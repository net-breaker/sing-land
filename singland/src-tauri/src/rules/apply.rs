#[allow(unused_imports)]
use super::*;

pub fn load_custom_rules(settings: &SettingsManager) -> Vec<CustomRule> {
    let Some(value) = settings.get_value(CUSTOM_RULES_KEY) else {
        return Vec::new();
    };
    let Ok(raw_rules) = serde_json::from_value::<Vec<CustomRule>>(value) else {
        return Vec::new();
    };
    raw_rules
        .into_iter()
        .filter_map(|rule| rule.normalized().ok())
        .collect()
}

pub fn persist_custom_rules(
    settings: &SettingsManager,
    rules: &[CustomRule],
) -> Result<Vec<CustomRule>, String> {
    let mut normalized = Vec::with_capacity(rules.len());
    let mut seen_ids = HashSet::new();
    for rule in rules {
        let item = rule.normalized()?;
        if !seen_ids.insert(item.id.clone()) {
            return Err(format!("Duplicate custom rule ID '{}'", item.id));
        }
        normalized.push(item);
    }

    let value = serde_json::to_value(&normalized).map_err(|e| e.to_string())?;
    settings.set(CUSTOM_RULES_KEY, value)?;
    Ok(normalized)
}

pub(super) fn is_clash_mode_only_rule(rule: &Value) -> bool {
    let Some(obj) = rule.as_object() else {
        return false;
    };
    obj.get("clash_mode").and_then(Value::as_str).is_some()
        && !obj.contains_key("domain")
        && !obj.contains_key("domain_suffix")
        && !obj.contains_key("domain_keyword")
        && !obj.contains_key("domain_regex")
        && !obj.contains_key("ip_cidr")
        && !obj.contains_key("source_ip_cidr")
        && !obj.contains_key("rule_set")
        && !obj.contains_key("port")
        && !obj.contains_key("process_name")
        && !obj.contains_key("process_path")
}

pub(super) fn resolve_outbound_tag(
    requested: &str,
    exact_tags: &HashSet<String>,
    lower_to_exact: &HashMap<String, String>,
    direct_tag: Option<&str>,
) -> Option<String> {
    if exact_tags.contains(requested) {
        return Some(requested.to_string());
    }
    let lower = requested.to_ascii_lowercase();
    if lower == "direct" {
        if let Some(tag) = direct_tag {
            return Some(tag.to_string());
        }
    }
    lower_to_exact.get(&lower).cloned()
}

