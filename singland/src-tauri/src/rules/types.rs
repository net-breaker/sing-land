#[allow(unused_imports)]
use super::*;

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

pub(super) static SHARED_CLIENT: OnceLock<reqwest::Client> = OnceLock::new();

pub(super) fn http_client() -> Result<&'static reqwest::Client, String> {
    if let Some(client) = SHARED_CLIENT.get() {
        return Ok(client);
    }
    let client = build_http_client(Duration::from_secs(5))?;
    let _ = SHARED_CLIENT.set(client);
    Ok(SHARED_CLIENT.get().expect("SHARED_CLIENT initialized"))
}

pub(super) fn deserialize_null_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    T: Default + Deserialize<'de>,
    D: Deserializer<'de>,
{
    Ok(Option::deserialize(deserializer)?.unwrap_or_default())
}

pub(super) fn default_enabled() -> bool {
    true
}

pub(super) fn default_action() -> String {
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
pub(super) struct ClashRulesPayload {
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub(super) rules: Vec<ClashRuleDto>,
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

pub(super) fn split_rule_values(raw: &str) -> Vec<String> {
    raw.split([',', '，', '\n', '\r'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect()
}

pub(super) fn normalize_cidr_entry(raw: &str) -> Result<String, String> {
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

pub(super) fn parse_port_entry(raw: &str) -> Result<u16, String> {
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

