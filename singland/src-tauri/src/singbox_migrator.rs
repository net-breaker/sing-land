//! Automatic compatibility migrator for legacy sing-box (1.10–1.13) JSON configurations
//! targeting sing-box 1.14+.
//!
//! Many subscription providers and user-supplied sing-box JSON profiles still emit pre-1.14
//! syntax (legacy `dns.servers[*].address`, `dns.fakeip`, `dns.rules[*].outbound`,
//! `detour: "direct"` pointing to an empty direct outbound, legacy inbound `sniff` /
//! `domain_strategy` / `inet4_address`, legacy `type: "dns"` outbounds, or outbound
//! `domain_strategy`). This module upgrades those constructs in-place into valid sing-box 1.14
//! JSON while leaving already-modern configurations completely untouched.

use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};
use std::net::IpAddr;
use url::Url;

#[derive(Debug, Clone)]
pub struct MigrationResult {
    pub config_json: String,
    pub migrated: bool,
    pub warnings: Vec<String>,
}

const DEFAULT_FAKEIP_INET4_RANGE: &str = "198.18.0.0/15";

fn is_ip_host(host: &str) -> bool {
    host.trim_matches(['[', ']']).parse::<IpAddr>().is_ok()
}

fn value_as_string_list(val: &Value) -> Vec<String> {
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

fn map_legacy_rcode(raw: &str) -> &'static str {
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

fn is_empty_direct_outbound(ob: &Map<String, Value>) -> bool {
    if ob.get("type").and_then(Value::as_str) != Some("direct") {
        return false;
    }
    ob.keys().all(|k| matches!(k.as_str(), "type" | "tag"))
}

fn collect_empty_direct_tags(root_obj: &Map<String, Value>) -> HashSet<String> {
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
struct LegacyFakeipOpts {
    inet4_range: Option<String>,
    inet6_range: Option<String>,
}

enum ParsedLegacyDnsAddress {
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

fn parse_legacy_dns_address(raw: &str) -> Option<ParsedLegacyDnsAddress> {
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

fn is_dns_rule_matcher_key(key: &str) -> bool {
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

fn dns_rule_has_matchers(rule_obj: &Map<String, Value>) -> bool {
    if rule_obj.get("type").and_then(Value::as_str) == Some("logical") {
        return rule_obj
            .get("rules")
            .and_then(Value::as_array)
            .is_some_and(|r| !r.is_empty());
    }
    rule_obj.keys().any(|k| is_dns_rule_matcher_key(k))
}

fn has_default_domain_resolver(root_obj: &Map<String, Value>) -> bool {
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

fn default_domain_resolver_tag(root_obj: &Map<String, Value>) -> Option<String> {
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

fn build_resolver_value(tag: &str, strategy: Option<&str>) -> Value {
    match strategy.map(str::trim).filter(|s| !s.is_empty()) {
        Some(strat) => json!({
            "server": tag,
            "strategy": strat,
        }),
        None => Value::String(tag.to_string()),
    }
}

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

/// Picks the best index in `dns.servers` to serve as `route.default_domain_resolver`.
/// Prefers direct (no detour) IP-based or local/dhcp servers to avoid bootstrap loops.
fn pick_default_resolver_index(servers: &[Value]) -> Option<usize> {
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

fn push_warning(warnings: &mut Vec<String>, msg: impl Into<String>) {
    let msg = msg.into();
    if !warnings.iter().any(|w| w == &msg) {
        warnings.push(msg);
    }
}

fn merge_tun_address_field(
    obj: &mut Map<String, Value>,
    target_key: &str,
    v4_key: &str,
    v6_key: &str,
) -> bool {
    let v4 = obj.remove(v4_key);
    let v6 = obj.remove(v6_key);
    if v4.is_none() && v6.is_none() {
        return false;
    }

    let mut merged: Vec<String> = obj
        .get(target_key)
        .map(value_as_string_list)
        .unwrap_or_default();

    for val in [v4, v6].into_iter().flatten() {
        for item in value_as_string_list(&val) {
            if !merged.iter().any(|existing| existing == &item) {
                merged.push(item);
            }
        }
    }

    if !merged.is_empty() {
        obj.insert(
            target_key.to_string(),
            Value::Array(merged.into_iter().map(Value::String).collect()),
        );
    }
    true
}

fn migrate_inbounds(
    root_obj: &mut Map<String, Value>,
    warnings: &mut Vec<String>,
) -> (bool, Option<String>) {
    let mut changed = false;
    let mut sniff_inbounds: Vec<Option<String>> = Vec::new();
    let mut sniff_timeout: Option<String> = None;
    let mut total_inbounds = 0usize;
    let mut inbound_domain_strategy: Option<String> = None;

    if let Some(inbounds) = root_obj.get_mut("inbounds").and_then(Value::as_array_mut) {
        total_inbounds = inbounds.len();
        for inbound in inbounds.iter_mut() {
            let Some(obj) = inbound.as_object_mut() else {
                continue;
            };
            let is_tun = obj.get("type").and_then(Value::as_str) == Some("tun");
            if is_tun {
                let tun_changed =
                    merge_tun_address_field(obj, "address", "inet4_address", "inet6_address")
                        | merge_tun_address_field(
                            obj,
                            "route_address",
                            "inet4_route_address",
                            "inet6_route_address",
                        )
                        | merge_tun_address_field(
                            obj,
                            "route_exclude_address",
                            "inet4_route_exclude_address",
                            "inet6_route_exclude_address",
                        );
                if tun_changed {
                    changed = true;
                    push_warning(
                        warnings,
                        "Migrated legacy TUN address fields (inet4_address/inet6_address) to 'address'",
                    );
                }
            }

            let tag = obj
                .get("tag")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string);

            let sniff = obj.remove("sniff");
            let sniff_override = obj.remove("sniff_override_destination");
            let timeout = obj.remove("sniff_timeout");
            let domain_strategy = obj.remove("domain_strategy");
            let udp_disable = obj.remove("udp_disable_domain_unmapping");

            if sniff.is_some()
                || sniff_override.is_some()
                || timeout.is_some()
                || domain_strategy.is_some()
                || udp_disable.is_some()
            {
                changed = true;
                push_warning(
                    warnings,
                    "Migrated legacy inbound fields (sniff / domain_strategy) to sing-box 1.14 rule actions",
                );
            }

            if sniff.and_then(|v| v.as_bool()) == Some(true) {
                sniff_inbounds.push(tag);
                if sniff_timeout.is_none() {
                    if let Some(ts) = timeout
                        .and_then(|v| v.as_str().map(str::trim).map(str::to_string))
                        .filter(|s| !s.is_empty())
                    {
                        sniff_timeout = Some(ts);
                    }
                }
            }

            if inbound_domain_strategy.is_none() {
                if let Some(ds) = domain_strategy
                    .and_then(|v| v.as_str().map(str::trim).map(str::to_string))
                    .filter(|s| !s.is_empty())
                {
                    inbound_domain_strategy = Some(ds);
                }
            }
        }
    }

    if !sniff_inbounds.is_empty() {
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
        let rules = rules_val.as_array_mut().expect("rules is array");

        let already_has_global_sniff = rules.iter().any(|r| {
            r.as_object().is_some_and(|obj| {
                obj.get("action").and_then(Value::as_str) == Some("sniff")
                    && !obj.contains_key("inbound")
            })
        });

        if !already_has_global_sniff {
            let apply_globally =
                sniff_inbounds.len() == total_inbounds || sniff_inbounds.iter().any(Option::is_none);
            let mut rule = Map::new();
            if !apply_globally {
                let tags: Vec<Value> = sniff_inbounds
                    .into_iter()
                    .flatten()
                    .map(Value::String)
                    .collect();
                if !tags.is_empty() {
                    rule.insert("inbound".to_string(), Value::Array(tags));
                }
            }
            rule.insert("action".to_string(), Value::String("sniff".to_string()));
            if let Some(ts) = sniff_timeout {
                rule.insert("timeout".to_string(), Value::String(ts));
            }
            rules.insert(0, Value::Object(rule));
        }
    }

    (changed, inbound_domain_strategy)
}

fn migrate_legacy_dns_outbounds(
    root_obj: &mut Map<String, Value>,
    warnings: &mut Vec<String>,
) -> bool {
    let mut dns_outbound_tags: HashSet<String> = HashSet::new();

    if let Some(outbounds) = root_obj.get_mut("outbounds").and_then(Value::as_array_mut) {
        outbounds.retain(|ob| {
            let Some(obj) = ob.as_object() else {
                return true;
            };
            if obj.get("type").and_then(Value::as_str) == Some("dns") {
                if let Some(tag) = obj
                    .get("tag")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    dns_outbound_tags.insert(tag.to_string());
                }
                return false;
            }
            true
        });

        if !dns_outbound_tags.is_empty() {
            for ob in outbounds.iter_mut() {
                if let Some(members) = ob
                    .as_object_mut()
                    .and_then(|o| o.get_mut("outbounds"))
                    .and_then(Value::as_array_mut)
                {
                    members.retain(|m| {
                        m.as_str()
                            .is_none_or(|t| !dns_outbound_tags.contains(t))
                    });
                }
            }
        }
    }

    if dns_outbound_tags.is_empty() {
        return false;
    }

    if let Some(rules) = root_obj
        .get_mut("route")
        .and_then(Value::as_object_mut)
        .and_then(|r| r.get_mut("rules"))
        .and_then(Value::as_array_mut)
    {
        for rule in rules.iter_mut() {
            let Some(obj) = rule.as_object_mut() else {
                continue;
            };
            let targets_dns = obj
                .get("outbound")
                .and_then(Value::as_str)
                .is_some_and(|t| dns_outbound_tags.contains(t));
            if targets_dns {
                obj.remove("outbound");
                obj.insert(
                    "action".to_string(),
                    Value::String("hijack-dns".to_string()),
                );
            }
        }
    }

    push_warning(
        warnings,
        "Migrated legacy 'dns' outbound to 'hijack-dns' route rule actions",
    );
    true
}

fn extract_outbound_domain_strategies(
    root_obj: &mut Map<String, Value>,
    warnings: &mut Vec<String>,
) -> (bool, HashMap<String, String>) {
    let mut changed = false;
    let mut strategies = HashMap::new();

    for section in ["outbounds", "endpoints"] {
        if let Some(items) = root_obj.get_mut(section).and_then(Value::as_array_mut) {
            for item in items.iter_mut() {
                let Some(obj) = item.as_object_mut() else {
                    continue;
                };
                let ds = obj.remove("domain_strategy");
                let fb = obj.remove("fallback_delay");
                if ds.is_some() || fb.is_some() {
                    changed = true;
                    push_warning(
                        warnings,
                        "Migrated deprecated outbound 'domain_strategy' to 'domain_resolver'",
                    );
                    if let (Some(tag), Some(strat)) = (
                        obj.get("tag")
                            .and_then(Value::as_str)
                            .map(str::trim)
                            .filter(|s| !s.is_empty()),
                        ds.as_ref()
                            .and_then(Value::as_str)
                            .map(str::trim)
                            .filter(|s| !s.is_empty()),
                    ) {
                        strategies.insert(tag.to_string(), strat.to_string());
                    }
                }
            }
        }
    }

    (changed, strategies)
}

fn apply_outbound_resolvers(
    root_obj: &mut Map<String, Value>,
    per_outbound_resolvers: &HashMap<String, (String, Option<String>)>,
    outbound_domain_strategies: &HashMap<String, String>,
) {
    let default_tag = default_domain_resolver_tag(root_obj);

    for section in ["outbounds", "endpoints"] {
        let Some(items) = root_obj.get_mut(section).and_then(Value::as_array_mut) else {
            continue;
        };
        for item in items.iter_mut() {
            let Some(obj) = item.as_object_mut() else {
                continue;
            };
            let Some(tag) = obj
                .get("tag")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
            else {
                continue;
            };
            let item_type = obj.get("type").and_then(Value::as_str).unwrap_or("");
            if matches!(item_type, "selector" | "urltest" | "block") {
                continue;
            }

            if let Some((srv_tag, rule_strat)) = per_outbound_resolvers.get(&tag) {
                if !obj.contains_key("domain_resolver") {
                    let strat = rule_strat
                        .as_deref()
                        .or_else(|| outbound_domain_strategies.get(&tag).map(String::as_str));
                    obj.insert(
                        "domain_resolver".to_string(),
                        build_resolver_value(srv_tag, strat),
                    );
                    continue;
                }
            }

            if let Some(strat) = outbound_domain_strategies.get(&tag) {
                match obj.get_mut("domain_resolver") {
                    Some(Value::String(existing_tag)) => {
                        let existing_tag = existing_tag.clone();
                        obj.insert(
                            "domain_resolver".to_string(),
                            build_resolver_value(&existing_tag, Some(strat)),
                        );
                    }
                    Some(Value::Object(dr_obj)) => {
                        if !dr_obj.contains_key("strategy") {
                            dr_obj.insert("strategy".to_string(), Value::String(strat.clone()));
                        }
                    }
                    _ => {
                        if let Some(ref def_tag) = default_tag {
                            obj.insert(
                                "domain_resolver".to_string(),
                                build_resolver_value(def_tag, Some(strat)),
                            );
                        }
                    }
                }
            }
        }
    }
}

fn migrate_dns_section(
    root_obj: &mut Map<String, Value>,
    empty_direct_tags: &HashSet<String>,
    inbound_domain_strategy: Option<&str>,
    warnings: &mut Vec<String>,
) -> (
    bool,
    Option<(String, Option<String>)>,
    HashMap<String, (String, Option<String>)>,
) {
    let mut changed = false;
    let mut default_resolver_from_rule: Option<(String, Option<String>)> = None;
    let mut per_outbound_resolvers: HashMap<String, (String, Option<String>)> = HashMap::new();

    if !root_obj.get("dns").is_some_and(Value::is_object) {
        return (false, None, per_outbound_resolvers);
    }

    // Snapshot non-empty direct check using immutable borrow before mutating `dns`.
    let non_empty_direct_tags: HashSet<String> = root_obj
        .get("outbounds")
        .and_then(Value::as_array)
        .map(|obs| {
            obs.iter()
                .filter_map(Value::as_object)
                .filter(|o| !is_empty_direct_outbound(o))
                .filter_map(|o| o.get("tag").and_then(Value::as_str).map(str::to_string))
                .collect()
        })
        .unwrap_or_default();

    let should_strip_detour = |detour: &str| {
        if empty_direct_tags.contains(detour) {
            return true;
        }
        detour.eq_ignore_ascii_case("direct") && !non_empty_direct_tags.contains(detour)
    };

    let dns_obj = root_obj
        .get_mut("dns")
        .and_then(Value::as_object_mut)
        .expect("verified dns object");

    // 1. Extract and remove legacy top-level `dns.fakeip` block (removed in sing-box 1.14.0).
    let mut fakeip_opts = LegacyFakeipOpts::default();
    if let Some(fakeip_val) = dns_obj.remove("fakeip") {
        changed = true;
        push_warning(
            warnings,
            "Migrated legacy 'dns.fakeip' block into 'type: fakeip' DNS server",
        );
        if let Some(fobj) = fakeip_val.as_object() {
            fakeip_opts.inet4_range = fobj
                .get("inet4_range")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string);
            fakeip_opts.inet6_range = fobj
                .get("inet6_range")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string);
        }
    }

    if let Some(ds) = inbound_domain_strategy {
        if !dns_obj.contains_key("strategy") {
            dns_obj.insert("strategy".to_string(), Value::String(ds.to_string()));
        }
    }

    let mut rcode_servers: HashMap<String, &'static str> = HashMap::new();
    let mut server_strategies: HashMap<String, String> = HashMap::new();
    let mut server_client_subnets: HashMap<String, String> = HashMap::new();
    let mut fallback_client_subnet: Option<String> = None;

    // 2. Migrate `dns.servers`
    if let Some(old_servers) = dns_obj.remove("servers").and_then(|v| match v {
        Value::Array(arr) => Some(arr),
        _ => None,
    }) {
        let mut new_servers: Vec<Value> = Vec::with_capacity(old_servers.len());

        for srv in old_servers {
            let Some(mut obj) = srv.as_object().cloned() else {
                new_servers.push(srv);
                continue;
            };

            let tag = obj
                .get("tag")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string);

            // Handle broken/pseudo `type: "rcode"` servers as well.
            if obj.get("type").and_then(Value::as_str) == Some("rcode") {
                changed = true;
                push_warning(
                    warnings,
                    "Migrated legacy 'rcode' DNS server to sing-box 1.14 predefined DNS rule actions",
                );
                let code = obj
                    .get("rcode")
                    .and_then(Value::as_str)
                    .map(map_legacy_rcode)
                    .unwrap_or("NOERROR");
                if let Some(t) = tag {
                    rcode_servers.insert(t, code);
                }
                continue;
            }

            let has_type = obj
                .get("type")
                .and_then(Value::as_str)
                .is_some_and(|s| !s.trim().is_empty());

            if !has_type {
                if let Some(address_str) = obj
                    .get("address")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                {
                    if let Some(parsed) = parse_legacy_dns_address(&address_str) {
                        changed = true;
                        push_warning(
                            warnings,
                            "Migrated legacy DNS server formats to sing-box 1.14 format",
                        );

                        obj.remove("address");
                        let address_resolver = obj
                            .remove("address_resolver")
                            .and_then(|v| v.as_str().map(str::trim).map(str::to_string))
                            .filter(|s| !s.is_empty());
                        let address_strategy = obj
                            .remove("address_strategy")
                            .and_then(|v| v.as_str().map(str::trim).map(str::to_string))
                            .filter(|s| !s.is_empty());
                        obj.remove("address_fallback_delay");

                        if let Some(strat) = obj
                            .remove("strategy")
                            .and_then(|v| v.as_str().map(str::trim).map(str::to_string))
                            .filter(|s| !s.is_empty())
                        {
                            if let Some(ref t) = tag {
                                server_strategies.insert(t.clone(), strat);
                            }
                        }

                        if let Some(subnet) = obj
                            .remove("client_subnet")
                            .and_then(|v| v.as_str().map(str::trim).map(str::to_string))
                            .filter(|s| !s.is_empty())
                        {
                            if fallback_client_subnet.is_none() {
                                fallback_client_subnet = Some(subnet.clone());
                            }
                            if let Some(ref t) = tag {
                                server_client_subnets.insert(t.clone(), subnet);
                            }
                        }

                        match parsed {
                            ParsedLegacyDnsAddress::Rcode(code) => {
                                if let Some(t) = tag {
                                    rcode_servers.insert(t, code);
                                }
                                continue;
                            }
                            ParsedLegacyDnsAddress::Local => {
                                obj.remove("detour");
                                obj.insert("type".to_string(), json!("local"));
                                new_servers.push(Value::Object(obj));
                                continue;
                            }
                            ParsedLegacyDnsAddress::Fakeip => {
                                obj.remove("detour");
                                obj.insert("type".to_string(), json!("fakeip"));
                                if !obj.contains_key("inet4_range") {
                                    if let Some(ref r4) = fakeip_opts.inet4_range {
                                        obj.insert("inet4_range".to_string(), json!(r4));
                                    } else if fakeip_opts.inet6_range.is_none()
                                        && !obj.contains_key("inet6_range")
                                    {
                                        obj.insert(
                                            "inet4_range".to_string(),
                                            json!(DEFAULT_FAKEIP_INET4_RANGE),
                                        );
                                    }
                                }
                                if !obj.contains_key("inet6_range") {
                                    if let Some(ref r6) = fakeip_opts.inet6_range {
                                        obj.insert("inet6_range".to_string(), json!(r6));
                                    }
                                }
                                new_servers.push(Value::Object(obj));
                                continue;
                            }
                            ParsedLegacyDnsAddress::Dhcp { interface } => {
                                obj.remove("detour");
                                obj.insert("type".to_string(), json!("dhcp"));
                                if let Some(iface) = interface {
                                    obj.insert("interface".to_string(), json!(iface));
                                }
                                new_servers.push(Value::Object(obj));
                                continue;
                            }
                            ParsedLegacyDnsAddress::Remote {
                                server_type,
                                server,
                                server_port,
                                path,
                                force_direct,
                            } => {
                                obj.insert("type".to_string(), json!(server_type));
                                obj.insert("server".to_string(), json!(server));
                                if let Some(port) = server_port {
                                    obj.insert("server_port".to_string(), json!(port));
                                }
                                if let Some(p) = path {
                                    obj.insert("path".to_string(), json!(p));
                                }
                                if force_direct {
                                    obj.remove("detour");
                                } else if let Some(detour) = obj
                                    .get("detour")
                                    .and_then(Value::as_str)
                                    .map(str::trim)
                                    .map(str::to_string)
                                {
                                    if detour.is_empty() || should_strip_detour(&detour) {
                                        obj.remove("detour");
                                    }
                                }
                                if let Some(resolver) = address_resolver {
                                    obj.insert(
                                        "domain_resolver".to_string(),
                                        build_resolver_value(
                                            &resolver,
                                            address_strategy.as_deref(),
                                        ),
                                    );
                                }
                                new_servers.push(Value::Object(obj));
                                continue;
                            }
                        }
                    }
                }
            } else {
                // Already uses `type`: still sanitize legacy/fatal fields if present.
                let srv_type = obj
                    .get("type")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();

                if srv_type == "fakeip" {
                    if !obj.contains_key("inet4_range") {
                        if let Some(ref r4) = fakeip_opts.inet4_range {
                            obj.insert("inet4_range".to_string(), json!(r4));
                            changed = true;
                        }
                    }
                    if !obj.contains_key("inet6_range") {
                        if let Some(ref r6) = fakeip_opts.inet6_range {
                            obj.insert("inet6_range".to_string(), json!(r6));
                            changed = true;
                        }
                    }
                }

                if let Some(detour) = obj
                    .get("detour")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .map(str::to_string)
                {
                    if matches!(srv_type.as_str(), "local" | "fakeip" | "hosts" | "dhcp")
                        || should_strip_detour(&detour)
                    {
                        obj.remove("detour");
                        changed = true;
                        push_warning(
                            warnings,
                            "Removed redundant 'detour: direct' from DNS servers for sing-box 1.14 compatibility",
                        );
                    }
                }

                if let Some(strat) = obj
                    .remove("strategy")
                    .and_then(|v| v.as_str().map(str::trim).map(str::to_string))
                    .filter(|s| !s.is_empty())
                {
                    changed = true;
                    if let Some(ref t) = tag {
                        server_strategies.insert(t.clone(), strat);
                    }
                }

                if let Some(subnet) = obj
                    .remove("client_subnet")
                    .and_then(|v| v.as_str().map(str::trim).map(str::to_string))
                    .filter(|s| !s.is_empty())
                {
                    changed = true;
                    if fallback_client_subnet.is_none() {
                        fallback_client_subnet = Some(subnet.clone());
                    }
                    if let Some(ref t) = tag {
                        server_client_subnets.insert(t.clone(), subnet);
                    }
                }

                if let Some(ar) = obj
                    .remove("address_resolver")
                    .and_then(|v| v.as_str().map(str::trim).map(str::to_string))
                    .filter(|s| !s.is_empty())
                {
                    let astrat = obj
                        .remove("address_strategy")
                        .and_then(|v| v.as_str().map(str::trim).map(str::to_string))
                        .filter(|s| !s.is_empty());
                    obj.remove("address_fallback_delay");
                    if !obj.contains_key("domain_resolver") {
                        obj.insert(
                            "domain_resolver".to_string(),
                            build_resolver_value(&ar, astrat.as_deref()),
                        );
                    }
                    changed = true;
                }
            }

            new_servers.push(Value::Object(obj));
        }

        if new_servers.is_empty() && !rcode_servers.is_empty() {
            new_servers.push(json!({
                "type": "local",
                "tag": "local",
            }));
        }

        // Collect remaining valid server tags
        let remaining_tags: HashSet<String> = new_servers
            .iter()
            .filter_map(|s| s.get("tag").and_then(Value::as_str))
            .map(str::to_string)
            .collect();

        // Update `dns.final` if it pointed to a removed `rcode` server, or if servers[0] is fakeip.
        let current_final = dns_obj
            .get("final")
            .and_then(Value::as_str)
            .map(str::to_string);
        if let Some(ref fin) = current_final {
            if rcode_servers.contains_key(fin) || !remaining_tags.contains(fin) {
                if let Some(idx) = pick_default_resolver_index(&new_servers) {
                    if let Some(tag) = new_servers[idx].get("tag").and_then(Value::as_str) {
                        dns_obj.insert("final".to_string(), Value::String(tag.to_string()));
                    } else {
                        dns_obj.remove("final");
                    }
                } else {
                    dns_obj.remove("final");
                }
                changed = true;
            }
        } else if new_servers
            .first()
            .and_then(|s| s.get("type"))
            .and_then(Value::as_str)
            == Some("fakeip")
        {
            if let Some(idx) = pick_default_resolver_index(&new_servers) {
                let tag = new_servers[idx]
                    .get("tag")
                    .and_then(Value::as_str)
                    .map(str::to_string)
                    .unwrap_or_else(|| {
                        let t = unique_dns_tag(&new_servers, "dns-default");
                        if let Some(obj) = new_servers[idx].as_object_mut() {
                            obj.insert("tag".to_string(), Value::String(t.clone()));
                        }
                        t
                    });
                dns_obj.insert("final".to_string(), Value::String(tag));
                changed = true;
            }
        }

        dns_obj.insert("servers".to_string(), Value::Array(new_servers));
    }

    let dns_top_strategy = dns_obj
        .get("strategy")
        .and_then(Value::as_str)
        .map(str::to_string);

    if let Some(subnet) = fallback_client_subnet {
        if !dns_obj.contains_key("client_subnet") && server_client_subnets.len() == 1 {
            dns_obj.insert("client_subnet".to_string(), Value::String(subnet));
        }
    }

    // 3. Migrate `dns.rules` (legacy `outbound` items + `rcode` server references + server strategy/client_subnet)
    if let Some(old_rules) = dns_obj.remove("rules").and_then(|v| match v {
        Value::Array(arr) => Some(arr),
        _ => None,
    }) {
        let mut new_rules: Vec<Value> = Vec::with_capacity(old_rules.len());

        for rule in old_rules {
            let Some(mut obj) = rule.as_object().cloned() else {
                new_rules.push(rule);
                continue;
            };

            // 3a. Handle legacy `outbound` DNS rule item (deprecated 1.12, removed 1.14)
            if let Some(outbound_val) = obj.remove("outbound") {
                changed = true;
                push_warning(
                    warnings,
                    "Migrated legacy 'outbound' DNS rules to 'route.default_domain_resolver'",
                );

                let outbounds = value_as_string_list(&outbound_val);
                let target_server = obj
                    .get("server")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string);
                let target_strategy = obj
                    .get("strategy")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string);

                if let Some(srv) = target_server {
                    if !rcode_servers.contains_key(&srv) {
                        for ob in outbounds {
                            if ob.eq_ignore_ascii_case("any") {
                                if default_resolver_from_rule.is_none() {
                                    default_resolver_from_rule =
                                        Some((srv.clone(), target_strategy.clone()));
                                }
                            } else {
                                per_outbound_resolvers
                                    .entry(ob)
                                    .or_insert_with(|| (srv.clone(), target_strategy.clone()));
                            }
                        }
                    }
                }

                if !dns_rule_has_matchers(&obj) {
                    // Pure `outbound` rule -> fully replaced by `default_domain_resolver` / `domain_resolver`.
                    continue;
                }
            }

            // 3b. Rewrite rules pointing to removed `rcode://` servers -> `action: "predefined"`
            if let Some(srv_tag) = obj
                .get("server")
                .and_then(Value::as_str)
                .map(str::to_string)
            {
                if let Some(&rcode) = rcode_servers.get(&srv_tag) {
                    changed = true;
                    obj.remove("server");
                    obj.remove("strategy");
                    obj.remove("disable_cache");
                    obj.remove("rewrite_ttl");
                    obj.remove("client_subnet");
                    obj.insert("action".to_string(), json!("predefined"));
                    obj.insert("rcode".to_string(), json!(rcode));
                } else {
                    if let Some(strat) = server_strategies.get(&srv_tag) {
                        if !obj.contains_key("strategy")
                            && dns_top_strategy.as_deref() != Some(strat.as_str())
                        {
                            obj.insert("strategy".to_string(), Value::String(strat.clone()));
                        }
                    }
                    if let Some(subnet) = server_client_subnets.get(&srv_tag) {
                        if !obj.contains_key("client_subnet") {
                            obj.insert(
                                "client_subnet".to_string(),
                                Value::String(subnet.clone()),
                            );
                        }
                    }
                }
            }

            new_rules.push(Value::Object(obj));
        }

        if !new_rules.is_empty() {
            dns_obj.insert("rules".to_string(), Value::Array(new_rules));
        }
    }

    (changed, default_resolver_from_rule, per_outbound_resolvers)
}

fn ensure_default_domain_resolver_and_bootstrap(
    root_obj: &mut Map<String, Value>,
    default_resolver_from_rule: Option<(String, Option<String>)>,
    warnings: &mut Vec<String>,
) -> bool {
    let mut changed = false;

    let has_dns_servers = root_obj
        .get("dns")
        .and_then(|d| d.get("servers"))
        .and_then(Value::as_array)
        .is_some_and(|s| !s.is_empty());

    if !has_dns_servers {
        return false;
    }

    if !has_default_domain_resolver(root_obj) {
        let servers = root_obj
            .get_mut("dns")
            .and_then(Value::as_object_mut)
            .and_then(|d| d.get_mut("servers"))
            .and_then(Value::as_array_mut)
            .expect("verified dns.servers");

        let chosen: Option<(String, Option<String>)> = default_resolver_from_rule
            .filter(|(tag, _)| {
                servers.iter().any(|s| {
                    s.get("tag").and_then(Value::as_str) == Some(tag.as_str())
                        && s.get("type").and_then(Value::as_str) != Some("fakeip")
                })
            })
            .or_else(|| {
                let idx = pick_default_resolver_index(servers)?;
                let tag = servers[idx]
                    .get("tag")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .unwrap_or_else(|| {
                        let new_tag = unique_dns_tag(servers, "singland-default-resolver");
                        if let Some(obj) = servers[idx].as_object_mut() {
                            obj.insert("tag".to_string(), Value::String(new_tag.clone()));
                        }
                        new_tag
                    });
                Some((tag, None))
            });

        if let Some((tag, strat)) = chosen {
            let route_val = root_obj
                .entry("route".to_string())
                .or_insert_with(|| Value::Object(Map::new()));
            if !route_val.is_object() {
                *route_val = Value::Object(Map::new());
            }
            let route_obj = route_val.as_object_mut().expect("route is object");
            route_obj.insert(
                "default_domain_resolver".to_string(),
                build_resolver_value(&tag, strat.as_deref()),
            );
            changed = true;
            push_warning(
                warnings,
                format!("Set 'route.default_domain_resolver' to '{tag}' for sing-box 1.14 compatibility"),
            );
        }
    }

    // Prevent circular bootstrap when `route.default_domain_resolver` points to a domain-based
    // DNS server that has neither `domain_resolver` nor `detour`.
    if let Some(def_tag) = default_domain_resolver_tag(root_obj) {
        if let Some(servers) = root_obj
            .get_mut("dns")
            .and_then(Value::as_object_mut)
            .and_then(|d| d.get_mut("servers"))
            .and_then(Value::as_array_mut)
        {
            let def_idx = servers
                .iter()
                .position(|s| s.get("tag").and_then(Value::as_str) == Some(def_tag.as_str()));

            if let Some(idx) = def_idx {
                let needs_bootstrap = servers[idx].as_object().is_some_and(|obj| {
                    let has_domain_server = obj
                        .get("server")
                        .and_then(Value::as_str)
                        .is_some_and(|h| !h.trim().is_empty() && !is_ip_host(h));
                    let has_resolver = obj.contains_key("domain_resolver");
                    let has_detour = obj
                        .get("detour")
                        .and_then(Value::as_str)
                        .is_some_and(|d| !d.trim().is_empty());
                    has_domain_server && !has_resolver && !has_detour
                });

                if needs_bootstrap {
                    // Find another self-contained server (IP or local/dhcp) or inject a local server.
                    let existing_boot_tag = servers.iter().enumerate().find_map(|(i, s)| {
                        if i == idx {
                            return None;
                        }
                        let t = s.get("type").and_then(Value::as_str).unwrap_or("");
                        let self_contained = matches!(t, "local" | "dhcp")
                            || s.get("server")
                                .and_then(Value::as_str)
                                .is_some_and(is_ip_host);
                        if !self_contained {
                            return None;
                        }
                        s.get("tag")
                            .and_then(Value::as_str)
                            .map(str::trim)
                            .filter(|tag| !tag.is_empty())
                            .map(str::to_string)
                    });

                    let boot_tag = match existing_boot_tag {
                        Some(t) => t,
                        None => {
                            let t = unique_dns_tag(servers, "singland-bootstrap-dns");
                            servers.push(json!({
                                "type": "local",
                                "tag": t,
                            }));
                            t
                        }
                    };

                    if let Some(obj) = servers[idx].as_object_mut() {
                        obj.insert(
                            "domain_resolver".to_string(),
                            Value::String(boot_tag),
                        );
                    }
                    changed = true;
                }
            }
        }
    }

    changed
}

/// Migrates a sing-box JSON configuration from legacy 1.10–1.13 formats to sing-box 1.14+.
///
/// If the configuration is already compatible and requires no changes, the original JSON string
/// is returned verbatim with `migrated = false`.
pub fn migrate_legacy_singbox_config(config_json: &str) -> Result<MigrationResult, String> {
    let mut root: Value = serde_json::from_str(config_json)
        .map_err(|e| format!("Invalid sing-box JSON config: {e}"))?;
    let Some(root_obj) = root.as_object_mut() else {
        return Err("sing-box configuration root must be a JSON object".to_string());
    };

    let mut warnings: Vec<String> = Vec::new();
    let mut migrated = false;

    // 1. Migrate legacy `type: "dns"` outbounds before other checks
    if migrate_legacy_dns_outbounds(root_obj, &mut warnings) {
        migrated = true;
    }

    // 2. Collect empty `direct` outbounds (used to avoid fatal `detour` on DNS servers)
    let empty_direct_tags = collect_empty_direct_tags(root_obj);

    // 3. Migrate legacy inbound fields (sniff, domain_strategy, TUN inet4_address/inet6_address)
    let (inbounds_changed, inbound_domain_strategy) = migrate_inbounds(root_obj, &mut warnings);
    if inbounds_changed {
        migrated = true;
    }

    // 4. Extract deprecated outbound/endpoint `domain_strategy`
    let (ob_strat_changed, outbound_domain_strategies) =
        extract_outbound_domain_strategies(root_obj, &mut warnings);
    if ob_strat_changed {
        migrated = true;
    }

    // 5. Migrate `dns` (`dns.servers`, `dns.fakeip`, `dns.rules`)
    let (dns_changed, default_resolver_from_rule, per_outbound_resolvers) = migrate_dns_section(
        root_obj,
        &empty_direct_tags,
        inbound_domain_strategy.as_deref(),
        &mut warnings,
    );
    if dns_changed {
        migrated = true;
    }

    // 6. Ensure `route.default_domain_resolver` is set when `dns.servers` exists, and avoid
    //    circular bootstrap when the default resolver itself uses a domain hostname.
    if ensure_default_domain_resolver_and_bootstrap(
        root_obj,
        default_resolver_from_rule,
        &mut warnings,
    ) {
        migrated = true;
    }

    // 7. Apply per-outbound `domain_resolver` / migrated `domain_strategy`
    if !per_outbound_resolvers.is_empty() || !outbound_domain_strategies.is_empty() {
        apply_outbound_resolvers(
            root_obj,
            &per_outbound_resolvers,
            &outbound_domain_strategies,
        );
    }

    if !migrated {
        return Ok(MigrationResult {
            config_json: config_json.to_string(),
            migrated: false,
            warnings,
        });
    }

    let serialized = serde_json::to_string_pretty(&root)
        .map_err(|e| format!("Failed to serialize migrated sing-box JSON: {e}"))?;

    Ok(MigrationResult {
        config_json: serialized,
        migrated: true,
        warnings,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::proxy_settings::{apply_proxy_settings_to_config, ProxySettings};
    use singland_service_protocol::security::prepare_runtime_config_json;
    use std::path::Path;

    #[test]
    fn migrates_legacy_subscription_dns_inbounds_and_outbound_dns_rule() {
        let legacy = r#"{
            "dns": {
                "servers": [
                    {
                        "tag": "remote",
                        "address": "https://1.1.1.1/dns-query",
                        "detour": "Proxy"
                    },
                    {
                        "tag": "local",
                        "address": "https://223.5.5.5/dns-query",
                        "detour": "direct"
                    },
                    {
                        "tag": "block",
                        "address": "rcode://success"
                    }
                ],
                "rules": [
                    {
                        "outbound": ["any"],
                        "server": "local"
                    },
                    {
                        "clash_mode": "global",
                        "server": "remote"
                    },
                    {
                        "clash_mode": "direct",
                        "server": "local"
                    },
                    {
                        "domain": ["ads.example.com"],
                        "server": "block"
                    }
                ],
                "strategy": "prefer_ipv4"
            },
            "inbounds": [
                {
                    "type": "tun",
                    "address": ["172.19.0.1/30"],
                    "auto_route": true,
                    "strict_route": true,
                    "stack": "system",
                    "sniff": true,
                    "sniff_override_destination": true,
                    "domain_strategy": "prefer_ipv4"
                },
                {
                    "type": "mixed",
                    "tag": "mixed-in",
                    "listen": "127.0.0.1",
                    "listen_port": 7890,
                    "sniff": true,
                    "sniff_override_destination": true,
                    "domain_strategy": "prefer_ipv4"
                }
            ],
            "outbounds": [
                {
                    "type": "selector",
                    "tag": "Proxy",
                    "outbounds": ["direct"]
                },
                {
                    "type": "direct",
                    "tag": "direct"
                }
            ],
            "route": {
                "auto_detect_interface": true,
                "rules": [
                    {
                        "protocol": "dns",
                        "action": "hijack-dns"
                    },
                    {
                        "clash_mode": "direct",
                        "outbound": "direct"
                    }
                ]
            }
        }"#;

        let res = migrate_legacy_singbox_config(legacy).expect("migration should succeed");
        assert!(res.migrated);
        assert!(!res.warnings.is_empty());

        let parsed: Value = serde_json::from_str(&res.config_json).unwrap();

        // DNS servers migrated to 1.14 format; rcode server removed; empty direct detour stripped
        let servers = parsed["dns"]["servers"].as_array().unwrap();
        assert_eq!(servers.len(), 2);
        assert_eq!(servers[0]["type"], "https");
        assert_eq!(servers[0]["server"], "1.1.1.1");
        assert_eq!(servers[0]["path"], "/dns-query");
        assert_eq!(servers[0]["detour"], "Proxy");
        assert!(servers[0].get("address").is_none());

        assert_eq!(servers[1]["type"], "https");
        assert_eq!(servers[1]["server"], "223.5.5.5");
        assert_eq!(servers[1]["path"], "/dns-query");
        assert!(servers[1].get("detour").is_none());

        // Legacy `outbound: ["any"]` rule removed and promoted to `route.default_domain_resolver`
        assert_eq!(parsed["route"]["default_domain_resolver"], "local");
        let dns_rules = parsed["dns"]["rules"].as_array().unwrap();
        assert_eq!(dns_rules.len(), 3);
        assert!(dns_rules.iter().all(|r| r.get("outbound").is_none()));
        assert_eq!(dns_rules[2]["action"], "predefined");
        assert_eq!(dns_rules[2]["rcode"], "NOERROR");
        assert!(dns_rules[2].get("server").is_none());

        // Legacy inbound fields removed and sniff rule prepended
        let inbounds = parsed["inbounds"].as_array().unwrap();
        for ib in inbounds {
            assert!(ib.get("sniff").is_none());
            assert!(ib.get("sniff_override_destination").is_none());
            assert!(ib.get("domain_strategy").is_none());
        }
        assert_eq!(parsed["route"]["rules"][0]["action"], "sniff");

        // Idempotent on second pass
        let second =
            migrate_legacy_singbox_config(&res.config_json).expect("second pass should succeed");
        assert!(!second.migrated);
        assert_eq!(second.config_json, res.config_json);

        // Verify full runtime pipeline compatibility
        let after_proxy =
            apply_proxy_settings_to_config(&res.config_json, &ProxySettings::default()).unwrap();
        let tmp_dir = std::env::temp_dir().join(format!(
            "singland-migrator-test-{}",
            std::process::id()
        ));
        let _ = std::fs::create_dir_all(&tmp_dir);
        let (cfg_path, _) = prepare_runtime_config_json(&after_proxy, &tmp_dir).unwrap();

        let bin_name = if cfg!(target_os = "windows") {
            "sing-box.exe"
        } else {
            "sing-box"
        };
        let candidates = [
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("..")
                .join("resources")
                .join("sing-box")
                .join(bin_name),
            singland_service_protocol::paths::installed_singbox_binary_path(),
        ];
        if let Some(singbox_bin) = candidates.into_iter().find(|p| p.is_file()) {
            let out = std::process::Command::new(&singbox_bin)
                .args(["check", "-c", cfg_path.to_string_lossy().as_ref()])
                .output()
                .expect("run sing-box check");
            assert!(
                out.status.success(),
                "sing-box check failed: {}",
                String::from_utf8_lossy(&out.stderr)
            );
        }
        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn migrates_legacy_fakeip_address_resolver_dns_outbound_and_tun_inet4_address() {
        let legacy = r#"{
            "dns": {
                "servers": [
                    {
                        "tag": "fakeip",
                        "address": "fakeip"
                    },
                    {
                        "tag": "doh",
                        "address": "https+local://dns.alidns.com/dns-query",
                        "address_resolver": "boot",
                        "address_strategy": "ipv4_only",
                        "strategy": "ipv4_only",
                        "detour": "Proxy"
                    },
                    {
                        "tag": "boot",
                        "address": "223.5.5.5"
                    },
                    {
                        "tag": "sys",
                        "address": "local"
                    },
                    {
                        "tag": "dhcp-eth",
                        "address": "dhcp://eth0"
                    }
                ],
                "fakeip": {
                    "enabled": true,
                    "inet4_range": "198.18.0.0/15",
                    "inet6_range": "fc00::/18"
                },
                "rules": [
                    {
                        "domain_suffix": ["cn"],
                        "server": "doh"
                    }
                ]
            },
            "inbounds": [
                {
                    "type": "tun",
                    "inet4_address": "172.19.0.1/30",
                    "inet6_address": "fdfe:dcba:9876::1/126"
                }
            ],
            "outbounds": [
                {
                    "type": "direct",
                    "tag": "direct",
                    "domain_strategy": "prefer_ipv4"
                },
                {
                    "type": "dns",
                    "tag": "dns-out"
                }
            ],
            "route": {
                "rules": [
                    {
                        "protocol": "dns",
                        "outbound": "dns-out"
                    }
                ]
            }
        }"#;

        let res = migrate_legacy_singbox_config(legacy).unwrap();
        assert!(res.migrated);
        let parsed: Value = serde_json::from_str(&res.config_json).unwrap();

        assert!(parsed["dns"].get("fakeip").is_none());
        let servers = parsed["dns"]["servers"].as_array().unwrap();
        assert_eq!(servers[0]["type"], "fakeip");
        assert_eq!(servers[0]["inet4_range"], "198.18.0.0/15");
        assert_eq!(servers[0]["inet6_range"], "fc00::/18");

        // `dns.final` auto-set because servers[0] is fakeip
        assert_eq!(parsed["dns"]["final"], "boot");

        // `https+local://` stripped detour and converted address_resolver + address_strategy
        assert_eq!(servers[1]["type"], "https");
        assert_eq!(servers[1]["server"], "dns.alidns.com");
        assert_eq!(servers[1]["path"], "/dns-query");
        assert!(servers[1].get("detour").is_none());
        assert_eq!(servers[1]["domain_resolver"]["server"], "boot");
        assert_eq!(servers[1]["domain_resolver"]["strategy"], "ipv4_only");
        assert!(servers[1].get("strategy").is_none());

        // Rule targeting `doh` inherited server's legacy strategy
        assert_eq!(parsed["dns"]["rules"][0]["strategy"], "ipv4_only");

        assert_eq!(servers[2]["type"], "udp");
        assert_eq!(servers[2]["server"], "223.5.5.5");
        assert_eq!(servers[3]["type"], "local");
        assert_eq!(servers[4]["type"], "dhcp");
        assert_eq!(servers[4]["interface"], "eth0");

        // TUN inet4_address/inet6_address merged into address
        assert_eq!(
            parsed["inbounds"][0]["address"],
            json!(["172.19.0.1/30", "fdfe:dcba:9876::1/126"])
        );
        assert!(parsed["inbounds"][0].get("inet4_address").is_none());

        // Legacy dns outbound removed and rule converted to hijack-dns
        let outbounds = parsed["outbounds"].as_array().unwrap();
        assert_eq!(outbounds.len(), 1);
        assert!(outbounds[0].get("domain_strategy").is_none());
        assert_eq!(outbounds[0]["domain_resolver"]["server"], "boot");
        assert_eq!(outbounds[0]["domain_resolver"]["strategy"], "prefer_ipv4");
        assert_eq!(parsed["route"]["rules"][0]["action"], "hijack-dns");
        assert!(parsed["route"]["rules"][0].get("outbound").is_none());
        assert_eq!(parsed["route"]["default_domain_resolver"], "boot");
    }

    #[test]
    fn leaves_modern_singbox_1_14_config_untouched() {
        let modern = r#"{
  "dns": {
    "servers": [
      {
        "type": "local",
        "tag": "local"
      }
    ]
  },
  "outbounds": [
    {
      "type": "direct",
      "tag": "direct"
    }
  ],
  "route": {
    "default_domain_resolver": "local",
    "rules": [
      {
        "action": "sniff"
      },
      {
        "protocol": "dns",
        "action": "hijack-dns"
      }
    ]
  }
}"#;

        let res = migrate_legacy_singbox_config(modern).unwrap();
        assert!(!res.migrated);
        assert!(res.warnings.is_empty());
        assert_eq!(res.config_json, modern);
    }

    #[test]
    fn breaks_circular_bootstrap_for_domain_based_default_resolver() {
        let legacy = r#"{
            "dns": {
                "servers": [
                    {
                        "tag": "alidns",
                        "address": "https://dns.alidns.com/dns-query"
                    }
                ]
            },
            "outbounds": [
                { "type": "direct", "tag": "direct" }
            ]
        }"#;

        let res = migrate_legacy_singbox_config(legacy).unwrap();
        assert!(res.migrated);
        let parsed: Value = serde_json::from_str(&res.config_json).unwrap();
        assert_eq!(parsed["route"]["default_domain_resolver"], "alidns");
        let servers = parsed["dns"]["servers"].as_array().unwrap();
        assert_eq!(servers.len(), 2);
        assert_eq!(servers[0]["domain_resolver"], "singland-bootstrap-dns");
        assert_eq!(servers[1]["type"], "local");
        assert_eq!(servers[1]["tag"], "singland-bootstrap-dns");
    }
}
