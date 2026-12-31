use crate::config::AppConfig;
use crate::endpoints::{apply_endpoints_to_config, load_managed_endpoints};
use crate::nodes::{apply_auth, build_api_url, build_http_client, extract_error_message, resolve_endpoint};
use crate::privileged_service::PrivilegedServiceClient;
use crate::proxy_settings::{apply_proxy_settings_to_config, load_proxy_settings};
use crate::settings::SettingsManager;
use crate::singbox::{ClearCacheResult, SingboxManager};
use crate::singbox_migrator::migrate_legacy_singbox_config;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use singland_service_protocol::security::{
    inspect_cache_file, is_safe_cache_relative_path, CacheFileMetadata, DEFAULT_CACHE_FILE_NAME,
};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::net::IpAddr;
use std::path::Path;
use std::time::Duration;
use tauri::{AppHandle, Emitter, State};
use url::Url;

pub const DNS_SETTINGS_KEY: &str = "dns";
pub const DEFAULT_FAKEIP_MODE: &str = "profile";
pub const VALID_FAKEIP_MODES: &[&str] = &["profile", "enabled", "disabled"];

const DEFAULT_FAKEIP_INET4_RANGE: &str = "198.18.0.0/15";
const DEFAULT_FAKEIP_INET6_RANGE: &str = "fc00::/18";

fn default_fakeip_mode() -> String {
    DEFAULT_FAKEIP_MODE.to_string()
}

pub fn normalize_fakeip_mode(raw: &str) -> Option<&'static str> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "profile" => Some("profile"),
        "enabled" => Some("enabled"),
        "disabled" => Some("disabled"),
        _ => None,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DnsSettings {
    #[serde(default)]
    pub disable_ipv6: bool,
    #[serde(default)]
    pub disable_cache: bool,
    #[serde(default = "default_fakeip_mode")]
    pub fakeip_mode: String,
    #[serde(default)]
    pub custom_upstream_enabled: bool,
    #[serde(default)]
    pub remote_server: String,
    #[serde(default)]
    pub direct_server: String,
}

impl Default for DnsSettings {
    fn default() -> Self {
        Self {
            disable_ipv6: false,
            disable_cache: false,
            fakeip_mode: DEFAULT_FAKEIP_MODE.to_string(),
            custom_upstream_enabled: false,
            remote_server: String::new(),
            direct_server: String::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedDnsUpstream {
    pub server_type: &'static str,
    pub server: String,
    pub server_port: Option<u16>,
    pub path: Option<String>,
    pub is_ip: bool,
}

fn is_ip_host(host: &str) -> bool {
    host.trim_matches(['[', ']']).parse::<IpAddr>().is_ok()
}

/// Parses a user-supplied DNS upstream URL (DoH/DoH3/DoT/DoQ/UDP/TCP) into a sing-box 1.14
/// typed DNS server specification.
pub fn parse_dns_upstream_url(raw: &str) -> Result<ParsedDnsUpstream, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("DNS upstream URL cannot be empty".to_string());
    }
    if trimmed.chars().any(char::is_whitespace) {
        return Err(format!("DNS upstream URL must not contain whitespace: '{trimmed}'"));
    }

    let lower = trimmed.to_ascii_lowercase();
    let (server_type, default_port, url_to_parse, supports_path) =
        if lower.starts_with("https://") {
            ("https", 443u16, trimmed.to_string(), true)
        } else if lower.starts_with("h3://") {
            ("h3", 443u16, format!("https://{}", &trimmed[5..]), true)
        } else if lower.starts_with("tls://") {
            ("tls", 853u16, format!("https://{}", &trimmed[6..]), false)
        } else if lower.starts_with("quic://") {
            ("quic", 853u16, format!("https://{}", &trimmed[7..]), false)
        } else if lower.starts_with("tcp://") {
            ("tcp", 53u16, format!("http://{}", &trimmed[6..]), false)
        } else if lower.starts_with("udp://") {
            ("udp", 53u16, format!("http://{}", &trimmed[6..]), false)
        } else {
            return Err(format!(
                "Unsupported DNS scheme in '{trimmed}'; expected https://, tls://, quic://, h3://, udp://, or tcp://"
            ));
        };

    let parsed = Url::parse(&url_to_parse)
        .map_err(|e| format!("Invalid DNS upstream URL '{trimmed}': {e}"))?;

    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(format!(
            "DNS upstream URL must not contain credentials: '{trimmed}'"
        ));
    }

    let host = parsed
        .host_str()
        .map(|h| h.trim_matches(['[', ']']).to_string())
        .filter(|h| !h.is_empty())
        .ok_or_else(|| format!("DNS upstream URL is missing host: '{trimmed}'"))?;

    let port = parsed.port().filter(|&p| p != default_port);

    let path = if supports_path {
        let p = parsed.path();
        if !p.is_empty() && p != "/" {
            Some(p.to_string())
        } else {
            None
        }
    } else {
        let p = parsed.path();
        if !p.is_empty() && p != "/" {
            return Err(format!(
                "{server_type}:// DNS upstream does not accept a URL path: '{trimmed}'"
            ));
        }
        None
    };

    Ok(ParsedDnsUpstream {
        server_type,
        is_ip: is_ip_host(&host),
        server: host,
        server_port: port,
        path,
    })
}

impl DnsSettings {
    pub fn has_active_overrides(&self) -> bool {
        self.disable_ipv6
            || self.disable_cache
            || self.fakeip_mode != DEFAULT_FAKEIP_MODE
            || (self.custom_upstream_enabled
                && (!self.remote_server.trim().is_empty() || !self.direct_server.trim().is_empty()))
    }

    pub fn validate(&self) -> Result<(), String> {
        if normalize_fakeip_mode(&self.fakeip_mode).is_none() {
            return Err(format!(
                "Invalid FakeIP mode '{}'; expected one of: {}",
                self.fakeip_mode,
                VALID_FAKEIP_MODES.join(", ")
            ));
        }

        if self.custom_upstream_enabled {
            let remote = self.remote_server.trim();
            let direct = self.direct_server.trim();
            if remote.is_empty() && direct.is_empty() {
                return Err(
                    "Please enter at least one custom remote or direct DNS upstream URL"
                        .to_string(),
                );
            }
            if !remote.is_empty() {
                parse_dns_upstream_url(remote)?;
            }
            if !direct.is_empty() {
                parse_dns_upstream_url(direct)?;
            }
        }

        Ok(())
    }

    pub fn normalized(&self) -> Result<Self, String> {
        self.validate()?;
        Ok(Self {
            disable_ipv6: self.disable_ipv6,
            disable_cache: self.disable_cache,
            fakeip_mode: normalize_fakeip_mode(&self.fakeip_mode)
                .unwrap_or(DEFAULT_FAKEIP_MODE)
                .to_string(),
            custom_upstream_enabled: self.custom_upstream_enabled,
            remote_server: self.remote_server.trim().to_string(),
            direct_server: self.direct_server.trim().to_string(),
        })
    }

