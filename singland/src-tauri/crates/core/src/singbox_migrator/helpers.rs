#[allow(unused_imports)]
use super::*;

#[derive(Debug, Clone)]
pub struct MigrationResult {
    pub config_json: String,
    pub migrated: bool,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct ValueMigrationResult {
    pub migrated: bool,
    pub warnings: Vec<String>,
}

pub(super) const DEFAULT_FAKEIP_INET4_RANGE: &str = "198.18.0.0/15";

pub(super) fn is_ip_host(host: &str) -> bool {
    host.trim_matches(['[', ']']).parse::<IpAddr>().is_ok()
}

pub(super) fn value_as_string_list(val: &Value) -> Vec<String> {
    match val {
        Value::String(s) => {
            let trimmed = s.trim();
            if trimmed.is_empty() {
                Vec::new()
            } else {
                vec![trimmed.to_string()]
            }
        }
        Value::Array(items) => items
            .iter()
            .filter_map(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect(),
        _ => Vec::new(),
    }
}

pub(super) fn map_legacy_rcode(raw: &str) -> &'static str {
    match raw.trim().to_ascii_lowercase().as_str() {
        "success" | "noerror" | "no_error" => "NOERROR",
        "format_error" | "formerr" => "FORMERR",
        "server_failure" | "servfail" => "SERVFAIL",
        "name_error" | "nxdomain" => "NXDOMAIN",
        "not_implemented" | "notimp" => "NOTIMP",
        "refused" => "REFUSED",
        _ => "NOERROR",
    }
}

pub(super) fn is_empty_direct_outbound(ob: &Map<String, Value>) -> bool {
    if ob.get("type").and_then(Value::as_str) != Some("direct") {
        return false;
    }
    ob.keys().all(|k| matches!(k.as_str(), "type" | "tag"))
}

pub(super) fn collect_empty_direct_tags(root_obj: &Map<String, Value>) -> HashSet<String> {
    let mut tags = HashSet::new();
    if let Some(outbounds) = root_obj.get("outbounds").and_then(Value::as_array) {
        for ob in outbounds {
            if let Some(obj) = ob.as_object() {
                if is_empty_direct_outbound(obj) {
                    if let Some(tag) = obj
                        .get("tag")
                        .and_then(Value::as_str)
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                    {
                        tags.insert(tag.to_string());
                    }
                }
            }
        }
    }
    tags
}

#[derive(Default)]
pub(super) struct LegacyFakeipOpts {
    pub(super) inet4_range: Option<String>,
    pub(super) inet6_range: Option<String>,
}

pub(super) enum ParsedLegacyDnsAddress {
    Local,
    Fakeip,
    Rcode(&'static str),
    Dhcp {
        interface: Option<String>,
    },
    Remote {
        server_type: &'static str,
        server: String,
        server_port: Option<u16>,
        path: Option<String>,
        force_direct: bool,
    },
}

pub(super) fn parse_legacy_dns_address(raw: &str) -> Option<ParsedLegacyDnsAddress> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }

    let lower = trimmed.to_ascii_lowercase();
    if lower == "local" || lower == "system" {
        return Some(ParsedLegacyDnsAddress::Local);
    }
    if lower == "fakeip" {
        return Some(ParsedLegacyDnsAddress::Fakeip);
    }
    if let Some(rest) = lower.strip_prefix("rcode://") {
        return Some(ParsedLegacyDnsAddress::Rcode(map_legacy_rcode(rest)));
    }
    if lower.starts_with("dhcp://") {
        let iface = trimmed["dhcp://".len()..].trim();
        let interface = if iface.is_empty()
            || iface.eq_ignore_ascii_case("auto")
            || iface.eq_ignore_ascii_case("system")
        {
            None
        } else {
            Some(iface.to_string())
        };
        return Some(ParsedLegacyDnsAddress::Dhcp { interface });
    }

    // Handle scheme://... including legacy `+local` suffixes (e.g. `https+local://...`)
    let (server_type, default_port, url_to_parse, force_direct) =
        if let Some(rest) = trimmed.strip_prefix("https+local://").or_else(|| {
            lower
                .starts_with("https+local://")
                .then(|| &trimmed["https+local://".len()..])
        }) {
            ("https", 443u16, format!("https://{rest}"), true)
        } else if let Some(rest) = lower
            .starts_with("h3+local://")
            .then(|| &trimmed["h3+local://".len()..])
        {
            ("h3", 443u16, format!("https://{rest}"), true)
        } else if let Some(rest) = lower
            .starts_with("tls+local://")
            .then(|| &trimmed["tls+local://".len()..])
        {
            ("tls", 853u16, format!("https://{rest}"), true)
        } else if let Some(rest) = lower
            .starts_with("quic+local://")
            .then(|| &trimmed["quic+local://".len()..])
        {
            ("quic", 853u16, format!("https://{rest}"), true)
        } else if let Some(rest) = lower
            .starts_with("tcp+local://")
            .then(|| &trimmed["tcp+local://".len()..])
        {
            ("tcp", 53u16, format!("http://{rest}"), true)
        } else if let Some(rest) = lower
            .starts_with("udp+local://")
            .then(|| &trimmed["udp+local://".len()..])
        {
            ("udp", 53u16, format!("http://{rest}"), true)
        } else if lower.starts_with("https://") {
            ("https", 443u16, trimmed.to_string(), false)
        } else if lower.starts_with("h3://") {
            ("h3", 443u16, format!("https://{}", &trimmed[5..]), false)
        } else if lower.starts_with("tls://") {
            ("tls", 853u16, format!("https://{}", &trimmed[6..]), false)
        } else if lower.starts_with("quic://") {
            ("quic", 853u16, format!("https://{}", &trimmed[7..]), false)
        } else if lower.starts_with("tcp://") {
            ("tcp", 53u16, format!("http://{}", &trimmed[6..]), false)
        } else if lower.starts_with("udp://") {
            ("udp", 53u16, format!("http://{}", &trimmed[6..]), false)
        } else if trimmed.contains("://") {
            return None;
        } else if trimmed.parse::<IpAddr>().is_ok() {
            return Some(ParsedLegacyDnsAddress::Remote {
                server_type: "udp",
                server: trimmed.to_string(),
                server_port: None,
                path: None,
                force_direct: false,
            });
        } else {
            ("udp", 53u16, format!("http://{trimmed}"), false)
        };

