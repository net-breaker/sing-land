#[allow(unused_imports)]
use super::*;

fn is_special_server_type(srv: &Value) -> bool {
    matches!(
        srv.get("type").and_then(Value::as_str).unwrap_or(""),
        "fakeip" | "hosts" | "tailscale" | "dhcp"
    )
}

fn server_tag(srv: &Value) -> Option<&str> {
    srv.get("tag")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

/// Injects enabled user custom hosts mappings into the runtime sing-box JSON config:
/// 1. Adds a `type: "hosts"` DNS server (`singland-custom-hosts`) with `predefined` entries.
/// 2. Prepends a top-priority DNS rule (`dns.rules[0]`) so custom hosts override MagicDNS and FakeIP.
/// 3. Inserts a non-terminal route `action: "resolve"` rule right after leading infra rules
///    (and ahead of endpoint `auto_route` CIDR rules) so both TUN and System Proxy traffic resolve
///    mapped domains to their internal IPs before IP-based routing.
pub fn apply_custom_hosts_to_value(
    root: &mut Value,
    entries: &[CustomHostEntry],
) -> Result<(), String> {
    let mut predefined = Map::new();
    let mut domains: Vec<String> = Vec::new();
    let mut domain_ips: HashMap<String, Vec<String>> = HashMap::new();

    for raw in entries.iter().filter(|e| e.enabled) {
        let Ok(entry) = raw.normalized() else {
            continue;
        };
        if let Some(existing) = domain_ips.get_mut(&entry.domain) {
            for ip in entry.ips {
                if !existing.contains(&ip) {
                    existing.push(ip);
                }
            }
        } else {
            domains.push(entry.domain.clone());
            domain_ips.insert(entry.domain, entry.ips);
        }
    }

    if domains.is_empty() {
        return Ok(());
    }

    for domain in &domains {
        if let Some(ips) = domain_ips.get(domain) {
            let val = if ips.len() == 1 {
                Value::String(ips[0].clone())
            } else {
                Value::Array(ips.iter().cloned().map(Value::String).collect())
            };
            predefined.insert(domain.clone(), val);
        }
    }

    let root_obj = root
        .as_object_mut()
        .ok_or_else(|| "sing-box configuration root must be a JSON object".to_string())?;

    // 1. Inject `singland-custom-hosts` DNS server and ensure a real fallback DNS server exists.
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

    servers.retain(|srv| server_tag(srv) != Some(CUSTOM_HOSTS_DNS_TAG));

    // If no regular DNS server exists yet, create a fallback `local` server so non-custom domains
    // continue resolving normally instead of falling back to the hosts server.
    let fallback_tag = servers
        .iter()
        .find(|srv| !is_special_server_type(srv))
        .and_then(server_tag)
        .map(str::to_string);

    let fallback_tag = match fallback_tag {
        Some(tag) => tag,
        None => {
            let local_tag = "singland-hosts-fallback".to_string();
            servers.push(json!({
                "type": "local",
                "tag": local_tag,
            }));
            local_tag
        }
    };

    servers.push(json!({
        "type": "hosts",
        "tag": CUSTOM_HOSTS_DNS_TAG,
        "predefined": Value::Object(predefined),
    }));

    let current_final = dns_obj
        .get("final")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    if current_final.is_none() || current_final == Some(CUSTOM_HOSTS_DNS_TAG) {
        dns_obj.insert("final".to_string(), Value::String(fallback_tag));
    }

    // 2. Prepend highest-priority DNS rule for custom host domains.
    let dns_rules_val = dns_obj
        .entry("rules".to_string())
        .or_insert_with(|| Value::Array(Vec::new()));
    if !dns_rules_val.is_array() {
        *dns_rules_val = Value::Array(Vec::new());
    }
    let dns_rules = dns_rules_val.as_array_mut().expect("dns rules is array");
    dns_rules.retain(|r| {
        r.get("server").and_then(Value::as_str).map(str::trim) != Some(CUSTOM_HOSTS_DNS_TAG)
    });
    dns_rules.insert(
        0,
        json!({
            "domain": domains,
            "server": CUSTOM_HOSTS_DNS_TAG,
        }),
    );

    // 3. Insert non-terminal route `resolve` rule immediately after leading infra rules
    //    (and ahead of endpoint `auto_route` CIDR rules) so System Proxy / mixed inbound traffic
    //    also resolves custom host domains before IP-based routing.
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

    let mut insert_idx = 0usize;
    while insert_idx < route_rules.len() && is_leading_infra_rule(&route_rules[insert_idx]) {
        insert_idx += 1;
    }

    route_rules.insert(
        insert_idx,
        json!({
            "domain": domains,
            "action": "resolve",
            "server": CUSTOM_HOSTS_DNS_TAG,
        }),
    );

    Ok(())
}