    pub fn sanitized(mut self) -> Self {
        self.fakeip_mode = normalize_fakeip_mode(&self.fakeip_mode)
            .unwrap_or(DEFAULT_FAKEIP_MODE)
            .to_string();
        self.remote_server = self.remote_server.trim().to_string();
        self.direct_server = self.direct_server.trim().to_string();
        if self.custom_upstream_enabled {
            let remote_ok =
                self.remote_server.is_empty() || parse_dns_upstream_url(&self.remote_server).is_ok();
            let direct_ok =
                self.direct_server.is_empty() || parse_dns_upstream_url(&self.direct_server).is_ok();
            if !remote_ok
                || !direct_ok
                || (self.remote_server.is_empty() && self.direct_server.is_empty())
            {
                self.custom_upstream_enabled = false;
            }
        }
        self
    }
}

pub fn load_dns_settings(settings: &SettingsManager) -> DnsSettings {
    settings
        .get_value(DNS_SETTINGS_KEY)
        .and_then(|value| serde_json::from_value::<DnsSettings>(value).ok())
        .map(DnsSettings::sanitized)
        .unwrap_or_default()
}

pub fn persist_dns_settings(
    settings: &SettingsManager,
    dns: &DnsSettings,
) -> Result<DnsSettings, String> {
    let normalized = dns.normalized()?;
    let value = serde_json::to_value(&normalized).map_err(|e| e.to_string())?;
    settings.set(DNS_SETTINGS_KEY, value)?;
    Ok(normalized)
}

// ---------------------------------------------------------------------------
// Runtime config overlay (never modifies original profile on disk)
// ---------------------------------------------------------------------------

fn unique_dns_tag(servers: &[Value], preferred: &str) -> String {
    let exists = |candidate: &str| {
        servers
            .iter()
            .filter_map(|s| s.get("tag").and_then(Value::as_str))
            .any(|t| t == candidate)
    };
    if !exists(preferred) {
        return preferred.to_string();
    }
    let mut idx = 1usize;
    loop {
        let candidate = format!("{preferred}-{idx}");
        if !exists(&candidate) {
            return candidate;
        }
        idx += 1;
    }
}

fn server_type(server: &Value) -> &str {
    server
        .get("type")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("")
}

fn server_tag(server: &Value) -> Option<&str> {
    server
        .get("tag")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

fn server_detour(server: &Value) -> Option<&str> {
    server
        .get("detour")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

fn is_special_dns_server_type(kind: &str) -> bool {
    matches!(kind, "fakeip" | "hosts" | "tailscale" | "dhcp")
}

fn is_self_contained_bootstrap(server: &Value) -> bool {
    let kind = server_type(server);
    if matches!(kind, "local" | "dhcp") {
        return true;
    }
    if is_special_dns_server_type(kind) {
        return false;
    }
    server_detour(server).is_none()
        && server
            .get("server")
            .and_then(Value::as_str)
            .is_some_and(is_ip_host)
}

fn domain_resolver_tag(val: &Value) -> Option<&str> {
    match val {
        Value::String(s) => {
            let t = s.trim();
            (!t.is_empty()).then_some(t)
        }
        Value::Object(obj) => obj
            .get("server")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty()),
        _ => None,
    }
}

fn collect_bootstrap_only_tags(
    servers: &[Value],
    rules: &[Value],
    final_tag: Option<&str>,
) -> HashSet<String> {
    let mut referenced_by_server_resolver: HashSet<String> = HashSet::new();
    for srv in servers {
        if let Some(dr) = srv.get("domain_resolver").and_then(domain_resolver_tag) {
            referenced_by_server_resolver.insert(dr.to_string());
        }
    }

    let mut referenced_by_rules: HashSet<String> = HashSet::new();
    for rule in rules {
        if let Some(t) = rule
            .get("server")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            referenced_by_rules.insert(t.to_string());
        }
    }

    referenced_by_server_resolver
        .into_iter()
        .filter(|tag| {
            !referenced_by_rules.contains(tag) && final_tag.is_none_or(|f| f != tag.as_str())
        })
        .collect()
}

fn classify_dns_server_indices(
    servers: &[Value],
    rules: &[Value],
    final_tag: Option<&str>,
) -> (Vec<usize>, Vec<usize>, HashSet<usize>) {
    let bootstrap_tags = collect_bootstrap_only_tags(servers, rules, final_tag);
    let mut bootstrap_indices = HashSet::new();
    let mut detoured_indices = Vec::new();
    let mut regular_indices = Vec::new();

    for (idx, srv) in servers.iter().enumerate() {
        let kind = server_type(srv);
        if is_special_dns_server_type(kind) {
            continue;
        }
        if server_tag(srv).is_some_and(|t| bootstrap_tags.contains(t)) {
            bootstrap_indices.insert(idx);
            continue;
        }
        if server_detour(srv).is_some() {
            detoured_indices.push(idx);
        }
        regular_indices.push(idx);
    }

    let final_index = final_tag.and_then(|f| {
        regular_indices
            .iter()
            .copied()
            .find(|&idx| server_tag(&servers[idx]) == Some(f))
    });

    let remote_indices: Vec<usize> = if !detoured_indices.is_empty() {
        detoured_indices
    } else if let Some(fi) = final_index {
        vec![fi]
    } else if let Some(&first) = regular_indices.first() {
        vec![first]
    } else {
        Vec::new()
    };

    let remote_set: HashSet<usize> = remote_indices.iter().copied().collect();
    let direct_indices: Vec<usize> = regular_indices
        .into_iter()
        .filter(|idx| !remote_set.contains(idx))
        .collect();

    (remote_indices, direct_indices, bootstrap_indices)
}

fn build_dns_server_object(
    parsed: &ParsedDnsUpstream,
    tag: String,
    detour: Option<String>,
    bootstrap_tag: Option<&str>,
) -> Value {
    let mut obj = Map::new();
    obj.insert("type".to_string(), json!(parsed.server_type));
    obj.insert("tag".to_string(), json!(tag));
    obj.insert("server".to_string(), json!(parsed.server));
    if let Some(port) = parsed.server_port {
        obj.insert("server_port".to_string(), json!(port));
    }
    if let Some(ref path) = parsed.path {
        obj.insert("path".to_string(), json!(path));
    }
    if !parsed.is_ip {
        if let Some(boot) = bootstrap_tag {
            obj.insert("domain_resolver".to_string(), json!(boot));
        }
    }
    if let Some(d) = detour.filter(|s| !s.trim().is_empty()) {
        obj.insert("detour".to_string(), json!(d));
    }
    Value::Object(obj)
}

fn ensure_bootstrap_server_tag(
    servers: &mut Vec<Value>,
    excluded_indices: &HashSet<usize>,
) -> String {
    for (idx, srv) in servers.iter().enumerate() {
        if excluded_indices.contains(&idx) {
            continue;
        }
        if is_self_contained_bootstrap(srv) {
            if let Some(tag) = server_tag(srv) {
                return tag.to_string();
            }
        }
    }

    let tag = unique_dns_tag(servers, "singland-dns-bootstrap");
    servers.push(json!({
        "type": "local",
        "tag": tag,
    }));
    tag
}

fn ensure_route_default_domain_resolver(root_obj: &mut Map<String, Value>, fallback_tag: &str) {
    let has_resolver = root_obj
        .get("route")
        .and_then(|r| r.get("default_domain_resolver"))
        .and_then(domain_resolver_tag)
        .is_some();
    if has_resolver {
        return;
    }

    let route_val = root_obj
        .entry("route".to_string())
        .or_insert_with(|| Value::Object(Map::new()));
    if !route_val.is_object() {
        *route_val = Value::Object(Map::new());
    }
    let route_obj = route_val.as_object_mut().expect("route is object");
    route_obj.insert(
        "default_domain_resolver".to_string(),
        Value::String(fallback_tag.to_string()),
    );
}

