#[allow(unused_imports)]
use super::*;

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

pub(super) fn server_type(server: &Value) -> &str {
    server
        .get("type")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("")
}

pub(super) fn server_tag(server: &Value) -> Option<&str> {
    server
        .get("tag")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

pub(super) fn server_detour(server: &Value) -> Option<&str> {
    server
        .get("detour")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

pub(super) fn is_special_dns_server_type(kind: &str) -> bool {
    matches!(kind, "fakeip" | "hosts" | "tailscale" | "dhcp")
}

pub(super) fn is_self_contained_bootstrap(server: &Value) -> bool {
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

pub(super) fn domain_resolver_tag(val: &Value) -> Option<&str> {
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

pub(super) fn collect_bootstrap_only_tags(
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

pub(super) fn classify_dns_server_indices(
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

pub(super) fn build_dns_server_object(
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

pub(super) fn ensure_bootstrap_server_tag(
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

pub(super) fn ensure_route_default_domain_resolver(root_obj: &mut Map<String, Value>, fallback_tag: &str) {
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

pub(super) fn apply_custom_upstreams(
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

pub(super) fn apply_fakeip_mode(root_obj: &mut Map<String, Value>, fakeip_mode: &str, disable_ipv6: bool) {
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

pub(super) fn clamp_domain_resolver_to_ipv4_only(val: &mut Value) {
    if let Some(obj) = val.as_object_mut() {
        if obj.contains_key("strategy") {
            obj.insert("strategy".to_string(), Value::String("ipv4_only".to_string()));
        }
    }
}

pub(super) fn is_aaaa_query_type(v: &Value) -> bool {
    match v {
        Value::String(s) => s.trim().eq_ignore_ascii_case("AAAA"),
        Value::Number(n) => n.as_u64() == Some(28),
        _ => false,
    }
}

pub(super) fn apply_disable_ipv6(root_obj: &mut Map<String, Value>) {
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
pub fn apply_dns_settings_to_value(
    root: &mut Value,
    settings: &DnsSettings,
) -> Result<(), String> {
    let normalized = settings.normalized()?;
    if !normalized.has_active_overrides() {
        return Ok(());
    }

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

    Ok(())
}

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
    apply_dns_settings_to_value(&mut root, &normalized)?;
    serde_json::to_string_pretty(&root).map_err(|e| e.to_string())
}

// ---------------------------------------------------------------------------
// Overview & Diagnostics DTOs
// ---------------------------------------------------------------------------
