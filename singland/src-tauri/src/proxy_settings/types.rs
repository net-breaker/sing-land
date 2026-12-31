#[allow(unused_imports)]
use super::*;

pub const PROXY_SETTINGS_KEY: &str = "proxy";

pub const DEFAULT_PROXY_MODE: &str = "rule";
pub const DEFAULT_PROXY_PORT: u16 = 7890;
pub const DEFAULT_ALLOW_LAN: bool = false;
pub const DEFAULT_SYSTEM_PROXY: bool = false;
pub const DEFAULT_TUN_ENABLED: bool = false;
pub const DEFAULT_TUN_STACK: &str = "mixed";
pub const DEFAULT_TUN_STRICT_ROUTE: bool = true;
pub const DEFAULT_TUN_MTU: u32 = 9000;

pub const MIN_TUN_MTU: u32 = 1280;
pub const MAX_TUN_MTU: u32 = 65535;
pub const VALID_PROXY_MODES: &[&str] = &["rule", "global", "direct"];
pub const VALID_TUN_STACKS: &[&str] = &["mixed", "system", "gvisor"];

pub(super) fn default_proxy_mode() -> String {
    DEFAULT_PROXY_MODE.to_string()
}

pub fn normalize_proxy_mode(raw: &str) -> Option<&'static str> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "rule" => Some("rule"),
        "global" => Some("global"),
        "direct" => Some("direct"),
        _ => None,
    }
}

pub(super) fn default_proxy_port() -> u16 {
    DEFAULT_PROXY_PORT
}

pub(super) fn default_allow_lan() -> bool {
    DEFAULT_ALLOW_LAN
}

pub(super) fn default_system_proxy() -> bool {
    DEFAULT_SYSTEM_PROXY
}

pub(super) fn default_tun_enabled() -> bool {
    DEFAULT_TUN_ENABLED
}

pub(super) fn default_tun_stack() -> String {
    DEFAULT_TUN_STACK.to_string()
}

pub(super) fn default_tun_strict_route() -> bool {
    DEFAULT_TUN_STRICT_ROUTE
}

pub(super) fn default_tun_mtu() -> u32 {
    DEFAULT_TUN_MTU
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TunSettings {
    #[serde(default = "default_tun_enabled")]
    pub enabled: bool,
    #[serde(default = "default_tun_stack")]
    pub stack: String,
    #[serde(default = "default_tun_strict_route")]
    pub strict_route: bool,
    #[serde(default = "default_tun_mtu")]
    pub mtu: u32,
}

impl Default for TunSettings {
    fn default() -> Self {
        Self {
            enabled: DEFAULT_TUN_ENABLED,
            stack: DEFAULT_TUN_STACK.to_string(),
            strict_route: DEFAULT_TUN_STRICT_ROUTE,
            mtu: DEFAULT_TUN_MTU,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ProxySettings {
    #[serde(default = "default_proxy_mode")]
    pub mode: String,
    #[serde(default = "default_proxy_port")]
    pub port: u16,
    #[serde(default = "default_allow_lan")]
    pub allow_lan: bool,
    #[serde(default = "default_system_proxy")]
    pub system_proxy: bool,
    #[serde(default)]
    pub system_proxy_bypass: Vec<String>,
    #[serde(default)]
    pub tun: TunSettings,
}

impl Default for ProxySettings {
    fn default() -> Self {
        Self {
            mode: DEFAULT_PROXY_MODE.to_string(),
            port: DEFAULT_PROXY_PORT,
            allow_lan: DEFAULT_ALLOW_LAN,
            system_proxy: DEFAULT_SYSTEM_PROXY,
            system_proxy_bypass: Vec::new(),
            tun: TunSettings::default(),
        }
    }
}

impl ProxySettings {
    pub fn validate(&self) -> Result<(), String> {
        if normalize_proxy_mode(&self.mode).is_none() {
            return Err(format!(
                "Invalid proxy mode '{}'; expected one of: {}",
                self.mode,
                VALID_PROXY_MODES.join(", ")
            ));
        }
        if self.port == 0 {
            return Err("Proxy port must be between 1 and 65535".to_string());
        }
        validate_custom_bypass_for_current_os(&self.system_proxy_bypass)?;
        if !VALID_TUN_STACKS.contains(&self.tun.stack.as_str()) {
            return Err(format!(
                "Invalid TUN stack '{}'; expected one of: {}",
                self.tun.stack,
                VALID_TUN_STACKS.join(", ")
            ));
        }
        if !(MIN_TUN_MTU..=MAX_TUN_MTU).contains(&self.tun.mtu) {
            return Err(format!(
                "TUN MTU must be between {} and {}",
                MIN_TUN_MTU, MAX_TUN_MTU
            ));
        }
        Ok(())
    }

    /// Replaces any out-of-range persisted field with its safe default.
    pub fn sanitized(mut self) -> Self {
        self.mode = normalize_proxy_mode(&self.mode)
            .unwrap_or(DEFAULT_PROXY_MODE)
            .to_string();
        if self.port == 0 {
            self.port = DEFAULT_PROXY_PORT;
        }
        self.system_proxy_bypass = sanitize_custom_bypass_list(&self.system_proxy_bypass);
        if !VALID_TUN_STACKS.contains(&self.tun.stack.as_str()) {
            self.tun.stack = DEFAULT_TUN_STACK.to_string();
        }
        if !(MIN_TUN_MTU..=MAX_TUN_MTU).contains(&self.tun.mtu) {
            self.tun.mtu = DEFAULT_TUN_MTU;
        }
        self
    }
}

pub fn load_proxy_settings(settings: &SettingsManager) -> ProxySettings {
    settings
        .get_value(PROXY_SETTINGS_KEY)
        .and_then(|value| serde_json::from_value::<ProxySettings>(value).ok())
        .map(ProxySettings::sanitized)
        .unwrap_or_default()
}

pub fn persist_proxy_settings(
    settings: &SettingsManager,
    proxy: &ProxySettings,
) -> Result<ProxySettings, String> {
    proxy.validate()?;
    let normalized_bypass = validate_custom_bypass_for_current_os(&proxy.system_proxy_bypass)?;
    let normalized = ProxySettings {
        mode: normalize_proxy_mode(&proxy.mode)
            .unwrap_or(DEFAULT_PROXY_MODE)
            .to_string(),
        system_proxy_bypass: normalized_bypass,
        ..proxy.clone()
    };
    let value = serde_json::to_value(&normalized).map_err(|e| e.to_string())?;
    settings.set(PROXY_SETTINGS_KEY, value)?;
    Ok(normalized)
}