fn apply_custom_upstreams(
    root_obj: &mut Map<String, Value>,
    remote_upstream: Option<&ParsedDnsUpstream>,
    direct_upstream: Option<&ParsedDnsUpstream>,
) {
    if remote_upstream.is_none() && direct_upstream.is_none() {
        return;
    }

    let dns_val = root_obj
        .entry("dns".to_string())
        .or_insert_with(|| Value::Object(Map::new()));
    if !dns_val.is_object() {
        *dns_val = Value::Object(Map::new());
    }
    let dns_obj = dns_val.as_object_mut().expect("dns is object");

    let final_tag = dns_obj
        .get("final")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    let rules_snapshot: Vec<Value> = dns_obj
        .get("rules")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();

    let mut servers: Vec<Value> = match dns_obj.remove("servers") {
        Some(Value::Array(items)) => items,
        _ => Vec::new(),
    };

    let (remote_indices, direct_indices, _bootstrap_indices) =
        classify_dns_server_indices(&servers, &rules_snapshot, final_tag.as_deref());

    let mut replaced_by_domain_indices: HashSet<usize> = HashSet::new();
    if remote_upstream.is_some_and(|u| !u.is_ip) {
        replaced_by_domain_indices.extend(remote_indices.iter().copied());
    }
    if direct_upstream.is_some_and(|u| !u.is_ip) {
        replaced_by_domain_indices.extend(direct_indices.iter().copied());
    }

    let needs_bootstrap = remote_upstream.is_some_and(|u| !u.is_ip)
        || direct_upstream.is_some_and(|u| !u.is_ip);
    let bootstrap_tag = if needs_bootstrap {
        Some(ensure_bootstrap_server_tag(
            &mut servers,
            &replaced_by_domain_indices,
        ))
    } else {
        None
    };

    let mut created_remote_tag: Option<String> = None;
    let mut created_direct_tag: Option<String> = None;

    if let Some(remote) = remote_upstream {
        if !remote_indices.is_empty() {
            for &idx in &remote_indices {
                let existing_tag = server_tag(&servers[idx])
                    .map(str::to_string)
                    .unwrap_or_else(|| unique_dns_tag(&servers, "singland-dns-remote"));
                let existing_detour = server_detour(&servers[idx]).map(str::to_string);
                servers[idx] = build_dns_server_object(
                    remote,
                    existing_tag,
                    existing_detour,
                    bootstrap_tag.as_deref(),
                );
            }
        } else {
            let tag = unique_dns_tag(&servers, "singland-dns-remote");
            servers.push(build_dns_server_object(
                remote,
                tag.clone(),
                None,
                bootstrap_tag.as_deref(),
            ));
            created_remote_tag = Some(tag);
        }
    }

    if let Some(direct) = direct_upstream {
        if !direct_indices.is_empty() {
            for &idx in &direct_indices {
                let existing_tag = server_tag(&servers[idx])
                    .map(str::to_string)
                    .unwrap_or_else(|| unique_dns_tag(&servers, "singland-dns-direct"));
                servers[idx] =
                    build_dns_server_object(direct, existing_tag, None, bootstrap_tag.as_deref());
            }
        } else {
            let tag = unique_dns_tag(&servers, "singland-dns-direct");
            servers.push(build_dns_server_object(
                direct,
                tag.clone(),
                None,
                bootstrap_tag.as_deref(),
            ));
            created_direct_tag = Some(tag);
        }
    }

    if let Some(ref new_remote) = created_remote_tag {
        let should_set_final = match final_tag.as_deref() {
            None => true,
            Some(f) => servers
                .iter()
                .find(|s| server_tag(s) == Some(f))
                .is_none_or(|s| server_type(s) == "fakeip"),
        };
        if should_set_final {
            dns_obj.insert("final".to_string(), Value::String(new_remote.clone()));
        }
    }

    dns_obj.insert("servers".to_string(), Value::Array(servers));

    if let Some(resolver_fallback) = bootstrap_tag
        .or(created_direct_tag)
        .or(created_remote_tag)
    {
        ensure_route_default_domain_resolver(root_obj, &resolver_fallback);
    }
}