    let parsed = Url::parse(&url_to_parse).ok()?;
    let host = parsed.host_str()?.trim_matches(['[', ']']);
    if host.is_empty() {
        return None;
    }

    let server_port = parsed.port().filter(|&p| p != default_port);
    let path = if matches!(server_type, "https" | "h3") {
        let p = parsed.path();
        if !p.is_empty() && p != "/" {
            Some(p.to_string())
        } else {
            None
        }
    } else {
        None
    };

    Some(ParsedLegacyDnsAddress::Remote {
        server_type,
        server: host.to_string(),
        server_port,
        path,
        force_direct,
    })
}

pub(super) fn is_dns_rule_matcher_key(key: &str) -> bool {
    !matches!(
        key,
        "server"
            | "action"
            | "strategy"
            | "disable_cache"
            | "rewrite_ttl"
            | "client_subnet"
            | "rcode"
            | "answer"
            | "ns"
            | "extra"
            | "method"
            | "no_drop"
            | "invert"
            | "type"
            | "mode"
    )
}

pub(super) fn dns_rule_has_matchers(rule_obj: &Map<String, Value>) -> bool {
    if rule_obj.get("type").and_then(Value::as_str) == Some("logical") {
        return rule_obj
            .get("rules")
            .and_then(Value::as_array)
            .is_some_and(|r| !r.is_empty());
    }
    rule_obj.keys().any(|k| is_dns_rule_matcher_key(k))
}

pub(super) fn has_default_domain_resolver(root_obj: &Map<String, Value>) -> bool {
    let Some(val) = root_obj
        .get("route")
        .and_then(|r| r.get("default_domain_resolver"))
    else {
        return false;
    };
    match val {
        Value::String(s) => !s.trim().is_empty(),
        Value::Object(obj) => obj
            .get("server")
            .and_then(Value::as_str)
            .is_some_and(|s| !s.trim().is_empty()),
        _ => false,
    }
}

pub(super) fn default_domain_resolver_tag(root_obj: &Map<String, Value>) -> Option<String> {
    let val = root_obj
        .get("route")
        .and_then(|r| r.get("default_domain_resolver"))?;
    match val {
        Value::String(s) => {
            let t = s.trim();
            (!t.is_empty()).then(|| t.to_string())
        }
        Value::Object(obj) => obj
            .get("server")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string),
        _ => None,
    }
}

pub(super) fn build_resolver_value(tag: &str, strategy: Option<&str>) -> Value {
    match strategy.map(str::trim).filter(|s| !s.is_empty()) {
        Some(strat) => json!({
            "server": tag,
            "strategy": strat,
        }),
        None => Value::String(tag.to_string()),
    }
}

pub(super) fn unique_dns_tag(servers: &[Value], preferred: &str) -> String {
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

/// Picks the best index in `dns.servers` to serve as `route.default_domain_resolver`.
/// Prefers direct (no detour) IP-based or local/dhcp servers to avoid bootstrap loops.
pub(super) fn pick_default_resolver_index(servers: &[Value]) -> Option<usize> {
    let is_usable = |srv: &Value| {
        let t = srv.get("type").and_then(Value::as_str).unwrap_or("");
        !matches!(t, "fakeip" | "hosts" | "tailscale")
    };
    let has_detour = |srv: &Value| {
        srv.get("detour")
            .and_then(Value::as_str)
            .is_some_and(|d| !d.trim().is_empty())
    };
    let is_self_contained = |srv: &Value| {
        let t = srv.get("type").and_then(Value::as_str).unwrap_or("");
        if matches!(t, "local" | "dhcp") {
            return true;
        }
        srv.get("server")
            .and_then(Value::as_str)
            .is_some_and(is_ip_host)
    };

    // 1. Non-detoured, self-contained (IP / local / dhcp)
    if let Some(idx) = servers
        .iter()
        .position(|s| is_usable(s) && !has_detour(s) && is_self_contained(s))
    {
        return Some(idx);
    }
    // 2. Non-detoured usable server
    if let Some(idx) = servers.iter().position(|s| is_usable(s) && !has_detour(s)) {
        return Some(idx);
    }
    // 3. Any usable server
    servers.iter().position(is_usable)
}

pub(super) fn push_warning(warnings: &mut Vec<String>, msg: impl Into<String>) {
    let msg = msg.into();
    if !warnings.iter().any(|w| w == &msg) {
        warnings.push(msg);
    }
}

