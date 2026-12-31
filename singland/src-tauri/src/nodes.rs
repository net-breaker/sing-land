use crate::config::AppConfig;
use crate::profiles::{resolve_profile_path, write_file_atomic};
use crate::singbox::{ClashApiEndpoint, SingboxManager};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use singland_service_protocol::security::generate_secure_secret;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::net::{SocketAddr, TcpListener};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, State};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::Semaphore;
use tokio::task::JoinSet;
use url::Url;

pub const INTERNAL_PROBE_INBOUND_TAG: &str = "singland-probe-in";

const DEFAULT_PROBE_HTTP_URL: &str = "http://www.gstatic.com/generate_204";
const DEFAULT_DELAY_TEST_URL: &str = "https://www.gstatic.com/generate_204";
/// Per-node delay timeout in milliseconds. Keep <= 30_000ms because sing-box's Clash API
/// `/proxies/{name}/delay` parses `timeout` as a signed 16-bit integer (max 32767).
const DEFAULT_DELAY_TIMEOUT_MS: u64 = 10_000;
const MIN_DELAY_TIMEOUT_MS: u64 = 1_000;
const MAX_DELAY_TIMEOUT_MS: u64 = 30_000;
/// When a cold QUIC/multiplexed node dial succeeds above this threshold, run one quick warm
/// follow-up probe to measure steady-state RTT (falling back to the first measurement if needed).
const WARM_FOLLOWUP_THRESHOLD_MS: u64 = 400;
const WARM_FOLLOWUP_TIMEOUT_MS: u64 = 4_000;
/// Bounded concurrency for batch/group node probes so simultaneous QUIC/TLS handshakes do not
/// saturate the uplink or trigger remote server session limits.
const BATCH_DELAY_CONCURRENCY: usize = 6;
const NODE_DELAY_RESULT_EVENT: &str = "nodes://delay-result";

static SHARED_CLASH_CLIENT: OnceLock<reqwest::Client> = OnceLock::new();

#[derive(Debug, Clone)]
pub struct DelayProbeConfig {
    pub port: u16,
    pub password: String,
    /// Maps outbound/endpoint tag -> ASCII SOCKS5 username (`"p0"`, `"p1"`, ...).
    pub user_by_tag: HashMap<String, String>,
    /// Tags using QUIC/multiplexed protocols where a cold session setup adds one-time latency.
    pub multiplexed_tags: HashSet<String>,
}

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

fn is_non_testable_proxy_type(proxy_type: &str) -> bool {
    matches!(
        proxy_type.trim().to_ascii_lowercase().as_str(),
        "reject" | "block" | "dns" | "compatible" | "pass"
    )
}

fn is_group_proxy_type(proxy_type: &str) -> bool {
    matches!(
        proxy_type.trim().to_ascii_lowercase().as_str(),
        "selector" | "urltest" | "fallback"
    )
}

