#[allow(unused_imports)]
use super::*;

pub(super) fn ensure_default_domain_resolver_and_bootstrap(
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

/// Migrates a parsed sing-box JSON `Value` in place from legacy 1.10–1.13 formats to sing-box 1.14+.
pub fn migrate_legacy_singbox_value(root: &mut Value) -> Result<ValueMigrationResult, String> {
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

    Ok(ValueMigrationResult { migrated, warnings })
}

/// Migrates a sing-box JSON configuration from legacy 1.10–1.13 formats to sing-box 1.14+.
///
/// If the configuration is already compatible and requires no changes, the original JSON string
/// is returned verbatim with `migrated = false`.
pub fn migrate_legacy_singbox_config(config_json: &str) -> Result<MigrationResult, String> {
    let mut root: Value = serde_json::from_str(config_json)
        .map_err(|e| format!("Invalid sing-box JSON config: {e}"))?;

    let outcome = migrate_legacy_singbox_value(&mut root)?;
    if !outcome.migrated {
        return Ok(MigrationResult {
            config_json: config_json.to_string(),
            migrated: false,
            warnings: outcome.warnings,
        });
    }

    let serialized = serde_json::to_string_pretty(&root)
        .map_err(|e| format!("Failed to serialize migrated sing-box JSON: {e}"))?;

    Ok(MigrationResult {
        config_json: serialized,
        migrated: true,
        warnings: outcome.warnings,
    })
}

