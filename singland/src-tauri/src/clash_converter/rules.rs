use super::yaml_seq;
use serde_json::{json, Map, Value as JsonValue};
use serde_yaml_ng::{Mapping as YamlMap, Value as YamlValue};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::net::IpAddr;

const MAX_LOGICAL_DEPTH: usize = 16;

#[derive(Debug, Default)]
pub(crate) struct RouteConversionOutput {
    pub rules: Vec<JsonValue>,
    pub rule_sets: Vec<JsonValue>,
    pub final_outbound: String,
    pub converted_rules: usize,
    pub skipped_rules: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum RuleTarget {
    Outbound(String),
    Reject { drop: bool },
}

fn resolve_rule_target(
    raw_target: &str,
    valid_tags: &HashSet<String>,
    reject_aliases: &HashMap<String, Option<String>>,
) -> Option<RuleTarget> {
    let trimmed = raw_target.trim();
    if trimmed.is_empty() {
        return None;
    }
    let upper = trimmed.to_ascii_uppercase();
    match upper.as_str() {
        "DIRECT" | "COMPATIBLE" => return Some(RuleTarget::Outbound("direct".to_string())),
        "REJECT" => return Some(RuleTarget::Reject { drop: false }),
        "REJECT-DROP" => return Some(RuleTarget::Reject { drop: true }),
        "PASS" => return None,
        _ => {}
    }
    if let Some(method) = reject_aliases.get(trimmed) {
        return Some(RuleTarget::Reject {
            drop: method.as_deref() == Some("drop"),
        });
    }
    if valid_tags.contains(trimmed) {
        return Some(RuleTarget::Outbound(trimmed.to_string()));
    }
    None
}

fn apply_target(rule: &mut Map<String, JsonValue>, target: &RuleTarget) {
    match target {
        RuleTarget::Outbound(tag) => {
            rule.insert("outbound".to_string(), json!(tag));
        }
        RuleTarget::Reject { drop } => {
            rule.insert("action".to_string(), json!("reject"));
            if *drop {
                rule.insert("method".to_string(), json!("drop"));
            }
        }
    }
}

fn normalize_cidr(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if let Some((ip_str, prefix_str)) = trimmed.split_once('/') {
        let ip: IpAddr = ip_str.parse().ok()?;
        let prefix: u8 = prefix_str.parse().ok()?;
        let max_prefix = if ip.is_ipv4() { 32 } else { 128 };
        if prefix <= max_prefix {
            Some(format!("{ip}/{prefix}"))
        } else {
            None
        }
    } else {
        let ip: IpAddr = trimmed.parse().ok()?;
        let prefix = if ip.is_ipv4() { 32 } else { 128 };
        Some(format!("{ip}/{prefix}"))
    }
}

fn parse_port_spec(payload: &str) -> (Vec<u16>, Vec<String>) {
    let mut ports = Vec::new();
    let mut ranges = Vec::new();
    for seg in payload.split('/') {
        let s = seg.trim();
        if s.is_empty() {
            continue;
        }
        if let Some((a, b)) = s.split_once('-').or_else(|| s.split_once(':')) {
            if let (Ok(start), Ok(end)) = (a.trim().parse::<u16>(), b.trim().parse::<u16>()) {
                if start > 0 && end >= start {
                    ranges.push(format!("{start}:{end}"));
                }
            }
        } else if let Ok(p) = s.parse::<u16>() {
            if p > 0 {
                ports.push(p);
            }
        }
    }
    (ports, ranges)
}

fn sanitize_rule_set_stem(raw: &str) -> String {
    raw.trim()
        .to_ascii_lowercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        .collect()
}

/// Splits a top-level Clash rule string respecting parenthesized expressions in `AND`/`OR`/`NOT`.
fn split_top_level_commas(input: &str) -> Vec<&str> {
    let mut parts = Vec::with_capacity(4);
    let mut depth = 0usize;
    let mut start = 0usize;
    for (idx, ch) in input.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                parts.push(input[start..idx].trim());
                start = idx + 1;
            }
            _ => {}
        }
    }
    parts.push(input[start..].trim());
    parts
}

