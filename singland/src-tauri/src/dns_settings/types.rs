#[allow(unused_imports)]
use super::*;

pub const DNS_SETTINGS_KEY: &str = "dns";
pub const DEFAULT_FAKEIP_MODE: &str = "profile";
pub const VALID_FAKEIP_MODES: &[&str] = &["profile", "enabled", "disabled"];

pub(super) const DEFAULT_FAKEIP_INET4_RANGE: &str = "198.18.0.0/15";
pub(super) const DEFAULT_FAKEIP_INET6_RANGE: &str = "fc00::/18";

pub(super) fn default_fakeip_mode() -> String {
    DEFAULT_FAKEIP_MODE.to_string()
}

pub fn normalize_fakeip_mode(raw: &str) -> Option<&'static str> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "profile" => Some("profile"),
        "enabled" => Some("enabled"),
        "disabled" => Some("disabled"),
        _ => None,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DnsSettings {
    #[serde(default)]
    pub disable_ipv6: bool,
    #[serde(default)]
    pub disable_cache: bool,
    #[serde(default = "default_fakeip_mode")]
    pub fakeip_mode: String,
    #[serde(default)]
    pub custom_upstream_enabled: bool,
    #[serde(default)]
    pub remote_server: String,
    #[serde(default)]
    pub direct_server: String,
}

impl Default for DnsSettings {
    fn default() -> Self {
        Self {
            disable_ipv6: false,
            disable_cache: false,
            fakeip_mode: DEFAULT_FAKEIP_MODE.to_string(),
            custom_upstream_enabled: false,
            remote_server: String::new(),
            direct_server: String::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedDnsUpstream {
    pub server_type: &'static str,
    pub server: String,
    pub server_port: Option<u16>,
    pub path: Option<String>,
    pub is_ip: bool,
}

