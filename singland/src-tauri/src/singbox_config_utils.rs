//! Shared sing-box JSON configuration helpers reused across migrator, DNS, proxy,
//! endpoints, nodes, and Clash converter modules.

use serde_json::{Map, Value};
use std::collections::HashSet;
use std::net::{IpAddr, TcpListener};

/// Default IPv4 FakeIP CIDR range used by sing-box DNS and legacy migrator.
pub const DEFAULT_FAKEIP_INET4_RANGE: &str = "198.18.0.0/15";

/// Returns true if `host` is an IPv4 or IPv6 literal (with or without surrounding `[...]`).
pub fn is_ip_host(host: &str) -> bool {
    let trimmed = host.trim().trim_start_matches('[').trim_end_matches(']');
    trimmed.parse::<IpAddr>().is_ok()
}

/// Returns true if `route.default_domain_resolver` is already configured on `root_obj`.
pub fn has_default_domain_resolver(root_obj: &Map<String, Value>) -> bool {
    let Some(route) = root_obj.get("route").and_then(Value::as_object) else {
        return false;
    };
    match route.get("default_domain_resolver") {
        Some(Value::String(s)) => !s.trim().is_empty(),
        Some(Value::Object(obj)) => obj
            .get("server")
            .and_then(Value::as_str)
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false),
        _ => false,
    }
}

/// Generates a tag that does not collide with any existing `tag` field in `items`.
///
/// If `preferred` is unused, returns `preferred`. Otherwise appends `-2`, `-3`, ...
/// using `fallback_prefix` (or `preferred` if `fallback_prefix` is empty).
pub fn unique_tag_in_items(items: &[Value], preferred: &str, fallback_prefix: &str) -> String {
    let used: HashSet<&str> = items
        .iter()
        .filter_map(|item| item.get("tag").and_then(Value::as_str))
        .collect();

    if !used.contains(preferred) {
        return preferred.to_string();
    }

    let prefix = if fallback_prefix.is_empty() {
        preferred
    } else {
        fallback_prefix
    };

    for idx in 2..10_000 {
        let candidate = format!("{prefix}-{idx}");
        if !used.contains(candidate.as_str()) {
            return candidate;
        }
    }

    format!("{prefix}-extra")
}

/// Allocates an ephemeral free local TCP port on `127.0.0.1`.
pub fn pick_free_local_port() -> Result<u16, String> {
    let listener = TcpListener::bind("127.0.0.1:0")
        .map_err(|e| format!("Failed to allocate local port: {e}"))?;
    let port = listener
        .local_addr()
        .map_err(|e| format!("Failed to inspect allocated port: {e}"))?
        .port();
    Ok(port)
}
