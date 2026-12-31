use super::{yaml_bool, yaml_map, yaml_str_non_empty, yaml_string_list};
use serde_json::{json, Map, Value as JsonValue};
use serde_yaml_ng::{Mapping as YamlMap, Value as YamlValue};
use std::collections::HashSet;
use std::net::IpAddr;
use url::Url;

const BOOTSTRAP_TAG: &str = "dns-bootstrap";
const HOSTS_TAG: &str = "dns-hosts";

pub(crate) struct DnsConversionOutput {
    pub dns_value: JsonValue,
    pub bootstrap_tag: String,
}

fn is_ip_host(host: &str) -> bool {
    host.trim_matches(['[', ']']).parse::<IpAddr>().is_ok()
}

/// Parses a Clash DNS entry (e.g. `https://dns.alidns.com/dns-query#DIRECT`, `tls://223.5.5.5:853`,
/// `223.5.5.5`, `system`, `dhcp://system`) into a sing-box 1.14 DNS server object.
fn parse_clash_dns_server(
    raw: &str,
    tag: &str,
    default_detour: Option<&str>,
    valid_tags: &HashSet<String>,
    bootstrap_tag: &str,
) -> Option<JsonValue> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }

    // Split optional Clash fragment e.g. `#DIRECT`, `#Proxy`, `#h3=true&ecs=...`
    let (addr_part, frag_part) = match trimmed.split_once('#') {
        Some((a, f)) => (a.trim(), Some(f.trim())),
        None => (trimmed, None),
    };

    let mut detour: Option<String> = default_detour
        .filter(|d| *d != "direct" && valid_tags.contains(*d))
        .map(str::to_string);

    if let Some(frag) = frag_part {
        let first_tok = frag.split('&').next().unwrap_or("").trim();
        if !first_tok.is_empty() && !first_tok.contains('=') {
            if first_tok.eq_ignore_ascii_case("DIRECT") {
                detour = None;
            } else if valid_tags.contains(first_tok) {
                detour = Some(first_tok.to_string());
            }
        }
    }

    let lower = addr_part.to_ascii_lowercase();
    if lower == "system" || lower == "local" {
        return Some(json!({
            "type": "local",
            "tag": tag,
        }));
    }
    if let Some(rest) = lower.strip_prefix("dhcp://") {
        let mut obj = Map::new();
        obj.insert("type".to_string(), json!("dhcp"));
        obj.insert("tag".to_string(), json!(tag));
        let iface = addr_part["dhcp://".len()..].trim();
        if !iface.is_empty() && !rest.eq_ignore_ascii_case("system") && !rest.eq_ignore_ascii_case("auto") {
            obj.insert("interface".to_string(), json!(iface));
        }
        return Some(JsonValue::Object(obj));
    }

    // Determine protocol & parse host/port/path
    let (sb_type, default_port, url_to_parse) = if lower.starts_with("https://") {
        ("https", 443u16, addr_part.to_string())
    } else if lower.starts_with("h3://") {
        ("h3", 443u16, format!("https://{}", &addr_part[5..]))
    } else if lower.starts_with("tls://") {
        ("tls", 853u16, format!("https://{}", &addr_part[6..]))
    } else if lower.starts_with("quic://") {
        ("quic", 853u16, format!("https://{}", &addr_part[7..]))
    } else if lower.starts_with("tcp://") {
        ("tcp", 53u16, format!("http://{}", &addr_part[6..]))
    } else if lower.starts_with("udp://") {
        ("udp", 53u16, format!("http://{}", &addr_part[6..]))
    } else if addr_part.contains("://") {
        // Unsupported DNS scheme (e.g. rcode://)
        return None;
    } else if addr_part.parse::<IpAddr>().is_ok() {
        let mut obj = Map::new();
        obj.insert("type".to_string(), json!("udp"));
        obj.insert("tag".to_string(), json!(tag));
        obj.insert("server".to_string(), json!(addr_part));
        if let Some(d) = detour {
            obj.insert("detour".to_string(), json!(d));
        }
        return Some(JsonValue::Object(obj));
    } else {
        ("udp", 53u16, format!("http://{addr_part}"))
    };

    let parsed = Url::parse(&url_to_parse).ok()?;
    let host = parsed.host_str()?.trim_matches(['[', ']']);
    if host.is_empty() {
        return None;
    }

    let mut obj = Map::new();
    obj.insert("type".to_string(), json!(sb_type));
    obj.insert("tag".to_string(), json!(tag));
    obj.insert("server".to_string(), json!(host));

    if let Some(port) = parsed.port() {
        if port != default_port {
            obj.insert("server_port".to_string(), json!(port));
        }
    }
    if matches!(sb_type, "https" | "h3") {
        let path = parsed.path();
        if !path.is_empty() && path != "/" {
            obj.insert("path".to_string(), json!(path));
        }
    }
    if !is_ip_host(host) && tag != bootstrap_tag {
        obj.insert("domain_resolver".to_string(), json!(bootstrap_tag));
    }
    if let Some(d) = detour {
        obj.insert("detour".to_string(), json!(d));
    }

    Some(JsonValue::Object(obj))
}

