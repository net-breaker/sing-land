use crate::config::AppConfig;
use crate::proxy_settings::is_leading_infra_rule;
use crate::rules::OutboundSummaryDto;
use crate::settings::SettingsManager;
use crate::singbox::SingboxManager;
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::net::IpAddr;
use std::path::Path;
use std::process::Stdio;
use std::sync::{Mutex, OnceLock};
use tauri::{AppHandle, Emitter, State};
use tokio::process::Command;

pub const ENDPOINTS_KEY: &str = "endpoints";
pub const DEFAULT_TAILSCALE_CONTROL_URL: &str = "https://controlplane.tailscale.com";
pub const DEFAULT_WIREGUARD_MTU: u32 = 1408;
pub const MIN_ENDPOINT_MTU: u32 = 1280;
pub const MAX_ENDPOINT_MTU: u32 = 65535;
pub const VALID_ENDPOINT_TYPES: &[&str] = &["tailscale", "wireguard"];

fn default_true() -> bool {
    true
}

fn default_tailscale_control_url() -> String {
    DEFAULT_TAILSCALE_CONTROL_URL.to_string()
}

fn default_magic_dns_domains() -> Vec<String> {
    vec![".ts.net".to_string()]
}

fn default_wireguard_mtu() -> u32 {
    DEFAULT_WIREGUARD_MTU
}