/// Injects enabled user custom rules into the runtime sing-box configuration JSON without
/// altering the user's original profile file on disk.
///
/// Rules are placed immediately after leading infrastructure rules (sniff, DNS hijack, private IP)
/// and Clash mode override rules (`clash_mode: direct` / `clash_mode: global`), so Global/Direct
/// modes continue to take effect while custom rules take top priority in Rule mode.
pub fn apply_custom_rules_to_value(
    root: &mut Value,
    custom_rules: &[CustomRule],
) -> Result<(), String> {
    let enabled_rules: Vec<&CustomRule> = custom_rules.iter().filter(|r| r.enabled).collect();
    if enabled_rules.is_empty() {
        return Ok(());
    }

    let root_obj = root
        .as_object_mut()
        .ok_or_else(|| "sing-box configuration root must be a JSON object".to_string())?;

    let mut exact_outbounds = HashSet::new();
    let mut lower_outbounds = HashMap::new();
    let mut direct_outbound_tag: Option<String> = None;

    if let Some(outbounds) = root_obj.get("outbounds").and_then(Value::as_array) {
        for ob in outbounds {
            let Some(tag) = ob
                .get("tag")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
            else {
                continue;
            };
            exact_outbounds.insert(tag.to_string());
            lower_outbounds
                .entry(tag.to_ascii_lowercase())
                .or_insert_with(|| tag.to_string());
            if direct_outbound_tag.is_none()
                && ob.get("type").and_then(Value::as_str) == Some("direct")
            {
                direct_outbound_tag = Some(tag.to_string());
            }
        }
    }

    if let Some(endpoints) = root_obj.get("endpoints").and_then(Value::as_array) {
        for ep in endpoints {
            let Some(tag) = ep
                .get("tag")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
            else {
                continue;
            };
            exact_outbounds.insert(tag.to_string());
            lower_outbounds
                .entry(tag.to_ascii_lowercase())
                .or_insert_with(|| tag.to_string());
        }
    }

    let mut available_rule_sets = HashSet::new();
    if let Some(rule_sets) = root_obj
        .get("route")
        .and_then(|r| r.get("rule_set"))
        .and_then(Value::as_array)
    {
        for rs in rule_sets {
            if let Some(tag) = rs
                .get("tag")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                available_rule_sets.insert(tag.to_string());
            }
        }
    }

    let mut injected_rules: Vec<Value> = Vec::with_capacity(enabled_rules.len());

    for raw_rule in enabled_rules {
        let Ok(rule) = raw_rule.normalized() else {
            continue;
        };
        let values = split_rule_values(&rule.value);
        if values.is_empty() {
            continue;
        }

        let mut obj = Map::new();
        match rule.rule_type.as_str() {
            "port" => {
                let mut ports = Vec::with_capacity(values.len());
                let mut valid = true;
                for v in &values {
                    match parse_port_entry(v) {
                        Ok(p) => ports.push(Value::Number(serde_json::Number::from(p))),
                        Err(_) => {
                            valid = false;
                            break;
                        }
                    }
                }
                if !valid || ports.is_empty() {
                    continue;
                }
                obj.insert("port".to_string(), Value::Array(ports));
            }
            "ip_cidr" | "source_ip_cidr" => {
                let mut cidrs = Vec::with_capacity(values.len());
                let mut valid = true;
                for v in &values {
                    match normalize_cidr_entry(v) {
                        Ok(cidr) => cidrs.push(Value::String(cidr)),
                        Err(_) => {
                            valid = false;
                            break;
                        }
                    }
                }
                if !valid || cidrs.is_empty() {
                    continue;
                }
                obj.insert(rule.rule_type.clone(), Value::Array(cidrs));
            }
            "rule_set" => {
                let missing: Vec<&String> = values
                    .iter()
                    .filter(|tag| !available_rule_sets.contains(*tag))
                    .collect();
                if !missing.is_empty() {
                    tracing::warn!(
                        category = "CustomRules",
                        "Skipping custom rule '{}' because rule_set {:?} is not defined in the active profile",
                        rule.id,
                        missing
                    );
                    continue;
                }
                obj.insert(
                    "rule_set".to_string(),
                    Value::Array(values.into_iter().map(Value::String).collect()),
                );
            }
            other => {
                obj.insert(
                    other.to_string(),
                    Value::Array(values.into_iter().map(Value::String).collect()),
                );
            }
        }

        if rule.invert {
            obj.insert("invert".to_string(), Value::Bool(true));
        }

        if rule.action == "reject" {
            obj.insert("action".to_string(), Value::String("reject".to_string()));
        } else {
            let Some(resolved_tag) = resolve_outbound_tag(
                &rule.outbound,
                &exact_outbounds,
                &lower_outbounds,
                direct_outbound_tag.as_deref(),
            ) else {
                tracing::warn!(
                    category = "CustomRules",
                    "Skipping custom rule '{}' because outbound '{}' does not exist in the active profile",
                    rule.id,
                    rule.outbound
                );
                continue;
            };
            obj.insert("outbound".to_string(), Value::String(resolved_tag));
        }

        injected_rules.push(Value::Object(obj));
    }

    if injected_rules.is_empty() {
        return Ok(());
    }

    let route_val = root_obj
        .entry("route".to_string())
        .or_insert_with(|| Value::Object(Map::new()));
    if !route_val.is_object() {
        *route_val = Value::Object(Map::new());
    }
    let route_obj = route_val.as_object_mut().expect("route is object");

    let mut rules: Vec<Value> = match route_obj.remove("rules") {
        Some(Value::Array(items)) => items,
        _ => Vec::new(),
    };

    let mut insert_idx = 0usize;
    while insert_idx < rules.len()
        && (is_leading_infra_rule(&rules[insert_idx]) || is_clash_mode_only_rule(&rules[insert_idx]))
    {
        insert_idx += 1;
    }

    rules.splice(insert_idx..insert_idx, injected_rules);
    route_obj.insert("rules".to_string(), Value::Array(rules));

    Ok(())
}

pub fn apply_custom_rules_to_config(
    config_json: &str,
    custom_rules: &[CustomRule],
) -> Result<String, String> {
    if !custom_rules.iter().any(|r| r.enabled) {
        return Ok(config_json.to_string());
    }
    let mut root: Value = serde_json::from_str(config_json)
        .map_err(|e| format!("Invalid sing-box JSON config: {e}"))?;
    apply_custom_rules_to_value(&mut root, custom_rules)?;
    serde_json::to_string_pretty(&root).map_err(|e| e.to_string())
}

