#[allow(unused_imports)]
use super::*;

pub async fn get_clash_mode_for_endpoint(ep: &ClashApiEndpoint) -> Result<String, String> {
    let client = shared_clash_client()?;
    let url = build_api_url(&ep.base_url, &["configs"], &[])?;

    let req = apply_auth(
        client.get(url).timeout(Duration::from_secs(5)),
        ep.secret.as_deref(),
    );
    let response = req.send().await.map_err(|e| e.to_string())?;

    if !response.status().is_success() {
        return Err(extract_error_message(response).await);
    }

    let payload: ClashConfigsPayload = response.json().await.map_err(|e| e.to_string())?;
    Ok(payload.mode.trim().to_ascii_lowercase())
}

pub async fn set_clash_mode_for_endpoint(ep: &ClashApiEndpoint, mode: &str) -> Result<(), String> {
    let client = shared_clash_client()?;
    let url = build_api_url(&ep.base_url, &["configs"], &[])?;

    let req = apply_auth(
        client.patch(url).timeout(Duration::from_secs(5)),
        ep.secret.as_deref(),
    )
    .json(&json!({ "mode": mode }));
    let response = req.send().await.map_err(|e| e.to_string())?;

    if !response.status().is_success() {
        return Err(extract_error_message(response).await);
    }

    Ok(())
}

/// Switches the active sing-box Clash mode live via `PATCH /configs` if sing-box is running.
/// Returns `Ok(true)` if applied to a running instance, `Ok(false)` if sing-box is not running.
pub async fn set_clash_mode(manager: &SingboxManager, mode: &str) -> Result<bool, String> {
    let Some(ep) = manager.clash_api_endpoint().await else {
        return Ok(false);
    };
    set_clash_mode_for_endpoint(&ep, mode).await?;
    Ok(true)
}

/// Reconciles the running sing-box Clash mode with the user's persisted mode right after
/// startup. Waits for the Clash API readiness signal first so requests succeed on the first
/// attempt without tripping Windows TCP SYN retransmission stalls.
pub async fn reconcile_clash_mode_after_start(
    ep: ClashApiEndpoint,
    expected_mode: String,
    mut ready_rx: tokio::sync::watch::Receiver<bool>,
) {
    if !*ready_rx.borrow() {
        let wait_res = tokio::time::timeout(
            Duration::from_secs(4),
            ready_rx.wait_for(|&ready| ready),
        )
        .await;
        if matches!(wait_res, Ok(Err(_))) {
            // Core stopped before becoming ready.
            return;
        }
    }

    const RETRY_DELAYS_MS: &[u64] = &[0, 150, 350, 700, 1200];

    for &delay_ms in RETRY_DELAYS_MS {
        if delay_ms > 0 {
            tokio::time::sleep(Duration::from_millis(delay_ms)).await;
        }
        if ready_rx.has_changed().is_err() {
            return;
        }
        match get_clash_mode_for_endpoint(&ep).await {
            Ok(current_mode) => {
                if current_mode != expected_mode {
                    if let Err(err) = set_clash_mode_for_endpoint(&ep, &expected_mode).await {
                        tracing::warn!(
                            category = "ProxyMode",
                            "Failed to reconcile Clash mode '{}' -> '{}': {}",
                            current_mode,
                            expected_mode,
                            err
                        );
                    } else {
                        tracing::info!(
                            category = "ProxyMode",
                            "Reconciled Clash mode from '{}' to '{}'",
                            current_mode,
                            expected_mode
                        );
                    }
                }
                return;
            }
            Err(_) => continue,
        }
    }
}

pub(crate) fn build_http_client(timeout: Duration) -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_millis(500))
        .timeout(timeout)
        .no_proxy()
        .build()
        .map_err(|e| e.to_string())
}

