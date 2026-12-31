use crate::config::AppConfig;
use crate::nodes::{
    apply_auth, build_api_url, build_http_client, extract_error_message, resolve_endpoint,
    INTERNAL_PROBE_INBOUND_TAG,
};
use crate::proxy_settings::is_leading_infra_rule;
use crate::settings::SettingsManager;
use crate::singbox::SingboxManager;
use regex::Regex;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};
use singland_service_protocol::security::{is_safe_geoip_filename, is_safe_geosite_filename};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::net::IpAddr;
use std::path::Path;
use std::sync::OnceLock;
use std::time::Duration;
use tauri::{AppHandle, Emitter, State};

pub const CUSTOM_RULES_KEY: &str = "customRules";

pub const VALID_CUSTOM_RULE_TYPES: &[&str] = &[
    "domain",
    "domain_suffix",
    "domain_keyword",
    "domain_regex",
    "ip_cidr",
    "source_ip_cidr",
    "port",
    "process_name",
    "process_path",
    "rule_set",
];

pub const VALID_CUSTOM_RULE_ACTIONS: &[&str] = &["route", "reject"];

static SHARED_CLIENT: OnceLock<reqwest::Client> = OnceLock::new();

fn http_client() -> Result<&'static reqwest::Client, String> {
    if let Some(client) = SHARED_CLIENT.get() {
        return Ok(client);
    }
    let client = build_http_client(Duration::from_secs(5))?;
    let _ = SHARED_CLIENT.set(client);
    Ok(SHARED_CLIENT.get().expect("SHARED_CLIENT initialized"))
}

fn deserialize_null_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    T: Default + Deserialize<'de>,
    D: Deserializer<'de>,
{
    Ok(Option::deserialize(deserializer)?.unwrap_or_default())
}

fn default_enabled() -> bool {
    true
}