fn is_multiplexed_outbound(item: &Value) -> bool {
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

fn pick_free_local_port() -> Result<u16, String> {
    let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    listener
        .local_addr()
        .map(|addr| addr.port())
        .map_err(|e| e.to_string())
}

fn unique_inbound_tag(inbounds: &[Value], preferred: &str) -> String {
    let exists = |candidate: &str| {
        inbounds
            .iter()
            .filter_map(|item| item.get("tag").and_then(Value::as_str))
            .any(|tag| tag == candidate)
    };
    if !exists(preferred) {
        return preferred.to_string();
    }
    let mut index = 1usize;
    loop {
        let candidate = format!("{preferred}-{index}");
        if !exists(&candidate) {
            return candidate;
        }
        index += 1;
    }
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
pub fn inject_delay_probe_into_config(
    config_json: &str,
) -> Result<(String, Option<DelayProbeConfig>), String> {
    let mut root: Value = serde_json::from_str(config_json)
        .map_err(|e| format!("Invalid sing-box JSON config: {e}"))?;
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
        return Ok((config_json.to_string(), None));
    }

    let port = pick_free_local_port()?;
    let password = generate_secure_secret()?;

    let mut inbounds: Vec<Value> = match root_obj.remove("inbounds") {
        Some(Value::Array(items)) => items,
        _ => Vec::new(),
    };
    let inbound_tag = unique_inbound_tag(&inbounds, INTERNAL_PROBE_INBOUND_TAG);

    let mut users = Vec::with_capacity(ordered_tags.len());
    let mut probe_rules = Vec::with_capacity(ordered_tags.len());
    let mut user_by_tag = HashMap::with_capacity(ordered_tags.len());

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

    let serialized = serde_json::to_string_pretty(&root).map_err(|e| e.to_string())?;
    Ok((
        serialized,
        Some(DelayProbeConfig {
            port,
            password,
            user_by_tag,
            multiplexed_tags,
        }),
    ))
}

#[derive(Debug, Clone)]
struct HttpProbeTarget {
    host: String,
    port: u16,
    host_header: String,
    path_and_query: String,
}

fn parse_http_probe_target(raw_url: &str) -> Option<HttpProbeTarget> {
    let parsed = Url::parse(raw_url).ok()?;
    if parsed.scheme() != "http" {
        return None;
    }
    let host = parsed.host_str()?.trim();
    if host.is_empty() || host.len() > 255 {
        return None;
    }
    let port = parsed.port().unwrap_or(80);
    let host_header = if port == 80 {
        host.to_string()
    } else {
        format!("{host}:{port}")
    };
    let mut path_and_query = parsed.path().to_string();
    if path_and_query.is_empty() {
        path_and_query.push('/');
    }
    if let Some(query) = parsed.query() {
        path_and_query.push('?');
        path_and_query.push_str(query);
    }
    Some(HttpProbeTarget {
        host: host.to_string(),
        port,
        host_header,
        path_and_query,
    })
}

fn parse_http_status_code(line: &str) -> Option<u16> {
    let rest = line.strip_prefix("HTTP/1.")?;
    let mut parts = rest.split_whitespace();
    let _minor = parts.next()?;
    let code_str = parts.next()?;
    code_str.parse::<u16>().ok()
}

async fn probe_once_via_socks5_http(
    port: u16,
    username: &str,
    password: &str,
    target: &HttpProbeTarget,
    timeout_ms: u64,
) -> SingleDelayOutcome {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let timeout_dur = Duration::from_millis(timeout_ms);

    let fut = async {
        let mut stream = match TcpStream::connect(addr).await {
            Ok(s) => s,
            Err(e) if e.kind() == std::io::ErrorKind::ConnectionRefused => {
                return SingleDelayOutcome::ConnectionLost(e.to_string());
            }
            Err(_) => return SingleDelayOutcome::Measured(None),
        };
        let _ = stream.set_nodelay(true);

        // 1. SOCKS5 method negotiation (RFC 1928): Username/Password (0x02).
        if stream.write_all(&[0x05, 0x01, 0x02]).await.is_err() {
            return SingleDelayOutcome::Measured(None);
        }
        let mut method_resp = [0u8; 2];
        if stream.read_exact(&mut method_resp).await.is_err()
            || method_resp[0] != 0x05
            || method_resp[1] != 0x02
        {
            return SingleDelayOutcome::Measured(None);
        }

        // 2. Username/Password subnegotiation (RFC 1929).
        let u_bytes = username.as_bytes();
        let p_bytes = password.as_bytes();
        if u_bytes.len() > 255 || p_bytes.len() > 255 {
            return SingleDelayOutcome::Error("SOCKS5 credentials exceed 255 bytes".to_string());
        }
        let mut auth_req = Vec::with_capacity(3 + u_bytes.len() + p_bytes.len());
        auth_req.push(0x01);
        auth_req.push(u_bytes.len() as u8);
        auth_req.extend_from_slice(u_bytes);
        auth_req.push(p_bytes.len() as u8);
        auth_req.extend_from_slice(p_bytes);
        if stream.write_all(&auth_req).await.is_err() {
            return SingleDelayOutcome::Measured(None);
        }
        let mut auth_resp = [0u8; 2];
        if stream.read_exact(&mut auth_resp).await.is_err() || auth_resp[1] != 0x00 {
            return SingleDelayOutcome::Measured(None);
        }

        // 3. SOCKS5 CONNECT with remote domain resolution (ATYP = 0x03).
        let host_bytes = target.host.as_bytes();
        let mut connect_req = Vec::with_capacity(7 + host_bytes.len());
        connect_req.extend_from_slice(&[0x05, 0x01, 0x00, 0x03, host_bytes.len() as u8]);
        connect_req.extend_from_slice(host_bytes);
        connect_req.push((target.port >> 8) as u8);
        connect_req.push((target.port & 0xff) as u8);

        let start = Instant::now();
        if stream.write_all(&connect_req).await.is_err() {
            return SingleDelayOutcome::Measured(None);
        }

        let mut reply_hdr = [0u8; 4];
        if stream.read_exact(&mut reply_hdr).await.is_err()
            || reply_hdr[0] != 0x05
            || reply_hdr[1] != 0x00
        {
            return SingleDelayOutcome::Measured(None);
        }

        let addr_tail_len: usize = match reply_hdr[3] {
            0x01 => 4 + 2,
            0x04 => 16 + 2,
            0x03 => {
                let mut len_buf = [0u8; 1];
                if stream.read_exact(&mut len_buf).await.is_err() {
                    return SingleDelayOutcome::Measured(None);
                }
                len_buf[0] as usize + 2
            }
            _ => return SingleDelayOutcome::Measured(None),
        };
        let mut discard = vec![0u8; addr_tail_len];
        if stream.read_exact(&mut discard).await.is_err() {
            return SingleDelayOutcome::Measured(None);
        }

        // 4. Send minimal HTTP/1.1 HEAD probe and wait for status line.
        let http_req = format!(
            "HEAD {} HTTP/1.1\r\nHost: {}\r\nUser-Agent: singland-probe/1.0\r\nConnection: close\r\n\r\n",
            target.path_and_query, target.host_header
        );
        if stream.write_all(http_req.as_bytes()).await.is_err() || stream.flush().await.is_err() {
            return SingleDelayOutcome::Measured(None);
        }

        let mut buf = [0u8; 512];
        let mut filled = 0usize;
        loop {
            if filled >= buf.len() {
                break;
            }
            match stream.read(&mut buf[filled..]).await {
                Ok(0) => break,
                Ok(n) => {
                    filled += n;
                    if buf[..filled].contains(&b'\n') {
                        break;
                    }
                }
                Err(_) => return SingleDelayOutcome::Measured(None),
            }
        }

        if filled == 0 {
            return SingleDelayOutcome::Measured(None);
        }
        let line_end = buf[..filled]
            .iter()
            .position(|&b| b == b'\n')
            .unwrap_or(filled);
        let status_line = std::str::from_utf8(&buf[..line_end]).unwrap_or("").trim();
        let Some(code) = parse_http_status_code(status_line) else {
            return SingleDelayOutcome::Measured(None);
        };
        if !(200..=399).contains(&code) {
            return SingleDelayOutcome::Measured(None);
        }

        let elapsed_ms = start.elapsed().as_millis().max(1) as u64;
        SingleDelayOutcome::Measured(Some(elapsed_ms))
    };

    match tokio::time::timeout(timeout_dur, fut).await {
        Ok(outcome) => outcome,
        Err(_) => SingleDelayOutcome::Measured(None),
    }
}

async fn probe_via_socks5_with_warmup(
    probe: &DelayProbeConfig,
    tag: &str,
    username: &str,
    target: &HttpProbeTarget,
    timeout_ms: u64,
) -> SingleDelayOutcome {
    let first = probe_once_via_socks5_http(
        probe.port,
        username,
        &probe.password,
        target,
        timeout_ms,
    )
    .await;

    match first {
        SingleDelayOutcome::Measured(Some(cold_ms))
            if cold_ms > WARM_FOLLOWUP_THRESHOLD_MS && probe.multiplexed_tags.contains(tag) =>
        {
            let followup_timeout = timeout_ms.min(WARM_FOLLOWUP_TIMEOUT_MS);
            if let SingleDelayOutcome::Measured(Some(warm_ms)) = probe_once_via_socks5_http(
                probe.port,
                username,
                &probe.password,
                target,
                followup_timeout,
            )
            .await
            {
                return SingleDelayOutcome::Measured(Some(warm_ms));
            }
            SingleDelayOutcome::Measured(Some(cold_ms))
        }
        other => other,
    }
}

async fn probe_node_auto(
    client: &reqwest::Client,
    ep: &ClashApiEndpoint,
    probe: Option<&DelayProbeConfig>,
    name: &str,
    custom_url: Option<&str>,
    test_timeout: u64,
) -> SingleDelayOutcome {
    if let Some(probe_cfg) = probe {
        if let Some(username) = probe_cfg.user_by_tag.get(name) {
            let http_target = match custom_url {
                None => parse_http_probe_target(DEFAULT_PROBE_HTTP_URL),
                Some(raw) => parse_http_probe_target(raw),
            };
            if let Some(target) = http_target {
                return probe_via_socks5_with_warmup(
                    probe_cfg,
                    name,
                    username,
                    &target,
                    test_timeout,
                )
                .await;
            }
        }
    }

    let clash_url = custom_url.unwrap_or(DEFAULT_DELAY_TEST_URL);
    probe_single_proxy_delay(client, ep, name, clash_url, test_timeout).await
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
    let probe = manager.delay_probe_config().await;
    let test_timeout = normalize_delay_timeout(timeout_ms);
    let custom_url = url.map(|u| u.trim().to_string()).filter(|u| !u.is_empty());
    let client = shared_clash_client()?;

    // If the user clicked a group tile (e.g. URLTest/Selector), resolve its active leaf node so
    // it also benefits from the fast loopback SOCKS5 HTTP probe.
    let mut target_name = name.clone();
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
    let probe = manager.delay_probe_config().await;
    let test_timeout = normalize_delay_timeout(timeout_ms);
    let custom_url = url.map(|u| u.trim().to_string()).filter(|u| !u.is_empty());

    run_batch_delay_tests(ep, probe, names, custom_url, test_timeout, test_id, Some(app)).await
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
    let ep = resolve_endpoint(&manager).await?;
    let probe = manager.delay_probe_config().await;
    let test_timeout = normalize_delay_timeout(timeout_ms);
    let custom_url = url.map(|u| u.trim().to_string()).filter(|u| !u.is_empty());

    let proxies = fetch_proxies_map(&ep).await?;
    let Some(leaf_nodes) = collect_group_leaf_nodes(&proxies, &group) else {
        return Err(format!("Proxy group '{group}' not found"));
    };

    let mut delays = run_batch_delay_tests(
        ep,
        probe,
        leaf_nodes,
        custom_url,
        test_timeout,
        test_id,
        Some(app),
    )
    .await?;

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

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileOutboundDto {
    pub index: usize,
    pub tag: String,
    pub outbound_type: String,
    pub category: String,
    pub server: String,
    pub server_port: Option<u16>,
    pub detour: String,
    pub tls_enabled: bool,
    pub transport_type: String,
    pub members: Vec<String>,
    pub default_member: String,
    pub url: String,
    pub interval: String,
    pub raw_json: Value,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileOutboundsResultDto {
    pub outbounds: Vec<ProfileOutboundDto>,
    pub endpoints: Vec<String>,
}

fn classify_outbound_category(outbound_type: &str) -> &'static str {
    match outbound_type.trim().to_ascii_lowercase().as_str() {
        "selector" | "urltest" | "fallback" => "group",
        "direct" | "block" | "dns" | "reject" => "builtin",
        _ => "proxy",
    }
}

fn extract_profile_outbounds_from_root(root: &Value) -> ProfileOutboundsResultDto {
    let mut outbounds = Vec::new();
    if let Some(items) = root.get("outbounds").and_then(Value::as_array) {
        for (index, item) in items.iter().enumerate() {
            let Some(obj) = item.as_object() else {
                continue;
            };
            let tag = obj
                .get("tag")
                .and_then(Value::as_str)
                .map(str::trim)
                .unwrap_or("")
                .to_string();
            let outbound_type = obj
                .get("type")
                .and_then(Value::as_str)
                .map(str::trim)
                .unwrap_or("")
                .to_string();
            let category = classify_outbound_category(&outbound_type).to_string();
            let server = obj
                .get("server")
                .and_then(Value::as_str)
                .map(str::trim)
                .unwrap_or("")
                .to_string();
            let server_port = obj
                .get("server_port")
                .and_then(Value::as_u64)
                .and_then(|p| u16::try_from(p).ok());
            let detour = obj
                .get("detour")
                .and_then(Value::as_str)
                .map(str::trim)
                .unwrap_or("")
                .to_string();
            let tls_enabled = obj
                .get("tls")
                .and_then(|t| t.get("enabled"))
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let transport_type = obj
                .get("transport")
                .and_then(|t| t.get("type"))
                .and_then(Value::as_str)
                .map(str::trim)
                .unwrap_or("")
                .to_string();
            let members = obj
                .get("outbounds")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(Value::as_str)
                        .map(|s| s.to_string())
                        .collect()
                })
                .unwrap_or_default();
            let default_member = obj
                .get("default")
                .and_then(Value::as_str)
                .map(str::trim)
                .unwrap_or("")
                .to_string();
            let url = obj
                .get("url")
                .and_then(Value::as_str)
                .map(str::trim)
                .unwrap_or("")
                .to_string();
            let interval = obj
                .get("interval")
                .and_then(Value::as_str)
                .map(str::trim)
                .unwrap_or("")
                .to_string();

            outbounds.push(ProfileOutboundDto {
                index,
                tag,
                outbound_type,
                category,
                server,
                server_port,
                detour,
                tls_enabled,
                transport_type,
                members,
                default_member,
                url,
                interval,
                raw_json: item.clone(),
            });
        }
    }

    let mut endpoints = Vec::new();
    if let Some(items) = root.get("endpoints").and_then(Value::as_array) {
        for item in items {
            if let Some(tag) = item
                .get("tag")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                endpoints.push(tag.to_string());
            }
        }
    }

    ProfileOutboundsResultDto {
        outbounds,
        endpoints,
    }
}

