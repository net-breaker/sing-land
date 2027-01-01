#[allow(unused_imports)]
use super::*;

pub(super) fn inbound_type(inbound: &Value) -> Option<&str> {
    inbound.get("type").and_then(Value::as_str)
}

pub(super) fn inbound_listen_port(inbound: &Value) -> Option<u16> {
    inbound
        .get("listen_port")
        .and_then(Value::as_u64)
        .and_then(|p| u16::try_from(p).ok())
}

pub(super) fn unique_tag(items: &[Value], preferred: &str, fallback_prefix: &str) -> String {
    let tag_exists = |candidate: &str| {
        items
            .iter()
            .filter_map(|item| item.get("tag").and_then(Value::as_str))
            .any(|existing| existing == candidate)
    };

    if !tag_exists(preferred) {
        return preferred.to_string();
    }
    if !tag_exists(fallback_prefix) {
        return fallback_prefix.to_string();
    }
    let mut index = 1usize;
    loop {
        let candidate = format!("{fallback_prefix}-{index}");
        if !tag_exists(&candidate) {
            return candidate;
        }
        index += 1;
    }
}

pub(super) fn unique_inbound_tag(inbounds: &[Value], preferred: &str, fallback_prefix: &str) -> String {
    unique_tag(inbounds, preferred, fallback_prefix)
}

pub(super) fn outbound_type(outbound: &Value) -> Option<&str> {
    outbound.get("type").and_then(Value::as_str)
}

pub(super) fn outbound_tag(outbound: &Value) -> Option<&str> {
    outbound
        .get("tag")
        .and_then(Value::as_str)
        .filter(|t| !t.trim().is_empty())
}

pub(super) fn find_clash_mode_in_rule(rule: &Value, expected_mode: &str) -> Option<String> {
    if let Some(mode) = rule.get("clash_mode").and_then(Value::as_str) {
        if mode.eq_ignore_ascii_case(expected_mode) {
            return Some(mode.to_string());
        }
    }
    if let Some(sub_rules) = rule.get("rules").and_then(Value::as_array) {
        for sub in sub_rules {
            if let Some(found) = find_clash_mode_in_rule(sub, expected_mode) {
                return Some(found);
            }
        }
    }
    None
}

pub(super) fn find_clash_mode_in_rules(rules: &[Value], expected_mode: &str) -> Option<String> {
    for rule in rules {
        if let Some(found) = find_clash_mode_in_rule(rule, expected_mode) {
            return Some(found);
        }
    }
    None
}

pub(super) fn is_dns_protocol_rule(rule: &Value) -> bool {
    match rule.get("protocol") {
        Some(Value::String(p)) => p.eq_ignore_ascii_case("dns"),
        Some(Value::Array(items)) => {
            !items.is_empty()
                && items
                    .iter()
                    .all(|item| item.as_str().is_some_and(|p| p.eq_ignore_ascii_case("dns")))
        }
        _ => false,
    }
}

/// Identifies leading infrastructure rules (sniff, DNS hijack/resolve, LAN/private IP bypass)
/// that must remain ahead of injected `clash_mode` rules so DNS and local network access keep
/// working in Global and Direct modes.
pub(crate) fn is_leading_infra_rule(rule: &Value) -> bool {
    let Some(obj) = rule.as_object() else {
        return false;
    };
    if obj.contains_key("clash_mode") {
        return false;
    }
    if let Some(action) = obj.get("action").and_then(Value::as_str) {
        if matches!(action, "sniff" | "hijack-dns" | "resolve") {
            return true;
        }
    }
    if is_dns_protocol_rule(rule) {
        return true;
    }
    if obj.get("ip_is_private").and_then(Value::as_bool) == Some(true)
        && !obj.contains_key("domain")
        && !obj.contains_key("domain_suffix")
        && !obj.contains_key("domain_keyword")
        && !obj.contains_key("rule_set")
    {
        return true;
    }
    false
}

pub(super) fn ensure_direct_outbound(outbounds: &mut Vec<Value>) -> String {
    if let Some(existing_tag) = outbounds
        .iter()
        .find(|ob| outbound_type(ob) == Some("direct"))
        .and_then(outbound_tag)
    {
        return existing_tag.to_string();
    }
    let tag = unique_tag(outbounds, "direct", "singland-direct");
    outbounds.push(json!({
        "type": "direct",
        "tag": tag,
    }));
    tag
}