fn apply_fakeip_mode(root_obj: &mut Map<String, Value>, fakeip_mode: &str, disable_ipv6: bool) {
    match fakeip_mode {
        "disabled" => {
            let mut removed_tags: HashSet<String> = HashSet::new();
            if let Some(dns_obj) = root_obj.get_mut("dns").and_then(Value::as_object_mut) {
                if let Some(servers) = dns_obj.get_mut("servers").and_then(Value::as_array_mut) {
                    servers.retain(|srv| {
                        if server_type(srv) == "fakeip" {
                            if let Some(t) = server_tag(srv) {
                                removed_tags.insert(t.to_string());
                            }
                            return false;
                        }
                        true
                    });
                }

                if !removed_tags.is_empty() {
                    if let Some(rules) = dns_obj.get_mut("rules").and_then(Value::as_array_mut) {
                        rules.retain(|rule| {
                            rule.get("server")
                                .and_then(Value::as_str)
                                .map(str::trim)
                                .is_none_or(|t| !removed_tags.contains(t))
                        });
                    }

                    let final_removed = dns_obj
                        .get("final")
                        .and_then(Value::as_str)
                        .map(str::trim)
                        .is_some_and(|f| removed_tags.contains(f));
                    if final_removed {
                        let fallback = dns_obj
                            .get("servers")
                            .and_then(Value::as_array)
                            .and_then(|servers| {
                                servers
                                    .iter()
                                    .find(|s| !is_special_dns_server_type(server_type(s)))
                                    .and_then(server_tag)
                                    .map(str::to_string)
                            });
                        match fallback {
                            Some(t) => {
                                dns_obj.insert("final".to_string(), Value::String(t));
                            }
                            None => {
                                dns_obj.remove("final");
                            }
                        }
                    }
                }
            }

            if let Some(cache_file) = root_obj
                .get_mut("experimental")
                .and_then(Value::as_object_mut)
                .and_then(|exp| exp.get_mut("cache_file"))
                .and_then(Value::as_object_mut)
            {
                cache_file.insert("store_fakeip".to_string(), Value::Bool(false));
            }
        }
        "enabled" => {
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

            // Ensure at least one real (non-fakeip) DNS server exists for fallback & default resolver.
            let mut fallback_real_tag = servers
                .iter()
                .find(|s| !is_special_dns_server_type(server_type(s)))
                .and_then(server_tag)
                .map(str::to_string);

            if fallback_real_tag.is_none() {
                let local_tag = unique_dns_tag(servers, "singland-dns-local");
                servers.push(json!({
                    "type": "local",
                    "tag": local_tag,
                }));
                fallback_real_tag = Some(local_tag);
            }

            let existing_fakeip_idx = servers.iter().position(|s| server_type(s) == "fakeip");
            let fakeip_tag = match existing_fakeip_idx {
                Some(idx) => {
                    let existing_tag = server_tag(&servers[idx]).map(str::to_string);
                    let tag = existing_tag
                        .unwrap_or_else(|| unique_dns_tag(servers, "singland-fakeip"));
                    if let Some(obj) = servers[idx].as_object_mut() {
                        obj.insert("tag".to_string(), Value::String(tag.clone()));
                        if !obj.contains_key("inet4_range") && !obj.contains_key("inet6_range") {
                            obj.insert(
                                "inet4_range".to_string(),
                                Value::String(DEFAULT_FAKEIP_INET4_RANGE.to_string()),
                            );
                        }
                    }
                    tag
                }
                None => {
                    let tag = unique_dns_tag(servers, "singland-fakeip");
                    let mut srv = Map::new();
                    srv.insert("type".to_string(), json!("fakeip"));
                    srv.insert("tag".to_string(), json!(tag));
                    srv.insert("inet4_range".to_string(), json!(DEFAULT_FAKEIP_INET4_RANGE));
                    if !disable_ipv6 {
                        srv.insert("inet6_range".to_string(), json!(DEFAULT_FAKEIP_INET6_RANGE));
                    }
                    servers.push(Value::Object(srv));
                    tag
                }
            };

            // Ensure `dns.final` is a non-fakeip server (otherwise sing-box rejects or loops).
            let current_final_is_fakeip_or_empty = dns_obj
                .get("final")
                .and_then(Value::as_str)
                .map(str::trim)
                .is_none_or(|f| f.is_empty() || f == fakeip_tag);
            if current_final_is_fakeip_or_empty {
                if let Some(ref real_tag) = fallback_real_tag {
                    dns_obj.insert("final".to_string(), Value::String(real_tag.clone()));
                }
            }

            dns_obj.insert("independent_cache".to_string(), Value::Bool(true));

            let rules_val = dns_obj
                .entry("rules".to_string())
                .or_insert_with(|| Value::Array(Vec::new()));
            if !rules_val.is_array() {
                *rules_val = Value::Array(Vec::new());
            }
            let rules = rules_val.as_array_mut().expect("rules is array");

            let has_fakeip_rule = rules.iter().any(|r| {
                r.get("server")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    == Some(fakeip_tag.as_str())
            });
            if !has_fakeip_rule {
                let query_types = if disable_ipv6 {
                    json!(["A"])
                } else {
                    json!(["A", "AAAA"])
                };
                rules.push(json!({
                    "query_type": query_types,
                    "server": fakeip_tag,
                }));
            }

            if let Some(ref real_tag) = fallback_real_tag {
                ensure_route_default_domain_resolver(root_obj, real_tag);
            }

            // FakeIP requires protocol sniffing on route rules to recover real domains.
            let route_val = root_obj
                .entry("route".to_string())
                .or_insert_with(|| Value::Object(Map::new()));
            if !route_val.is_object() {
                *route_val = Value::Object(Map::new());
            }
            let route_obj = route_val.as_object_mut().expect("route is object");
            let route_rules_val = route_obj
                .entry("rules".to_string())
                .or_insert_with(|| Value::Array(Vec::new()));
            if !route_rules_val.is_array() {
                *route_rules_val = Value::Array(Vec::new());
            }
            let route_rules = route_rules_val.as_array_mut().expect("route rules is array");
            let has_sniff = route_rules.iter().any(|r| {
                r.get("action").and_then(Value::as_str) == Some("sniff")
                    && !r.as_object().is_some_and(|o| o.contains_key("inbound"))
            });
            if !has_sniff {
                route_rules.insert(0, json!({ "action": "sniff" }));
            }

            // Enable cache_file.store_fakeip so FakeIP mappings survive reconnects/restarts cleanly.
            let exp_val = root_obj
                .entry("experimental".to_string())
                .or_insert_with(|| Value::Object(Map::new()));
            if !exp_val.is_object() {
                *exp_val = Value::Object(Map::new());
            }
            let exp_obj = exp_val.as_object_mut().expect("experimental is object");
            let cf_val = exp_obj
                .entry("cache_file".to_string())
                .or_insert_with(|| Value::Object(Map::new()));
            if !cf_val.is_object() {
                *cf_val = Value::Object(Map::new());
            }
            let cf_obj = cf_val.as_object_mut().expect("cache_file is object");
            cf_obj.insert("enabled".to_string(), Value::Bool(true));
            cf_obj.insert("store_fakeip".to_string(), Value::Bool(true));
        }
        _ => {}
    }
}

fn clamp_domain_resolver_to_ipv4_only(val: &mut Value) {
    if let Some(obj) = val.as_object_mut() {
        if obj.contains_key("strategy") {
            obj.insert("strategy".to_string(), Value::String("ipv4_only".to_string()));
        }
    }
}

fn is_aaaa_query_type(v: &Value) -> bool {
    match v {
        Value::String(s) => s.trim().eq_ignore_ascii_case("AAAA"),
        Value::Number(n) => n.as_u64() == Some(28),
        _ => false,
    }
}

fn apply_disable_ipv6(root_obj: &mut Map<String, Value>) {
    let dns_val = root_obj
        .entry("dns".to_string())
        .or_insert_with(|| Value::Object(Map::new()));
    if !dns_val.is_object() {
        *dns_val = Value::Object(Map::new());
    }
    let dns_obj = dns_val.as_object_mut().expect("dns is object");
    dns_obj.insert("strategy".to_string(), Value::String("ipv4_only".to_string()));

    let mut fakeip_tags: HashSet<String> = HashSet::new();
    if let Some(servers) = dns_obj.get_mut("servers").and_then(Value::as_array_mut) {
        for srv in servers.iter_mut() {
            if let Some(obj) = srv.as_object_mut() {
                if obj.get("type").and_then(Value::as_str) == Some("fakeip") {
                    obj.remove("inet6_range");
                    if !obj.contains_key("inet4_range") {
                        obj.insert(
                            "inet4_range".to_string(),
                            Value::String(DEFAULT_FAKEIP_INET4_RANGE.to_string()),
                        );
                    }
                    if let Some(t) = obj.get("tag").and_then(Value::as_str) {
                        fakeip_tags.insert(t.trim().to_string());
                    }
                }
                if let Some(dr) = obj.get_mut("domain_resolver") {
                    clamp_domain_resolver_to_ipv4_only(dr);
                }
            }
        }
    }

    if let Some(rules) = dns_obj.get_mut("rules").and_then(Value::as_array_mut) {
        let mut next_rules = Vec::with_capacity(rules.len());
        for mut rule in rules.drain(..) {
            let mut drop_rule = false;
            if let Some(obj) = rule.as_object_mut() {
                if obj.contains_key("strategy") {
                    obj.insert("strategy".to_string(), Value::String("ipv4_only".to_string()));
                }
                let targets_fakeip = obj
                    .get("server")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .is_some_and(|t| fakeip_tags.contains(t));
                if targets_fakeip {
                    if let Some(qt) = obj.get_mut("query_type") {
                        match qt {
                            Value::Array(items) => {
                                items.retain(|item| !is_aaaa_query_type(item));
                                if items.is_empty() {
                                    drop_rule = true;
                                }
                            }
                            other if is_aaaa_query_type(other) => {
                                drop_rule = true;
                            }
                            _ => {}
                        }
                    }
                }
            }
            if !drop_rule {
                next_rules.push(rule);
            }
        }
        *rules = next_rules;
    }

    if let Some(dr) = root_obj
        .get_mut("route")
        .and_then(Value::as_object_mut)
        .and_then(|r| r.get_mut("default_domain_resolver"))
    {
        clamp_domain_resolver_to_ipv4_only(dr);
    }

    for section in ["outbounds", "endpoints"] {
        if let Some(items) = root_obj.get_mut(section).and_then(Value::as_array_mut) {
            for item in items.iter_mut() {
                if let Some(dr) = item
                    .as_object_mut()
                    .and_then(|o| o.get_mut("domain_resolver"))
                {
                    clamp_domain_resolver_to_ipv4_only(dr);
                }
            }
        }
    }
}