pub(crate) fn build_api_url(
    base_url: &str,
    segments: &[&str],
    query: &[(&str, String)],
) -> Result<Url, String> {
    let mut url = Url::parse(base_url).map_err(|e| format!("Invalid Clash API URL: {e}"))?;
    {
        let mut path_segments = url
            .path_segments_mut()
            .map_err(|_| "Clash API URL cannot be a base".to_string())?;
        path_segments.pop_if_empty();
        for segment in segments {
            path_segments.push(segment);
        }
    }
    if !query.is_empty() {
        let mut pairs = url.query_pairs_mut();
        for (key, value) in query {
            pairs.append_pair(key, value);
        }
    }
    Ok(url)
}

pub(crate) fn apply_auth(req: reqwest::RequestBuilder, secret: Option<&str>) -> reqwest::RequestBuilder {
    match secret {
        Some(token) if !token.is_empty() => req.header("Authorization", format!("Bearer {token}")),
        _ => req,
    }
}

pub(crate) async fn extract_error_message(response: reqwest::Response) -> String {
    let status = response.status();
    if let Ok(text) = response.text().await {
        if let Ok(json_val) = serde_json::from_str::<Value>(&text) {
            if let Some(msg) = json_val.get("message").and_then(|m| m.as_str()) {
                return format!("HTTP {}: {}", status.as_u16(), msg);
            }
        }
        let trimmed = text.trim();
        if !trimmed.is_empty() {
            return format!("HTTP {}: {}", status.as_u16(), trimmed);
        }
    }
    format!("HTTP {}", status.as_u16())
}

pub(super) fn shared_clash_client() -> Result<&'static reqwest::Client, String> {
    if let Some(client) = SHARED_CLASH_CLIENT.get() {
        return Ok(client);
    }
    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_millis(500))
        .no_proxy()
        .pool_max_idle_per_host(16)
        .build()
        .map_err(|e| e.to_string())?;
    let _ = SHARED_CLASH_CLIENT.set(client);
    Ok(SHARED_CLASH_CLIENT
        .get()
        .expect("SHARED_CLASH_CLIENT initialized"))
}

pub(super) fn normalize_delay_timeout(timeout_ms: Option<u64>) -> u64 {
    timeout_ms
        .unwrap_or(DEFAULT_DELAY_TIMEOUT_MS)
        .clamp(MIN_DELAY_TIMEOUT_MS, MAX_DELAY_TIMEOUT_MS)
}

pub(super) fn is_non_testable_proxy_type(proxy_type: &str) -> bool {
    matches!(
        proxy_type.trim().to_ascii_lowercase().as_str(),
        "reject" | "block" | "dns" | "compatible" | "pass"
    )
}

pub(super) fn is_group_proxy_type(proxy_type: &str) -> bool {
    matches!(
        proxy_type.trim().to_ascii_lowercase().as_str(),
        "selector" | "urltest" | "fallback"
    )
}

