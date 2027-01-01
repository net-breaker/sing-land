#[allow(unused_imports)]
use super::*;

pub(super) fn merge_tun_address_field(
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

pub(super) fn migrate_inbounds(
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

pub(super) fn migrate_legacy_dns_outbounds(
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
                        !m.as_str()
                            .is_some_and(|t| dns_outbound_tags.contains(t))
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

pub(super) fn extract_outbound_domain_strategies(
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

pub(super) fn apply_outbound_resolvers(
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