/// Applies runtime DNS overrides onto a sing-box JSON configuration without mutating the
/// original profile on disk.
pub fn apply_dns_settings_to_config(
    raw_config_json: &str,
    settings: &DnsSettings,
) -> Result<String, String> {
    let normalized = settings.normalized()?;
    if !normalized.has_active_overrides() {
        return Ok(raw_config_json.to_string());
    }

    let mut root: Value = serde_json::from_str(raw_config_json)
        .map_err(|e| format!("Invalid sing-box JSON config: {e}"))?;
    let root_obj = root
        .as_object_mut()
        .ok_or_else(|| "sing-box configuration root must be a JSON object".to_string())?;

    if normalized.custom_upstream_enabled {
        let remote = (!normalized.remote_server.is_empty())
            .then(|| parse_dns_upstream_url(&normalized.remote_server))
            .transpose()?;
        let direct = (!normalized.direct_server.is_empty())
            .then(|| parse_dns_upstream_url(&normalized.direct_server))
            .transpose()?;
        apply_custom_upstreams(root_obj, remote.as_ref(), direct.as_ref());
    }

    if normalized.fakeip_mode != DEFAULT_FAKEIP_MODE {
        apply_fakeip_mode(root_obj, &normalized.fakeip_mode, normalized.disable_ipv6);
    }

    if normalized.disable_ipv6 {
        apply_disable_ipv6(root_obj);
    }

    if normalized.disable_cache {
        let dns_val = root_obj
            .entry("dns".to_string())
            .or_insert_with(|| Value::Object(Map::new()));
        if !dns_val.is_object() {
            *dns_val = Value::Object(Map::new());
        }
        if let Some(dns_obj) = dns_val.as_object_mut() {
            dns_obj.insert("disable_cache".to_string(), Value::Bool(true));
        }
    }

    serde_json::to_string_pretty(&root).map_err(|e| e.to_string())
}

// ---------------------------------------------------------------------------
// Overview & Diagnostics DTOs
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveDnsSettingsResult {
    pub settings: DnsSettings,
    pub core_restart_required: bool,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DnsServerSummaryDto {
    pub tag: String,
    pub server_type: String,
    pub address: String,
    pub detour: String,
    pub role: String,
    pub overridden: bool,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FakeipStatusDto {
    pub enabled: bool,
    pub server_tag: String,
    pub inet4_range: String,
    pub inet6_range: String,
    pub store_fakeip: bool,
    pub can_flush: bool,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CacheFileStatusDto {
    pub enabled: bool,
    pub path: String,
    pub exists: bool,
    pub size_bytes: u64,
    pub modified_ms: Option<i64>,
    pub direct_exists: bool,
    pub direct_size_bytes: u64,
    pub service_exists: bool,
    pub service_size_bytes: u64,
    pub store_rdrc: bool,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DnsOverviewDto {
    pub has_profile: bool,
    pub singbox_status: String,
    pub active_backend: String,
    pub effective_strategy: String,
    pub disable_cache: bool,
    pub final_server: String,
    pub default_domain_resolver: String,
    pub servers: Vec<DnsServerSummaryDto>,
    pub fakeip: FakeipStatusDto,
    pub cache_file: CacheFileStatusDto,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClearCacheResultDto {
    pub removed_bytes: u64,
    pub removed_files: u32,
    pub restarted: bool,
}

impl From<ClearCacheResult> for ClearCacheResultDto {
    fn from(value: ClearCacheResult) -> Self {
        Self {
            removed_bytes: value.removed_bytes,
            removed_files: value.removed_files,
            restarted: value.restarted,
        }
    }
}

fn format_dns_server_address(srv: &Value) -> String {
    let kind = server_type(srv);
    match kind {
        "local" => "local".to_string(),
        "dhcp" => {
            let iface = srv
                .get("interface")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty());
            match iface {
                Some(i) => format!("dhcp://{i}"),
                None => "dhcp://auto".to_string(),
            }
        }
        "fakeip" => {
            let mut ranges = Vec::new();
            if let Some(v4) = srv
                .get("inet4_range")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                ranges.push(v4);
            }
            if let Some(v6) = srv
                .get("inet6_range")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                ranges.push(v6);
            }
            if ranges.is_empty() {
                "fakeip".to_string()
            } else {
                ranges.join(", ")
            }
        }
        "hosts" => "hosts".to_string(),
        "tailscale" => srv
            .get("endpoint")
            .and_then(Value::as_str)
            .map(|ep| format!("tailscale://{ep}"))
            .unwrap_or_else(|| "tailscale".to_string()),
        "https" | "h3" | "tls" | "quic" | "udp" | "tcp" => {
            let host = srv
                .get("server")
                .and_then(Value::as_str)
                .map(str::trim)
                .unwrap_or("");
            if host.is_empty() {
                return kind.to_string();
            }
            let formatted_host = if host.contains(':') && !host.starts_with('[') {
                format!("[{host}]")
            } else {
                host.to_string()
            };
            let port_part = srv
                .get("server_port")
                .and_then(Value::as_u64)
                .map(|p| format!(":{p}"))
                .unwrap_or_default();
            let path_part = if matches!(kind, "https" | "h3") {
                srv.get("path")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|p| !p.is_empty())
                    .map(str::to_string)
                    .unwrap_or_else(|| "/dns-query".to_string())
            } else {
                String::new()
            };
            format!("{kind}://{formatted_host}{port_part}{path_part}")
        }
        _ => srv
            .get("address")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| kind.to_string()),
    }
}