fn extract_bootstrap_ip(dns_map: Option<&YamlMap>) -> String {
    if let Some(dm) = dns_map {
        for raw in yaml_string_list(dm, "default-nameserver") {
            let cleaned = raw.split('#').next().unwrap_or("").trim();
            let cleaned = cleaned
                .strip_prefix("udp://")
                .or_else(|| cleaned.strip_prefix("tcp://"))
                .unwrap_or(cleaned);
            if cleaned.parse::<IpAddr>().is_ok() {
                return cleaned.to_string();
            }
            if let Ok(parsed) = Url::parse(&format!("http://{cleaned}")) {
                if let Some(h) = parsed.host_str() {
                    let h = h.trim_matches(['[', ']']);
                    if h.parse::<IpAddr>().is_ok() {
                        return h.to_string();
                    }
                }
            }
        }
    }
    "223.5.5.5".to_string()
}

fn convert_hosts_server(root: &YamlMap) -> Option<(JsonValue, Vec<String>)> {
    let hosts_map = yaml_map(root, "hosts")?;
    if hosts_map.is_empty() {
        return None;
    }

    let mut predefined = Map::new();
    let mut exact_domains = Vec::new();

    for (k, v) in hosts_map {
        let Some(host) = k.as_str().map(str::trim).filter(|s| !s.is_empty()) else {
            continue;
        };
        // sing-box hosts `predefined` keys are exact hostnames (skip Clash wildcard entries)
        if host.contains('*') || host.starts_with('+') || host.starts_with('.') {
            continue;
        }
        match v {
            YamlValue::String(ip) if ip.trim().parse::<IpAddr>().is_ok() => {
                predefined.insert(host.to_string(), json!(ip.trim()));
                exact_domains.push(host.to_string());
            }
            YamlValue::Sequence(seq) => {
                let ips: Vec<String> = seq
                    .iter()
                    .filter_map(|item| item.as_str().map(str::trim))
                    .filter(|ip| ip.parse::<IpAddr>().is_ok())
                    .map(str::to_string)
                    .collect();
                if ips.len() == 1 {
                    predefined.insert(host.to_string(), json!(ips[0]));
                    exact_domains.push(host.to_string());
                } else if !ips.is_empty() {
                    predefined.insert(host.to_string(), json!(ips));
                    exact_domains.push(host.to_string());
                }
            }
            _ => {}
        }
    }

    if predefined.is_empty() {
        return None;
    }

    let server = json!({
        "type": "hosts",
        "tag": HOSTS_TAG,
        "predefined": JsonValue::Object(predefined),
    });
    Some((server, exact_domains))
}

