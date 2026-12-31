#[allow(unused_imports)]
use super::*;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct NodeSelectionChangedEvent {
    group: String,
    node: String,
}

pub async fn fetch_proxies_for_manager(
    manager: &SingboxManager,
) -> Result<ProxiesResponseDto, String> {
    let ep = resolve_endpoint(manager).await?;
    let proxies = fetch_proxies_map(&ep).await?;
    Ok(ProxiesResponseDto {
        proxies,
        cache_file_enabled: ep.cache_file_enabled,
    })
}

pub async fn select_proxy_internal(
    app: &AppHandle,
    group: &str,
    node: &str,
    persist_and_emit: bool,
) -> Result<(), String> {
    let manager = app.state::<SingboxManager>();
    let ep = resolve_endpoint(&manager).await?;
    let client = shared_clash_client()?;
    let url = build_api_url(&ep.base_url, &["proxies", group], &[])?;

    let req = apply_auth(
        client.put(url).timeout(Duration::from_secs(5)),
        ep.secret.as_deref(),
    )
    .json(&json!({ "name": node }));
    let response = req.send().await.map_err(|e| e.to_string())?;

    if !response.status().is_success() {
        return Err(extract_error_message(response).await);
    }

    if persist_and_emit {
        if !ep.cache_file_enabled {
            let settings = app.state::<SettingsManager>();
            if let Some(selected_id) = settings.get_string("profile.selected") {
                let mut saved = settings
                    .get_value("profile.selectedNodes")
                    .and_then(|v| v.as_object().cloned())
                    .unwrap_or_default();
                let profile_entry = saved
                    .entry(selected_id)
                    .or_insert_with(|| Value::Object(Map::new()));
                if !profile_entry.is_object() {
                    *profile_entry = Value::Object(Map::new());
                }
                if let Some(obj) = profile_entry.as_object_mut() {
                    obj.insert(group.to_string(), Value::String(node.to_string()));
                }
                let next_val = Value::Object(saved);
                let _ = settings.set("profile.selectedNodes", next_val.clone());
                singbox::emit_external_setting_changed(app, "profile.selectedNodes", next_val);
            }
        }
        let _ = app.emit(
            "nodes://selection-changed",
            NodeSelectionChangedEvent {
                group: group.to_string(),
                node: node.to_string(),
            },
        );
    }

    tray::on_node_selected(app, group, node);
    Ok(())
}

#[tauri::command]
pub async fn get_proxies(
    manager: State<'_, SingboxManager>,
) -> Result<ProxiesResponseDto, String> {
    fetch_proxies_for_manager(&manager).await
}

#[tauri::command]
pub async fn select_proxy(
    group: String,
    node: String,
    app: AppHandle,
) -> Result<(), String> {
    select_proxy_internal(&app, &group, &node, false).await
}

pub(crate) async fn test_proxy_delay_internal(
    app: &AppHandle,
    manager: &SingboxManager,
    name: &str,
    url: Option<String>,
    timeout_ms: Option<u64>,
) -> Result<Option<u64>, String> {
    let ep = resolve_endpoint(manager).await?;
    let probe = manager.delay_probe_config().await;
    let test_timeout = normalize_delay_timeout(timeout_ms);
    let custom_url = url.map(|u| u.trim().to_string()).filter(|u| !u.is_empty());
    let client = shared_clash_client()?;

    // If the user clicked a group tile (e.g. URLTest/Selector), resolve its active leaf node so
    // it also benefits from the fast loopback SOCKS5 HTTP probe.
    let mut target_name = name.to_string();
    if let Some(ref probe_cfg) = probe {
        if !probe_cfg.user_by_tag.contains_key(&target_name) {
            if let Ok(proxies) = fetch_proxies_map(&ep).await {
                let resolved = resolve_leaf_name(&proxies, &target_name);
                if probe_cfg.user_by_tag.contains_key(resolved) {
                    target_name = resolved.to_string();
                }
            }
        }
    }

    match probe_node_auto(
        client,
        &ep,
        probe.as_ref(),
        &target_name,
        custom_url.as_deref(),
        test_timeout,
    )
    .await
    {
        SingleDelayOutcome::Measured(delay) => {
            tray::on_node_delay_measured(app, &target_name, delay);
            if target_name != name {
                tray::on_node_delay_measured(app, name, delay);
            }
            let _ = app.emit(
                NODE_DELAY_RESULT_EVENT,
                NodeDelayResultEvent {
                    test_id: None,
                    name: name.to_string(),
                    delay,
                },
            );
            Ok(delay)
        }
        SingleDelayOutcome::ConnectionLost(err) | SingleDelayOutcome::Error(err) => {
            tray::on_node_delay_measured(app, name, None);
            let _ = app.emit(
                NODE_DELAY_RESULT_EVENT,
                NodeDelayResultEvent {
                    test_id: None,
                    name: name.to_string(),
                    delay: None,
                },
            );
            Err(err)
        }
    }
}

