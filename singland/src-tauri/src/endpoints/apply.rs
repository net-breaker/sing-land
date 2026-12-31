#[allow(unused_imports)]
use super::*;

pub(super) fn has_default_domain_resolver(root_obj: &Map<String, Value>) -> bool {
    let Some(resolver) = root_obj
        .get("route")
        .and_then(|r| r.get("default_domain_resolver"))
    else {
        return false;
    };
    match resolver {
        Value::String(s) => !s.trim().is_empty(),
        Value::Object(obj) => obj
            .get("server")
            .and_then(Value::as_str)
            .is_some_and(|s| !s.trim().is_empty()),
        _ => false,
    }
}

pub(super) fn ensure_fallback_dns_resolver(root_obj: &mut Map<String, Value>) -> String {
    if let Some(servers) = root_obj
        .get("dns")
        .and_then(|d| d.get("servers"))
        .and_then(Value::as_array)
    {
        // Prefer an existing non-fakeip/non-tailscale server (especially `local`).
        for preferred_type in ["local", "udp", "https", "tls", "quic", "tcp", "dhcp"] {
            for srv in servers {
                let srv_type = srv.get("type").and_then(Value::as_str).unwrap_or("");
                if srv_type == preferred_type {
                    if let Some(tag) = srv
                        .get("tag")
                        .and_then(Value::as_str)
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                    {
                        return tag.to_string();
                    }
                }
            }
        }
        // Fallback for legacy dns server entries that only specify `address` + `tag`.
        for srv in servers {
            let srv_type = srv.get("type").and_then(Value::as_str).unwrap_or("");
            if srv_type == "fakeip" || srv_type == "tailscale" {
                continue;
            }
            if let Some(tag) = srv
                .get("tag")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                return tag.to_string();
            }
        }
    }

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

    let tag = "singland-ep-resolver".to_string();
    let already_present = servers
        .iter()
        .any(|s| s.get("tag").and_then(Value::as_str) == Some(tag.as_str()));
    if !already_present {
        servers.push(json!({
            "type": "local",
            "tag": tag,
        }));
    }
    tag
}

pub(super) fn wireguard_needs_domain_resolver(wg: &WireGuardEndpointConfig) -> bool {
    wg.peers
        .iter()
        .any(|peer| peer.address.trim().parse::<IpAddr>().is_err())
}

pub(super) fn tailscale_needs_domain_resolver(ts: &TailscaleEndpointConfig) -> bool {
    let url_str = if ts.control_url.trim().is_empty() {
        DEFAULT_TAILSCALE_CONTROL_URL
    } else {
        ts.control_url.trim()
    };
    match url::Url::parse(url_str) {
        Ok(parsed) => parsed
            .host_str()
            .is_none_or(|h| h.trim_matches(['[', ']']).parse::<IpAddr>().is_err()),
        Err(_) => true,
    }
}

pub(super) fn collect_available_detour_tags(root_obj: &Map<String, Value>, managed: &[&ManagedEndpoint]) -> HashSet<String> {
    let mut tags = HashSet::new();
    if let Some(outbounds) = root_obj.get("outbounds").and_then(Value::as_array) {
        for ob in outbounds {
            if let Some(tag) = ob
                .get("tag")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                tags.insert(tag.to_string());
            }
        }
    }
    if let Some(endpoints) = root_obj.get("endpoints").and_then(Value::as_array) {
        for ep in endpoints {
            if let Some(tag) = ep
                .get("tag")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                tags.insert(tag.to_string());
            }
        }
    }
    for ep in managed {
        tags.insert(ep.tag.clone());
    }
    tags
}

