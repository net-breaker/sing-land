#[allow(unused_imports)]
use super::*;

pub(super) async fn fetch_proxies_map(ep: &ClashApiEndpoint) -> Result<HashMap<String, ProxyNodeDto>, String> {
    let client = shared_clash_client()?;
    let url = build_api_url(&ep.base_url, &["proxies"], &[])?;

    let req = apply_auth(
        client.get(url).timeout(Duration::from_secs(5)),
        ep.secret.as_deref(),
    );
    let response = req.send().await.map_err(|e| e.to_string())?;

    if !response.status().is_success() {
        return Err(extract_error_message(response).await);
    }

    let payload: ClashProxiesPayload = response.json().await.map_err(|e| e.to_string())?;
    Ok(payload.proxies)
}

pub(super) enum SingleDelayOutcome {
    Measured(Option<u64>),
    ConnectionLost(String),
    Error(String),
}

pub(super) async fn probe_single_proxy_delay(
    client: &reqwest::Client,
    ep: &ClashApiEndpoint,
    name: &str,
    test_url: &str,
    test_timeout: u64,
) -> SingleDelayOutcome {
    let api_url = match build_api_url(
        &ep.base_url,
        &["proxies", name, "delay"],
        &[
            ("url", test_url.to_string()),
            ("timeout", test_timeout.to_string()),
        ],
    ) {
        Ok(url) => url,
        Err(e) => return SingleDelayOutcome::Error(e),
    };

    let req = apply_auth(
        client
            .get(api_url)
            .timeout(Duration::from_millis(test_timeout + 3_000)),
        ep.secret.as_deref(),
    );

    let response = match req.send().await {
        Ok(resp) => resp,
        Err(e) if e.is_timeout() => return SingleDelayOutcome::Measured(None),
        Err(e) if e.is_connect() => return SingleDelayOutcome::ConnectionLost(e.to_string()),
        Err(e) => return SingleDelayOutcome::Error(e.to_string()),
    };

    if !response.status().is_success() {
        // Clash API returns 503/504/408 when the node fails or times out the delay test.
        let status = response.status().as_u16();
        if status == 503 || status == 504 || status == 408 {
            return SingleDelayOutcome::Measured(None);
        }
        return SingleDelayOutcome::Error(extract_error_message(response).await);
    }

    let payload: Value = match response.json().await {
        Ok(val) => val,
        Err(e) => return SingleDelayOutcome::Error(e.to_string()),
    };
    let delay = payload
        .get("delay")
        .and_then(|v| v.as_u64())
        .filter(|&d| d > 0);
    SingleDelayOutcome::Measured(delay)
}

pub(super) async fn run_batch_delay_tests(
    ep: ClashApiEndpoint,
    probe: Option<DelayProbeConfig>,
    names: Vec<String>,
    custom_url: Option<String>,
    test_timeout: u64,
    test_id: Option<String>,
    app: Option<AppHandle>,
) -> Result<HashMap<String, u64>, String> {
    let mut unique_names = Vec::with_capacity(names.len());
    let mut seen = HashSet::with_capacity(names.len());
    for raw in names {
        let trimmed = raw.trim();
        if !trimmed.is_empty() && seen.insert(trimmed.to_string()) {
            unique_names.push(trimmed.to_string());
        }
    }

    if unique_names.is_empty() {
        return Ok(HashMap::new());
    }

    let client = shared_clash_client()?.clone();
    let probe_arc = probe.map(Arc::new);
    let semaphore = Arc::new(Semaphore::new(BATCH_DELAY_CONCURRENCY));
    let aborted = Arc::new(AtomicBool::new(false));
    let mut join_set = JoinSet::new();

    for name in unique_names {
        let permit_sem = Arc::clone(&semaphore);
        let client_clone = client.clone();
        let ep_clone = ep.clone();
        let probe_clone = probe_arc.clone();
        let url_clone = custom_url.clone();
        let aborted_clone = Arc::clone(&aborted);
        let app_clone = app.clone();
        let test_id_clone = test_id.clone();

        join_set.spawn(async move {
            let Ok(_permit) = permit_sem.acquire_owned().await else {
                return (name, SingleDelayOutcome::Measured(None));
            };
            if aborted_clone.load(Ordering::Relaxed) {
                return (
                    name,
                    SingleDelayOutcome::ConnectionLost("aborted".to_string()),
                );
            }

            let outcome = probe_node_auto(
                &client_clone,
                &ep_clone,
                probe_clone.as_deref(),
                &name,
                url_clone.as_deref(),
                test_timeout,
            )
            .await;

            match &outcome {
                SingleDelayOutcome::Measured(delay) => {
                    if let Some(app_handle) = &app_clone {
                        tray::on_node_delay_measured(app_handle, &name, *delay);
                        let _ = app_handle.emit(
                            NODE_DELAY_RESULT_EVENT,
                            NodeDelayResultEvent {
                                test_id: test_id_clone,
                                name: name.clone(),
                                delay: *delay,
                            },
                        );
                    }
                }
                SingleDelayOutcome::ConnectionLost(_) => {
                    aborted_clone.store(true, Ordering::Relaxed);
                }
                SingleDelayOutcome::Error(err) => {
                    tracing::debug!(
                        category = "Nodes",
                        "Delay test for '{}' failed: {}",
                        name,
                        err
                    );
                    if let Some(app_handle) = &app_clone {
                        tray::on_node_delay_measured(app_handle, &name, None);
                        let _ = app_handle.emit(
                            NODE_DELAY_RESULT_EVENT,
                            NodeDelayResultEvent {
                                test_id: test_id_clone,
                                name: name.clone(),
                                delay: None,
                            },
                        );
                    }
                }
            }

            (name, outcome)
        });
    }

    let mut delays = HashMap::new();
    let mut connection_lost_err: Option<String> = None;

    while let Some(joined) = join_set.join_next().await {
        let Ok((name, outcome)) = joined else {
            continue;
        };
        match outcome {
            SingleDelayOutcome::Measured(Some(delay)) => {
                delays.insert(name, delay);
            }
            SingleDelayOutcome::Measured(None) | SingleDelayOutcome::Error(_) => {}
            SingleDelayOutcome::ConnectionLost(err) => {
                if connection_lost_err.is_none() && err != "aborted" {
                    connection_lost_err = Some(err);
                }
                join_set.abort_all();
            }
        }
    }

    if let Some(err) = connection_lost_err {
        if delays.is_empty() {
            return Err(err);
        }
    }

    Ok(delays)
}