#[tauri::command]
pub async fn test_proxy_delay(
    name: String,
    url: Option<String>,
    timeout_ms: Option<u64>,
    app: AppHandle,
    manager: State<'_, SingboxManager>,
) -> Result<Option<u64>, String> {
    test_proxy_delay_internal(&app, &manager, &name, url, timeout_ms).await
}

/// Tests a deduplicated batch of proxy nodes concurrently, giving each node its own independent
/// timeout and emitting progressive `nodes://delay-result` events as each probe finishes.
#[tauri::command]
pub async fn test_nodes_delay(
    names: Vec<String>,
    url: Option<String>,
    timeout_ms: Option<u64>,
    test_id: Option<String>,
    app: AppHandle,
    manager: State<'_, SingboxManager>,
) -> Result<HashMap<String, u64>, String> {
    let ep = resolve_endpoint(&manager).await?;
    let probe = manager.delay_probe_config().await;
    let test_timeout = normalize_delay_timeout(timeout_ms);
    let custom_url = url.map(|u| u.trim().to_string()).filter(|u| !u.is_empty());

    let res = run_batch_delay_tests(
        ep,
        probe,
        names,
        custom_url,
        test_timeout,
        test_id,
        Some(app.clone()),
    )
    .await?;
    let _ = tray::update_tray_menu_current(&app);
    Ok(res)
}

pub(crate) async fn test_group_delay_internal(
    app: &AppHandle,
    manager: &SingboxManager,
    group: &str,
    url: Option<String>,
    timeout_ms: Option<u64>,
    test_id: Option<String>,
) -> Result<HashMap<String, u64>, String> {
    let ep = resolve_endpoint(manager).await?;
    let probe = manager.delay_probe_config().await;
    let test_timeout = normalize_delay_timeout(timeout_ms);
    let custom_url = url.map(|u| u.trim().to_string()).filter(|u| !u.is_empty());

    let proxies = fetch_proxies_map(&ep).await?;
    let Some(leaf_nodes) = collect_group_leaf_nodes(&proxies, group) else {
        return Err(format!("Proxy group '{group}' not found"));
    };

    let mut delays = run_batch_delay_tests(
        ep,
        probe,
        leaf_nodes,
        custom_url,
        test_timeout,
        test_id,
        Some(app.clone()),
    )
    .await?;

    if let Some(group_entry) = proxies.get(group) {
        for member in &group_entry.all {
            if delays.contains_key(member) {
                continue;
            }
            let resolved = resolve_leaf_name(&proxies, member);
            if let Some(&leaf_delay) = delays.get(resolved) {
                delays.insert(member.clone(), leaf_delay);
                tray::on_node_delay_measured(app, member, Some(leaf_delay));
            }
        }
    }

    let _ = tray::update_tray_menu_current(app);
    Ok(delays)
}

/// Tests all unique testable leaf nodes reachable from `group` concurrently.
#[tauri::command]
pub async fn test_group_delay(
    group: String,
    url: Option<String>,
    timeout_ms: Option<u64>,
    test_id: Option<String>,
    app: AppHandle,
    manager: State<'_, SingboxManager>,
) -> Result<HashMap<String, u64>, String> {
    test_group_delay_internal(&app, &manager, &group, url, timeout_ms, test_id).await
}