/// Injects enabled managed Tailscale & WireGuard endpoints (plus optional MagicDNS and
/// auto-route CIDR rules) into the runtime sing-box JSON without mutating the user's
/// original profile file on disk.
pub fn apply_endpoints_to_config(
    config_json: &str,
    managed_endpoints: &[ManagedEndpoint],
) -> Result<String, String> {
    let enabled: Vec<&ManagedEndpoint> = managed_endpoints.iter().filter(|ep| ep.enabled).collect();
    if enabled.is_empty() {
        return Ok(config_json.to_string());
    }

    let mut root: Value = serde_json::from_str(config_json)
        .map_err(|e| format!("Invalid sing-box JSON config: {e}"))?;
    let root_obj = root
        .as_object_mut()
        .ok_or_else(|| "sing-box configuration root must be a JSON object".to_string())?;

    let available_detours = collect_available_detour_tags(root_obj, &enabled);

    let needs_resolver = !has_default_domain_resolver(root_obj)
        && enabled.iter().any(|ep| match ep.endpoint_type.as_str() {
            "tailscale" => ep
                .tailscale
                .as_ref()
                .is_none_or(tailscale_needs_domain_resolver),
            "wireguard" => ep
                .wireguard
                .as_ref()
                .is_some_and(wireguard_needs_domain_resolver),
            _ => false,
        });

    let fallback_resolver = if needs_resolver {
        let resolver_tag = ensure_fallback_dns_resolver(root_obj);
        let route_val = root_obj
            .entry("route".to_string())
            .or_insert_with(|| Value::Object(Map::new()));
        if !route_val.is_object() {
            *route_val = Value::Object(Map::new());
        }
        let route_obj = route_val.as_object_mut().expect("route is object");
        route_obj.insert(
            "default_domain_resolver".to_string(),
            Value::String(resolver_tag.clone()),
        );
        Some(resolver_tag)
    } else {
        None
    };

    let managed_tags_lower: HashSet<String> = enabled
        .iter()
        .map(|ep| ep.tag.to_ascii_lowercase())
        .collect();

    let mut existing_endpoints: Vec<Value> = match root_obj.remove("endpoints") {
        Some(Value::Array(items)) => items
            .into_iter()
            .filter(|item| {
                let Some(tag) = item.get("tag").and_then(Value::as_str) else {
                    return true;
                };
                !managed_tags_lower.contains(&tag.to_ascii_lowercase())
            })
            .collect(),
        _ => Vec::new(),
    };

    let mut injected_route_rules: Vec<Value> = Vec::new();
    let mut injected_dns_servers: Vec<(String, Value)> = Vec::new();
    let mut injected_dns_rules: Vec<Value> = Vec::new();

    for raw_ep in &enabled {
        let Ok(ep) = raw_ep.normalized() else {
            continue;
        };

        let resolved_detour = if ep.detour.is_empty() {
            None
        } else if available_detours.contains(&ep.detour) && ep.detour != ep.tag {
            Some(ep.detour.clone())
        } else {
            tracing::warn!(
                category = "Endpoints",
                "Ignoring detour '{}' for endpoint '{}' because target is not defined in active profile",
                ep.detour,
                ep.tag
            );
            None
        };

        match ep.endpoint_type.as_str() {
            "tailscale" => {
                let ts = ep.tailscale.unwrap_or_default();
                let mut obj = Map::new();
                obj.insert("type".to_string(), Value::String("tailscale".to_string()));
                obj.insert("tag".to_string(), Value::String(ep.tag.clone()));
                obj.insert(
                    "state_directory".to_string(),
                    Value::String(format!(
                        "endpoints/tailscale/{}",
                        sanitize_state_dir_segment(&ep.id)
                    )),
                );
                if !ts.auth_key.is_empty() {
                    obj.insert("auth_key".to_string(), Value::String(ts.auth_key.clone()));
                }
                if !ts.control_url.is_empty() {
                    obj.insert(
                        "control_url".to_string(),
                        Value::String(ts.control_url.clone()),
                    );
                }
                if ts.ephemeral {
                    obj.insert("ephemeral".to_string(), Value::Bool(true));
                }
                if !ts.hostname.is_empty() {
                    obj.insert("hostname".to_string(), Value::String(ts.hostname.clone()));
                }
                if ts.accept_routes {
                    obj.insert("accept_routes".to_string(), Value::Bool(true));
                }
                if !ts.exit_node.is_empty() {
                    obj.insert("exit_node".to_string(), Value::String(ts.exit_node.clone()));
                    if ts.exit_node_allow_lan_access {
                        obj.insert(
                            "exit_node_allow_lan_access".to_string(),
                            Value::Bool(true),
                        );
                    }
                }
                if !ts.advertise_routes.is_empty() {
                    obj.insert(
                        "advertise_routes".to_string(),
                        Value::Array(
                            ts.advertise_routes
                                .iter()
                                .cloned()
                                .map(Value::String)
                                .collect(),
                        ),
                    );
                }
                if ts.advertise_exit_node {
                    obj.insert("advertise_exit_node".to_string(), Value::Bool(true));
                }
                if ts.system_interface {
                    obj.insert("system_interface".to_string(), Value::Bool(true));
                    if !ts.system_interface_name.is_empty() {
                        obj.insert(
                            "system_interface_name".to_string(),
                            Value::String(ts.system_interface_name.clone()),
                        );
                    }
                    if ts.system_interface_mtu > 0 {
                        obj.insert(
                            "system_interface_mtu".to_string(),
                            Value::Number(serde_json::Number::from(ts.system_interface_mtu)),
                        );
                    }
                }
                if !ts.udp_timeout.is_empty() {
                    obj.insert(
                        "udp_timeout".to_string(),
                        Value::String(ts.udp_timeout.clone()),
                    );
                }
                if let Some(detour) = resolved_detour {
                    obj.insert("detour".to_string(), Value::String(detour));
                }
                if tailscale_needs_domain_resolver(&ts) {
                    if let Some(resolver) = &fallback_resolver {
                        obj.insert(
                            "domain_resolver".to_string(),
                            Value::String(resolver.clone()),
                        );
                    }
                }

                existing_endpoints.push(Value::Object(obj));

                if ts.magic_dns_enabled {
                    let dns_tag = format!("singland-ts-dns-{}", sanitize_state_dir_segment(&ep.tag));
                    injected_dns_servers.push((
                        dns_tag.clone(),
                        json!({
                            "type": "tailscale",
                            "tag": dns_tag,
                            "endpoint": ep.tag,
                            "accept_default_resolvers": ts.accept_default_resolvers,
                        }),
                    ));
                    if !ts.magic_dns_domains.is_empty() {
                        injected_dns_rules.push(json!({
                            "domain_suffix": ts.magic_dns_domains,
                            "server": dns_tag,
                        }));
                    }
                }
            }
            "wireguard" => {
                let Some(wg) = ep.wireguard else {
                    continue;
                };
                let mut obj = Map::new();
                obj.insert("type".to_string(), Value::String("wireguard".to_string()));
                obj.insert("tag".to_string(), Value::String(ep.tag.clone()));
                if wg.system {
                    obj.insert("system".to_string(), Value::Bool(true));
                    if !wg.name.is_empty() {
                        obj.insert("name".to_string(), Value::String(wg.name.clone()));
                    }
                }
                if wg.mtu > 0 {
                    obj.insert(
                        "mtu".to_string(),
                        Value::Number(serde_json::Number::from(wg.mtu)),
                    );
                }
                obj.insert(
                    "address".to_string(),
                    Value::Array(wg.address.iter().cloned().map(Value::String).collect()),
                );
                obj.insert(
                    "private_key".to_string(),
                    Value::String(wg.private_key.clone()),
                );
                if wg.listen_port > 0 {
                    obj.insert(
                        "listen_port".to_string(),
                        Value::Number(serde_json::Number::from(wg.listen_port)),
                    );
                }
                let peers_json: Vec<Value> = wg
                    .peers
                    .iter()
                    .map(|peer| {
                        let mut p = Map::new();
                        p.insert("address".to_string(), Value::String(peer.address.clone()));
                        p.insert(
                            "port".to_string(),
                            Value::Number(serde_json::Number::from(peer.port)),
                        );
                        p.insert(
                            "public_key".to_string(),
                            Value::String(peer.public_key.clone()),
                        );
                        if !peer.pre_shared_key.is_empty() {
                            p.insert(
                                "pre_shared_key".to_string(),
                                Value::String(peer.pre_shared_key.clone()),
                            );
                        }
                        if !peer.allowed_ips.is_empty() {
                            p.insert(
                                "allowed_ips".to_string(),
                                Value::Array(
                                    peer.allowed_ips
                                        .iter()
                                        .cloned()
                                        .map(Value::String)
                                        .collect(),
                                ),
                            );
                        }
                        if peer.persistent_keepalive_interval > 0 {
                            p.insert(
                                "persistent_keepalive_interval".to_string(),
                                Value::Number(serde_json::Number::from(
                                    peer.persistent_keepalive_interval,
                                )),
                            );
                        }
                        if peer.reserved.len() == 3 {
                            p.insert(
                                "reserved".to_string(),
                                Value::Array(
                                    peer.reserved
                                        .iter()
                                        .map(|b| Value::Number(serde_json::Number::from(*b)))
                                        .collect(),
                                ),
                            );
                        }
                        Value::Object(p)
                    })
                    .collect();
                obj.insert("peers".to_string(), Value::Array(peers_json));
                if !wg.udp_timeout.is_empty() {
                    obj.insert(
                        "udp_timeout".to_string(),
                        Value::String(wg.udp_timeout.clone()),
                    );
                }
                if let Some(detour) = resolved_detour {
                    obj.insert("detour".to_string(), Value::String(detour));
                }
                if wireguard_needs_domain_resolver(&wg) {
                    if let Some(resolver) = &fallback_resolver {
                        obj.insert(
                            "domain_resolver".to_string(),
                            Value::String(resolver.clone()),
                        );
                    }
                }

                existing_endpoints.push(Value::Object(obj));
            }
            _ => continue,
        }

        if ep.auto_route && !ep.route_cidrs.is_empty() {
            injected_route_rules.push(json!({
                "ip_cidr": ep.route_cidrs,
                "action": "route",
                "outbound": ep.tag,
            }));
        }
    }

    root_obj.insert("endpoints".to_string(), Value::Array(existing_endpoints));

    if !injected_dns_servers.is_empty() || !injected_dns_rules.is_empty() {
        let dns_val = root_obj
            .entry("dns".to_string())
            .or_insert_with(|| Value::Object(Map::new()));
        if !dns_val.is_object() {
            *dns_val = Value::Object(Map::new());
        }
        let dns_obj = dns_val.as_object_mut().expect("dns is object");

        if !injected_dns_servers.is_empty() {
            let servers_val = dns_obj
                .entry("servers".to_string())
                .or_insert_with(|| Value::Array(Vec::new()));
            if !servers_val.is_array() {
                *servers_val = Value::Array(Vec::new());
            }
            let servers = servers_val.as_array_mut().expect("servers is array");
            let new_tags: HashSet<&str> = injected_dns_servers
                .iter()
                .map(|(t, _)| t.as_str())
                .collect();
            servers.retain(|s| {
                s.get("tag")
                    .and_then(Value::as_str)
                    .is_none_or(|t| !new_tags.contains(t))
            });
            for (_, srv) in injected_dns_servers {
                servers.push(srv);
            }
        }

        if !injected_dns_rules.is_empty() {
            let rules_val = dns_obj
                .entry("rules".to_string())
                .or_insert_with(|| Value::Array(Vec::new()));
            if !rules_val.is_array() {
                *rules_val = Value::Array(Vec::new());
            }
            let dns_rules = rules_val.as_array_mut().expect("dns rules is array");
            for (idx, rule) in injected_dns_rules.into_iter().enumerate() {
                dns_rules.insert(idx, rule);
            }
        }
    }

    if !injected_route_rules.is_empty() {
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
        let rules = rules_val.as_array_mut().expect("route rules is array");

        let mut insert_idx = 0usize;
        while insert_idx < rules.len() && is_leading_infra_rule(&rules[insert_idx]) {
            insert_idx += 1;
        }

        for (offset, rule) in injected_route_rules.into_iter().enumerate() {
            rules.insert(insert_idx + offset, rule);
        }
    }

    serde_json::to_string_pretty(&root).map_err(|e| e.to_string())
}

// ---------------------------------------------------------------------------
// WireGuard .conf parser
// ---------------------------------------------------------------------------