fn validate_outbound_value(outbound: &Value) -> Result<(String, String), String> {
    let obj = outbound
        .as_object()
        .ok_or_else(|| "Outbound configuration must be a JSON object".to_string())?;
    let tag = obj
        .get("tag")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "Outbound 'tag' is required".to_string())?
        .to_string();
    let outbound_type = obj
        .get("type")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "Outbound 'type' is required".to_string())?
        .to_string();

    if let Some(port_val) = obj.get("server_port") {
        let valid_port = port_val
            .as_u64()
            .map(|p| (1..=65535).contains(&p))
            .unwrap_or(false);
        if !valid_port {
            return Err("Outbound 'server_port' must be an integer between 1 and 65535".to_string());
        }
    }

    if is_group_proxy_type(&outbound_type) {
        let members = obj
            .get("outbounds")
            .and_then(Value::as_array)
            .ok_or_else(|| format!("Group outbound '{tag}' must define an 'outbounds' array"))?;
        if members.is_empty() {
            return Err(format!(
                "Group outbound '{tag}' must contain at least one member"
            ));
        }
        for member in members {
            let Some(m) = member.as_str().map(str::trim).filter(|s| !s.is_empty()) else {
                return Err(format!(
                    "Group outbound '{tag}' contains an invalid member entry"
                ));
            };
            if m == tag {
                return Err(format!("Group outbound '{tag}' cannot reference itself"));
            }
        }
    }

    Ok((tag, outbound_type))
}

