use crate::singbox::{ClashApiEndpoint, SingboxManager};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use tauri::{AppHandle, Emitter, State};
use tokio::sync::Semaphore;
use tokio::task::JoinSet;
use url::Url;

const DEFAULT_DELAY_TEST_URL: &str = "https://www.gstatic.com/generate_204";
/// Per-node delay timeout in milliseconds. sing-box 1.14 performs a warm-up + measured HTTPS
/// probe for QUIC/Hysteria2/multiplex outbounds within a single timeout context, so 5s often
/// times out healthy nodes. Keep <= 30_000ms because sing-box's `/proxies/{name}/delay` parses
/// `timeout` as a signed 16-bit integer (max 32767).
const DEFAULT_DELAY_TIMEOUT_MS: u64 = 10_000;
const MIN_DELAY_TIMEOUT_MS: u64 = 1_000;
const MAX_DELAY_TIMEOUT_MS: u64 = 30_000;
/// Bounded concurrency for batch/group node probes so simultaneous QUIC/TLS handshakes do not
/// saturate the uplink or trigger remote server session limits.
const BATCH_DELAY_CONCURRENCY: usize = 6;
const NODE_DELAY_RESULT_EVENT: &str = "nodes://delay-result";

static SHARED_CLASH_CLIENT: OnceLock<reqwest::Client> = OnceLock::new();

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NodeDelayResultEvent {
    pub test_id: Option<String>,
    pub name: String,
    pub delay: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProxyHistoryItem {
    #[serde(default)]
    pub time: String,
    #[serde(default)]
    pub delay: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProxyNodeDto {
    #[serde(default)]
    pub name: String,
    #[serde(rename = "type", default)]
    pub proxy_type: String,
    #[serde(default)]
    pub now: Option<String>,
    #[serde(default)]
    pub all: Vec<String>,
    #[serde(default)]
    pub history: Vec<ProxyHistoryItem>,
    #[serde(default)]
    pub udp: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProxiesResponseDto {
    pub proxies: HashMap<String, ProxyNodeDto>,
    pub cache_file_enabled: bool,
}

#[derive(Debug, Deserialize)]
struct ClashProxiesPayload {
    #[serde(default)]
    proxies: HashMap<String, ProxyNodeDto>,
}

#[derive(Debug, Deserialize)]
struct ClashConfigsPayload {
    #[serde(default)]
    mode: String,
}

pub(crate) async fn resolve_endpoint(manager: &SingboxManager) -> Result<ClashApiEndpoint, String> {
    manager
        .clash_api_endpoint()
        .await
        .ok_or_else(|| "Clash API is not available for the active sing-box instance".to_string())
}

pub async fn get_clash_mode_for_endpoint(ep: &ClashApiEndpoint) -> Result<String, String> {
    let client = build_http_client(Duration::from_secs(5))?;
    let url = build_api_url(&ep.base_url, &["configs"], &[])?;

    let req = apply_auth(client.get(url), ep.secret.as_deref());
    let response = req.send().await.map_err(|e| e.to_string())?;

    if !response.status().is_success() {
        return Err(extract_error_message(response).await);
    }

    let payload: ClashConfigsPayload = response.json().await.map_err(|e| e.to_string())?;
    Ok(payload.mode.trim().to_ascii_lowercase())
}

pub async fn set_clash_mode_for_endpoint(ep: &ClashApiEndpoint, mode: &str) -> Result<(), String> {
    let client = build_http_client(Duration::from_secs(5))?;
    let url = build_api_url(&ep.base_url, &["configs"], &[])?;

    let req = apply_auth(client.patch(url), ep.secret.as_deref()).json(&json!({ "mode": mode }));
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
/// startup. This ensures profiles with `experimental.cache_file.enabled = true` (which may
/// restore an older mode from `cache.db`) still honor Singland's configured mode.
pub async fn reconcile_clash_mode_after_start(ep: ClashApiEndpoint, expected_mode: String) {
    const RETRY_DELAYS_MS: &[u64] = &[150, 300, 500, 800, 1200];

    for delay_ms in RETRY_DELAYS_MS {
        tokio::time::sleep(Duration::from_millis(*delay_ms)).await;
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

fn shared_clash_client() -> Result<&'static reqwest::Client, String> {
    if let Some(client) = SHARED_CLASH_CLIENT.get() {
        return Ok(client);
    }
    let client = reqwest::Client::builder()
        .no_proxy()
        .pool_max_idle_per_host(16)
        .build()
        .map_err(|e| e.to_string())?;
    let _ = SHARED_CLASH_CLIENT.set(client);
    Ok(SHARED_CLASH_CLIENT
        .get()
        .expect("SHARED_CLASH_CLIENT initialized"))
}

fn normalize_delay_timeout(timeout_ms: Option<u64>) -> u64 {
    timeout_ms
        .unwrap_or(DEFAULT_DELAY_TIMEOUT_MS)
        .clamp(MIN_DELAY_TIMEOUT_MS, MAX_DELAY_TIMEOUT_MS)
}

fn normalize_delay_url(url: Option<String>) -> String {
    url.map(|u| u.trim().to_string())
        .filter(|u| !u.is_empty())
        .unwrap_or_else(|| DEFAULT_DELAY_TEST_URL.to_string())
}

fn is_non_testable_proxy_type(proxy_type: &str) -> bool {
    matches!(
        proxy_type.trim().to_ascii_lowercase().as_str(),
        "reject" | "block" | "dns" | "compatible" | "pass"
    )
}

fn is_group_node(node: &ProxyNodeDto) -> bool {
    !node.all.is_empty()
}

/// Recursively collects all unique testable leaf proxy names belonging to `group_name`,
/// preserving encounter order and guarding against group reference cycles.
fn collect_group_leaf_nodes(
    proxies: &HashMap<String, ProxyNodeDto>,
    group_name: &str,
) -> Option<Vec<String>> {
    let root = proxies.get(group_name)?;
    let mut visited_groups = HashSet::new();
    let mut seen_leaves = HashSet::new();
    let mut leaves = Vec::new();

    fn walk(
        proxies: &HashMap<String, ProxyNodeDto>,
        current_name: &str,
        visited_groups: &mut HashSet<String>,
        seen_leaves: &mut HashSet<String>,
        leaves: &mut Vec<String>,
    ) {
        let Some(entry) = proxies.get(current_name) else {
            return;
        };
        if is_group_node(entry) {
            if !visited_groups.insert(current_name.to_string()) {
                return;
            }
            for child in &entry.all {
                walk(proxies, child, visited_groups, seen_leaves, leaves);
            }
        } else if !is_non_testable_proxy_type(&entry.proxy_type)
            && seen_leaves.insert(current_name.to_string())
        {
            leaves.push(current_name.to_string());
        }
    }

    if is_group_node(root) {
        walk(
            proxies,
            group_name,
            &mut visited_groups,
            &mut seen_leaves,
            &mut leaves,
        );
    } else if !is_non_testable_proxy_type(&root.proxy_type) {
        leaves.push(group_name.to_string());
    }
    Some(leaves)
}

fn resolve_leaf_name<'a>(
    proxies: &'a HashMap<String, ProxyNodeDto>,
    start: &'a str,
) -> &'a str {
    let mut visited = HashSet::new();
    let mut current = start;
    while visited.insert(current) {
        let Some(entry) = proxies.get(current) else {
            break;
        };
        if !is_group_node(entry) {
            return current;
        }
        let Some(now) = entry.now.as_deref().filter(|s| !s.is_empty()) else {
            break;
        };
        current = now;
    }
    current
}

async fn fetch_proxies_map(ep: &ClashApiEndpoint) -> Result<HashMap<String, ProxyNodeDto>, String> {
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

enum SingleDelayOutcome {
    Measured(Option<u64>),
    ConnectionLost(String),
    Error(String),
}

async fn probe_single_proxy_delay(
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

async fn run_batch_delay_tests(
    ep: ClashApiEndpoint,
    names: Vec<String>,
    test_url: String,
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
    let semaphore = Arc::new(Semaphore::new(BATCH_DELAY_CONCURRENCY));
    let aborted = Arc::new(AtomicBool::new(false));
    let mut join_set = JoinSet::new();

    for name in unique_names {
        let permit_sem = Arc::clone(&semaphore);
        let client_clone = client.clone();
        let ep_clone = ep.clone();
        let url_clone = test_url.clone();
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

            let outcome = probe_single_proxy_delay(
                &client_clone,
                &ep_clone,
                &name,
                &url_clone,
                test_timeout,
            )
            .await;

            match &outcome {
                SingleDelayOutcome::Measured(delay) => {
                    if let Some(app_handle) = &app_clone {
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

#[tauri::command]
pub async fn get_proxies(
    manager: State<'_, SingboxManager>,
) -> Result<ProxiesResponseDto, String> {
    let ep = resolve_endpoint(&manager).await?;
    let proxies = fetch_proxies_map(&ep).await?;
    Ok(ProxiesResponseDto {
        proxies,
        cache_file_enabled: ep.cache_file_enabled,
    })
}

#[tauri::command]
pub async fn select_proxy(
    group: String,
    node: String,
    manager: State<'_, SingboxManager>,
) -> Result<(), String> {
    let ep = resolve_endpoint(&manager).await?;
    let client = shared_clash_client()?;
    let url = build_api_url(&ep.base_url, &["proxies", &group], &[])?;

    let req = apply_auth(
        client.put(url).timeout(Duration::from_secs(5)),
        ep.secret.as_deref(),
    )
    .json(&json!({ "name": node }));
    let response = req.send().await.map_err(|e| e.to_string())?;

    if !response.status().is_success() {
        return Err(extract_error_message(response).await);
    }

    Ok(())
}

#[tauri::command]
pub async fn test_proxy_delay(
    name: String,
    url: Option<String>,
    timeout_ms: Option<u64>,
    manager: State<'_, SingboxManager>,
) -> Result<Option<u64>, String> {
    let ep = resolve_endpoint(&manager).await?;
    let test_timeout = normalize_delay_timeout(timeout_ms);
    let test_url = normalize_delay_url(url);
    let client = shared_clash_client()?;

    match probe_single_proxy_delay(client, &ep, &name, &test_url, test_timeout).await {
        SingleDelayOutcome::Measured(delay) => Ok(delay),
        SingleDelayOutcome::ConnectionLost(err) | SingleDelayOutcome::Error(err) => Err(err),
    }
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
    let test_timeout = normalize_delay_timeout(timeout_ms);
    let test_url = normalize_delay_url(url);

    run_batch_delay_tests(ep, names, test_url, test_timeout, test_id, Some(app)).await
}

/// Tests all unique testable leaf nodes reachable from `group` concurrently via per-node
/// `/proxies/{name}/delay` requests.
///
/// Using per-node probes instead of sing-box's `/group/{group}/delay` avoids:
/// 1. sing-box applying a single shared timeout across all waves of 10 nodes (which cancels
///    later waves in medium/large profiles before they finish), and
/// 2. `URLTestGroup.checking` mutex collisions returning `{}` when overlapping groups or
///    sing-box's own startup check run concurrently.
#[tauri::command]
pub async fn test_group_delay(
    group: String,
    url: Option<String>,
    timeout_ms: Option<u64>,
    test_id: Option<String>,
    app: AppHandle,
    manager: State<'_, SingboxManager>,
) -> Result<HashMap<String, u64>, String> {
    let ep = resolve_endpoint(&manager).await?;
    let test_timeout = normalize_delay_timeout(timeout_ms);
    let test_url = normalize_delay_url(url);

    let proxies = fetch_proxies_map(&ep).await?;
    let Some(leaf_nodes) = collect_group_leaf_nodes(&proxies, &group) else {
        return Err(format!("Proxy group '{group}' not found"));
    };

    let mut delays =
        run_batch_delay_tests(ep, leaf_nodes, test_url, test_timeout, test_id, Some(app)).await?;

    if let Some(group_entry) = proxies.get(&group) {
        for member in &group_entry.all {
            if delays.contains_key(member) {
                continue;
            }
            let resolved = resolve_leaf_name(&proxies, member);
            if let Some(&leaf_delay) = delays.get(resolved) {
                delays.insert(member.clone(), leaf_delay);
            }
        }
    }

    Ok(delays)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_encoded_clash_api_urls() {
        let url = build_api_url(
            "http://127.0.0.1:9090",
            &["proxies", "节点选择"],
            &[],
        )
        .unwrap();
        assert_eq!(
            url.as_str(),
            "http://127.0.0.1:9090/proxies/%E8%8A%82%E7%82%B9%E9%80%89%E6%8B%A9"
        );

        let delay_url = build_api_url(
            "http://127.0.0.1:9090/",
            &["proxies", "日本/东京 01", "delay"],
            &[
                ("url", DEFAULT_DELAY_TEST_URL.to_string()),
                ("timeout", "5000".to_string()),
            ],
        )
        .unwrap();
        assert_eq!(
            delay_url.path(),
            "/proxies/%E6%97%A5%E6%9C%AC%2F%E4%B8%9C%E4%BA%AC%2001/delay"
        );
        assert!(delay_url.query().unwrap().contains("timeout=5000"));
    }

    #[test]
    fn deserializes_clash_proxies_payload() {
        let raw = r#"{
            "proxies": {
                "Proxy": {
                    "type": "Selector",
                    "name": "Proxy",
                    "udp": true,
                    "now": "Node A",
                    "all": ["Node A", "Node B"],
                    "history": [{"time": "2026-01-01T00:00:00Z", "delay": 120}]
                },
                "Node A": {
                    "type": "Shadowsocks",
                    "name": "Node A",
                    "udp": true,
                    "history": [{"time": "2026-01-01T00:00:00Z", "delay": 120}]
                }
            }
        }"#;
        let parsed: ClashProxiesPayload = serde_json::from_str(raw).unwrap();
        let proxy = parsed.proxies.get("Proxy").unwrap();
        assert_eq!(proxy.proxy_type, "Selector");
        assert_eq!(proxy.now.as_deref(), Some("Node A"));
        assert_eq!(proxy.all, vec!["Node A", "Node B"]);
        assert_eq!(proxy.history.len(), 1);
        assert_eq!(proxy.history[0].delay, 120);
    }

    #[test]
    fn normalizes_delay_timeout_within_singbox_int16_bounds() {
        assert_eq!(normalize_delay_timeout(None), DEFAULT_DELAY_TIMEOUT_MS);
        assert_eq!(normalize_delay_timeout(Some(100)), MIN_DELAY_TIMEOUT_MS);
        assert_eq!(normalize_delay_timeout(Some(8_000)), 8_000);
        assert_eq!(normalize_delay_timeout(Some(60_000)), MAX_DELAY_TIMEOUT_MS);
        assert!(MAX_DELAY_TIMEOUT_MS <= i16::MAX as u64);
    }

    #[test]
    fn collects_unique_testable_leaf_nodes_with_cycle_guard() {
        let mut proxies = HashMap::new();
        proxies.insert(
            "Proxy".to_string(),
            ProxyNodeDto {
                name: "Proxy".to_string(),
                proxy_type: "Selector".to_string(),
                now: Some("Auto".to_string()),
                all: vec![
                    "Auto".to_string(),
                    "Node A".to_string(),
                    "Reject".to_string(),
                    "Direct".to_string(),
                ],
                history: vec![],
                udp: true,
            },
        );
        proxies.insert(
            "Auto".to_string(),
            ProxyNodeDto {
                name: "Auto".to_string(),
                proxy_type: "URLTest".to_string(),
                now: Some("Node B".to_string()),
                all: vec![
                    "Node A".to_string(),
                    "Node B".to_string(),
                    "Proxy".to_string(), // cycle back to parent
                ],
                history: vec![],
                udp: true,
            },
        );
        proxies.insert(
            "Node A".to_string(),
            ProxyNodeDto {
                name: "Node A".to_string(),
                proxy_type: "Hysteria2".to_string(),
                now: None,
                all: vec![],
                history: vec![],
                udp: true,
            },
        );
        proxies.insert(
            "Node B".to_string(),
            ProxyNodeDto {
                name: "Node B".to_string(),
                proxy_type: "VLESS".to_string(),
                now: None,
                all: vec![],
                history: vec![],
                udp: true,
            },
        );
        proxies.insert(
            "Reject".to_string(),
            ProxyNodeDto {
                name: "Reject".to_string(),
                proxy_type: "Reject".to_string(),
                now: None,
                all: vec![],
                history: vec![],
                udp: false,
            },
        );
        proxies.insert(
            "Direct".to_string(),
            ProxyNodeDto {
                name: "Direct".to_string(),
                proxy_type: "Direct".to_string(),
                now: None,
                all: vec![],
                history: vec![],
                udp: true,
            },
        );

        let leaves = collect_group_leaf_nodes(&proxies, "Proxy").unwrap();
        assert_eq!(leaves, vec!["Node A", "Node B", "Direct"]);
        assert_eq!(resolve_leaf_name(&proxies, "Proxy"), "Node B");
        assert!(collect_group_leaf_nodes(&proxies, "Missing").is_none());
    }
}
