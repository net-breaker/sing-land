#[allow(unused_imports)]
use super::*;

pub(super) type ResolverSpec = (String, Option<String>);
pub(super) type DnsMigrationResult = (bool, Option<ResolverSpec>, HashMap<String, ResolverSpec>);

pub(super) fn migrate_dns_section(
    root_obj: &mut Map<String, Value>,
    empty_direct_tags: &HashSet<String>,
    inbound_domain_strategy: Option<&str>,
    warnings: &mut Vec<String>,
) -> DnsMigrationResult {
    let mut changed = false;
    let mut default_resolver_from_rule: Option<ResolverSpec> = None;
    let mut per_outbound_resolvers: HashMap<String, ResolverSpec> = HashMap::new();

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