fn rename_outbound_references(root: &mut Value, old_tag: &str, new_tag: &str) {
    if old_tag == new_tag {
        return;
    }

    if let Some(outbounds) = root.get_mut("outbounds").and_then(Value::as_array_mut) {
        for item in outbounds {
            let Some(obj) = item.as_object_mut() else {
                continue;
            };
            if let Some(members) = obj.get_mut("outbounds").and_then(Value::as_array_mut) {
                for m in members {
                    if m.as_str() == Some(old_tag) {
                        *m = Value::String(new_tag.to_string());
                    }
                }
            }
            if obj.get("default").and_then(Value::as_str) == Some(old_tag) {
                obj.insert("default".to_string(), Value::String(new_tag.to_string()));
            }
            if obj.get("detour").and_then(Value::as_str) == Some(old_tag) {
                obj.insert("detour".to_string(), Value::String(new_tag.to_string()));
            }
        }
    }

    if let Some(route) = root.get_mut("route").and_then(Value::as_object_mut) {
        if route.get("final").and_then(Value::as_str) == Some(old_tag) {
            route.insert("final".to_string(), Value::String(new_tag.to_string()));
        }
        if route.get("default_domain_resolver").and_then(Value::as_str) == Some(old_tag) {
            route.insert(
                "default_domain_resolver".to_string(),
                Value::String(new_tag.to_string()),
            );
        }
        if let Some(rules) = route.get_mut("rules").and_then(Value::as_array_mut) {
            for rule in rules {
                if let Some(obj) = rule.as_object_mut() {
                    if obj.get("outbound").and_then(Value::as_str) == Some(old_tag) {
                        obj.insert("outbound".to_string(), Value::String(new_tag.to_string()));
                    }
                }
            }
        }
        if let Some(rule_sets) = route.get_mut("rule_set").and_then(Value::as_array_mut) {
            for rs in rule_sets {
                if let Some(obj) = rs.as_object_mut() {
                    if obj.get("download_detour").and_then(Value::as_str) == Some(old_tag) {
                        obj.insert(
                            "download_detour".to_string(),
                            Value::String(new_tag.to_string()),
                        );
                    }
                }
            }
        }
    }

    if let Some(dns) = root.get_mut("dns").and_then(Value::as_object_mut) {
        if let Some(servers) = dns.get_mut("servers").and_then(Value::as_array_mut) {
            for server in servers {
                if let Some(obj) = server.as_object_mut() {
                    if obj.get("detour").and_then(Value::as_str) == Some(old_tag) {
                        obj.insert("detour".to_string(), Value::String(new_tag.to_string()));
                    }
                }
            }
        }
    }

    if let Some(endpoints) = root.get_mut("endpoints").and_then(Value::as_array_mut) {
        for ep in endpoints {
            if let Some(obj) = ep.as_object_mut() {
                if obj.get("detour").and_then(Value::as_str) == Some(old_tag) {
                    obj.insert("detour".to_string(), Value::String(new_tag.to_string()));
                }
            }
        }
    }
}