/// Parses a Clash match condition (without target) into a sing-box rule condition Map.
fn parse_condition(
    rule_type_upper: &str,
    payload: &str,
    geoip_tags: &mut BTreeSet<String>,
    geosite_tags: &mut BTreeSet<String>,
    depth: usize,
) -> Result<Map<String, JsonValue>, String> {
    if depth > MAX_LOGICAL_DEPTH {
        return Err("logical rule nesting limit exceeded".to_string());
    }

    let mut cond = Map::new();
    match rule_type_upper {
        "DOMAIN" => {
            if payload.is_empty() {
                return Err("empty DOMAIN payload".to_string());
            }
            cond.insert("domain".to_string(), json!([payload]));
        }
        "DOMAIN-SUFFIX" => {
            if payload.is_empty() {
                return Err("empty DOMAIN-SUFFIX payload".to_string());
            }
            cond.insert("domain_suffix".to_string(), json!([payload]));
        }
        "DOMAIN-KEYWORD" => {
            if payload.is_empty() {
                return Err("empty DOMAIN-KEYWORD payload".to_string());
            }
            cond.insert("domain_keyword".to_string(), json!([payload]));
        }
        "DOMAIN-REGEX" => {
            if payload.is_empty() {
                return Err("empty DOMAIN-REGEX payload".to_string());
            }
            cond.insert("domain_regex".to_string(), json!([payload]));
        }
        "IP-CIDR" | "IP-CIDR6" => {
            let cidr = normalize_cidr(payload)
                .ok_or_else(|| format!("invalid CIDR '{payload}'"))?;
            cond.insert("ip_cidr".to_string(), json!([cidr]));
        }
        "SRC-IP-CIDR" => {
            let cidr = normalize_cidr(payload)
                .ok_or_else(|| format!("invalid source CIDR '{payload}'"))?;
            cond.insert("source_ip_cidr".to_string(), json!([cidr]));
        }
        "DST-PORT" => {
            let (ports, ranges) = parse_port_spec(payload);
            if ports.is_empty() && ranges.is_empty() {
                return Err(format!("invalid DST-PORT '{payload}'"));
            }
            if !ports.is_empty() {
                cond.insert("port".to_string(), json!(ports));
            }
            if !ranges.is_empty() {
                cond.insert("port_range".to_string(), json!(ranges));
            }
        }
        "SRC-PORT" => {
            let (ports, ranges) = parse_port_spec(payload);
            if ports.is_empty() && ranges.is_empty() {
                return Err(format!("invalid SRC-PORT '{payload}'"));
            }
            if !ports.is_empty() {
                cond.insert("source_port".to_string(), json!(ports));
            }
            if !ranges.is_empty() {
                cond.insert("source_port_range".to_string(), json!(ranges));
            }
        }
        "PROCESS-NAME" => {
            if payload.is_empty() {
                return Err("empty PROCESS-NAME payload".to_string());
            }
            cond.insert("process_name".to_string(), json!([payload]));
        }
        "PROCESS-PATH" => {
            if payload.is_empty() {
                return Err("empty PROCESS-PATH payload".to_string());
            }
            cond.insert("process_path".to_string(), json!([payload]));
        }
        "NETWORK" => {
            let net = payload.to_ascii_lowercase();
            if net != "tcp" && net != "udp" {
                return Err(format!("unsupported NETWORK '{payload}'"));
            }
            cond.insert("network".to_string(), json!([net]));
        }
        "GEOIP" => {
            let upper = payload.to_ascii_uppercase();
            if upper == "LAN" || upper == "PRIVATE" {
                cond.insert("ip_is_private".to_string(), json!(true));
            } else {
                let stem = sanitize_rule_set_stem(payload);
                if stem.is_empty() {
                    return Err(format!("invalid GEOIP code '{payload}'"));
                }
                let tag = format!("geoip-{stem}");
                geoip_tags.insert(stem);
                cond.insert("rule_set".to_string(), json!([tag]));
            }
        }
        "GEOSITE" => {
            let stem = sanitize_rule_set_stem(payload);
            if stem.is_empty() {
                return Err(format!("invalid GEOSITE name '{payload}'"));
            }
            let tag = format!("geosite-{stem}");
            geosite_tags.insert(stem);
            cond.insert("rule_set".to_string(), json!([tag]));
        }
        "AND" | "OR" | "NOT" => {
            let inner = payload
                .trim()
                .strip_prefix('(')
                .and_then(|s| s.strip_suffix(')'))
                .ok_or_else(|| format!("malformed {rule_type_upper} expression '{payload}'"))?;

            if rule_type_upper == "NOT" {
                let sub_inner = inner
                    .trim()
                    .strip_prefix('(')
                    .and_then(|s| s.strip_suffix(')'))
                    .unwrap_or(inner);
                let sub_parts = split_top_level_commas(sub_inner);
                if sub_parts.len() < 2 {
                    return Err(format!("malformed NOT sub-rule '{sub_inner}'"));
                }
                let mut sub = parse_condition(
                    &sub_parts[0].to_ascii_uppercase(),
                    sub_parts[1],
                    geoip_tags,
                    geosite_tags,
                    depth + 1,
                )?;
                sub.insert("invert".to_string(), json!(true));
                return Ok(sub);
            }

            let sub_items = split_top_level_commas(inner);
            let mut sub_rules = Vec::new();
            for sub_raw in sub_items {
                let trimmed = sub_raw
                    .trim()
                    .strip_prefix('(')
                    .and_then(|s| s.strip_suffix(')'))
                    .unwrap_or(sub_raw.trim());
                let sub_parts = split_top_level_commas(trimmed);
                if sub_parts.len() < 2 {
                    return Err(format!("malformed sub-rule '{trimmed}'"));
                }
                let sub_cond = parse_condition(
                    &sub_parts[0].to_ascii_uppercase(),
                    sub_parts[1],
                    geoip_tags,
                    geosite_tags,
                    depth + 1,
                )?;
                sub_rules.push(JsonValue::Object(sub_cond));
            }
            if sub_rules.is_empty() {
                return Err(format!("empty {rule_type_upper} sub-rules"));
            }
            cond.insert("type".to_string(), json!("logical"));
            cond.insert("mode".to_string(), json!(rule_type_upper.to_ascii_lowercase()));
            cond.insert("rules".to_string(), JsonValue::Array(sub_rules));
        }
        other => {
            return Err(format!("unsupported rule type '{other}'"));
        }
    }
    Ok(cond)
}