pub(super) fn ensure_global_outbound(
    outbounds: &mut Vec<Value>,
    route_final: Option<&str>,
    direct_tag: &str,
) -> String {
    if outbounds
        .iter()
        .any(|ob| outbound_tag(ob) == Some("GLOBAL"))
    {
        return "GLOBAL".to_string();
    }

    let mut candidates: Vec<String> = Vec::new();
    let mut first_selector: Option<String> = None;
    let mut first_urltest: Option<String> = None;

    for ob in outbounds.iter() {
        let Some(tag) = outbound_tag(ob) else {
            continue;
        };
        if tag == "GLOBAL" {
            continue;
        }
        let kind = outbound_type(ob).unwrap_or("");
        if matches!(kind, "direct" | "block" | "dns") {
            continue;
        }
        if !candidates.iter().any(|existing| existing == tag) {
            if kind == "selector" && first_selector.is_none() {
                first_selector = Some(tag.to_string());
            } else if kind == "urltest" && first_urltest.is_none() {
                first_urltest = Some(tag.to_string());
            }
            candidates.push(tag.to_string());
        }
    }

    let preferred_default = route_final
        .filter(|final_tag| candidates.iter().any(|c| c == final_tag))
        .map(str::to_string)
        .or(first_selector)
        .or(first_urltest)
        .or_else(|| candidates.first().cloned())
        .unwrap_or_else(|| direct_tag.to_string());

    if !candidates.iter().any(|c| c == direct_tag) {
        candidates.push(direct_tag.to_string());
    }

    outbounds.push(json!({
        "type": "selector",
        "tag": "GLOBAL",
        "outbounds": candidates,
        "default": preferred_default,
    }));
    "GLOBAL".to_string()
}

/// Ensures the runtime sing-box configuration supports `rule`, `global`, and `direct` Clash
/// modes without modifying the user's original profile on disk:
/// - Sets `experimental.clash_api.default_mode` to the persisted mode (reusing existing case
///   when the profile already declares matching `clash_mode` rules).
/// - Injects `clash_mode: "direct"` and `clash_mode: "global"` route rules (along with a
///   `direct` outbound and selectable `GLOBAL` outbound if missing) after leading protocol/DNS
///   infrastructure rules.
/// - When starting in `global` or `direct` mode, registers `"rule"` in sing-box's Clash API
///   `mode-list` via a non-matching logical rule so live switching back to `rule` always works.
pub(super) fn apply_proxy_mode_to_root(root_obj: &mut Map<String, Value>, mode: &str) {
    let normalized_mode = normalize_proxy_mode(mode).unwrap_or(DEFAULT_PROXY_MODE);

    let mut outbounds: Vec<Value> = match root_obj.remove("outbounds") {
        Some(Value::Array(items)) => items,
        _ => Vec::new(),
    };

    let dns_has_rule_mode = root_obj
        .get("dns")
        .and_then(|d| d.get("rules"))
        .and_then(Value::as_array)
        .and_then(|rules| find_clash_mode_in_rules(rules, "rule"))
        .is_some();

    let route_val = root_obj
        .entry("route".to_string())
        .or_insert_with(|| Value::Object(Map::new()));
    if !route_val.is_object() {
        *route_val = Value::Object(Map::new());
    }
    let route_obj = route_val.as_object_mut().expect("route is object");

    let route_final = route_obj
        .get("final")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    let mut rules: Vec<Value> = match route_obj.remove("rules") {
        Some(Value::Array(items)) => items,
        _ => Vec::new(),
    };

    let existing_direct_literal = find_clash_mode_in_rules(&rules, "direct");
    let existing_global_literal = find_clash_mode_in_rules(&rules, "global");
    let existing_rule_literal = find_clash_mode_in_rules(&rules, "rule");

    let need_direct_outbound = existing_direct_literal.is_none()
        || existing_global_literal.is_none()
        || (normalized_mode != "rule" && existing_rule_literal.is_none() && !dns_has_rule_mode);

    let direct_tag = if need_direct_outbound {
        Some(ensure_direct_outbound(&mut outbounds))
    } else {
        None
    };

    let mut insert_idx = 0usize;
    while insert_idx < rules.len() && is_leading_infra_rule(&rules[insert_idx]) {
        insert_idx += 1;
    }

    if existing_direct_literal.is_none() {
        let tag = direct_tag.as_deref().expect("direct outbound ensured");
        rules.insert(
            insert_idx,
            json!({
                "clash_mode": "direct",
                "outbound": tag,
            }),
        );
        insert_idx += 1;
    }

    if existing_global_literal.is_none() {
        let tag = direct_tag.as_deref().expect("direct outbound ensured");
        let global_tag = ensure_global_outbound(&mut outbounds, route_final.as_deref(), tag);
        rules.insert(
            insert_idx,
            json!({
                "clash_mode": "global",
                "outbound": global_tag,
            }),
        );
    }

    if normalized_mode != "rule" && existing_rule_literal.is_none() && !dns_has_rule_mode {
        let tag = direct_tag.as_deref().expect("direct outbound ensured");
        let direct_literal = existing_direct_literal.as_deref().unwrap_or("direct");
        // Contradictory AND rule: never matches any traffic, but ensures sing-box registers
        // "rule" in Clash API `mode-list` when `default_mode` is "global" or "direct".
        rules.push(json!({
            "type": "logical",
            "mode": "and",
            "rules": [
                { "clash_mode": "rule" },
                { "clash_mode": direct_literal }
            ],
            "outbound": tag,
        }));
    }

    route_obj.insert("rules".to_string(), Value::Array(rules));
    root_obj.insert("outbounds".to_string(), Value::Array(outbounds));

    let effective_default_mode = match normalized_mode {
        "direct" => existing_direct_literal.as_deref().unwrap_or("direct"),
        "global" => existing_global_literal.as_deref().unwrap_or("global"),
        _ => existing_rule_literal.as_deref().unwrap_or("rule"),
    };

    let experimental = root_obj
        .entry("experimental".to_string())
        .or_insert_with(|| Value::Object(Map::new()));
    if !experimental.is_object() {
        *experimental = Value::Object(Map::new());
    }
    let exp_obj = experimental.as_object_mut().expect("experimental is object");

    let clash_api = exp_obj
        .entry("clash_api".to_string())
        .or_insert_with(|| Value::Object(Map::new()));
    if !clash_api.is_object() {
        *clash_api = Value::Object(Map::new());
    }
    let clash_obj = clash_api.as_object_mut().expect("clash_api is object");
    clash_obj.insert(
        "default_mode".to_string(),
        Value::String(effective_default_mode.to_string()),
    );
}