fn sync_outbound_group_memberships(
    outbounds: &mut [Value],
    target_tag: &str,
    join_groups: &[String],
) -> Result<(), String> {
    let desired: HashSet<&str> = join_groups
        .iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty() && *s != target_tag)
        .collect();

    for item in outbounds.iter_mut() {
        let Some(obj) = item.as_object_mut() else {
            continue;
        };
        let group_type = obj.get("type").and_then(Value::as_str).unwrap_or("");
        if !is_group_proxy_type(group_type) {
            continue;
        }
        let group_tag = obj
            .get("tag")
            .and_then(Value::as_str)
            .map(str::trim)
            .unwrap_or("")
            .to_string();
        if group_tag.is_empty() || group_tag == target_tag {
            continue;
        }

        let should_include = desired.contains(group_tag.as_str());
        let Some(members) = obj.get_mut("outbounds").and_then(Value::as_array_mut) else {
            continue;
        };
        let currently_in = members.iter().any(|m| m.as_str() == Some(target_tag));

        if should_include && !currently_in {
            members.push(Value::String(target_tag.to_string()));
        } else if !should_include && currently_in {
            if members.len() <= 1 {
                return Err(format!(
                    "Cannot remove '{target_tag}' from group '{group_tag}' because it is the only member"
                ));
            }
            members.retain(|m| m.as_str() != Some(target_tag));
            if obj.get("default").and_then(Value::as_str) == Some(target_tag) {
                obj.remove("default");
            }
        }
    }

    Ok(())
}

pub(crate) fn upsert_outbound_in_config_json(
    config_json: &str,
    original_tag: Option<&str>,
    outbound: Value,
    join_groups: Option<&[String]>,
) -> Result<(String, ProfileOutboundsResultDto), String> {
    let (new_tag, new_type) = validate_outbound_value(&outbound)?;

    let mut root: Value = serde_json::from_str(config_json)
        .map_err(|e| format!("Invalid sing-box JSON config: {e}"))?;
    let root_obj = root
        .as_object_mut()
        .ok_or_else(|| "sing-box configuration root must be a JSON object".to_string())?;

    let outbounds_val = root_obj
        .entry("outbounds".to_string())
        .or_insert_with(|| Value::Array(Vec::new()));
    if !outbounds_val.is_array() {
        return Err("Profile 'outbounds' field is not an array".to_string());
    }
    let outbounds = outbounds_val.as_array_mut().expect("outbounds is array");

    let trimmed_original = original_tag.map(str::trim).filter(|s| !s.is_empty());

    let duplicate_exists = outbounds.iter().any(|item| {
        let Some(existing_tag) = item.get("tag").and_then(Value::as_str).map(str::trim) else {
            return false;
        };
        if existing_tag != new_tag {
            return false;
        }
        trimmed_original != Some(existing_tag)
    });
    if duplicate_exists {
        return Err(format!("An outbound with tag '{new_tag}' already exists"));
    }

    if let Some(old_tag) = trimmed_original {
        let pos = outbounds
            .iter()
            .position(|item| item.get("tag").and_then(Value::as_str).map(str::trim) == Some(old_tag))
            .ok_or_else(|| format!("Outbound '{old_tag}' not found in profile"))?;
        outbounds[pos] = outbound;
        if old_tag != new_tag {
            rename_outbound_references(&mut root, old_tag, &new_tag);
        }
    } else {
        // Insert new proxy nodes before trailing built-in outbounds (direct/block/dns) when present.
        let insert_idx = if classify_outbound_category(&new_type) == "proxy" {
            outbounds
                .iter()
                .position(|item| {
                    let kind = item.get("type").and_then(Value::as_str).unwrap_or("");
                    classify_outbound_category(kind) == "builtin"
                })
                .unwrap_or(outbounds.len())
        } else {
            outbounds.len()
        };
        outbounds.insert(insert_idx, outbound);
    }

    if let Some(groups) = join_groups {
        if !is_group_proxy_type(&new_type) {
            if let Some(outbounds_mut) = root.get_mut("outbounds").and_then(Value::as_array_mut) {
                sync_outbound_group_memberships(outbounds_mut, &new_tag, groups)?;
            }
        }
    }

    let summary = extract_profile_outbounds_from_root(&root);
    let formatted = serde_json::to_string_pretty(&root).map_err(|e| e.to_string())?;
    Ok((formatted, summary))
}