pub(super) fn is_multiplexed_outbound(item: &Value) -> bool {
    let kind = item
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    if matches!(
        kind.as_str(),
        "hysteria" | "hysteria2" | "tuic" | "anytls" | "wireguard" | "tailscale" | "snell"
    ) {
        return true;
    }
    item.get("multiplex")
        .and_then(|m| m.get("enabled"))
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

pub(super) fn pick_free_local_port() -> Result<u16, String> {
    crate::singbox_config_utils::pick_free_local_port()
}

pub(super) fn unique_inbound_tag(inbounds: &[Value], preferred: &str) -> String {
    crate::singbox_config_utils::unique_tag_in_items(inbounds, preferred, preferred)
}

/// Injects an internal loopback-only SOCKS5 inbound (`singland-probe-in`) with per-outbound
/// `auth_user` routing rules into the runtime sing-box config JSON.
///
/// Why this is needed: sing-box 1.14's Clash API `/proxies/{name}/delay` strips `http://` URLs
/// (forcing HTTPS), executes two sequential HTTPS requests for QUIC/multiplexed outbounds, and
/// hardcodes a 5-second `http.Client{Timeout: C.TCPTimeout}` regardless of the caller's `timeout`
/// query parameter. Routing lightweight `HEAD http://www.gstatic.com/generate_204` probes through
/// a dedicated loopback SOCKS5 inbound avoids the hardcoded 5s TLS stall, works identically in
/// `rule`, `global`, and `direct` modes, and matches the latency behavior of Mihomo/v2rayN.
pub fn inject_delay_probe_into_value(
    root: &mut Value,
) -> Result<Option<DelayProbeConfig>, String> {
    let root_obj = root
        .as_object_mut()
        .ok_or_else(|| "sing-box configuration root must be a JSON object".to_string())?;

    let mut ordered_tags: Vec<String> = Vec::new();
    let mut seen_tags: HashSet<String> = HashSet::new();
    let mut multiplexed_tags: HashSet<String> = HashSet::new();

    for section in ["outbounds", "endpoints"] {
        if let Some(items) = root_obj.get(section).and_then(Value::as_array) {
            for item in items {
                let Some(tag) = item
                    .get("tag")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                else {
                    continue;
                };
                let kind = item.get("type").and_then(Value::as_str).unwrap_or("");
                if is_group_proxy_type(kind) || is_non_testable_proxy_type(kind) {
                    continue;
                }
                if seen_tags.insert(tag.to_string()) {
                    ordered_tags.push(tag.to_string());
                }
                if is_multiplexed_outbound(item) {
                    multiplexed_tags.insert(tag.to_string());
                }
            }
        }
    }

    if ordered_tags.is_empty() {
        return Ok(None);
    }

    let port = pick_free_local_port()?;
    let password = generate_secure_secret()?;

    let mut inbounds: Vec<Value> = match root_obj.remove("inbounds") {
        Some(Value::Array(items)) => items,
        _ => Vec::new(),
    };
    let inbound_tag = unique_inbound_tag(&inbounds, INTERNAL_PROBE_INBOUND_TAG);

    let mut users = Vec::with_capacity(ordered_tags.len() + 1);
    let mut probe_rules = Vec::with_capacity(ordered_tags.len() + 1);
    let mut user_by_tag = HashMap::with_capacity(ordered_tags.len());

    let dns_user = INTERNAL_PROBE_DNS_USER.to_string();
    users.push(json!({
        "username": dns_user,
        "password": password,
    }));
    probe_rules.push(json!({
        "inbound": [inbound_tag],
        "auth_user": [dns_user],
        "action": "hijack-dns",
    }));

    for (idx, tag) in ordered_tags.into_iter().enumerate() {
        let username = format!("p{idx}");
        users.push(json!({
            "username": username,
            "password": password,
        }));
        probe_rules.push(json!({
            "inbound": [inbound_tag],
            "auth_user": [username],
            "outbound": tag,
        }));
        user_by_tag.insert(tag, username);
    }

    inbounds.push(json!({
        "type": "socks",
        "tag": inbound_tag,
        "listen": "127.0.0.1",
        "listen_port": port,
        "users": users,
    }));
    root_obj.insert("inbounds".to_string(), Value::Array(inbounds));

    let route_val = root_obj
        .entry("route".to_string())
        .or_insert_with(|| Value::Object(Map::new()));
    if !route_val.is_object() {
        *route_val = Value::Object(Map::new());
    }
    let route_obj = route_val.as_object_mut().expect("route is object");
    let existing_rules: Vec<Value> = match route_obj.remove("rules") {
        Some(Value::Array(items)) => items,
        _ => Vec::new(),
    };

    let mut merged_rules = Vec::with_capacity(probe_rules.len() + existing_rules.len());
    merged_rules.extend(probe_rules);
    merged_rules.extend(existing_rules);
    route_obj.insert("rules".to_string(), Value::Array(merged_rules));

    Ok(Some(DelayProbeConfig {
        port,
        password,
        dns_user,
        user_by_tag,
        multiplexed_tags,
    }))
}