fn default_allowed_ips() -> Vec<String> {
    vec!["0.0.0.0/0".to_string(), "::/0".to_string()]
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TailscaleEndpointConfig {
    #[serde(default)]
    pub auth_key: String,
    #[serde(default = "default_tailscale_control_url")]
    pub control_url: String,
    #[serde(default)]
    pub hostname: String,
    #[serde(default)]
    pub ephemeral: bool,
    #[serde(default = "default_true")]
    pub accept_routes: bool,
    #[serde(default)]
    pub exit_node: String,
    #[serde(default)]
    pub exit_node_allow_lan_access: bool,
    #[serde(default)]
    pub advertise_routes: Vec<String>,
    #[serde(default)]
    pub advertise_exit_node: bool,
    #[serde(default)]
    pub system_interface: bool,
    #[serde(default)]
    pub system_interface_name: String,
    #[serde(default)]
    pub system_interface_mtu: u32,
    #[serde(default = "default_true")]
    pub magic_dns_enabled: bool,
    #[serde(default = "default_magic_dns_domains")]
    pub magic_dns_domains: Vec<String>,
    #[serde(default)]
    pub accept_default_resolvers: bool,
    #[serde(default)]
    pub udp_timeout: String,
}

impl Default for TailscaleEndpointConfig {
    fn default() -> Self {
        Self {
            auth_key: String::new(),
            control_url: default_tailscale_control_url(),
            hostname: String::new(),
            ephemeral: false,
            accept_routes: true,
            exit_node: String::new(),
            exit_node_allow_lan_access: false,
            advertise_routes: Vec::new(),
            advertise_exit_node: false,
            system_interface: false,
            system_interface_name: String::new(),
            system_interface_mtu: 0,
            magic_dns_enabled: true,
            magic_dns_domains: default_magic_dns_domains(),
            accept_default_resolvers: false,
            udp_timeout: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WireGuardPeerConfig {
    pub address: String,
    pub port: u16,
    pub public_key: String,
    #[serde(default)]
    pub pre_shared_key: String,
    #[serde(default = "default_allowed_ips")]
    pub allowed_ips: Vec<String>,
    #[serde(default)]
    pub persistent_keepalive_interval: u16,
    #[serde(default)]
    pub reserved: Vec<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WireGuardEndpointConfig {
    #[serde(default)]
    pub system: bool,
    #[serde(default)]
    pub name: String,
    #[serde(default = "default_wireguard_mtu")]
    pub mtu: u32,
    #[serde(default)]
    pub address: Vec<String>,
    #[serde(default)]
    pub private_key: String,
    #[serde(default)]
    pub listen_port: u16,
    #[serde(default)]
    pub peers: Vec<WireGuardPeerConfig>,
    #[serde(default)]
    pub udp_timeout: String,
}

impl Default for WireGuardEndpointConfig {
    fn default() -> Self {
        Self {
            system: false,
            name: String::new(),
            mtu: DEFAULT_WIREGUARD_MTU,
            address: Vec::new(),
            private_key: String::new(),
            listen_port: 0,
            peers: Vec::new(),
            udp_timeout: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ManagedEndpoint {
    pub id: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    pub tag: String,
    pub endpoint_type: String,
    #[serde(default)]
    pub remark: String,
    #[serde(default)]
    pub detour: String,
    #[serde(default = "default_true")]
    pub auto_route: bool,
    #[serde(default)]
    pub route_cidrs: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tailscale: Option<TailscaleEndpointConfig>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wireguard: Option<WireGuardEndpointConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileEndpointDto {
    pub tag: String,
    pub endpoint_type: String,
    pub system_interface: bool,
    pub detour: String,
    pub addresses: Vec<String>,
    pub peers_count: usize,
    pub primary_peer: String,
    pub control_url: String,
    pub hostname: String,
    pub accept_routes: bool,
    pub exit_node: String,
    pub overridden_by_managed: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EndpointRuntimeHint {
    pub tag: String,
    pub state: String,
    pub auth_url: Option<String>,
    pub last_message: String,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EndpointsOverviewDto {
    pub profile_endpoints: Vec<ProfileEndpointDto>,
    pub outbounds: Vec<OutboundSummaryDto>,
    pub runtime_hints: Vec<EndpointRuntimeHint>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WireGuardKeypairDto {
    pub private_key: String,
    pub public_key: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParsedWireGuardConfDto {
    pub mtu: u32,
    pub address: Vec<String>,
    pub private_key: String,
    pub listen_port: u16,
    pub peers: Vec<WireGuardPeerConfig>,
    pub suggested_route_cidrs: Vec<String>,
}

// ---------------------------------------------------------------------------
// Runtime log hint tracking (Tailscale login URLs & endpoint status)
// ---------------------------------------------------------------------------

static RUNTIME_HINTS: OnceLock<Mutex<HashMap<String, EndpointRuntimeHint>>> = OnceLock::new();

fn runtime_hints_store() -> &'static Mutex<HashMap<String, EndpointRuntimeHint>> {
    RUNTIME_HINTS.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn get_runtime_hints_snapshot() -> Vec<EndpointRuntimeHint> {
    let Ok(guard) = runtime_hints_store().lock() else {
        return Vec::new();
    };
    let mut list: Vec<EndpointRuntimeHint> = guard.values().cloned().collect();
    list.sort_by(|a, b| a.tag.cmp(&b.tag));
    list
}

pub fn reset_runtime_hints(app: &AppHandle) {
    let changed = if let Ok(mut guard) = runtime_hints_store().lock() {
        let was_non_empty = !guard.is_empty();
        guard.clear();
        was_non_empty
    } else {
        false
    };
    if changed {
        let _ = app.emit("endpoints://runtime-event", Vec::<EndpointRuntimeHint>::new());
    }
}

fn parse_runtime_hint_from_log(level: &str, message: &str) -> Option<(String, String, Option<String>)> {
    static EP_TAG_RE: OnceLock<Regex> = OnceLock::new();
    static URL_RE: OnceLock<Regex> = OnceLock::new();

    let ep_re = EP_TAG_RE.get_or_init(|| {
        Regex::new(r"(?i)endpoint/(?:tailscale|wireguard)\[([^\]]+)\]").expect("valid ep tag regex")
    });
    let url_re = URL_RE.get_or_init(|| {
        Regex::new(r#"https?://[^\s"'<>]+"#).expect("valid url regex")
    });

    let tag = ep_re
        .captures(message)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str().trim().to_string());

    let lower = message.to_ascii_lowercase();

    // Detect Tailscale interactive authentication URL in sing-box / tsnet logs.
    let auth_url = if lower.contains("authenticate")
        || lower.contains("authurl")
        || lower.contains("login.tailscale.com")
        || lower.contains("to login")
        || lower.contains("visit:")
    {
        url_re.find(message).map(|m| {
            m.as_str()
                .trim_end_matches([',', '.', ';', ')', ']'])
                .to_string()
        })
    } else {
        None
    };

    if let Some(url) = auth_url {
        let resolved_tag = tag.unwrap_or_else(|| "*".to_string());
        return Some((resolved_tag, "needs_auth".to_string(), Some(url)));
    }

    let resolved_tag = tag?;

    if level.eq_ignore_ascii_case("error") || level.eq_ignore_ascii_case("fatal") {
        return Some((resolved_tag, "error".to_string(), None));
    }

    if lower.contains("started")
        || lower.contains("connected")
        || lower.contains("authenticated")
        || lower.contains("running")
        || lower.contains("tailscale up")
    {
        return Some((resolved_tag, "connected".to_string(), None));
    }

    None
}

pub fn observe_singbox_log(app: &AppHandle, level: &str, message: &str) {
    let Some((tag, state, auth_url)) = parse_runtime_hint_from_log(level, message) else {
        return;
    };

    let now = chrono::Utc::now().timestamp_millis();
    let snapshot = {
        let Ok(mut guard) = runtime_hints_store().lock() else {
            return;
        };
        let entry = guard
            .entry(tag.clone())
            .or_insert_with(|| EndpointRuntimeHint {
                tag: tag.clone(),
                state: state.clone(),
                auth_url: None,
                last_message: String::new(),
                updated_at: now,
            });
        let prev_state = entry.state.clone();
        let prev_url = entry.auth_url.clone();

        entry.state = state.clone();
        if let Some(url) = auth_url {
            entry.auth_url = Some(url);
        } else if state == "connected" {
            entry.auth_url = None;
        }
        entry.last_message = message.trim().to_string();
        entry.updated_at = now;

        if prev_state == entry.state && prev_url == entry.auth_url {
            return;
        }

        let mut list: Vec<EndpointRuntimeHint> = guard.values().cloned().collect();
        list.sort_by(|a, b| a.tag.cmp(&b.tag));
        list
    };

    let _ = app.emit("endpoints://runtime-event", snapshot);
}

// ---------------------------------------------------------------------------
// Validation & normalization
// ---------------------------------------------------------------------------

fn normalize_cidr(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_whitespace) {
        return Err(format!("Invalid CIDR entry '{raw}'"));
    }
    if let Some((ip_part, prefix_part)) = trimmed.split_once('/') {
        let ip: IpAddr = ip_part
            .parse()
            .map_err(|_| format!("Invalid IP address in CIDR '{trimmed}'"))?;
        let prefix: u8 = prefix_part
            .parse()
            .map_err(|_| format!("Invalid prefix length in CIDR '{trimmed}'"))?;
        let max_prefix = if ip.is_ipv4() { 32 } else { 128 };
        if prefix > max_prefix {
            return Err(format!(
                "CIDR prefix /{prefix} exceeds maximum /{max_prefix} in '{trimmed}'"
            ));
        }
        Ok(format!("{ip}/{prefix}"))
    } else {
        let ip: IpAddr = trimmed
            .parse()
            .map_err(|_| format!("Invalid IP or CIDR '{trimmed}'"))?;
        let prefix = if ip.is_ipv4() { 32 } else { 128 };
        Ok(format!("{ip}/{prefix}"))
    }
}

fn normalize_cidr_list(items: &[String]) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for raw in items {
        for part in raw.split([',', '，', '\n', '\r']) {
            let trimmed = part.trim();
            if trimmed.is_empty() {
                continue;
            }
            let normalized = normalize_cidr(trimmed)?;
            if seen.insert(normalized.clone()) {
                out.push(normalized);
            }
        }
    }
    Ok(out)
}

fn normalize_string_list(items: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for raw in items {
        for part in raw.split([',', '，', '\n', '\r']) {
            let trimmed = part.trim();
            if trimmed.is_empty() {
                continue;
            }
            if seen.insert(trimmed.to_string()) {
                out.push(trimmed.to_string());
            }
        }
    }
    out
}

fn validate_control_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return Ok(DEFAULT_TAILSCALE_CONTROL_URL.to_string());
    }
    let parsed = url::Url::parse(trimmed)
        .map_err(|e| format!("Invalid Tailscale control URL '{trimmed}': {e}"))?;
    if !matches!(parsed.scheme(), "http" | "https") || parsed.host_str().is_none() {
        return Err(format!(
            "Tailscale control URL must use http:// or https:// with a valid host: '{trimmed}'"
        ));
    }
    Ok(trimmed.to_string())
}

fn validate_mtu(mtu: u32, allow_zero: bool, label: &str) -> Result<u32, String> {
    if allow_zero && mtu == 0 {
        return Ok(0);
    }
    if !(MIN_ENDPOINT_MTU..=MAX_ENDPOINT_MTU).contains(&mtu) {
        return Err(format!(
            "{label} MTU must be between {MIN_ENDPOINT_MTU} and {MAX_ENDPOINT_MTU}"
        ));
    }
    Ok(mtu)
}

fn sanitize_state_dir_segment(raw: &str) -> String {
    let mut out: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_') {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect();
    if out.is_empty() || out.chars().all(|c| c == '_') {
        out = "default".to_string();
    }
    if out.len() > 64 {
        out.truncate(64);
    }
    out
}

impl ManagedEndpoint {
    pub fn normalized(&self) -> Result<Self, String> {
        let id = self.id.trim().to_string();
        if id.is_empty() {
            return Err("Endpoint ID cannot be empty".to_string());
        }

        let tag = self.tag.trim().to_string();
        if tag.is_empty() {
            return Err("Endpoint tag cannot be empty".to_string());
        }
        if tag.chars().any(char::is_whitespace) {
            return Err(format!("Endpoint tag '{tag}' must not contain whitespace"));
        }

        let endpoint_type = self.endpoint_type.trim().to_ascii_lowercase();
        if !VALID_ENDPOINT_TYPES.contains(&endpoint_type.as_str()) {
            return Err(format!(
                "Unsupported endpoint type '{}'; expected one of: {}",
                self.endpoint_type,
                VALID_ENDPOINT_TYPES.join(", ")
            ));
        }

        let route_cidrs = normalize_cidr_list(&self.route_cidrs)?;

        let (tailscale, wireguard) = match endpoint_type.as_str() {
            "tailscale" => {
                let raw_ts = self.tailscale.clone().unwrap_or_default();
                let control_url = validate_control_url(&raw_ts.control_url)?;
                let advertise_routes = normalize_cidr_list(&raw_ts.advertise_routes)?;
                let system_interface_mtu = validate_mtu(
                    raw_ts.system_interface_mtu,
                    true,
                    "Tailscale system interface",
                )?;
                let magic_dns_domains = normalize_string_list(&raw_ts.magic_dns_domains);

                let ts = TailscaleEndpointConfig {
                    auth_key: raw_ts.auth_key.trim().to_string(),
                    control_url,
                    hostname: raw_ts.hostname.trim().to_string(),
                    ephemeral: raw_ts.ephemeral,
                    accept_routes: raw_ts.accept_routes,
                    exit_node: raw_ts.exit_node.trim().to_string(),
                    exit_node_allow_lan_access: raw_ts.exit_node_allow_lan_access,
                    advertise_routes,
                    advertise_exit_node: raw_ts.advertise_exit_node,
                    system_interface: raw_ts.system_interface,
                    system_interface_name: raw_ts.system_interface_name.trim().to_string(),
                    system_interface_mtu,
                    magic_dns_enabled: raw_ts.magic_dns_enabled,
                    magic_dns_domains,
                    accept_default_resolvers: raw_ts.accept_default_resolvers,
                    udp_timeout: raw_ts.udp_timeout.trim().to_string(),
                };
                (Some(ts), None)
            }
            "wireguard" => {
                let raw_wg = self.wireguard.clone().unwrap_or_default();
                let mtu = if raw_wg.mtu == 0 {
                    DEFAULT_WIREGUARD_MTU
                } else {
                    validate_mtu(raw_wg.mtu, false, "WireGuard")?
                };
                let address = normalize_cidr_list(&raw_wg.address)?;
                if address.is_empty() {
                    return Err("WireGuard endpoint requires at least one local address CIDR".to_string());
                }
                let private_key = raw_wg.private_key.trim().to_string();
                if private_key.is_empty() {
                    return Err("WireGuard private key cannot be empty".to_string());
                }
                if raw_wg.peers.is_empty() {
                    return Err("WireGuard endpoint requires at least one peer".to_string());
                }

                let mut peers = Vec::with_capacity(raw_wg.peers.len());
                for (idx, peer) in raw_wg.peers.iter().enumerate() {
                    let peer_addr = peer.address.trim().to_string();
                    if peer_addr.is_empty() {
                        return Err(format!("WireGuard peer #{} address cannot be empty", idx + 1));
                    }
                    if peer.port == 0 {
                        return Err(format!(
                            "WireGuard peer #{} port must be between 1 and 65535",
                            idx + 1
                        ));
                    }
                    let peer_pub = peer.public_key.trim().to_string();
                    if peer_pub.is_empty() {
                        return Err(format!(
                            "WireGuard peer #{} public key cannot be empty",
                            idx + 1
                        ));
                    }
                    let allowed_ips = normalize_cidr_list(&peer.allowed_ips)?;
                    if !peer.reserved.is_empty() && peer.reserved.len() != 3 {
                        return Err(format!(
                            "WireGuard peer #{} reserved field must contain exactly 3 bytes",
                            idx + 1
                        ));
                    }
                    peers.push(WireGuardPeerConfig {
                        address: peer_addr,
                        port: peer.port,
                        public_key: peer_pub,
                        pre_shared_key: peer.pre_shared_key.trim().to_string(),
                        allowed_ips,
                        persistent_keepalive_interval: peer.persistent_keepalive_interval,
                        reserved: peer.reserved.clone(),
                    });
                }

                let wg = WireGuardEndpointConfig {
                    system: raw_wg.system,
                    name: raw_wg.name.trim().to_string(),
                    mtu,
                    address,
                    private_key,
                    listen_port: raw_wg.listen_port,
                    peers,
                    udp_timeout: raw_wg.udp_timeout.trim().to_string(),
                };
                (None, Some(wg))
            }
            _ => unreachable!("validated above"),
        };

        Ok(Self {
            id,
            enabled: self.enabled,
            tag,
            endpoint_type,
            remark: self.remark.trim().to_string(),
            detour: self.detour.trim().to_string(),
            auto_route: self.auto_route,
            route_cidrs,
            tailscale,
            wireguard,
        })
    }
}

pub fn load_managed_endpoints(settings: &SettingsManager) -> Vec<ManagedEndpoint> {
    let Some(value) = settings.get_value(ENDPOINTS_KEY) else {
        return Vec::new();
    };
    let Ok(raw_list) = serde_json::from_value::<Vec<ManagedEndpoint>>(value) else {
        return Vec::new();
    };
    raw_list
        .into_iter()
        .filter_map(|ep| ep.normalized().ok())
        .collect()
}

pub fn persist_managed_endpoints(
    settings: &SettingsManager,
    endpoints: &[ManagedEndpoint],
) -> Result<Vec<ManagedEndpoint>, String> {
    let mut normalized = Vec::with_capacity(endpoints.len());
    let mut seen_ids = HashSet::new();
    let mut seen_tags = HashSet::new();

    for ep in endpoints {
        let item = ep.normalized()?;
        if !seen_ids.insert(item.id.clone()) {
            return Err(format!("Duplicate endpoint ID '{}'", item.id));
        }
        if !seen_tags.insert(item.tag.to_ascii_lowercase()) {
            return Err(format!("Duplicate endpoint tag '{}'", item.tag));
        }
        normalized.push(item);
    }

    let value = serde_json::to_value(&normalized).map_err(|e| e.to_string())?;
    settings.set(ENDPOINTS_KEY, value)?;
    Ok(normalized)
}

// ---------------------------------------------------------------------------
// Runtime config injection
// ---------------------------------------------------------------------------

fn has_default_domain_resolver(root_obj: &Map<String, Value>) -> bool {
    let Some(resolver) = root_obj
        .get("route")
        .and_then(|r| r.get("default_domain_resolver"))
    else {
        return false;
    };
    match resolver {
        Value::String(s) => !s.trim().is_empty(),
        Value::Object(obj) => obj
            .get("server")
            .and_then(Value::as_str)
            .is_some_and(|s| !s.trim().is_empty()),
        _ => false,
    }
}

fn ensure_fallback_dns_resolver(root_obj: &mut Map<String, Value>) -> String {
    if let Some(servers) = root_obj
        .get("dns")
        .and_then(|d| d.get("servers"))
        .and_then(Value::as_array)
    {
        // Prefer an existing non-fakeip/non-tailscale server (especially `local`).
        for preferred_type in ["local", "udp", "https", "tls", "quic", "tcp", "dhcp"] {
            for srv in servers {
                let srv_type = srv.get("type").and_then(Value::as_str).unwrap_or("");
                if srv_type == preferred_type {
                    if let Some(tag) = srv
                        .get("tag")
                        .and_then(Value::as_str)
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                    {
                        return tag.to_string();
                    }
                }
            }
        }
        // Fallback for legacy dns server entries that only specify `address` + `tag`.
        for srv in servers {
            let srv_type = srv.get("type").and_then(Value::as_str).unwrap_or("");
            if srv_type == "fakeip" || srv_type == "tailscale" {
                continue;
            }
            if let Some(tag) = srv
                .get("tag")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                return tag.to_string();
            }
        }
    }

    let dns_val = root_obj
        .entry("dns".to_string())
        .or_insert_with(|| Value::Object(Map::new()));
    if !dns_val.is_object() {
        *dns_val = Value::Object(Map::new());
    }
    let dns_obj = dns_val.as_object_mut().expect("dns is object");
    let servers_val = dns_obj
        .entry("servers".to_string())
        .or_insert_with(|| Value::Array(Vec::new()));
    if !servers_val.is_array() {
        *servers_val = Value::Array(Vec::new());
    }
    let servers = servers_val.as_array_mut().expect("servers is array");

    let tag = "singland-ep-resolver".to_string();
    let already_present = servers
        .iter()
        .any(|s| s.get("tag").and_then(Value::as_str) == Some(tag.as_str()));
    if !already_present {
        servers.push(json!({
            "type": "local",
            "tag": tag,
        }));
    }
    tag
}

fn wireguard_needs_domain_resolver(wg: &WireGuardEndpointConfig) -> bool {
    wg.peers
        .iter()
        .any(|peer| peer.address.trim().parse::<IpAddr>().is_err())
}

fn tailscale_needs_domain_resolver(ts: &TailscaleEndpointConfig) -> bool {
    let url_str = if ts.control_url.trim().is_empty() {
        DEFAULT_TAILSCALE_CONTROL_URL
    } else {
        ts.control_url.trim()
    };
    match url::Url::parse(url_str) {
        Ok(parsed) => parsed
            .host_str()
            .is_none_or(|h| h.trim_matches(['[', ']']).parse::<IpAddr>().is_err()),
        Err(_) => true,
    }
}

fn collect_available_detour_tags(root_obj: &Map<String, Value>, managed: &[&ManagedEndpoint]) -> HashSet<String> {
    let mut tags = HashSet::new();
    if let Some(outbounds) = root_obj.get("outbounds").and_then(Value::as_array) {
        for ob in outbounds {
            if let Some(tag) = ob
                .get("tag")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                tags.insert(tag.to_string());
            }
        }
    }
    if let Some(endpoints) = root_obj.get("endpoints").and_then(Value::as_array) {
        for ep in endpoints {
            if let Some(tag) = ep
                .get("tag")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                tags.insert(tag.to_string());
            }
        }
    }
    for ep in managed {
        tags.insert(ep.tag.clone());
    }
    tags
}

/// Injects enabled managed Tailscale & WireGuard endpoints (plus optional MagicDNS and
/// auto-route CIDR rules) into the runtime sing-box JSON without mutating the user's
/// original profile file on disk.
pub fn apply_endpoints_to_config(
    config_json: &str,
    managed_endpoints: &[ManagedEndpoint],
) -> Result<String, String> {
    let enabled: Vec<&ManagedEndpoint> = managed_endpoints.iter().filter(|ep| ep.enabled).collect();
    if enabled.is_empty() {
        return Ok(config_json.to_string());
    }

    let mut root: Value = serde_json::from_str(config_json)
        .map_err(|e| format!("Invalid sing-box JSON config: {e}"))?;
    let root_obj = root
        .as_object_mut()
        .ok_or_else(|| "sing-box configuration root must be a JSON object".to_string())?;

    let available_detours = collect_available_detour_tags(root_obj, &enabled);

    let needs_resolver = !has_default_domain_resolver(root_obj)
        && enabled.iter().any(|ep| match ep.endpoint_type.as_str() {
            "tailscale" => ep
                .tailscale
                .as_ref()
                .is_none_or(tailscale_needs_domain_resolver),
            "wireguard" => ep
                .wireguard
                .as_ref()
                .is_some_and(wireguard_needs_domain_resolver),
            _ => false,
        });

    let fallback_resolver = if needs_resolver {
        let resolver_tag = ensure_fallback_dns_resolver(root_obj);
        let route_val = root_obj
            .entry("route".to_string())
            .or_insert_with(|| Value::Object(Map::new()));
        if !route_val.is_object() {
            *route_val = Value::Object(Map::new());
        }
        let route_obj = route_val.as_object_mut().expect("route is object");
        route_obj.insert(
            "default_domain_resolver".to_string(),
            Value::String(resolver_tag.clone()),
        );
        Some(resolver_tag)
    } else {
        None
    };

    let managed_tags_lower: HashSet<String> = enabled
        .iter()
        .map(|ep| ep.tag.to_ascii_lowercase())
        .collect();

    let mut existing_endpoints: Vec<Value> = match root_obj.remove("endpoints") {
        Some(Value::Array(items)) => items
            .into_iter()
            .filter(|item| {
                let Some(tag) = item.get("tag").and_then(Value::as_str) else {
                    return true;
                };
                !managed_tags_lower.contains(&tag.to_ascii_lowercase())
            })
            .collect(),
        _ => Vec::new(),
    };

    let mut injected_route_rules: Vec<Value> = Vec::new();
    let mut injected_dns_servers: Vec<(String, Value)> = Vec::new();
    let mut injected_dns_rules: Vec<Value> = Vec::new();

    for raw_ep in &enabled {
        let Ok(ep) = raw_ep.normalized() else {
            continue;
        };

        let resolved_detour = if ep.detour.is_empty() {
            None
        } else if available_detours.contains(&ep.detour) && ep.detour != ep.tag {
            Some(ep.detour.clone())
        } else {
            tracing::warn!(
                category = "Endpoints",
                "Ignoring detour '{}' for endpoint '{}' because target is not defined in active profile",
                ep.detour,
                ep.tag
            );
            None
        };

        match ep.endpoint_type.as_str() {
            "tailscale" => {
                let ts = ep.tailscale.unwrap_or_default();
                let mut obj = Map::new();
                obj.insert("type".to_string(), Value::String("tailscale".to_string()));
                obj.insert("tag".to_string(), Value::String(ep.tag.clone()));
                obj.insert(
                    "state_directory".to_string(),
                    Value::String(format!(
                        "endpoints/tailscale/{}",
                        sanitize_state_dir_segment(&ep.id)
                    )),
                );
                if !ts.auth_key.is_empty() {
                    obj.insert("auth_key".to_string(), Value::String(ts.auth_key.clone()));
                }
                if !ts.control_url.is_empty() {
                    obj.insert(
                        "control_url".to_string(),
                        Value::String(ts.control_url.clone()),
                    );
                }
                if ts.ephemeral {
                    obj.insert("ephemeral".to_string(), Value::Bool(true));
                }
                if !ts.hostname.is_empty() {
                    obj.insert("hostname".to_string(), Value::String(ts.hostname.clone()));
                }
                if ts.accept_routes {
                    obj.insert("accept_routes".to_string(), Value::Bool(true));
                }
                if !ts.exit_node.is_empty() {
                    obj.insert("exit_node".to_string(), Value::String(ts.exit_node.clone()));
                    if ts.exit_node_allow_lan_access {
                        obj.insert(
                            "exit_node_allow_lan_access".to_string(),
                            Value::Bool(true),
                        );
                    }
                }
                if !ts.advertise_routes.is_empty() {
                    obj.insert(
                        "advertise_routes".to_string(),
                        Value::Array(
                            ts.advertise_routes
                                .iter()
                                .cloned()
                                .map(Value::String)
                                .collect(),
                        ),
                    );
                }
                if ts.advertise_exit_node {
                    obj.insert("advertise_exit_node".to_string(), Value::Bool(true));
                }
                if ts.system_interface {
                    obj.insert("system_interface".to_string(), Value::Bool(true));
                    if !ts.system_interface_name.is_empty() {
                        obj.insert(
                            "system_interface_name".to_string(),
                            Value::String(ts.system_interface_name.clone()),
                        );
                    }
                    if ts.system_interface_mtu > 0 {
                        obj.insert(
                            "system_interface_mtu".to_string(),
                            Value::Number(serde_json::Number::from(ts.system_interface_mtu)),
                        );
                    }
                }
                if !ts.udp_timeout.is_empty() {
                    obj.insert(
                        "udp_timeout".to_string(),
                        Value::String(ts.udp_timeout.clone()),
                    );
                }
                if let Some(detour) = resolved_detour {
                    obj.insert("detour".to_string(), Value::String(detour));
                }
                if tailscale_needs_domain_resolver(&ts) {
                    if let Some(resolver) = &fallback_resolver {
                        obj.insert(
                            "domain_resolver".to_string(),
                            Value::String(resolver.clone()),
                        );
                    }
                }

                existing_endpoints.push(Value::Object(obj));

                if ts.magic_dns_enabled {
                    let dns_tag = format!("singland-ts-dns-{}", sanitize_state_dir_segment(&ep.tag));
                    injected_dns_servers.push((
                        dns_tag.clone(),
                        json!({
                            "type": "tailscale",
                            "tag": dns_tag,
                            "endpoint": ep.tag,
                            "accept_default_resolvers": ts.accept_default_resolvers,
                        }),
                    ));
                    if !ts.magic_dns_domains.is_empty() {
                        injected_dns_rules.push(json!({
                            "domain_suffix": ts.magic_dns_domains,
                            "server": dns_tag,
                        }));
                    }
                }
            }
            "wireguard" => {
                let Some(wg) = ep.wireguard else {
                    continue;
                };
                let mut obj = Map::new();
                obj.insert("type".to_string(), Value::String("wireguard".to_string()));
                obj.insert("tag".to_string(), Value::String(ep.tag.clone()));
                if wg.system {
                    obj.insert("system".to_string(), Value::Bool(true));
                    if !wg.name.is_empty() {
                        obj.insert("name".to_string(), Value::String(wg.name.clone()));
                    }
                }
                if wg.mtu > 0 {
                    obj.insert(
                        "mtu".to_string(),
                        Value::Number(serde_json::Number::from(wg.mtu)),
                    );
                }
                obj.insert(
                    "address".to_string(),
                    Value::Array(wg.address.iter().cloned().map(Value::String).collect()),
                );
                obj.insert(
                    "private_key".to_string(),
                    Value::String(wg.private_key.clone()),
                );
                if wg.listen_port > 0 {
                    obj.insert(
                        "listen_port".to_string(),
                        Value::Number(serde_json::Number::from(wg.listen_port)),
                    );
                }
                let peers_json: Vec<Value> = wg
                    .peers
                    .iter()
                    .map(|peer| {
                        let mut p = Map::new();
                        p.insert("address".to_string(), Value::String(peer.address.clone()));
                        p.insert(
                            "port".to_string(),
                            Value::Number(serde_json::Number::from(peer.port)),
                        );
                        p.insert(
                            "public_key".to_string(),
                            Value::String(peer.public_key.clone()),
                        );
                        if !peer.pre_shared_key.is_empty() {
                            p.insert(
                                "pre_shared_key".to_string(),
                                Value::String(peer.pre_shared_key.clone()),
                            );
                        }
                        if !peer.allowed_ips.is_empty() {
                            p.insert(
                                "allowed_ips".to_string(),
                                Value::Array(
                                    peer.allowed_ips
                                        .iter()
                                        .cloned()
                                        .map(Value::String)
                                        .collect(),
                                ),
                            );
                        }
                        if peer.persistent_keepalive_interval > 0 {
                            p.insert(
                                "persistent_keepalive_interval".to_string(),
                                Value::Number(serde_json::Number::from(
                                    peer.persistent_keepalive_interval,
                                )),
                            );
                        }
                        if peer.reserved.len() == 3 {
                            p.insert(
                                "reserved".to_string(),
                                Value::Array(
                                    peer.reserved
                                        .iter()
                                        .map(|b| Value::Number(serde_json::Number::from(*b)))
                                        .collect(),
                                ),
                            );
                        }
                        Value::Object(p)
                    })
                    .collect();
                obj.insert("peers".to_string(), Value::Array(peers_json));
                if !wg.udp_timeout.is_empty() {
                    obj.insert(
                        "udp_timeout".to_string(),
                        Value::String(wg.udp_timeout.clone()),
                    );
                }
                if let Some(detour) = resolved_detour {
                    obj.insert("detour".to_string(), Value::String(detour));
                }
                if wireguard_needs_domain_resolver(&wg) {
                    if let Some(resolver) = &fallback_resolver {
                        obj.insert(
                            "domain_resolver".to_string(),
                            Value::String(resolver.clone()),
                        );
                    }
                }

                existing_endpoints.push(Value::Object(obj));
            }
            _ => continue,
        }

        if ep.auto_route && !ep.route_cidrs.is_empty() {
            injected_route_rules.push(json!({
                "ip_cidr": ep.route_cidrs,
                "action": "route",
                "outbound": ep.tag,
            }));
        }
    }

    root_obj.insert("endpoints".to_string(), Value::Array(existing_endpoints));

    if !injected_dns_servers.is_empty() || !injected_dns_rules.is_empty() {
        let dns_val = root_obj
            .entry("dns".to_string())
            .or_insert_with(|| Value::Object(Map::new()));
        if !dns_val.is_object() {
            *dns_val = Value::Object(Map::new());
        }
        let dns_obj = dns_val.as_object_mut().expect("dns is object");

        if !injected_dns_servers.is_empty() {
            let servers_val = dns_obj
                .entry("servers".to_string())
                .or_insert_with(|| Value::Array(Vec::new()));
            if !servers_val.is_array() {
                *servers_val = Value::Array(Vec::new());
            }
            let servers = servers_val.as_array_mut().expect("servers is array");
            let new_tags: HashSet<&str> = injected_dns_servers
                .iter()
                .map(|(t, _)| t.as_str())
                .collect();
            servers.retain(|s| {
                s.get("tag")
                    .and_then(Value::as_str)
                    .is_none_or(|t| !new_tags.contains(t))
            });
            for (_, srv) in injected_dns_servers {
                servers.push(srv);
            }
        }

        if !injected_dns_rules.is_empty() {
            let rules_val = dns_obj
                .entry("rules".to_string())
                .or_insert_with(|| Value::Array(Vec::new()));
            if !rules_val.is_array() {
                *rules_val = Value::Array(Vec::new());
            }
            let dns_rules = rules_val.as_array_mut().expect("dns rules is array");
            for (idx, rule) in injected_dns_rules.into_iter().enumerate() {
                dns_rules.insert(idx, rule);
            }
        }
    }

    if !injected_route_rules.is_empty() {
        let route_val = root_obj
            .entry("route".to_string())
            .or_insert_with(|| Value::Object(Map::new()));
        if !route_val.is_object() {
            *route_val = Value::Object(Map::new());
        }
        let route_obj = route_val.as_object_mut().expect("route is object");
        let rules_val = route_obj
            .entry("rules".to_string())
            .or_insert_with(|| Value::Array(Vec::new()));
        if !rules_val.is_array() {
            *rules_val = Value::Array(Vec::new());
        }
        let rules = rules_val.as_array_mut().expect("route rules is array");

        let mut insert_idx = 0usize;
        while insert_idx < rules.len() && is_leading_infra_rule(&rules[insert_idx]) {
            insert_idx += 1;
        }

        for (offset, rule) in injected_route_rules.into_iter().enumerate() {
            rules.insert(insert_idx + offset, rule);
        }
    }

    serde_json::to_string_pretty(&root).map_err(|e| e.to_string())
}

// ---------------------------------------------------------------------------
// WireGuard .conf parser
// ---------------------------------------------------------------------------

fn split_endpoint_host_port(raw: &str) -> Result<(String, u16), String> {
    let trimmed = raw.trim();
    if let Some(rest) = trimmed.strip_prefix('[') {
        let Some((host, port_part)) = rest.split_once(']') else {
            return Err(format!("Invalid IPv6 endpoint '{trimmed}'"));
        };
        let port_str = port_part
            .strip_prefix(':')
            .ok_or_else(|| format!("Missing port in endpoint '{trimmed}'"))?;
        let port: u16 = port_str
            .trim()
            .parse()
            .map_err(|_| format!("Invalid port in endpoint '{trimmed}'"))?;
        if port == 0 || host.trim().is_empty() {
            return Err(format!("Invalid endpoint '{trimmed}'"));
        }
        return Ok((host.trim().to_string(), port));
    }

    let Some((host, port_str)) = trimmed.rsplit_once(':') else {
        return Err(format!(
            "WireGuard Endpoint '{trimmed}' must be in host:port format"
        ));
    };
    let port: u16 = port_str
        .trim()
        .parse()
        .map_err(|_| format!("Invalid port in endpoint '{trimmed}'"))?;
    if port == 0 || host.trim().is_empty() {
        return Err(format!("Invalid endpoint '{trimmed}'"));
    }
    Ok((host.trim().to_string(), port))
}

fn is_catch_all_cidr(cidr: &str) -> bool {
    matches!(cidr, "0.0.0.0/0" | "::/0")
}

pub fn parse_wireguard_conf_text(content: &str) -> Result<ParsedWireGuardConfDto, String> {
    enum Section {
        None,
        Interface,
        Peer,
    }

    let mut section = Section::None;
    let mut mtu = DEFAULT_WIREGUARD_MTU;
    let mut addresses: Vec<String> = Vec::new();
    let mut private_key = String::new();
    let mut listen_port: u16 = 0;

    let mut peers: Vec<WireGuardPeerConfig> = Vec::new();
    let mut current_peer: Option<WireGuardPeerConfig> = None;

    let flush_peer = |slot: &mut Option<WireGuardPeerConfig>, out: &mut Vec<WireGuardPeerConfig>| {
        if let Some(peer) = slot.take() {
            if !peer.address.is_empty() || !peer.public_key.is_empty() {
                out.push(peer);
            }
        }
    };

    for raw_line in content.lines() {
        let without_comment = raw_line
            .split(['#', ';'])
            .next()
            .unwrap_or("")
            .trim();
        if without_comment.is_empty() {
            continue;
        }

        if without_comment.starts_with('[') && without_comment.ends_with(']') {
            let name = without_comment[1..without_comment.len() - 1]
                .trim()
                .to_ascii_lowercase();
            flush_peer(&mut current_peer, &mut peers);
            section = match name.as_str() {
                "interface" => Section::Interface,
                "peer" => {
                    current_peer = Some(WireGuardPeerConfig {
                        address: String::new(),
                        port: 51820,
                        public_key: String::new(),
                        pre_shared_key: String::new(),
                        allowed_ips: Vec::new(),
                        persistent_keepalive_interval: 0,
                        reserved: Vec::new(),
                    });
                    Section::Peer
                }
                _ => Section::None,
            };
            continue;
        }

        let Some((key_raw, val_raw)) = without_comment.split_once('=') else {
            continue;
        };
        let key = key_raw.trim().to_ascii_lowercase();
        let val = val_raw.trim();

        match section {
            Section::Interface => match key.as_str() {
                "privatekey" => private_key = val.to_string(),
                "address" => {
                    let parsed = normalize_cidr_list(&[val.to_string()])?;
                    for cidr in parsed {
                        if !addresses.contains(&cidr) {
                            addresses.push(cidr);
                        }
                    }
                }
                "listenport" => {
                    if let Ok(p) = val.parse::<u16>() {
                        listen_port = p;
                    }
                }
                "mtu" => {
                    if let Ok(m) = val.parse::<u32>() {
                        if (MIN_ENDPOINT_MTU..=MAX_ENDPOINT_MTU).contains(&m) {
                            mtu = m;
                        }
                    }
                }
                _ => {}
            },
            Section::Peer => {
                if let Some(peer) = current_peer.as_mut() {
                    match key.as_str() {
                        "publickey" => peer.public_key = val.to_string(),
                        "presharedkey" => peer.pre_shared_key = val.to_string(),
                        "endpoint" => {
                            let (host, port) = split_endpoint_host_port(val)?;
                            peer.address = host;
                            peer.port = port;
                        }
                        "allowedips" => {
                            let parsed = normalize_cidr_list(&[val.to_string()])?;
                            for cidr in parsed {
                                if !peer.allowed_ips.contains(&cidr) {
                                    peer.allowed_ips.push(cidr);
                                }
                            }
                        }
                        "persistentkeepalive" => {
                            if let Ok(secs) = val.parse::<u16>() {
                                peer.persistent_keepalive_interval = secs;
                            }
                        }
                        _ => {}
                    }
                }
            }
            Section::None => {}
        }
    }

    flush_peer(&mut current_peer, &mut peers);

    if private_key.is_empty() {
        return Err("WireGuard config is missing [Interface] PrivateKey".to_string());
    }
    if addresses.is_empty() {
        return Err("WireGuard config is missing [Interface] Address".to_string());
    }
    if peers.is_empty() {
        return Err("WireGuard config does not contain any [Peer] section".to_string());
    }

    let mut suggested_route_cidrs = Vec::new();
    for peer in &mut peers {
        if peer.allowed_ips.is_empty() {
            peer.allowed_ips = default_allowed_ips();
        }
        for cidr in &peer.allowed_ips {
            if !is_catch_all_cidr(cidr) && !suggested_route_cidrs.contains(cidr) {
                suggested_route_cidrs.push(cidr.clone());
            }
        }
    }

    Ok(ParsedWireGuardConfDto {
        mtu,
        address: addresses,
        private_key,
        listen_port,
        peers,
        suggested_route_cidrs,
    })
}

// ---------------------------------------------------------------------------
// Profile inspection
// ---------------------------------------------------------------------------

fn value_as_string_vec(val: Option<&Value>) -> Vec<String> {
    match val {
        Some(Value::String(s)) if !s.trim().is_empty() => vec![s.trim().to_string()],
        Some(Value::Array(arr)) => arr
            .iter()
            .filter_map(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect(),
        _ => Vec::new(),
    }
}

fn inspect_profile_endpoints(
    profile_path: Option<&str>,
    managed: &[ManagedEndpoint],
) -> Result<(Vec<ProfileEndpointDto>, Vec<OutboundSummaryDto>), String> {
    let Some(path) = profile_path.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok((Vec::new(), Vec::new()));
    };
    if !Path::new(path).is_file() {
        return Ok((Vec::new(), Vec::new()));
    }

    let content = fs::read_to_string(path).map_err(|e| format!("Failed to read profile: {e}"))?;
    let root: Value =
        serde_json::from_str(&content).map_err(|e| format!("Invalid profile JSON: {e}"))?;

    let enabled_managed_tags: HashSet<String> = managed
        .iter()
        .filter(|ep| ep.enabled)
        .map(|ep| ep.tag.to_ascii_lowercase())
        .collect();

    let mut profile_endpoints = Vec::new();
    if let Some(endpoints) = root.get("endpoints").and_then(Value::as_array) {
        for item in endpoints {
            let Some(obj) = item.as_object() else {
                continue;
            };
            let ep_type = obj
                .get("type")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_ascii_lowercase();
            let tag = obj
                .get("tag")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string();
            if ep_type.is_empty() && tag.is_empty() {
                continue;
            }

            let system_interface = match ep_type.as_str() {
                "wireguard" => obj.get("system").and_then(Value::as_bool).unwrap_or(false),
                "tailscale" => obj
                    .get("system_interface")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
                _ => false,
            };

            let detour = obj
                .get("detour")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string();

            let addresses = value_as_string_vec(obj.get("address"));
            let peers = obj.get("peers").and_then(Value::as_array);
            let peers_count = peers.map_or(0, Vec::len);
            let primary_peer = peers
                .and_then(|arr| arr.first())
                .and_then(|p| {
                    let addr = p.get("address").and_then(Value::as_str).unwrap_or("").trim();
                    let port = p.get("port").and_then(Value::as_u64).unwrap_or(0);
                    if addr.is_empty() {
                        None
                    } else if port > 0 {
                        Some(format!("{addr}:{port}"))
                    } else {
                        Some(addr.to_string())
                    }
                })
                .unwrap_or_default();

            let control_url = obj
                .get("control_url")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string();
            let hostname = obj
                .get("hostname")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string();
            let accept_routes = obj
                .get("accept_routes")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let exit_node = obj
                .get("exit_node")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string();

            let overridden_by_managed =
                !tag.is_empty() && enabled_managed_tags.contains(&tag.to_ascii_lowercase());

            profile_endpoints.push(ProfileEndpointDto {
                tag,
                endpoint_type: ep_type,
                system_interface,
                detour,
                addresses,
                peers_count,
                primary_peer,
                control_url,
                hostname,
                accept_routes,
                exit_node,
                overridden_by_managed,
            });
        }
    }

    let mut outbounds = Vec::new();
    if let Some(list) = root.get("outbounds").and_then(Value::as_array) {
        for ob in list {
            let Some(tag) = ob
                .get("tag")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
            else {
                continue;
            };
            let outbound_type = ob
                .get("type")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string();
            outbounds.push(OutboundSummaryDto {
                tag: tag.to_string(),
                outbound_type,
            });
        }
    }

    Ok((profile_endpoints, outbounds))
}

fn resolve_singbox_binary(config: &AppConfig) -> Result<std::path::PathBuf, String> {
    let bin_name = if cfg!(target_os = "windows") {
        "sing-box.exe"
    } else {
        "sing-box"
    };
    let runtime_path = config.singbox_directory.join(bin_name);
    if runtime_path.is_file() {
        return Ok(runtime_path);
    }
    if config.resource_singbox_path.is_file() {
        return Ok(config.resource_singbox_path.clone());
    }
    Err("sing-box binary not found".to_string())
}

// ---------------------------------------------------------------------------
// Tauri Commands
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn get_managed_endpoints(settings: State<'_, SettingsManager>) -> Vec<ManagedEndpoint> {
    load_managed_endpoints(&settings)
}

#[tauri::command]
pub async fn save_managed_endpoints(
    app: AppHandle,
    endpoints: Vec<ManagedEndpoint>,
    settings: State<'_, SettingsManager>,
    singbox: State<'_, SingboxManager>,
) -> Result<Vec<ManagedEndpoint>, String> {
    let prev = load_managed_endpoints(&settings);
    let saved = persist_managed_endpoints(&settings, &endpoints)?;
    let _ = app.emit("endpoints://updated", &saved);

    if prev != saved && singbox.status().await == "running" {
        if let Some(profile_path) = singbox.current_profile_path().await {
            if let Err(err) = singbox.restart(app.clone(), profile_path).await {
                tracing::error!(
                    category = "Endpoints",
                    "Failed to restart sing-box after saving endpoints: {}",
                    err
                );
                return Err(err);
            }
        }
    }

    Ok(saved)
}

#[tauri::command]
pub fn get_endpoints_overview(
    profile_path: Option<String>,
    settings: State<'_, SettingsManager>,
) -> Result<EndpointsOverviewDto, String> {
    let managed = load_managed_endpoints(&settings);
    let (profile_endpoints, outbounds) =
        inspect_profile_endpoints(profile_path.as_deref(), &managed)?;
    let runtime_hints = get_runtime_hints_snapshot();
    Ok(EndpointsOverviewDto {
        profile_endpoints,
        outbounds,
        runtime_hints,
    })
}

#[tauri::command]
pub async fn generate_wireguard_keypair(
    config: State<'_, AppConfig>,
) -> Result<WireGuardKeypairDto, String> {
    let bin = resolve_singbox_binary(&config)?;
    let mut cmd = Command::new(&bin);
    cmd.args(["generate", "wg-keypair"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    #[cfg(target_os = "windows")]
    {
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let output = cmd
        .output()
        .await
        .map_err(|e| format!("Failed to execute sing-box generate wg-keypair: {e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "sing-box generate wg-keypair failed: {}",
            stderr.trim()
        ));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut private_key = String::new();
    let mut public_key = String::new();

    for line in stdout.lines() {
        let trimmed = line.trim();
        if let Some(val) = trimmed.strip_prefix("PrivateKey:") {
            private_key = val.trim().to_string();
        } else if let Some(val) = trimmed.strip_prefix("PublicKey:") {
            public_key = val.trim().to_string();
        }
    }

    if private_key.is_empty() || public_key.is_empty() {
        return Err(format!(
            "Unexpected output from sing-box generate wg-keypair: {}",
            stdout.trim()
        ));
    }

    Ok(WireGuardKeypairDto {
        private_key,
        public_key,
    })
}

#[tauri::command]
pub fn parse_wireguard_conf(content: String) -> Result<ParsedWireGuardConfDto, String> {
    parse_wireguard_conf_text(&content)
}

#[tauri::command]
pub async fn clear_tailscale_state(
    app: AppHandle,
    endpoint_id: String,
    config: State<'_, AppConfig>,
    singbox: State<'_, SingboxManager>,
) -> Result<(), String> {
    let segment = sanitize_state_dir_segment(endpoint_id.trim());
    let state_dir = config
        .singbox_directory
        .join("endpoints")
        .join("tailscale")
        .join(&segment);

    if state_dir.exists() {
        fs::remove_dir_all(&state_dir)
            .map_err(|e| format!("Failed to clear Tailscale state directory: {e}"))?;
    }

    // Also clear any cached runtime hint so UI reflects fresh auth state.
    reset_runtime_hints(&app);

    if singbox.status().await == "running" {
        if let Some(profile_path) = singbox.current_profile_path().await {
            let _ = singbox.restart(app, profile_path).await;
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_tailscale() -> ManagedEndpoint {
        ManagedEndpoint {
            id: "ep-ts-1".to_string(),
            enabled: true,
            tag: "ts-home".to_string(),
            endpoint_type: "tailscale".to_string(),
            remark: "Home Tailnet".to_string(),
            detour: String::new(),
            auto_route: true,
            route_cidrs: vec!["100.64.0.0/10".to_string(), "fd7a:115c:a1e0::/48".to_string()],
            tailscale: Some(TailscaleEndpointConfig {
                auth_key: "tskey-auth-test".to_string(),
                hostname: "singland-box".to_string(),
                magic_dns_enabled: true,
                magic_dns_domains: vec![".ts.net".to_string()],
                ..TailscaleEndpointConfig::default()
            }),
            wireguard: None,
        }
    }

    fn sample_wireguard() -> ManagedEndpoint {
        ManagedEndpoint {
            id: "ep-wg-1".to_string(),
            enabled: true,
            tag: "wg-office".to_string(),
            endpoint_type: "wireguard".to_string(),
            remark: "Office WG".to_string(),
            detour: "direct".to_string(),
            auto_route: true,
            route_cidrs: vec!["10.10.0.0/16".to_string()],
            tailscale: None,
            wireguard: Some(WireGuardEndpointConfig {
                mtu: 1408,
                address: vec!["10.10.0.2/32".to_string()],
                private_key: "8BNs7G/OD3z00bzZUZZCROEX1w9YyXPXV+KfwG8dN0Q=".to_string(),
                peers: vec![WireGuardPeerConfig {
                    address: "wg.example.com".to_string(),
                    port: 51820,
                    public_key: "KjArfzTYEBumYunj021X3xmHOkkmKb1D+RTnLT/YJ0Q=".to_string(),
                    pre_shared_key: String::new(),
                    allowed_ips: vec!["0.0.0.0/0".to_string()],
                    persistent_keepalive_interval: 25,
                    reserved: vec![1, 2, 3],
                }],
                ..WireGuardEndpointConfig::default()
            }),
        }
    }

    #[test]
    fn injects_tailscale_and_wireguard_endpoints_with_dns_and_routes() {
        let base = r#"{
            "outbounds": [{"type": "direct", "tag": "direct"}],
            "route": {
                "rules": [
                    {"action": "sniff"},
                    {"protocol": "dns", "action": "hijack-dns"},
                    {"clash_mode": "global", "outbound": "direct"}
                ],
                "final": "direct"
            }
        }"#;

        let out = apply_endpoints_to_config(base, &[sample_tailscale(), sample_wireguard()])
            .expect("apply endpoints");
        let parsed: Value = serde_json::from_str(&out).unwrap();

        let eps = parsed["endpoints"].as_array().unwrap();
        assert_eq!(eps.len(), 2);
        assert_eq!(eps[0]["type"], "tailscale");
        assert_eq!(eps[0]["tag"], "ts-home");
        assert_eq!(eps[0]["state_directory"], "endpoints/tailscale/ep-ts-1");
        assert_eq!(eps[0]["domain_resolver"], "singland-ep-resolver");

        assert_eq!(eps[1]["type"], "wireguard");
        assert_eq!(eps[1]["tag"], "wg-office");
        assert_eq!(eps[1]["detour"], "direct");
        assert_eq!(eps[1]["domain_resolver"], "singland-ep-resolver");

        // Fallback local resolver + Tailscale MagicDNS server injected.
        let dns_servers = parsed["dns"]["servers"].as_array().unwrap();
        assert!(dns_servers
            .iter()
            .any(|s| s["tag"] == "singland-ep-resolver" && s["type"] == "local"));
        assert!(dns_servers
            .iter()
            .any(|s| s["type"] == "tailscale" && s["endpoint"] == "ts-home"));

        // MagicDNS rule prepended.
        let dns_rules = parsed["dns"]["rules"].as_array().unwrap();
        assert_eq!(dns_rules[0]["domain_suffix"][0], ".ts.net");

        // Auto-route rules placed right after sniff & hijack-dns, before clash_mode: global.
        let route_rules = parsed["route"]["rules"].as_array().unwrap();
        assert_eq!(route_rules[0]["action"], "sniff");
        assert_eq!(route_rules[1]["action"], "hijack-dns");
        assert_eq!(route_rules[2]["outbound"], "ts-home");
        assert_eq!(route_rules[3]["outbound"], "wg-office");
        assert_eq!(route_rules[4]["clash_mode"], "global");
    }

    #[test]
    fn parses_standard_wireguard_conf() {
        let conf = r#"
# Example wg-quick config
[Interface]
PrivateKey = 8BNs7G/OD3z00bzZUZZCROEX1w9YyXPXV+KfwG8dN0Q=
Address = 10.7.0.2/24, fd42:42:42::2/64
ListenPort = 51821
MTU = 1380

[Peer]
PublicKey = KjArfzTYEBumYunj021X3xmHOkkmKb1D+RTnLT/YJ0Q=
PresharedKey = AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=
Endpoint = [2001:db8::1]:51820
AllowedIPs = 10.7.0.0/24, 192.168.50.0/24
PersistentKeepalive = 25
"#;

        let parsed = parse_wireguard_conf_text(conf).expect("parse wg conf");
        assert_eq!(parsed.mtu, 1380);
        assert_eq!(parsed.listen_port, 51821);
        assert_eq!(parsed.address, vec!["10.7.0.2/24", "fd42:42:42::2/64"]);
        assert_eq!(parsed.peers.len(), 1);
        assert_eq!(parsed.peers[0].address, "2001:db8::1");
        assert_eq!(parsed.peers[0].port, 51820);
        assert_eq!(parsed.peers[0].persistent_keepalive_interval, 25);
        assert_eq!(
            parsed.suggested_route_cidrs,
            vec!["10.7.0.0/24", "192.168.50.0/24"]
        );
    }

    #[test]
    fn detects_tailscale_auth_url_from_log() {
        let msg = "endpoint/tailscale[ts-home]: to authenticate, visit: https://login.tailscale.com/a/1234567890abcdef";
        let hint = parse_runtime_hint_from_log("info", msg).expect("detect auth url");
        assert_eq!(hint.0, "ts-home");
        assert_eq!(hint.1, "needs_auth");
        assert_eq!(
            hint.2.as_deref(),
            Some("https://login.tailscale.com/a/1234567890abcdef")
        );
    }

    #[test]
    fn generated_endpoints_config_passes_bundled_singbox_check_if_available() {
        let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        let bin_name = if cfg!(target_os = "windows") {
            "sing-box.exe"
        } else {
            "sing-box"
        };
        let singbox_bin = manifest_dir
            .join("..")
            .join("..")
            .join("controller")
            .join("resources")
            .join("sing-box")
            .join(bin_name);
        if !singbox_bin.is_file() {
            return;
        }

        let base = r#"{
            "inbounds": [{"type": "mixed", "tag": "mixed-in", "listen": "127.0.0.1", "listen_port": 7890}],
            "outbounds": [{"type": "direct", "tag": "direct"}],
            "route": {
                "rules": [
                    {"action": "sniff"},
                    {"protocol": "dns", "action": "hijack-dns"}
                ],
                "final": "direct"
            }
        }"#;

        let generated =
            apply_endpoints_to_config(base, &[sample_tailscale(), sample_wireguard()])
                .expect("apply managed endpoints");

        let tmp_path = std::env::temp_dir().join(format!(
            "singland-endpoints-check-{}.json",
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        fs::write(&tmp_path, &generated).expect("write temp config");

        let output = std::process::Command::new(&singbox_bin)
            .args(["check", "-c", tmp_path.to_string_lossy().as_ref()])
            .output()
            .expect("run sing-box check");

        let _ = fs::remove_file(&tmp_path);
        assert!(
            output.status.success(),
            "sing-box check failed:\nstdout: {}\nstderr: {}\nconfig:\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr),
            generated
        );
    }
}