pub(crate) fn convert_dns(
    root: &YamlMap,
    valid_tags: &HashSet<String>,
    primary_proxy_tag: Option<&str>,
    route_rule_sets: &[JsonValue],
    warnings: &mut Vec<String>,
) -> DnsConversionOutput {
    let dns_map = yaml_map(root, "dns");
    let dns_enabled = dns_map
        .and_then(|m| yaml_bool(m, "enable"))
        .unwrap_or(false);

    if let Some(dm) = dns_map {
        if yaml_str_non_empty(dm, "enhanced-mode")
            .is_some_and(|m| m.eq_ignore_ascii_case("fake-ip"))
        {
            warnings.push(
                "Clash DNS 'fake-ip' mode was normalized to standard sing-box 1.14 DNS for broad compatibility"
                    .to_string(),
            );
        }
    }

    let bootstrap_ip = extract_bootstrap_ip(dns_map);
    let mut servers: Vec<JsonValue> = Vec::new();
    let mut dns_rules: Vec<JsonValue> = Vec::new();

    // 1. Optional hosts server
    if let Some((hosts_server, host_domains)) = convert_hosts_server(root) {
        servers.push(hosts_server);
        dns_rules.push(json!({
            "domain": host_domains,
            "server": HOSTS_TAG,
        }));
    }

    // 2. Always include IP-based bootstrap DNS server (used for domain_resolver & route.default_domain_resolver)
    servers.push(json!({
        "type": "udp",
        "tag": BOOTSTRAP_TAG,
        "server": bootstrap_ip,
    }));

    let mut direct_dns_tag: Option<String> = None;
    let mut remote_dns_tag: Option<String> = None;

    if dns_enabled {
        if let Some(dm) = dns_map {
            // Primary nameserver -> direct DNS
            for raw in yaml_string_list(dm, "nameserver") {
                if let Some(srv) =
                    parse_clash_dns_server(&raw, "dns-direct", None, valid_tags, BOOTSTRAP_TAG)
                {
                    servers.push(srv);
                    direct_dns_tag = Some("dns-direct".to_string());
                    break;
                }
            }

            // Fallback nameserver -> remote DNS (routed via primary proxy if available)
            for raw in yaml_string_list(dm, "fallback") {
                if let Some(srv) = parse_clash_dns_server(
                    &raw,
                    "dns-remote",
                    primary_proxy_tag,
                    valid_tags,
                    BOOTSTRAP_TAG,
                ) {
                    servers.push(srv);
                    remote_dns_tag = Some("dns-remote".to_string());
                    break;
                }
            }

            // Convert nameserver-policy entries
            if let Some(policy_map) = yaml_map(dm, "nameserver-policy") {
                let mut policy_idx = 0usize;
                for (k, v) in policy_map {
                    let Some(pattern) = k.as_str().map(str::trim).filter(|s| !s.is_empty()) else {
                        continue;
                    };
                    let raw_server = match v {
                        YamlValue::String(s) => Some(s.as_str()),
                        YamlValue::Sequence(seq) => seq.first().and_then(YamlValue::as_str),
                        _ => None,
                    };
                    let Some(raw_srv) = raw_server else {
                        continue;
                    };

                    let tag = format!("dns-policy-{policy_idx}");
                    let Some(srv) =
                        parse_clash_dns_server(raw_srv, &tag, None, valid_tags, BOOTSTRAP_TAG)
                    else {
                        continue;
                    };

                    let mut rule_opt: Option<JsonValue> = None;
                    if let Some(suffix) = pattern
                        .strip_prefix("+.")
                        .or_else(|| pattern.strip_prefix("*."))
                        .or_else(|| pattern.strip_prefix('.'))
                    {
                        if !suffix.is_empty() && !suffix.contains('*') {
                            rule_opt = Some(json!({
                                "domain_suffix": [suffix],
                                "server": tag,
                            }));
                        }
                    } else if !pattern.contains(':') && !pattern.contains('*') {
                        rule_opt = Some(json!({
                            "domain": [pattern],
                            "server": tag,
                        }));
                    }

                    if let Some(rule) = rule_opt {
                        servers.push(srv);
                        dns_rules.push(rule);
                        policy_idx += 1;
                    }
                }
            }
        }
    }

    // Ensure a direct DNS server exists
    let direct_tag = match direct_dns_tag {
        Some(t) => t,
        None => {
            servers.push(json!({
                "type": "https",
                "tag": "dns-direct",
                "server": "dns.alidns.com",
                "path": "/dns-query",
                "domain_resolver": BOOTSTRAP_TAG,
            }));
            "dns-direct".to_string()
        }
    };

    // Ensure a remote DNS server exists when we have a proxy outbound
    let final_tag = if let Some(r_tag) = remote_dns_tag {
        r_tag
    } else if let Some(proxy_tag) = primary_proxy_tag.filter(|t| *t != "direct") {
        servers.push(json!({
            "type": "https",
            "tag": "dns-remote",
            "server": "1.1.1.1",
            "path": "/dns-query",
            "detour": proxy_tag,
        }));
        "dns-remote".to_string()
    } else {
        direct_tag.clone()
    };

    // If both remote and direct DNS exist and geosite-cn rule_set is present, route CN DNS directly
    let has_geosite_cn = route_rule_sets
        .iter()
        .any(|rs| rs.get("tag").and_then(JsonValue::as_str) == Some("geosite-cn"));
    if final_tag != direct_tag && has_geosite_cn {
        dns_rules.push(json!({
            "rule_set": ["geosite-cn"],
            "server": direct_tag,
        }));
    }

    let mut dns_obj = Map::new();
    dns_obj.insert("servers".to_string(), JsonValue::Array(servers));
    if !dns_rules.is_empty() {
        dns_obj.insert("rules".to_string(), JsonValue::Array(dns_rules));
    }
    dns_obj.insert("final".to_string(), json!(final_tag));
    dns_obj.insert("strategy".to_string(), json!("prefer_ipv4"));

    DnsConversionOutput {
        dns_value: JsonValue::Object(dns_obj),
        bootstrap_tag: BOOTSTRAP_TAG.to_string(),
    }
}