fn extract_safe_cache_rel_path_from_root(root: &Value) -> String {
    root.get("experimental")
        .and_then(|e| e.get("cache_file"))
        .and_then(|c| c.get("path"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|p| !p.is_empty() && is_safe_cache_relative_path(p))
        .unwrap_or(DEFAULT_CACHE_FILE_NAME)
        .to_string()
}

pub fn extract_cache_relative_path_for_profile(profile_path: Option<&str>) -> Option<String> {
    let path = profile_path.map(str::trim).filter(|s| !s.is_empty())?;
    let content = fs::read_to_string(path).ok()?;
    let root: Value = serde_json::from_str(&content).ok()?;
    Some(extract_safe_cache_rel_path_from_root(&root))
}

fn build_overview_from_configs(
    baseline_json: Option<&str>,
    effective_json: Option<&str>,
    singbox_status: String,
    active_backend: String,
    direct_cache: CacheFileMetadata,
    service_cache: CacheFileMetadata,
) -> DnsOverviewDto {
    let mut dto = DnsOverviewDto {
        has_profile: effective_json.is_some(),
        singbox_status: singbox_status.clone(),
        active_backend,
        ..DnsOverviewDto::default()
    };

    let mut baseline_servers_by_tag: HashMap<String, String> = HashMap::new();
    if let Some(base_str) = baseline_json {
        if let Ok(base_root) = serde_json::from_str::<Value>(base_str) {
            if let Some(servers) = base_root
                .get("dns")
                .and_then(|d| d.get("servers"))
                .and_then(Value::as_array)
            {
                for srv in servers {
                    if let Some(tag) = server_tag(srv) {
                        baseline_servers_by_tag
                            .insert(tag.to_string(), format_dns_server_address(srv));
                    }
                }
            }
        }
    }

    let mut cache_rel_path = DEFAULT_CACHE_FILE_NAME.to_string();

    if let Some(eff_str) = effective_json {
        if let Ok(root) = serde_json::from_str::<Value>(eff_str) {
            cache_rel_path = extract_safe_cache_rel_path_from_root(&root);

            dto.default_domain_resolver = root
                .get("route")
                .and_then(|r| r.get("default_domain_resolver"))
                .and_then(domain_resolver_tag)
                .unwrap_or("")
                .to_string();

            if let Some(cf) = root
                .get("experimental")
                .and_then(|e| e.get("cache_file"))
                .and_then(Value::as_object)
            {
                dto.cache_file.enabled = cf.get("enabled").and_then(Value::as_bool).unwrap_or(false);
                dto.fakeip.store_fakeip = cf
                    .get("store_fakeip")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                dto.cache_file.store_rdrc = cf
                    .get("store_rdrc")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
            }

            if let Some(dns_obj) = root.get("dns").and_then(Value::as_object) {
                dto.effective_strategy = dns_obj
                    .get("strategy")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim()
                    .to_string();
                dto.disable_cache = dns_obj
                    .get("disable_cache")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                dto.final_server = dns_obj
                    .get("final")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim()
                    .to_string();

                let rules = dns_obj
                    .get("rules")
                    .and_then(Value::as_array)
                    .map(Vec::as_slice)
                    .unwrap_or(&[]);

                if let Some(servers) = dns_obj.get("servers").and_then(Value::as_array) {
                    let (remote_indices, direct_indices, bootstrap_indices) =
                        classify_dns_server_indices(
                            servers,
                            rules,
                            (!dto.final_server.is_empty()).then_some(dto.final_server.as_str()),
                        );
                    let remote_set: HashSet<usize> = remote_indices.into_iter().collect();
                    let direct_set: HashSet<usize> = direct_indices.into_iter().collect();

                    for (idx, srv) in servers.iter().enumerate() {
                        let kind = server_type(srv).to_string();
                        let tag = server_tag(srv).unwrap_or("").to_string();
                        let address = format_dns_server_address(srv);
                        let detour = server_detour(srv).unwrap_or("").to_string();

                        if kind == "fakeip" && !dto.fakeip.enabled {
                            dto.fakeip.enabled = true;
                            dto.fakeip.server_tag = tag.clone();
                            dto.fakeip.inet4_range = srv
                                .get("inet4_range")
                                .and_then(Value::as_str)
                                .unwrap_or("")
                                .trim()
                                .to_string();
                            dto.fakeip.inet6_range = srv
                                .get("inet6_range")
                                .and_then(Value::as_str)
                                .unwrap_or("")
                                .trim()
                                .to_string();
                        }

                        let role = if kind == "fakeip" {
                            "fakeip"
                        } else if matches!(kind.as_str(), "hosts" | "tailscale" | "dhcp") {
                            "special"
                        } else if bootstrap_indices.contains(&idx) {
                            "bootstrap"
                        } else if remote_set.contains(&idx) {
                            "remote"
                        } else if direct_set.contains(&idx) {
                            "direct"
                        } else {
                            "other"
                        };

                        let overridden = if tag.starts_with("singland-dns-")
                            || tag.starts_with("singland-fakeip")
                        {
                            true
                        } else if !tag.is_empty() {
                            baseline_servers_by_tag
                                .get(&tag)
                                .is_some_and(|base_addr| base_addr != &address)
                        } else {
                            false
                        };

                        dto.servers.push(DnsServerSummaryDto {
                            tag,
                            server_type: kind,
                            address,
                            detour,
                            role: role.to_string(),
                            overridden,
                        });
                    }
                }
            }
        }
    }

    dto.fakeip.can_flush = singbox_status == "running" && dto.fakeip.enabled;

    let combined_exists = direct_cache.exists || service_cache.exists;
    let combined_size = direct_cache
        .size_bytes
        .saturating_add(service_cache.size_bytes);
    let combined_modified = match (direct_cache.modified_ms, service_cache.modified_ms) {
        (Some(a), Some(b)) => Some(a.max(b)),
        (Some(a), None) => Some(a),
        (None, Some(b)) => Some(b),
        (None, None) => None,
    };

    dto.cache_file.path = cache_rel_path;
    dto.cache_file.exists = combined_exists;
    dto.cache_file.size_bytes = combined_size;
    dto.cache_file.modified_ms = combined_modified;
    dto.cache_file.direct_exists = direct_cache.exists;
    dto.cache_file.direct_size_bytes = direct_cache.size_bytes;
    dto.cache_file.service_exists = service_cache.exists;
    dto.cache_file.service_size_bytes = service_cache.size_bytes;

    dto
}

// ---------------------------------------------------------------------------
// Tauri Commands
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn get_dns_settings(settings: State<'_, SettingsManager>) -> DnsSettings {
    load_dns_settings(&settings)
}

#[tauri::command]
pub async fn save_dns_settings(
    dns_settings: DnsSettings,
    app: AppHandle,
    settings: State<'_, SettingsManager>,
) -> Result<SaveDnsSettingsResult, String> {
    let previous = load_dns_settings(&settings);
    let saved = persist_dns_settings(&settings, &dns_settings)?;
    let core_restart_required = previous != saved;

    let _ = app.emit("dns://settings-changed", &saved);

    Ok(SaveDnsSettingsResult {
        settings: saved,
        core_restart_required,
    })
}

#[tauri::command]
pub async fn get_dns_overview(
    profile_path: Option<String>,
    config: State<'_, AppConfig>,
    settings: State<'_, SettingsManager>,
    singbox: State<'_, SingboxManager>,
    service_client: State<'_, PrivilegedServiceClient>,
) -> Result<DnsOverviewDto, String> {
    let dns_settings = load_dns_settings(&settings);
    let proxy_settings = load_proxy_settings(&settings);
    let managed_endpoints = load_managed_endpoints(&settings);

    let singbox_status = singbox.status().await;
    let active_backend = singbox.active_backend().await;

    let resolved_profile = profile_path
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .or(singbox.current_profile_path().await);

    let mut baseline_json: Option<String> = None;
    let mut effective_json: Option<String> = None;
    let mut cache_rel_path = DEFAULT_CACHE_FILE_NAME.to_string();

    if let Some(ref path) = resolved_profile {
        if Path::new(path).is_file() {
            if let Ok(raw) = fs::read_to_string(path) {
                if let Ok(migrated) = migrate_legacy_singbox_config(&raw) {
                    let with_proxy =
                        apply_proxy_settings_to_config(&migrated.config_json, &proxy_settings)
                            .unwrap_or_else(|_| migrated.config_json.clone());
                    let base_with_ep =
                        apply_endpoints_to_config(&with_proxy, &managed_endpoints)
                            .unwrap_or_else(|_| with_proxy.clone());

                    let with_dns = apply_dns_settings_to_config(&with_proxy, &dns_settings)
                        .unwrap_or_else(|_| with_proxy.clone());
                    let eff_with_ep =
                        apply_endpoints_to_config(&with_dns, &managed_endpoints)
                            .unwrap_or(with_dns);

                    if let Ok(eff_val) = serde_json::from_str::<Value>(&eff_with_ep) {
                        cache_rel_path = extract_safe_cache_rel_path_from_root(&eff_val);
                    }

                    baseline_json = Some(base_with_ep);
                    effective_json = Some(eff_with_ep);
                }
            }
        }
    }

    let direct_cache = inspect_cache_file(&config.singbox_directory, Some(&cache_rel_path))
        .unwrap_or_default();

    let service_cache = match service_client
        .cache_status(Some(cache_rel_path.clone()))
        .await
    {
        Ok(meta) => meta,
        Err(_) => CacheFileMetadata::default(),
    };

    Ok(build_overview_from_configs(
        baseline_json.as_deref(),
        effective_json.as_deref(),
        singbox_status,
        active_backend,
        direct_cache,
        service_cache,
    ))
}

#[tauri::command]
pub async fn flush_fakeip_cache(singbox: State<'_, SingboxManager>) -> Result<(), String> {
    let ep = resolve_endpoint(&singbox).await?;
    let client = build_http_client(Duration::from_secs(5))?;
    let url = build_api_url(&ep.base_url, &["cache", "fakeip", "flush"], &[])?;

    let req = apply_auth(client.post(url), ep.secret.as_deref());
    let response = req.send().await.map_err(|e| e.to_string())?;

    if !response.status().is_success() {
        return Err(extract_error_message(response).await);
    }

    tracing::info!(
        category = "DnsSettings",
        "Flushed FakeIP cache via Clash API"
    );
    Ok(())
}

#[tauri::command]
pub async fn clear_cache_db(
    profile_path: Option<String>,
    app: AppHandle,
    singbox: State<'_, SingboxManager>,
) -> Result<ClearCacheResultDto, String> {
    let resolved_profile = profile_path
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .or(singbox.current_profile_path().await);

    let relative_path = extract_cache_relative_path_for_profile(resolved_profile.as_deref());
    let res = singbox.clear_cache_db(app, relative_path).await?;
    Ok(ClearCacheResultDto::from(res))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_supported_dns_upstream_urls() {
        let doh = parse_dns_upstream_url("https://1.1.1.1/dns-query").unwrap();
        assert_eq!(doh.server_type, "https");
        assert_eq!(doh.server, "1.1.1.1");
        assert_eq!(doh.server_port, None);
        assert_eq!(doh.path.as_deref(), Some("/dns-query"));
        assert!(doh.is_ip);

        let doh_domain = parse_dns_upstream_url("https://dns.google:8443/custom-query").unwrap();
        assert_eq!(doh_domain.server_type, "https");
        assert_eq!(doh_domain.server, "dns.google");
        assert_eq!(doh_domain.server_port, Some(8443));
        assert_eq!(doh_domain.path.as_deref(), Some("/custom-query"));
        assert!(!doh_domain.is_ip);

        let dot = parse_dns_upstream_url("tls://8.8.8.8:853").unwrap();
        assert_eq!(dot.server_type, "tls");
        assert_eq!(dot.server, "8.8.8.8");
        assert_eq!(dot.server_port, None); // 853 is default for tls
        assert!(dot.is_ip);

        let doq = parse_dns_upstream_url("quic://dns.adguard-dns.com:8853").unwrap();
        assert_eq!(doq.server_type, "quic");
        assert_eq!(doq.server, "dns.adguard-dns.com");
        assert_eq!(doq.server_port, Some(8853));
        assert!(!doq.is_ip);

        let h3 = parse_dns_upstream_url("h3://dns.alidns.com/dns-query").unwrap();
        assert_eq!(h3.server_type, "h3");
        assert_eq!(h3.server, "dns.alidns.com");
        assert_eq!(h3.path.as_deref(), Some("/dns-query"));

        assert!(parse_dns_upstream_url("").is_err());
        assert!(parse_dns_upstream_url("1.1.1.1").is_err());
        assert!(parse_dns_upstream_url("ftp://1.1.1.1").is_err());
        assert!(parse_dns_upstream_url("tls://8.8.8.8/dns-query").is_err());
        assert!(parse_dns_upstream_url("https://user:pass@1.1.1.1/dns-query").is_err());
    }

    #[test]
    fn overrides_remote_and_direct_upstreams_preserving_tags_detour_and_bootstrap() {
        let base = r#"{
            "dns": {
                "servers": [
                    { "type": "udp", "tag": "dns-bootstrap", "server": "223.5.5.5" },
                    { "type": "https", "tag": "dns-direct", "server": "dns.alidns.com", "path": "/dns-query", "domain_resolver": "dns-bootstrap" },
                    { "type": "https", "tag": "dns-remote", "server": "1.1.1.1", "path": "/dns-query", "detour": "Proxy" }
                ],
                "rules": [
                    { "rule_set": ["geosite-cn"], "server": "dns-direct" }
                ],
                "final": "dns-remote",
                "strategy": "prefer_ipv4"
            },
            "outbounds": [
                { "type": "selector", "tag": "Proxy", "outbounds": ["direct"] },
                { "type": "direct", "tag": "direct" }
            ],
            "route": {
                "default_domain_resolver": "dns-bootstrap",
                "final": "Proxy"
            }
        }"#;

        let settings = DnsSettings {
            custom_upstream_enabled: true,
            remote_server: "tls://dns.google:853".to_string(),
            direct_server: "https://doh.pub/dns-query".to_string(),
            ..DnsSettings::default()
        };

        let out = apply_dns_settings_to_config(base, &settings).unwrap();
        let parsed: Value = serde_json::from_str(&out).unwrap();
        let servers = parsed["dns"]["servers"].as_array().unwrap();

        // Bootstrap untouched
        assert_eq!(servers[0]["tag"], "dns-bootstrap");
        assert_eq!(servers[0]["server"], "223.5.5.5");

        // Direct replaced in-place with doh.pub and bootstrap domain_resolver
        assert_eq!(servers[1]["tag"], "dns-direct");
        assert_eq!(servers[1]["type"], "https");
        assert_eq!(servers[1]["server"], "doh.pub");
        assert_eq!(servers[1]["path"], "/dns-query");
        assert_eq!(servers[1]["domain_resolver"], "dns-bootstrap");
        assert!(servers[1].get("detour").is_none());

        // Remote replaced in-place preserving tag & detour
        assert_eq!(servers[2]["tag"], "dns-remote");
        assert_eq!(servers[2]["type"], "tls");
        assert_eq!(servers[2]["server"], "dns.google");
        assert_eq!(servers[2]["detour"], "Proxy");
        assert_eq!(servers[2]["domain_resolver"], "dns-bootstrap");
        assert!(servers[2].get("path").is_none());
    }

    #[test]
    fn injects_local_bootstrap_when_overriding_only_server_with_domain_doh() {
        let base = r#"{
            "dns": {
                "servers": [
                    { "type": "udp", "tag": "main-dns", "server": "8.8.8.8" }
                ],
                "final": "main-dns"
            },
            "outbounds": [{ "type": "direct", "tag": "direct" }]
        }"#;

        let settings = DnsSettings {
            custom_upstream_enabled: true,
            remote_server: "https://dns.quad9.net/dns-query".to_string(),
            ..DnsSettings::default()
        };

        let out = apply_dns_settings_to_config(base, &settings).unwrap();
        let parsed: Value = serde_json::from_str(&out).unwrap();
        let servers = parsed["dns"]["servers"].as_array().unwrap();
        assert_eq!(servers.len(), 2);
        assert_eq!(servers[0]["tag"], "main-dns");
        assert_eq!(servers[0]["type"], "https");
        assert_eq!(servers[0]["server"], "dns.quad9.net");
        assert_eq!(servers[0]["domain_resolver"], "singland-dns-bootstrap");
        assert_eq!(servers[1]["tag"], "singland-dns-bootstrap");
        assert_eq!(servers[1]["type"], "local");
    }

    #[test]
    fn forces_ipv4_only_and_disables_cache_and_fakeip_ipv6() {
        let base = r#"{
            "dns": {
                "strategy": "prefer_ipv6",
                "servers": [
                    { "type": "https", "tag": "remote", "server": "1.1.1.1" },
                    { "type": "fakeip", "tag": "fakeip", "inet4_range": "198.18.0.0/15", "inet6_range": "fc00::/18" }
                ],
                "rules": [
                    { "domain_suffix": ["example.com"], "server": "remote", "strategy": "prefer_ipv6" },
                    { "query_type": ["A", "AAAA"], "server": "fakeip" }
                ],
                "final": "remote"
            },
            "route": {
                "default_domain_resolver": { "server": "remote", "strategy": "prefer_ipv4" }
            }
        }"#;

        let settings = DnsSettings {
            disable_ipv6: true,
            disable_cache: true,
            ..DnsSettings::default()
        };

        let out = apply_dns_settings_to_config(base, &settings).unwrap();
        let parsed: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(parsed["dns"]["strategy"], "ipv4_only");
        assert_eq!(parsed["dns"]["disable_cache"], true);
        assert_eq!(parsed["route"]["default_domain_resolver"]["strategy"], "ipv4_only");

        let servers = parsed["dns"]["servers"].as_array().unwrap();
        assert!(servers[1].get("inet6_range").is_none());
        assert_eq!(servers[1]["inet4_range"], "198.18.0.0/15");

        let rules = parsed["dns"]["rules"].as_array().unwrap();
        assert_eq!(rules[0]["strategy"], "ipv4_only");
        assert_eq!(rules[1]["query_type"], json!(["A"]));
    }

    #[test]
    fn toggles_fakeip_enabled_and_disabled_cleanly() {
        let without_fakeip = r#"{
            "dns": {
                "servers": [
                    { "type": "https", "tag": "dns-direct", "server": "223.5.5.5" },
                    { "type": "https", "tag": "dns-remote", "server": "1.1.1.1", "detour": "Proxy" }
                ],
                "rules": [
                    { "domain_suffix": ["cn"], "server": "dns-direct" }
                ],
                "final": "dns-remote"
            },
            "outbounds": [
                { "type": "selector", "tag": "Proxy", "outbounds": ["direct"] },
                { "type": "direct", "tag": "direct" }
            ],
            "route": { "rules": [] }
        }"#;

        // 1. Force enable FakeIP
        let enabled_cfg = apply_dns_settings_to_config(
            without_fakeip,
            &DnsSettings {
                fakeip_mode: "enabled".to_string(),
                ..DnsSettings::default()
            },
        )
        .unwrap();
        let parsed_en: Value = serde_json::from_str(&enabled_cfg).unwrap();
        assert_eq!(parsed_en["dns"]["independent_cache"], true);
        assert!(parsed_en["dns"]["servers"]
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s["type"] == "fakeip" && s["tag"] == "singland-fakeip"));
        let dns_rules = parsed_en["dns"]["rules"].as_array().unwrap();
        assert_eq!(dns_rules[0]["server"], "dns-direct");
        assert_eq!(dns_rules[1]["server"], "singland-fakeip");
        assert_eq!(dns_rules[1]["query_type"], json!(["A", "AAAA"]));
        assert_eq!(parsed_en["route"]["rules"][0]["action"], "sniff");
        assert_eq!(parsed_en["experimental"]["cache_file"]["enabled"], true);
        assert_eq!(parsed_en["experimental"]["cache_file"]["store_fakeip"], true);

        // 2. Force disable FakeIP on that config
        let disabled_cfg = apply_dns_settings_to_config(
            &enabled_cfg,
            &DnsSettings {
                fakeip_mode: "disabled".to_string(),
                ..DnsSettings::default()
            },
        )
        .unwrap();
        let parsed_dis: Value = serde_json::from_str(&disabled_cfg).unwrap();
        assert!(parsed_dis["dns"]["servers"]
            .as_array()
            .unwrap()
            .iter()
            .all(|s| s["type"] != "fakeip"));
        assert_eq!(parsed_dis["dns"]["rules"].as_array().unwrap().len(), 1);
        assert_eq!(parsed_dis["experimental"]["cache_file"]["store_fakeip"], false);
    }

    #[test]
    fn builds_overview_with_overridden_badges_and_cache_totals() {
        let baseline = r#"{
            "dns": {
                "servers": [
                    { "type": "https", "tag": "dns-remote", "server": "1.1.1.1", "detour": "Proxy" }
                ],
                "final": "dns-remote"
            },
            "experimental": { "cache_file": { "enabled": true, "store_fakeip": true } }
        }"#;
        let effective = apply_dns_settings_to_config(
            baseline,
            &DnsSettings {
                disable_ipv6: true,
                fakeip_mode: "enabled".to_string(),
                custom_upstream_enabled: true,
                remote_server: "tls://8.8.8.8:853".to_string(),
                ..DnsSettings::default()
            },
        )
        .unwrap();

        let overview = build_overview_from_configs(
            Some(baseline),
            Some(&effective),
            "running".to_string(),
            "direct".to_string(),
            CacheFileMetadata {
                exists: true,
                size_bytes: 1024,
                modified_ms: Some(1000),
            },
            CacheFileMetadata {
                exists: true,
                size_bytes: 2048,
                modified_ms: Some(2000),
            },
        );

        assert_eq!(overview.effective_strategy, "ipv4_only");
        assert!(overview.fakeip.enabled);
        assert!(overview.fakeip.can_flush);
        assert_eq!(overview.fakeip.inet4_range, "198.18.0.0/15");
        assert!(overview.fakeip.inet6_range.is_empty());
        assert_eq!(overview.cache_file.size_bytes, 3072);
        assert_eq!(overview.cache_file.modified_ms, Some(2000));
        assert!(overview
            .servers
            .iter()
            .any(|s| s.tag == "dns-remote" && s.overridden && s.address == "tls://8.8.8.8"));
    }

    #[test]
    fn persists_and_loads_dns_settings() {
        let tmp_dir = std::env::temp_dir().join(format!(
            "singland-dns-settings-test-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let mgr = SettingsManager::new(&tmp_dir).unwrap();
        assert_eq!(load_dns_settings(&mgr), DnsSettings::default());

        let custom = DnsSettings {
            disable_ipv6: true,
            disable_cache: true,
            fakeip_mode: "disabled".to_string(),
            custom_upstream_enabled: true,
            remote_server: "https://1.1.1.1/dns-query".to_string(),
            direct_server: "https://dns.alidns.com/dns-query".to_string(),
        };
        persist_dns_settings(&mgr, &custom).unwrap();
        assert_eq!(load_dns_settings(&mgr), custom);

        let reloaded = SettingsManager::new(&tmp_dir).unwrap();
        assert_eq!(load_dns_settings(&reloaded), custom);

        let _ = fs::remove_dir_all(&tmp_dir);
    }
}