fn default_action() -> String {
    "route".to_string()
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ClashRuleDto {
    #[serde(rename = "type", default)]
    pub rule_type: String,
    #[serde(default)]
    pub payload: String,
    #[serde(default)]
    pub proxy: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
struct ClashRulesPayload {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    rules: Vec<ClashRuleDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CustomRule {
    pub id: String,
    #[serde(default = "default_enabled")]
    pub enabled: bool,
    pub rule_type: String,
    pub value: String,
    #[serde(default = "default_action")]
    pub action: String,
    #[serde(default)]
    pub outbound: String,
    #[serde(default)]
    pub invert: bool,
    #[serde(default)]
    pub remark: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuleSetInfoDto {
    pub tag: String,
    pub rule_set_type: String,
    pub format: String,
    pub url: String,
    pub path: String,
    pub download_detour: String,
    pub update_interval: String,
    pub rules_count: usize,
    pub builtin_geoip: bool,
    pub builtin_geosite: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutboundSummaryDto {
    pub tag: String,
    pub outbound_type: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileRulesOverviewDto {
    pub final_outbound: String,
    pub rule_sets: Vec<RuleSetInfoDto>,
    pub outbounds: Vec<OutboundSummaryDto>,
    pub profile_rules_count: usize,
}

fn split_rule_values(raw: &str) -> Vec<String> {
    raw.split([',', '，', '\n', '\r'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect()
}

fn normalize_cidr_entry(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_whitespace) {
        return Err(format!("Invalid CIDR entry '{raw}'"));
    }
    if let Some((ip_part, prefix_part)) = trimmed.split_once('/') {
        let ip: IpAddr = ip_part
            .parse()
            .map_err(|_| format!("Invalid IP address in CIDR '{trimmed}'"))?;
        let prefix: u8 = prefix_part
            .parse()
            .map_err(|_| format!("Invalid prefix length in CIDR '{trimmed}'"))?;
        let max_prefix = if ip.is_ipv4() { 32 } else { 128 };
        if prefix > max_prefix {
            return Err(format!(
                "CIDR prefix /{prefix} exceeds maximum /{max_prefix} in '{trimmed}'"
            ));
        }
        Ok(format!("{ip}/{prefix}"))
    } else {
        let ip: IpAddr = trimmed
            .parse()
            .map_err(|_| format!("Invalid IP or CIDR '{trimmed}'"))?;
        let prefix = if ip.is_ipv4() { 32 } else { 128 };
        Ok(format!("{ip}/{prefix}"))
    }
}

fn parse_port_entry(raw: &str) -> Result<u16, String> {
    let trimmed = raw.trim();
    let port: u16 = trimmed
        .parse()
        .map_err(|_| format!("Invalid port '{trimmed}': expected integer 1-65535"))?;
    if port == 0 {
        return Err("Port must be between 1 and 65535".to_string());
    }
    Ok(port)
}

impl CustomRule {
    pub fn normalized(&self) -> Result<Self, String> {
        let id = self.id.trim().to_string();
        if id.is_empty() {
            return Err("Custom rule ID cannot be empty".to_string());
        }

        let rule_type = self.rule_type.trim().to_ascii_lowercase();
        if !VALID_CUSTOM_RULE_TYPES.contains(&rule_type.as_str()) {
            return Err(format!(
                "Unsupported custom rule type '{}'; expected one of: {}",
                self.rule_type,
                VALID_CUSTOM_RULE_TYPES.join(", ")
            ));
        }

        let values = split_rule_values(&self.value);
        if values.is_empty() {
            return Err("Custom rule match value cannot be empty".to_string());
        }

        match rule_type.as_str() {
            "port" => {
                for item in &values {
                    parse_port_entry(item)?;
                }
            }
            "ip_cidr" | "source_ip_cidr" => {
                for item in &values {
                    normalize_cidr_entry(item)?;
                }
            }
            "domain_regex" => {
                for item in &values {
                    Regex::new(item)
                        .map_err(|e| format!("Invalid regular expression '{item}': {e}"))?;
                }
            }
            _ => {}
        }

        let action = self.action.trim().to_ascii_lowercase();
        if !VALID_CUSTOM_RULE_ACTIONS.contains(&action.as_str()) {
            return Err(format!(
                "Unsupported custom rule action '{}'; expected one of: {}",
                self.action,
                VALID_CUSTOM_RULE_ACTIONS.join(", ")
            ));
        }

        let outbound = if action == "reject" {
            String::new()
        } else {
            let trimmed = self.outbound.trim().to_string();
            if trimmed.is_empty() {
                return Err("Target outbound cannot be empty for route action".to_string());
            }
            trimmed
        };

        Ok(Self {
            id,
            enabled: self.enabled,
            rule_type,
            value: values.join(", "),
            action,
            outbound,
            invert: self.invert,
            remark: self.remark.trim().to_string(),
        })
    }
}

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

fn is_clash_mode_only_rule(rule: &Value) -> bool {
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

fn resolve_outbound_tag(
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
pub fn apply_custom_rules_to_config(
    config_json: &str,
    custom_rules: &[CustomRule],
) -> Result<String, String> {
    let enabled_rules: Vec<&CustomRule> = custom_rules.iter().filter(|r| r.enabled).collect();
    if enabled_rules.is_empty() {
        return Ok(config_json.to_string());
    }

    let mut root: Value = serde_json::from_str(config_json)
        .map_err(|e| format!("Invalid sing-box JSON config: {e}"))?;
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
        return Ok(config_json.to_string());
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

    serde_json::to_string_pretty(&root).map_err(|e| e.to_string())
}

fn has_bundled_ruleset_match(
    dir: &Path,
    url: &str,
    path: &str,
    tag: &str,
    is_safe: fn(&str) -> bool,
) -> bool {
    let mut candidates = Vec::new();
    for raw in [url, path] {
        if let Some(segment) = raw
            .split(['?', '#'])
            .next()
            .and_then(|s| s.rsplit('/').next())
        {
            let decoded = segment.replace("%21", "!").replace("%40", "@");
            if is_safe(&decoded) {
                candidates.push(decoded.to_ascii_lowercase());
            }
        }
    }
    let trimmed_tag = tag.trim();
    if !trimmed_tag.is_empty() {
        let lower = trimmed_tag.to_ascii_lowercase();
        let candidate = if lower.ends_with(".srs") {
            lower
        } else {
            format!("{lower}.srs")
        };
        if is_safe(&candidate) && !candidates.contains(&candidate) {
            candidates.push(candidate);
        }
    }

    candidates.iter().any(|name| dir.join(name).is_file())
}

fn parse_profile_overview_json(
    raw_json: &str,
    geoip_dir: &Path,
    geosite_dir: &Path,
) -> Result<ProfileRulesOverviewDto, String> {
    let root: Value = serde_json::from_str(raw_json)
        .map_err(|e| format!("Invalid sing-box JSON profile: {e}"))?;

    let mut outbounds = Vec::new();
    let mut seen_tags = HashSet::new();
    if let Some(items) = root.get("outbounds").and_then(Value::as_array) {
        for item in items {
            let Some(tag) = item
                .get("tag")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
            else {
                continue;
            };
            let outbound_type = item
                .get("type")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            if outbound_type == "dns" {
                continue;
            }
            if seen_tags.insert(tag.to_string()) {
                outbounds.push(OutboundSummaryDto {
                    tag: tag.to_string(),
                    outbound_type,
                });
            }
        }
    }

    if let Some(items) = root.get("endpoints").and_then(Value::as_array) {
        for item in items {
            let Some(tag) = item
                .get("tag")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
            else {
                continue;
            };
            let ep_type = item
                .get("type")
                .and_then(Value::as_str)
                .unwrap_or("endpoint")
                .to_string();
            if seen_tags.insert(tag.to_string()) {
                outbounds.push(OutboundSummaryDto {
                    tag: tag.to_string(),
                    outbound_type: ep_type,
                });
            }
        }
    }

    let route = root.get("route").and_then(Value::as_object);
    let final_outbound = route
        .and_then(|r| r.get("final"))
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("")
        .to_string();

    let profile_rules_count = route
        .and_then(|r| r.get("rules"))
        .and_then(Value::as_array)
        .map(Vec::len)
        .unwrap_or(0);

    let mut rule_sets = Vec::new();
    if let Some(items) = route
        .and_then(|r| r.get("rule_set"))
        .and_then(Value::as_array)
    {
        for item in items {
            let Some(obj) = item.as_object() else {
                continue;
            };
            let tag = obj
                .get("tag")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string();
            if tag.is_empty() {
                continue;
            }
            let rule_set_type = obj
                .get("type")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let format = obj
                .get("format")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let url = obj
                .get("url")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let path = obj
                .get("path")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let download_detour = obj
                .get("download_detour")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let update_interval = obj
                .get("update_interval")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let rules_count = obj
                .get("rules")
                .and_then(Value::as_array)
                .map(Vec::len)
                .unwrap_or(0);
            let builtin_geoip = (rule_set_type == "remote" || rule_set_type == "local")
                && has_bundled_ruleset_match(
                    geoip_dir,
                    &url,
                    &path,
                    &tag,
                    is_safe_geoip_filename,
                );
            let builtin_geosite = (rule_set_type == "remote" || rule_set_type == "local")
                && has_bundled_ruleset_match(
                    geosite_dir,
                    &url,
                    &path,
                    &tag,
                    is_safe_geosite_filename,
                );

            rule_sets.push(RuleSetInfoDto {
                tag,
                rule_set_type,
                format,
                url,
                path,
                download_detour,
                update_interval,
                rules_count,
                builtin_geoip,
                builtin_geosite,
            });
        }
    }

    Ok(ProfileRulesOverviewDto {
        final_outbound,
        rule_sets,
        outbounds,
        profile_rules_count,
    })
}

#[tauri::command]
pub async fn get_rules(manager: State<'_, SingboxManager>) -> Result<Vec<ClashRuleDto>, String> {
    let ep = resolve_endpoint(&manager).await?;
    let client = http_client()?;
    let url = build_api_url(&ep.base_url, &["rules"], &[])?;

    let req = apply_auth(client.get(url), ep.secret.as_deref());
    let response = req.send().await.map_err(|e| e.to_string())?;

    if !response.status().is_success() {
        return Err(extract_error_message(response).await);
    }

    let payload: ClashRulesPayload = response.json().await.map_err(|e| e.to_string())?;
    let rules = payload
        .rules
        .into_iter()
        .filter(|rule| !rule.payload.contains(INTERNAL_PROBE_INBOUND_TAG))
        .collect();
    Ok(rules)
}

#[tauri::command]
pub fn get_profile_rules_overview(
    profile_path: String,
    config: State<'_, AppConfig>,
) -> Result<ProfileRulesOverviewDto, String> {
    let content = fs::read_to_string(&profile_path)
        .map_err(|e| format!("Failed to read profile {profile_path}: {e}"))?;
    let geoip_dir = if config.geoip_directory.is_dir() {
        &config.geoip_directory
    } else {
        &config.resource_geoip_dir
    };
    let geosite_dir = if config.geosite_directory.is_dir() {
        &config.geosite_directory
    } else {
        &config.resource_geosite_dir
    };
    parse_profile_overview_json(&content, geoip_dir, geosite_dir)
}

#[tauri::command]
pub fn get_custom_rules(settings: State<'_, SettingsManager>) -> Vec<CustomRule> {
    load_custom_rules(&settings)
}

#[tauri::command]
pub fn save_custom_rules(
    rules: Vec<CustomRule>,
    app: AppHandle,
    settings: State<'_, SettingsManager>,
) -> Result<Vec<CustomRule>, String> {
    let saved = persist_custom_rules(&settings, &rules)?;
    let _ = app.emit("rules://custom-changed", &saved);
    Ok(saved)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample_rule(id: &str, rule_type: &str, value: &str, action: &str, outbound: &str) -> CustomRule {
        CustomRule {
            id: id.to_string(),
            enabled: true,
            rule_type: rule_type.to_string(),
            value: value.to_string(),
            action: action.to_string(),
            outbound: outbound.to_string(),
            invert: false,
            remark: String::new(),
        }
    }

    #[test]
    fn deserializes_singbox_clash_rules_payload() {
        let raw = r#"{
            "rules": [
                {"type":"default","payload":"","proxy":"sniff"},
                {"type":"default","payload":"domain_suffix=[google.com github.com]","proxy":"route(Proxy)"},
                {"type":"logical","payload":"clash_mode=rule && clash_mode=direct","proxy":"route(direct)"}
            ]
        }"#;
        let payload: ClashRulesPayload = serde_json::from_str(raw).unwrap();
        assert_eq!(payload.rules.len(), 3);
        assert_eq!(payload.rules[0].proxy, "sniff");
        assert_eq!(payload.rules[1].payload, "domain_suffix=[google.com github.com]");
        assert_eq!(payload.rules[2].rule_type, "logical");

        let null_payload: ClashRulesPayload = serde_json::from_str(r#"{"rules": null}"#).unwrap();
        assert!(null_payload.rules.is_empty());
    }

    #[test]
    fn validates_custom_rules_types_ports_cidrs_and_regex() {
        assert!(sample_rule("r1", "domain_suffix", "google.com, github.com", "route", "Proxy")
            .normalized()
            .is_ok());
        assert!(sample_rule("r2", "port", "80, 443", "route", "direct")
            .normalized()
            .is_ok());
        assert!(sample_rule("r3", "port", "0", "route", "direct")
            .normalized()
            .is_err());
        assert!(sample_rule("r4", "port", "abc", "route", "direct")
            .normalized()
            .is_err());
        assert!(sample_rule("r5", "ip_cidr", "1.1.1.1, 10.0.0.0/8", "route", "direct")
            .normalized()
            .is_ok());
        assert!(sample_rule("r6", "ip_cidr", "10.0.0.1/33", "route", "direct")
            .normalized()
            .is_err());
        assert!(sample_rule("r7", "domain_regex", "^ads\\..*$", "reject", "")
            .normalized()
            .is_ok());
        assert!(sample_rule("r8", "domain_regex", "[unclosed", "reject", "")
            .normalized()
            .is_err());
        assert!(sample_rule("r9", "domain", "a.com", "route", "")
            .normalized()
            .is_err());
        assert!(sample_rule("r10", "unknown_type", "a.com", "route", "direct")
            .normalized()
            .is_err());
    }

    #[test]
    fn injects_custom_rules_after_infra_and_clash_mode_rules() {
        let base_config = json!({
            "outbounds": [
                { "type": "selector", "tag": "Proxy", "outbounds": ["direct"] },
                { "type": "direct", "tag": "DIRECT" }
            ],
            "route": {
                "rule_set": [
                    { "tag": "geosite-cn", "type": "remote", "format": "binary", "url": "https://example.com/cn.srs" }
                ],
                "rules": [
                    { "action": "sniff" },
                    { "protocol": "dns", "action": "hijack-dns" },
                    { "ip_is_private": true, "outbound": "DIRECT" },
                    { "clash_mode": "direct", "outbound": "DIRECT" },
                    { "clash_mode": "global", "outbound": "Proxy" },
                    { "rule_set": "geosite-cn", "outbound": "DIRECT" }
                ],
                "final": "Proxy"
            }
        })
        .to_string();

        let mut inverted_rule = sample_rule("r2", "ip_cidr", "1.1.1.1, 192.168.0.0/16", "route", "direct");
        inverted_rule.invert = true;

        let mut disabled_rule = sample_rule("r-disabled", "domain", "ignored.com", "reject", "");
        disabled_rule.enabled = false;

        let rules = vec![
            sample_rule("r1", "domain_suffix", "openai.com, claude.ai", "route", "Proxy"),
            inverted_rule,
            sample_rule("r3", "port", "443, 8443", "reject", ""),
            sample_rule("r4", "domain", "missing-outbound.example", "route", "NonExistent"),
            sample_rule("r5", "rule_set", "missing-rs", "route", "Proxy"),
            disabled_rule,
        ];

        let out_str = apply_custom_rules_to_config(&base_config, &rules).unwrap();
        let out: Value = serde_json::from_str(&out_str).unwrap();
        let route_rules = out["route"]["rules"].as_array().unwrap();

        // 5 leading rules + 3 valid enabled custom rules + 1 trailing profile rule = 9
        assert_eq!(route_rules.len(), 9);
        assert_eq!(route_rules[0]["action"], "sniff");
        assert_eq!(route_rules[4]["clash_mode"], "global");

        // Custom rule 1
        assert_eq!(route_rules[5]["domain_suffix"], json!(["openai.com", "claude.ai"]));
        assert_eq!(route_rules[5]["outbound"], "Proxy");

        // Custom rule 2: bare IP normalized to /32 and "direct" resolved to "DIRECT"
        assert_eq!(route_rules[6]["ip_cidr"], json!(["1.1.1.1/32", "192.168.0.0/16"]));
        assert_eq!(route_rules[6]["outbound"], "DIRECT");
        assert_eq!(route_rules[6]["invert"], true);

        // Custom rule 3: ports parsed as numbers + native reject action
        assert_eq!(route_rules[7]["port"], json!([443, 8443]));
        assert_eq!(route_rules[7]["action"], "reject");

        // Existing profile rule preserved after custom rules
        assert_eq!(route_rules[8]["rule_set"], "geosite-cn");
    }

    #[test]
    fn parses_profile_overview_rule_sets_and_outbounds() {
        let raw = json!({
            "outbounds": [
                { "type": "selector", "tag": "Proxy", "outbounds": ["direct"] },
                { "type": "direct", "tag": "direct" },
                { "type": "dns", "tag": "dns-out" }
            ],
            "route": {
                "final": "Proxy",
                "rules": [
                    { "action": "sniff" },
                    { "domain": "example.com", "outbound": "direct" }
                ],
                "rule_set": [
                    {
                        "tag": "geoip-cn",
                        "type": "remote",
                        "format": "binary",
                        "url": "https://example.com/geoip-cn.srs",
                        "download_detour": "Proxy",
                        "update_interval": "1d"
                    },
                    {
                        "tag": "inline-custom",
                        "type": "inline",
                        "rules": [{ "domain": ["a.com", "b.com"] }]
                    }
                ]
            }
        })
        .to_string();

        let overview =
            parse_profile_overview_json(&raw, Path::new("/nonexistent"), Path::new("/nonexistent"))
                .unwrap();
        assert_eq!(overview.final_outbound, "Proxy");
        assert_eq!(overview.profile_rules_count, 2);
        assert_eq!(overview.outbounds.len(), 2); // dns-out excluded
        assert_eq!(overview.rule_sets.len(), 2);
        assert_eq!(overview.rule_sets[0].tag, "geoip-cn");
        assert_eq!(overview.rule_sets[0].download_detour, "Proxy");
        assert!(!overview.rule_sets[0].builtin_geoip);
        assert!(!overview.rule_sets[0].builtin_geosite);
        assert_eq!(overview.rule_sets[1].rules_count, 1);
    }

    #[test]
    fn custom_rules_config_passes_bundled_singbox_check_if_available() {
        let singbox_bin = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../resources/sing-box")
            .join(if cfg!(windows) { "sing-box.exe" } else { "sing-box" });
        if !singbox_bin.is_file() {
            return;
        }

        let geoip_cn = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../resources/geoip/geoip-cn.srs");
        let has_geoip = geoip_cn.is_file();

        let mut route_obj = json!({
            "rules": [
                { "action": "sniff" },
                { "protocol": "dns", "action": "hijack-dns" }
            ],
            "final": "Proxy"
        });
        if has_geoip {
            route_obj["rule_set"] = json!([
                {
                    "tag": "geoip-cn",
                    "type": "local",
                    "format": "binary",
                    "path": geoip_cn.to_string_lossy().to_string()
                }
            ]);
        }

        let base_profile = json!({
            "inbounds": [
                { "type": "mixed", "tag": "mixed-in", "listen": "127.0.0.1", "listen_port": 17890 }
            ],
            "outbounds": [
                { "type": "selector", "tag": "Proxy", "outbounds": ["direct"] },
                { "type": "direct", "tag": "direct" }
            ],
            "route": route_obj
        })
        .to_string();

        let mut inverted_cidr = sample_rule("r5", "ip_cidr", "1.1.1.1, 10.0.0.0/8", "route", "direct");
        inverted_cidr.invert = true;

        let mut rules = vec![
            sample_rule("r1", "domain", "example.com", "route", "direct"),
            sample_rule("r2", "domain_suffix", "google.com, github.com", "route", "Proxy"),
            sample_rule("r3", "domain_keyword", "openai", "route", "Proxy"),
            sample_rule("r4", "domain_regex", "^ads\\..*$", "reject", ""),
            inverted_cidr,
            sample_rule("r6", "source_ip_cidr", "192.168.1.0/24", "route", "direct"),
            sample_rule("r7", "port", "443, 8443", "route", "Proxy"),
            sample_rule("r8", "process_name", "curl", "route", "direct"),
            sample_rule("r9", "process_path", "C:\\Program Files\\App\\app.exe", "route", "direct"),
        ];
        if has_geoip {
            rules.push(sample_rule("r10", "rule_set", "geoip-cn", "route", "direct"));
        }

        let with_proxy = crate::proxy_settings::apply_proxy_settings_to_config(
            &base_profile,
            &crate::proxy_settings::ProxySettings::default(),
        )
        .unwrap();
        let final_json = apply_custom_rules_to_config(&with_proxy, &rules).unwrap();

        let tmp_path = std::env::temp_dir().join(format!(
            "singland-custom-rules-check-{}.json",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::write(&tmp_path, &final_json).unwrap();

        let output = std::process::Command::new(&singbox_bin)
            .args(["check", "-c"])
            .arg(&tmp_path)
            .output()
            .unwrap();
        let _ = fs::remove_file(&tmp_path);

        assert!(
            output.status.success(),
            "sing-box check failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}