/// Applies the user's persisted proxy & TUN settings onto a raw sing-box JSON profile,
/// returning the effective runtime JSON without modifying the original profile on disk.
///
/// The UI settings always take full ownership of local proxy port, LAN listening address,
/// system proxy toggle, and TUN inbound settings so switching profiles preserves the user's
/// configuration seamlessly.
pub fn apply_proxy_settings_to_value(
    root: &mut Value,
    settings: &ProxySettings,
) -> Result<(), String> {
    settings.validate()?;

    let root_obj = root
        .as_object_mut()
        .ok_or_else(|| "sing-box configuration root must be a JSON object".to_string())?;

    let mut inbounds: Vec<Value> = match root_obj.remove("inbounds") {
        Some(Value::Array(items)) => items,
        _ => Vec::new(),
    };

    let target_listen = if settings.allow_lan {
        "0.0.0.0"
    } else {
        "127.0.0.1"
    };

    // 1. Apply local mixed proxy settings (port, allow_lan, system_proxy).
    let primary_mixed_idx = inbounds
        .iter()
        .position(|item| inbound_type(item) == Some("mixed") && item.is_object());

    let primary_idx = match primary_mixed_idx {
        Some(idx) => {
            let obj = inbounds[idx].as_object_mut().expect("verified object");
            if obj.get("tag").and_then(Value::as_str).is_none_or(str::is_empty) {
                obj.insert("tag".to_string(), Value::String("mixed-in".to_string()));
            }
            obj.insert(
                "listen".to_string(),
                Value::String(target_listen.to_string()),
            );
            obj.insert(
                "listen_port".to_string(),
                Value::Number(serde_json::Number::from(settings.port)),
            );
            // OS system proxy (with automatic bypass/ignore addresses) is managed directly by
            // Singland in the user session so sing-box does not overwrite ProxyOverride or fail
            // under the privileged background service.
            obj.insert("set_system_proxy".to_string(), Value::Bool(false));
            idx
        }
        None => {
            let tag = unique_inbound_tag(&inbounds, "mixed-in", "singland-mixed-in");
            inbounds.insert(
                0,
                json!({
                    "type": "mixed",
                    "tag": tag,
                    "listen": target_listen,
                    "listen_port": settings.port,
                    "set_system_proxy": false,
                }),
            );
            0
        }
    };

    // Reconcile other local proxy inbounds so they don't collide on the same port or fight
    // over OS system proxy / LAN exposure.
    let mut reconciled_inbounds = Vec::with_capacity(inbounds.len());
    for (idx, mut inbound) in inbounds.into_iter().enumerate() {
        if idx == primary_idx {
            reconciled_inbounds.push(inbound);
            continue;
        }

        let kind = inbound_type(&inbound).map(str::to_string);
        if matches!(kind.as_deref(), Some("mixed" | "http" | "socks")) {
            if inbound_listen_port(&inbound) == Some(settings.port) {
                // Drop conflicting listener on the managed proxy port.
                continue;
            }
            if let Some(obj) = inbound.as_object_mut() {
                obj.insert(
                    "listen".to_string(),
                    Value::String(target_listen.to_string()),
                );
                if matches!(kind.as_deref(), Some("mixed" | "http"))
                    && obj.contains_key("set_system_proxy")
                {
                    obj.insert("set_system_proxy".to_string(), Value::Bool(false));
                }
            }
        }
        reconciled_inbounds.push(inbound);
    }

    // 2. Apply TUN mode settings.
    if !settings.tun.enabled {
        reconciled_inbounds.retain(|item| inbound_type(item) != Some("tun"));
    } else {
        let mut kept_tun = false;
        let mut next_inbounds = Vec::with_capacity(reconciled_inbounds.len() + 1);

        for mut inbound in reconciled_inbounds {
            if inbound_type(&inbound) == Some("tun") {
                if kept_tun {
                    // Avoid duplicate TUN interfaces from the original profile.
                    continue;
                }
                if let Some(obj) = inbound.as_object_mut() {
                    if obj.get("tag").and_then(Value::as_str).is_none_or(str::is_empty) {
                        obj.insert("tag".to_string(), Value::String("tun-in".to_string()));
                    }
                    let has_address = obj.contains_key("address")
                        || obj.contains_key("inet4_address")
                        || obj.contains_key("inet6_address");
                    if !has_address {
                        obj.insert(
                            "address".to_string(),
                            json!(["172.19.0.1/30", "fdfe:dcba:9876::1/126"]),
                        );
                    }
                    obj.insert(
                        "mtu".to_string(),
                        Value::Number(serde_json::Number::from(settings.tun.mtu)),
                    );
                    obj.insert("auto_route".to_string(), Value::Bool(true));
                    obj.insert(
                        "strict_route".to_string(),
                        Value::Bool(settings.tun.strict_route),
                    );
                    obj.insert(
                        "stack".to_string(),
                        Value::String(settings.tun.stack.clone()),
                    );
                    kept_tun = true;
                    next_inbounds.push(inbound);
                }
            } else {
                next_inbounds.push(inbound);
            }
        }

        if !kept_tun {
            let tag = unique_inbound_tag(&next_inbounds, "tun-in", "singland-tun-in");
            next_inbounds.push(json!({
                "type": "tun",
                "tag": tag,
                "address": ["172.19.0.1/30", "fdfe:dcba:9876::1/126"],
                "mtu": settings.tun.mtu,
                "auto_route": true,
                "strict_route": settings.tun.strict_route,
                "stack": settings.tun.stack,
            }));
        }

        reconciled_inbounds = next_inbounds;

        // Ensure outbound traffic does not loop back into TUN when no explicit default_interface
        // is configured on the profile.
        let route = root_obj
            .entry("route".to_string())
            .or_insert_with(|| Value::Object(Map::new()));
        if let Some(route_obj) = route.as_object_mut() {
            let has_default_interface = route_obj
                .get("default_interface")
                .and_then(Value::as_str)
                .is_some_and(|s| !s.trim().is_empty());
            if !has_default_interface {
                route_obj.insert("auto_detect_interface".to_string(), Value::Bool(true));
            }
        }
    }

    root_obj.insert("inbounds".to_string(), Value::Array(reconciled_inbounds));

    // 3. Apply proxy routing mode (rule / global / direct) and ensure compatible clash_mode rules.
    apply_proxy_mode_to_root(root_obj, &settings.mode);

    // 4. Enable process discovery by default so Connections ("By App") and process quick rules
    //    populate process metadata out of the box, while respecting an explicit `find_process: false`.
    if let Some(route_obj) = root_obj.get_mut("route").and_then(Value::as_object_mut) {
        if route_obj.get("find_process").and_then(Value::as_bool).is_none() {
            route_obj.insert("find_process".to_string(), Value::Bool(true));
        }
    }

    Ok(())
}

pub fn apply_proxy_settings_to_config(
    raw_config_json: &str,
    settings: &ProxySettings,
) -> Result<String, String> {
    let mut root: Value = serde_json::from_str(raw_config_json)
        .map_err(|e| format!("Invalid sing-box JSON config: {e}"))?;
    apply_proxy_settings_to_value(&mut root, settings)?;
    serde_json::to_string_pretty(&root).map_err(|e| e.to_string())
}