#[derive(Debug, PartialEq, Eq, Hash)]
enum MergeValueKey {
    Str(String),
    Port(u16),
}

/// O(1) streaming batch accumulator for consolidating consecutive simple rules with the same
/// matcher key and target/action while preserving exact rule evaluation order.
struct ActiveMergeBatch {
    key: &'static str,
    target: RuleTarget,
    seen: HashSet<MergeValueKey>,
    values: Vec<JsonValue>,
}

impl ActiveMergeBatch {
    fn new(key: &'static str, target: RuleTarget) -> Self {
        Self {
            key,
            target,
            seen: HashSet::new(),
            values: Vec::new(),
        }
    }

    fn push_str(&mut self, value: String) {
        if self.seen.insert(MergeValueKey::Str(value.clone())) {
            self.values.push(JsonValue::String(value));
        }
    }

    fn push_port(&mut self, port: u16) {
        if self.seen.insert(MergeValueKey::Port(port)) {
            self.values.push(json!(port));
        }
    }

    fn flush_into(self, rules: &mut Vec<JsonValue>) {
        if self.values.is_empty() {
            return;
        }
        let mut obj = Map::new();
        obj.insert(self.key.to_string(), JsonValue::Array(self.values));
        apply_target(&mut obj, &self.target);
        rules.push(JsonValue::Object(obj));
    }
}

fn flush_batch(batch: &mut Option<ActiveMergeBatch>, rules: &mut Vec<JsonValue>) {
    if let Some(active) = batch.take() {
        active.flush_into(rules);
    }
}

fn push_string_batch(
    batch: &mut Option<ActiveMergeBatch>,
    rules: &mut Vec<JsonValue>,
    key: &'static str,
    target: RuleTarget,
    value: String,
) {
    let matches_active = batch
        .as_ref()
        .is_some_and(|b| b.key == key && b.target == target);
    if !matches_active {
        flush_batch(batch, rules);
        *batch = Some(ActiveMergeBatch::new(key, target));
    }
    if let Some(active) = batch.as_mut() {
        active.push_str(value);
    }
}