pub(crate) fn delete_outbound_in_config_json(
    config_json: &str,
    tag: &str,
) -> Result<(String, ProfileOutboundsResultDto), String> {
    let target_tag = tag.trim();
    if target_tag.is_empty() {
        return Err("Outbound tag is required".to_string());
    }

    let mut root: Value = serde_json::from_str(config_json)
        .map_err(|e| format!("Invalid sing-box JSON config: {e}"))?;

    // Guard against deleting an outbound that is the sole remaining member of any group.
    if let Some(outbounds) = root.get("outbounds").and_then(Value::as_array) {
        for item in outbounds {
            let Some(obj) = item.as_object() else {
                continue;
            };
            let group_type = obj.get("type").and_then(Value::as_str).unwrap_or("");
            if !is_group_proxy_type(group_type) {
                continue;
            }
            let group_tag = obj.get("tag").and_then(Value::as_str).unwrap_or("");
            if group_tag == target_tag {
                continue;
            }
            if let Some(members) = obj.get("outbounds").and_then(Value::as_array) {
                let remaining = members
                    .iter()
                    .filter(|m| m.as_str() != Some(target_tag))
                    .count();
                if members.iter().any(|m| m.as_str() == Some(target_tag)) && remaining == 0 {
                    return Err(format!(
                        "Cannot delete '{target_tag}': it is the only member of group '{group_tag}'"
                    ));
                }
            }
        }
    }

    let outbounds = root
        .get_mut("outbounds")
        .and_then(Value::as_array_mut)
        .ok_or_else(|| "Profile does not contain an 'outbounds' array".to_string())?;

    let pos = outbounds
        .iter()
        .position(|item| item.get("tag").and_then(Value::as_str).map(str::trim) == Some(target_tag))
        .ok_or_else(|| format!("Outbound '{target_tag}' not found in profile"))?;
    outbounds.remove(pos);

    for item in outbounds.iter_mut() {
        let Some(obj) = item.as_object_mut() else {
            continue;
        };
        if let Some(members) = obj.get_mut("outbounds").and_then(Value::as_array_mut) {
            members.retain(|m| m.as_str() != Some(target_tag));
        }
        if obj.get("default").and_then(Value::as_str) == Some(target_tag) {
            obj.remove("default");
        }
        if obj.get("detour").and_then(Value::as_str) == Some(target_tag) {
            obj.remove("detour");
        }
    }

    let summary = extract_profile_outbounds_from_root(&root);
    let formatted = serde_json::to_string_pretty(&root).map_err(|e| e.to_string())?;
    Ok((formatted, summary))
}

#[tauri::command]
pub fn get_profile_outbounds(
    profile_path: String,
    config: State<'_, AppConfig>,
) -> Result<ProfileOutboundsResultDto, String> {
    let resolved = resolve_profile_path(&profile_path, &config.profiles_directory, false)?;
    let content = fs::read_to_string(&resolved).map_err(|e| e.to_string())?;
    let root: Value = serde_json::from_str(&content)
        .map_err(|e| format!("Invalid sing-box JSON config: {e}"))?;
    Ok(extract_profile_outbounds_from_root(&root))
}

#[tauri::command]
pub fn upsert_profile_outbound(
    profile_path: String,
    original_tag: Option<String>,
    outbound: Value,
    join_groups: Option<Vec<String>>,
    config: State<'_, AppConfig>,
) -> Result<ProfileOutboundsResultDto, String> {
    let resolved = resolve_profile_path(&profile_path, &config.profiles_directory, false)?;
    let content = fs::read_to_string(&resolved).map_err(|e| e.to_string())?;
    let (updated_json, result) = upsert_outbound_in_config_json(
        &content,
        original_tag.as_deref(),
        outbound,
        join_groups.as_deref(),
    )?;
    write_file_atomic(&resolved, &updated_json)?;
    Ok(result)
}