fn push_ports_batch(
    batch: &mut Option<ActiveMergeBatch>,
    rules: &mut Vec<JsonValue>,
    key: &'static str,
    target: RuleTarget,
    ports: Vec<u16>,
) {
    let matches_active = batch
        .as_ref()
        .is_some_and(|b| b.key == key && b.target == target);
    if !matches_active {
        flush_batch(batch, rules);
        *batch = Some(ActiveMergeBatch::new(key, target));
    }
    if let Some(active) = batch.as_mut() {
        for p in ports {
            active.push_port(p);
        }
    }
}

fn push_strings_batch(
    batch: &mut Option<ActiveMergeBatch>,
    rules: &mut Vec<JsonValue>,
    key: &'static str,
    target: RuleTarget,
    items: Vec<String>,
) {
    let matches_active = batch
        .as_ref()
        .is_some_and(|b| b.key == key && b.target == target);
    if !matches_active {
        flush_batch(batch, rules);
        *batch = Some(ActiveMergeBatch::new(key, target));
    }
    if let Some(active) = batch.as_mut() {
        for item in items {
            active.push_str(item);
        }
    }
}

pub(crate) fn convert_rules(
    root: &YamlMap,
    valid_tags: &HashSet<String>,
    reject_aliases: &HashMap<String, Option<String>>,
    primary_proxy_tag: Option<&str>,
    warnings: &mut Vec<String>,
) -> RouteConversionOutput {
    let mut output = RouteConversionOutput::default();
    let mut rules: Vec<JsonValue> = vec![
        json!({ "action": "sniff" }),
        json!({ "protocol": "dns", "action": "hijack-dns" }),
    ];

    let mut geoip_tags: BTreeSet<String> = BTreeSet::new();
    let mut geosite_tags: BTreeSet<String> = BTreeSet::new();
    let mut skipped_by_type: HashMap<String, usize> = HashMap::new();
    let mut final_outbound: Option<String> = None;
    let mut final_reject_drop: Option<bool> = None;
    let mut active_batch: Option<ActiveMergeBatch> = None;

    if let Some(raw_rules) = yaml_seq(root, "rules") {
        for item in raw_rules {
            let Some(raw_line) = (match item {
                YamlValue::String(s) => Some(s.as_str()),
                _ => None,
            }) else {
                continue;
            };

            let trimmed = raw_line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            let parts = split_top_level_commas(trimmed);
            if parts.len() < 2 {
                output.skipped_rules += 1;
                continue;
            }

            let rule_type = parts[0].to_ascii_uppercase();
            if rule_type == "MATCH" || rule_type == "FINAL" {
                let target_raw = parts[1];
                match resolve_rule_target(target_raw, valid_tags, reject_aliases) {
                    Some(RuleTarget::Outbound(tag)) => {
                        final_outbound = Some(tag);
                        final_reject_drop = None;
                    }
                    Some(RuleTarget::Reject { drop }) => {
                        final_reject_drop = Some(drop);
                    }
                    None => {
                        warnings.push(format!(
                            "MATCH rule target '{target_raw}' was not found; falling back to default outbound"
                        ));
                    }
                }
                output.converted_rules += 1;
                continue;
            }

            if parts.len() < 3 {
                output.skipped_rules += 1;
                continue;
            }

            let payload = parts[1];
            let target_raw = parts[2];

            let Some(target) = resolve_rule_target(target_raw, valid_tags, reject_aliases) else {
                output.skipped_rules += 1;
                *skipped_by_type
                    .entry(format!("missing-target:{target_raw}"))
                    .or_insert(0) += 1;
                continue;
            };

            // Fast O(1) path for common simple rules to avoid per-rule Map/Vec allocations
            match rule_type.as_str() {
                "DOMAIN" if !payload.is_empty() => {
                    push_string_batch(
                        &mut active_batch,
                        &mut rules,
                        "domain",
                        target,
                        payload.to_string(),
                    );
                    output.converted_rules += 1;
                    continue;
                }
                "DOMAIN-SUFFIX" if !payload.is_empty() => {
                    push_string_batch(
                        &mut active_batch,
                        &mut rules,
                        "domain_suffix",
                        target,
                        payload.to_string(),
                    );
                    output.converted_rules += 1;
                    continue;
                }
                "DOMAIN-KEYWORD" if !payload.is_empty() => {
                    push_string_batch(
                        &mut active_batch,
                        &mut rules,
                        "domain_keyword",
                        target,
                        payload.to_string(),
                    );
                    output.converted_rules += 1;
                    continue;
                }
                "DOMAIN-REGEX" if !payload.is_empty() => {
                    push_string_batch(
                        &mut active_batch,
                        &mut rules,
                        "domain_regex",
                        target,
                        payload.to_string(),
                    );
                    output.converted_rules += 1;
                    continue;
                }
                "IP-CIDR" | "IP-CIDR6" => {
                    if let Some(cidr) = normalize_cidr(payload) {
                        push_string_batch(&mut active_batch, &mut rules, "ip_cidr", target, cidr);
                        output.converted_rules += 1;
                    } else {
                        output.skipped_rules += 1;
                        *skipped_by_type.entry(rule_type).or_insert(0) += 1;
                    }
                    continue;
                }
                "SRC-IP-CIDR" => {
                    if let Some(cidr) = normalize_cidr(payload) {
                        push_string_batch(
                            &mut active_batch,
                            &mut rules,
                            "source_ip_cidr",
                            target,
                            cidr,
                        );
                        output.converted_rules += 1;
                    } else {
                        output.skipped_rules += 1;
                        *skipped_by_type.entry(rule_type).or_insert(0) += 1;
                    }
                    continue;
                }
                "PROCESS-NAME" if !payload.is_empty() => {
                    push_string_batch(
                        &mut active_batch,
                        &mut rules,
                        "process_name",
                        target,
                        payload.to_string(),
                    );
                    output.converted_rules += 1;
                    continue;
                }
                "PROCESS-PATH" if !payload.is_empty() => {
                    push_string_batch(
                        &mut active_batch,
                        &mut rules,
                        "process_path",
                        target,
                        payload.to_string(),
                    );
                    output.converted_rules += 1;
                    continue;
                }
                "DST-PORT" => {
                    let (ports, ranges) = parse_port_spec(payload);
                    if ports.is_empty() && ranges.is_empty() {
                        output.skipped_rules += 1;
                        *skipped_by_type.entry(rule_type).or_insert(0) += 1;
                    } else if ranges.is_empty() {
                        push_ports_batch(&mut active_batch, &mut rules, "port", target, ports);
                        output.converted_rules += 1;
                    } else if ports.is_empty() {
                        push_strings_batch(
                            &mut active_batch,
                            &mut rules,
                            "port_range",
                            target,
                            ranges,
                        );
                        output.converted_rules += 1;
                    } else {
                        flush_batch(&mut active_batch, &mut rules);
                        let mut cond = Map::new();
                        cond.insert("port".to_string(), json!(ports));
                        cond.insert("port_range".to_string(), json!(ranges));
                        apply_target(&mut cond, &target);
                        rules.push(JsonValue::Object(cond));
                        output.converted_rules += 1;
                    }
                    continue;
                }
                "SRC-PORT" => {
                    let (ports, ranges) = parse_port_spec(payload);
                    if ports.is_empty() && ranges.is_empty() {
                        output.skipped_rules += 1;
                        *skipped_by_type.entry(rule_type).or_insert(0) += 1;
                    } else if ranges.is_empty() {
                        push_ports_batch(
                            &mut active_batch,
                            &mut rules,
                            "source_port",
                            target,
                            ports,
                        );
                        output.converted_rules += 1;
                    } else if ports.is_empty() {
                        push_strings_batch(
                            &mut active_batch,
                            &mut rules,
                            "source_port_range",
                            target,
                            ranges,
                        );
                        output.converted_rules += 1;
                    } else {
                        flush_batch(&mut active_batch, &mut rules);
                        let mut cond = Map::new();
                        cond.insert("source_port".to_string(), json!(ports));
                        cond.insert("source_port_range".to_string(), json!(ranges));
                        apply_target(&mut cond, &target);
                        rules.push(JsonValue::Object(cond));
                        output.converted_rules += 1;
                    }
                    continue;
                }
                "GEOIP" => {
                    let upper = payload.to_ascii_uppercase();
                    if upper == "LAN" || upper == "PRIVATE" {
                        flush_batch(&mut active_batch, &mut rules);
                        let mut cond = Map::new();
                        cond.insert("ip_is_private".to_string(), json!(true));
                        apply_target(&mut cond, &target);
                        rules.push(JsonValue::Object(cond));
                        output.converted_rules += 1;
                    } else {
                        let stem = sanitize_rule_set_stem(payload);
                        if stem.is_empty() {
                            output.skipped_rules += 1;
                            *skipped_by_type.entry(rule_type).or_insert(0) += 1;
                        } else {
                            let tag = format!("geoip-{stem}");
                            geoip_tags.insert(stem);
                            push_string_batch(&mut active_batch, &mut rules, "rule_set", target, tag);
                            output.converted_rules += 1;
                        }
                    }
                    continue;
                }
                "GEOSITE" => {
                    let stem = sanitize_rule_set_stem(payload);
                    if stem.is_empty() {
                        output.skipped_rules += 1;
                        *skipped_by_type.entry(rule_type).or_insert(0) += 1;
                    } else {
                        let tag = format!("geosite-{stem}");
                        geosite_tags.insert(stem);
                        push_string_batch(&mut active_batch, &mut rules, "rule_set", target, tag);
                        output.converted_rules += 1;
                    }
                    continue;
                }
                _ => {}
            }

            // General path (NETWORK, AND/OR/NOT logical rules, or unsupported rules)
            match parse_condition(&rule_type, payload, &mut geoip_tags, &mut geosite_tags, 0) {
                Ok(mut cond) => {
                    flush_batch(&mut active_batch, &mut rules);
                    apply_target(&mut cond, &target);
                    rules.push(JsonValue::Object(cond));
                    output.converted_rules += 1;
                }
                Err(_) => {
                    output.skipped_rules += 1;
                    *skipped_by_type.entry(rule_type).or_insert(0) += 1;
                }
            }
        }
    }

    flush_batch(&mut active_batch, &mut rules);

    if let Some(drop) = final_reject_drop {
        let mut catch_all = Map::new();
        catch_all.insert("action".to_string(), json!("reject"));
        if drop {
            catch_all.insert("method".to_string(), json!("drop"));
        }
        rules.push(JsonValue::Object(catch_all));
    }

    // Summarize skipped rule categories into concise warnings
    let mut skipped_entries: Vec<(String, usize)> = skipped_by_type.into_iter().collect();
    skipped_entries.sort_by(|a, b| a.0.cmp(&b.0));
    for (category, count) in skipped_entries {
        if let Some(target) = category.strip_prefix("missing-target:") {
            warnings.push(format!(
                "Skipped {count} rule(s) targeting unavailable outbound '{target}'"
            ));
        } else {
            warnings.push(format!(
                "Skipped {count} unsupported '{category}' rule(s)"
            ));
        }
    }

    // Build remote rule_sets for referenced GEOIP / GEOSITE tags.
    // Note: Singland automatically injects `initial_path: "geoip/geoip-<cc>.srs"` at runtime
    // for SagerNet/sing-geoip URLs so bundled GeoIP files work immediately offline.
    let download_detour = primary_proxy_tag.filter(|t| *t != "direct");
    let mut rule_sets = Vec::new();

    for cc in geoip_tags {
        let mut rs = Map::new();
        rs.insert("type".to_string(), json!("remote"));
        rs.insert("tag".to_string(), json!(format!("geoip-{cc}")));
        rs.insert("format".to_string(), json!("binary"));
        rs.insert(
            "url".to_string(),
            json!(format!(
                "https://raw.githubusercontent.com/SagerNet/sing-geoip/rule-set/geoip-{cc}.srs"
            )),
        );
        if let Some(detour) = download_detour {
            rs.insert("download_detour".to_string(), json!(detour));
        }
        rule_sets.push(JsonValue::Object(rs));
    }

    for site in geosite_tags {
        let mut rs = Map::new();
        rs.insert("type".to_string(), json!("remote"));
        rs.insert("tag".to_string(), json!(format!("geosite-{site}")));
        rs.insert("format".to_string(), json!("binary"));
        rs.insert(
            "url".to_string(),
            json!(format!(
                "https://raw.githubusercontent.com/SagerNet/sing-geosite/rule-set/geosite-{site}.srs"
            )),
        );
        if let Some(detour) = download_detour {
            rs.insert("download_detour".to_string(), json!(detour));
        }
        rule_sets.push(JsonValue::Object(rs));
    }

    output.rules = rules;
    output.rule_sets = rule_sets;
    output.final_outbound = final_outbound
        .or_else(|| primary_proxy_tag.map(str::to_string))
        .unwrap_or_else(|| "direct".to_string());
    output
}