#[tauri::command]
pub fn delete_profile_outbound(
    profile_path: String,
    tag: String,
    config: State<'_, AppConfig>,
) -> Result<ProfileOutboundsResultDto, String> {
    let resolved = resolve_profile_path(&profile_path, &config.profiles_directory, false)?;
    let content = fs::read_to_string(&resolved).map_err(|e| e.to_string())?;
    let (updated_json, result) = delete_outbound_in_config_json(&content, &tag)?;
    write_file_atomic(&resolved, &updated_json)?;
    Ok(result)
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

    #[test]
    fn parses_http_probe_targets_and_status_lines() {
        let target = parse_http_probe_target(DEFAULT_PROBE_HTTP_URL).unwrap();
        assert_eq!(target.host, "www.gstatic.com");
        assert_eq!(target.port, 80);
        assert_eq!(target.host_header, "www.gstatic.com");
        assert_eq!(target.path_and_query, "/generate_204");

        let custom = parse_http_probe_target("http://example.com:8080/check?a=1").unwrap();
        assert_eq!(custom.host_header, "example.com:8080");
        assert_eq!(custom.path_and_query, "/check?a=1");

        assert!(parse_http_probe_target("https://www.gstatic.com/generate_204").is_none());
        assert_eq!(parse_http_status_code("HTTP/1.1 204 No Content"), Some(204));
        assert_eq!(parse_http_status_code("HTTP/1.0 200 OK"), Some(200));
        assert_eq!(parse_http_status_code("INVALID"), None);
    }

    #[test]
    fn injects_delay_probe_inbound_and_auth_rules_ahead_of_clash_mode() {
        let raw = r#"{
            "inbounds": [
                { "type": "mixed", "tag": "mixed-in", "listen": "127.0.0.1", "listen_port": 7890 }
            ],
            "outbounds": [
                { "type": "selector", "tag": "Proxy", "outbounds": ["HY2", "VLESS", "direct"] },
                { "type": "hysteria2", "tag": "HY2", "server": "1.1.1.1", "server_port": 443, "password": "pw" },
                { "type": "vless", "tag": "VLESS", "server": "2.2.2.2", "server_port": 443, "uuid": "00000000-0000-0000-0000-000000000000" },
                { "type": "direct", "tag": "direct" },
                { "type": "block", "tag": "block" }
            ],
            "route": {
                "rules": [
                    { "clash_mode": "direct", "outbound": "direct" }
                ],
                "final": "Proxy"
            }
        }"#;

        let (updated, probe) = inject_delay_probe_into_config(raw).unwrap();
        let probe = probe.expect("probe config injected");
        assert!(probe.port > 0);
        assert_eq!(probe.password.len(), 64);
        assert!(probe.user_by_tag.contains_key("HY2"));
        assert!(probe.user_by_tag.contains_key("VLESS"));
        assert!(probe.user_by_tag.contains_key("direct"));
        assert!(!probe.user_by_tag.contains_key("Proxy"));
        assert!(!probe.user_by_tag.contains_key("block"));
        assert!(probe.multiplexed_tags.contains("HY2"));
        assert!(!probe.multiplexed_tags.contains("VLESS"));

        let parsed: Value = serde_json::from_str(&updated).unwrap();
        let rules = parsed["route"]["rules"].as_array().unwrap();
        // Probe rules must come ahead of clash_mode=direct so probing works in Direct mode.
        assert_eq!(rules.len(), 4);
        assert_eq!(rules[0]["inbound"][0], INTERNAL_PROBE_INBOUND_TAG);
        assert_eq!(rules[3]["clash_mode"], "direct");
    }

    #[test]
    fn injected_delay_probe_config_passes_bundled_singbox_check_if_available() {
        let bin_name = if cfg!(target_os = "windows") {
            "sing-box.exe"
        } else {
            "sing-box"
        };
        let candidates = [
            std::path::PathBuf::from(format!("../resources/sing-box/{bin_name}")),
            std::path::PathBuf::from(format!("resources/sing-box/{bin_name}")),
        ];
        let Some(singbox_bin) = candidates.into_iter().find(|p| p.is_file()) else {
            return;
        };

        let raw = r#"{
            "inbounds": [
                { "type": "mixed", "tag": "mixed-in", "listen": "127.0.0.1", "listen_port": 7890 }
            ],
            "outbounds": [
                { "type": "selector", "tag": "Proxy", "outbounds": ["HY2", "direct"] },
                { "type": "hysteria2", "tag": "HY2", "server": "1.1.1.1", "server_port": 443, "password": "pw", "tls": { "enabled": true, "server_name": "example.com" } },
                { "type": "direct", "tag": "direct" }
            ],
            "route": {
                "rules": [
                    { "clash_mode": "direct", "outbound": "direct" }
                ],
                "final": "Proxy"
            }
        }"#;
        let (updated, _) = inject_delay_probe_into_config(raw).unwrap();
        let tmp = std::env::temp_dir().join(format!(
            "singland-probe-check-{}.json",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::write(&tmp, updated).unwrap();
        let out = std::process::Command::new(&singbox_bin)
            .args(["check", "-c", &tmp.to_string_lossy(), "--disable-color"])
            .output()
            .unwrap();
        let _ = std::fs::remove_file(&tmp);
        assert!(
            out.status.success(),
            "sing-box check failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    #[tokio::test]
    async fn probes_http_head_through_mock_socks5_server() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();

        let server = tokio::spawn(async move {
            let (mut sock, _) = listener.accept().await.unwrap();
            // 1. Method negotiation
            let mut m = [0u8; 3];
            sock.read_exact(&mut m).await.unwrap();
            assert_eq!(m, [0x05, 0x01, 0x02]);
            sock.write_all(&[0x05, 0x02]).await.unwrap();

            // 2. Username/password auth
            let mut ver_ulen = [0u8; 2];
            sock.read_exact(&mut ver_ulen).await.unwrap();
            assert_eq!(ver_ulen[0], 0x01);
            let mut u = vec![0u8; ver_ulen[1] as usize];
            sock.read_exact(&mut u).await.unwrap();
            assert_eq!(u, b"p0");
            let mut plen = [0u8; 1];
            sock.read_exact(&mut plen).await.unwrap();
            let mut p = vec![0u8; plen[0] as usize];
            sock.read_exact(&mut p).await.unwrap();
            assert_eq!(p, b"secret");
            sock.write_all(&[0x01, 0x00]).await.unwrap();

            // 3. CONNECT with domain ATYP=0x03
            let mut hdr = [0u8; 5];
            sock.read_exact(&mut hdr).await.unwrap();
            assert_eq!(&hdr[..4], &[0x05, 0x01, 0x00, 0x03]);
            let mut domain = vec![0u8; hdr[4] as usize];
            sock.read_exact(&mut domain).await.unwrap();
            assert_eq!(domain, b"www.gstatic.com");
            let mut port_bytes = [0u8; 2];
            sock.read_exact(&mut port_bytes).await.unwrap();
            assert_eq!(u16::from_be_bytes(port_bytes), 80);
            sock.write_all(&[0x05, 0x00, 0x00, 0x01, 127, 0, 0, 1, 0, 0])
                .await
                .unwrap();

            // 4. HTTP HEAD request
            let mut req_buf = [0u8; 256];
            let n = sock.read(&mut req_buf).await.unwrap();
            let req_text = std::str::from_utf8(&req_buf[..n]).unwrap();
            assert!(req_text.starts_with("HEAD /generate_204 HTTP/1.1\r\n"));
            assert!(req_text.contains("Host: www.gstatic.com\r\n"));
            sock.write_all(b"HTTP/1.1 204 No Content\r\nContent-Length: 0\r\n\r\n")
                .await
                .unwrap();
        });

        let target = parse_http_probe_target(DEFAULT_PROBE_HTTP_URL).unwrap();
        let outcome = probe_once_via_socks5_http(port, "p0", "secret", &target, 3_000).await;
        server.await.unwrap();
        match outcome {
            SingleDelayOutcome::Measured(Some(ms)) => assert!((1..3_000).contains(&ms)),
            _ => panic!("expected successful SOCKS5 HTTP probe measurement"),
        }
    }

    #[test]
    fn upserts_renames_syncs_groups_and_deletes_profile_outbounds() {
        let raw = r#"{
            "outbounds": [
                { "type": "selector", "tag": "Proxy", "outbounds": ["Node-1", "direct"], "default": "Node-1" },
                { "type": "vless", "tag": "Node-1", "server": "1.1.1.1", "server_port": 443, "uuid": "abc", "tls": { "enabled": true } },
                { "type": "direct", "tag": "direct" }
            ],
            "route": {
                "final": "Node-1",
                "rules": [{ "outbound": "Node-1", "domain": ["example.com"] }]
            }
        }"#;

        // 1. Add a new node and attach it to "Proxy"
        let new_node = json!({
            "type": "hysteria2",
            "tag": "Node-2",
            "server": "2.2.2.2",
            "server_port": 8443,
            "password": "pw",
            "tls": { "enabled": true }
        });
        let (after_add, res_add) = upsert_outbound_in_config_json(
            raw,
            None,
            new_node,
            Some(&["Proxy".to_string()]),
        )
        .unwrap();
        assert_eq!(res_add.outbounds.len(), 4);
        let proxy_group = res_add.outbounds.iter().find(|o| o.tag == "Proxy").unwrap();
        assert!(proxy_group.members.contains(&"Node-2".to_string()));
        // Inserted before built-in "direct"
        assert_eq!(res_add.outbounds[2].tag, "Node-2");
        assert_eq!(res_add.outbounds[3].tag, "direct");

        // 2. Rename Node-1 -> Node-1-Renamed and verify reference propagation
        let renamed_node = json!({
            "type": "vless",
            "tag": "Node-1-Renamed",
            "server": "1.1.1.2",
            "server_port": 443,
            "uuid": "abc",
            "tls": { "enabled": true }
        });
        let (after_rename, res_rename) = upsert_outbound_in_config_json(
            &after_add,
            Some("Node-1"),
            renamed_node,
            None,
        )
        .unwrap();
        let parsed_rename: Value = serde_json::from_str(&after_rename).unwrap();
        assert_eq!(parsed_rename["route"]["final"], "Node-1-Renamed");
        assert_eq!(parsed_rename["route"]["rules"][0]["outbound"], "Node-1-Renamed");
        let proxy_after_rename = res_rename.outbounds.iter().find(|o| o.tag == "Proxy").unwrap();
        assert_eq!(proxy_after_rename.default_member, "Node-1-Renamed");
        assert!(proxy_after_rename.members.contains(&"Node-1-Renamed".to_string()));
        assert!(!proxy_after_rename.members.contains(&"Node-1".to_string()));

        // 3. Delete Node-2 and verify cleanup from Proxy group
        let (_after_delete, res_delete) =
            delete_outbound_in_config_json(&after_rename, "Node-2").unwrap();
        assert_eq!(res_delete.outbounds.len(), 3);
        let proxy_after_delete = res_delete.outbounds.iter().find(|o| o.tag == "Proxy").unwrap();
        assert!(!proxy_after_delete.members.contains(&"Node-2".to_string()));
    }
}
