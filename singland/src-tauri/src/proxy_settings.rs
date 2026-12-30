use crate::settings::SettingsManager;
use crate::singbox::SingboxManager;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use tauri::State;

pub const PROXY_SETTINGS_KEY: &str = "proxy";

pub const DEFAULT_PROXY_PORT: u16 = 7890;
pub const DEFAULT_ALLOW_LAN: bool = false;
pub const DEFAULT_SYSTEM_PROXY: bool = false;
pub const DEFAULT_TUN_ENABLED: bool = false;
pub const DEFAULT_TUN_STACK: &str = "mixed";
pub const DEFAULT_TUN_STRICT_ROUTE: bool = true;
pub const DEFAULT_TUN_MTU: u32 = 9000;

pub const MIN_TUN_MTU: u32 = 1280;
pub const MAX_TUN_MTU: u32 = 65535;
pub const VALID_TUN_STACKS: &[&str] = &["mixed", "system", "gvisor"];

fn default_proxy_port() -> u16 {
    DEFAULT_PROXY_PORT
}

fn default_allow_lan() -> bool {
    DEFAULT_ALLOW_LAN
}

fn default_system_proxy() -> bool {
    DEFAULT_SYSTEM_PROXY
}

fn default_tun_enabled() -> bool {
    DEFAULT_TUN_ENABLED
}

fn default_tun_stack() -> String {
    DEFAULT_TUN_STACK.to_string()
}

fn default_tun_strict_route() -> bool {
    DEFAULT_TUN_STRICT_ROUTE
}

fn default_tun_mtu() -> u32 {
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
    #[serde(default = "default_proxy_port")]
    pub port: u16,
    #[serde(default = "default_allow_lan")]
    pub allow_lan: bool,
    #[serde(default = "default_system_proxy")]
    pub system_proxy: bool,
    #[serde(default)]
    pub tun: TunSettings,
}

impl Default for ProxySettings {
    fn default() -> Self {
        Self {
            port: DEFAULT_PROXY_PORT,
            allow_lan: DEFAULT_ALLOW_LAN,
            system_proxy: DEFAULT_SYSTEM_PROXY,
            tun: TunSettings::default(),
        }
    }
}

impl ProxySettings {
    pub fn validate(&self) -> Result<(), String> {
        if self.port == 0 {
            return Err("Proxy port must be between 1 and 65535".to_string());
        }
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
        if self.port == 0 {
            self.port = DEFAULT_PROXY_PORT;
        }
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
    let value = serde_json::to_value(proxy).map_err(|e| e.to_string())?;
    settings.set(PROXY_SETTINGS_KEY, value)?;
    Ok(proxy.clone())
}

fn inbound_type(inbound: &Value) -> Option<&str> {
    inbound.get("type").and_then(Value::as_str)
}

fn inbound_listen_port(inbound: &Value) -> Option<u16> {
    inbound
        .get("listen_port")
        .and_then(Value::as_u64)
        .and_then(|p| u16::try_from(p).ok())
}

fn unique_inbound_tag(inbounds: &[Value], preferred: &str, fallback_prefix: &str) -> String {
    let tag_exists = |candidate: &str| {
        inbounds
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

/// Applies the user's persisted proxy & TUN settings onto a raw sing-box JSON profile,
/// returning the effective runtime JSON without modifying the original profile on disk.
///
/// The UI settings always take full ownership of local proxy port, LAN listening address,
/// system proxy toggle, and TUN inbound settings so switching profiles preserves the user's
/// configuration seamlessly.
pub fn apply_proxy_settings_to_config(
    raw_config_json: &str,
    settings: &ProxySettings,
) -> Result<String, String> {
    settings.validate()?;

    let mut root: Value = serde_json::from_str(raw_config_json)
        .map_err(|e| format!("Invalid sing-box JSON config: {e}"))?;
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
    serde_json::to_string_pretty(&root).map_err(|e| e.to_string())
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveProxySettingsResult {
    pub settings: ProxySettings,
    pub core_restart_required: bool,
}

#[tauri::command]
pub fn get_proxy_settings(settings: State<'_, SettingsManager>) -> ProxySettings {
    load_proxy_settings(&settings)
}

#[tauri::command]
pub async fn save_proxy_settings(
    proxy_settings: ProxySettings,
    settings: State<'_, SettingsManager>,
    singbox: State<'_, SingboxManager>,
) -> Result<SaveProxySettingsResult, String> {
    let previous = load_proxy_settings(&settings);
    let saved = persist_proxy_settings(&settings, &proxy_settings)?;

    let core_restart_required = previous.port != saved.port
        || previous.allow_lan != saved.allow_lan
        || previous.tun != saved.tun;

    if !core_restart_required {
        let force_disable = previous.system_proxy && !saved.system_proxy;
        singbox.sync_system_proxy(&saved, force_disable).await?;
    } else if previous.system_proxy && !saved.system_proxy {
        let _ = singbox.disable_system_proxy(true);
    }

    Ok(SaveProxySettingsResult {
        settings: saved,
        core_restart_required,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_proxy_settings_bounds() {
        assert!(ProxySettings::default().validate().is_ok());

        let mut bad_port = ProxySettings::default();
        bad_port.port = 0;
        assert!(bad_port.validate().is_err());

        let mut bad_stack = ProxySettings::default();
        bad_stack.tun.stack = "invalid".to_string();
        assert!(bad_stack.validate().is_err());

        let mut bad_mtu_low = ProxySettings::default();
        bad_mtu_low.tun.mtu = 500;
        assert!(bad_mtu_low.validate().is_err());

        let mut bad_mtu_high = ProxySettings::default();
        bad_mtu_high.tun.mtu = 70000;
        assert!(bad_mtu_high.validate().is_err());
    }

    #[test]
    fn injects_mixed_and_removes_tun_when_tun_disabled() {
        let raw = r#"{
            "inbounds": [
                {
                    "type": "tun",
                    "tag": "tun-in",
                    "address": ["172.19.0.1/30"],
                    "auto_route": true
                }
            ],
            "outbounds": [{ "type": "direct", "tag": "direct" }]
        }"#;

        let settings = ProxySettings {
            port: 10809,
            allow_lan: true,
            system_proxy: true,
            tun: TunSettings {
                enabled: false,
                ..TunSettings::default()
            },
        };

        let applied = apply_proxy_settings_to_config(raw, &settings).unwrap();
        let parsed: Value = serde_json::from_str(&applied).unwrap();
        let inbounds = parsed["inbounds"].as_array().unwrap();
        assert_eq!(inbounds.len(), 1);
        assert_eq!(inbounds[0]["type"], "mixed");
        assert_eq!(inbounds[0]["listen"], "0.0.0.0");
        assert_eq!(inbounds[0]["listen_port"], 10809);
        assert_eq!(inbounds[0]["set_system_proxy"], false);
    }

    #[test]
    fn updates_existing_mixed_and_tun_preserving_tags_and_custom_fields() {
        let raw = r#"{
            "inbounds": [
                {
                    "type": "mixed",
                    "tag": "custom-mixed",
                    "listen": "0.0.0.0",
                    "listen_port": 7890,
                    "set_system_proxy": true,
                    "users": [{ "username": "u", "password": "p" }]
                },
                {
                    "type": "http",
                    "tag": "conflict-http",
                    "listen": "0.0.0.0",
                    "listen_port": 8888,
                    "set_system_proxy": true
                },
                {
                    "type": "http",
                    "tag": "other-http",
                    "listen": "0.0.0.0",
                    "listen_port": 8889,
                    "set_system_proxy": true
                },
                {
                    "type": "tun",
                    "tag": "my-tun",
                    "interface_name": "utun99",
                    "address": ["172.18.0.1/30"],
                    "stack": "system",
                    "strict_route": false,
                    "mtu": 1500
                }
            ],
            "outbounds": [{ "type": "direct", "tag": "direct" }]
        }"#;

        let settings = ProxySettings {
            port: 8888,
            allow_lan: false,
            system_proxy: false,
            tun: TunSettings {
                enabled: true,
                stack: "gvisor".to_string(),
                strict_route: true,
                mtu: 9000,
            },
        };

        let applied = apply_proxy_settings_to_config(raw, &settings).unwrap();
        let parsed: Value = serde_json::from_str(&applied).unwrap();
        let inbounds = parsed["inbounds"].as_array().unwrap();
        // conflict-http (port 8888) was dropped, 3 inbounds remain
        assert_eq!(inbounds.len(), 3);

        assert_eq!(inbounds[0]["tag"], "custom-mixed");
        assert_eq!(inbounds[0]["listen"], "127.0.0.1");
        assert_eq!(inbounds[0]["listen_port"], 8888);
        assert_eq!(inbounds[0]["set_system_proxy"], false);
        assert!(inbounds[0]["users"].is_array());

        assert_eq!(inbounds[1]["tag"], "other-http");
        assert_eq!(inbounds[1]["listen"], "127.0.0.1");
        assert_eq!(inbounds[1]["set_system_proxy"], false);

        assert_eq!(inbounds[2]["tag"], "my-tun");
        assert_eq!(inbounds[2]["interface_name"], "utun99");
        assert_eq!(inbounds[2]["address"], json!(["172.18.0.1/30"]));
        assert_eq!(inbounds[2]["stack"], "gvisor");
        assert_eq!(inbounds[2]["strict_route"], true);
        assert_eq!(inbounds[2]["mtu"], 9000);
        assert_eq!(inbounds[2]["auto_route"], true);

        assert_eq!(parsed["route"]["auto_detect_interface"], true);
    }

    #[test]
    fn injects_tun_inbound_when_missing_and_preserves_explicit_default_interface() {
        let raw = r#"{
            "outbounds": [{ "type": "direct", "tag": "direct" }],
            "route": { "default_interface": "en0" }
        }"#;

        let settings = ProxySettings {
            port: 7890,
            allow_lan: false,
            system_proxy: false,
            tun: TunSettings {
                enabled: true,
                stack: "mixed".to_string(),
                strict_route: true,
                mtu: 9000,
            },
        };

        let applied = apply_proxy_settings_to_config(raw, &settings).unwrap();
        let parsed: Value = serde_json::from_str(&applied).unwrap();
        let inbounds = parsed["inbounds"].as_array().unwrap();
        assert_eq!(inbounds.len(), 2);
        assert_eq!(inbounds[0]["type"], "mixed");
        assert_eq!(inbounds[1]["type"], "tun");
        assert_eq!(inbounds[1]["tag"], "tun-in");
        assert_eq!(inbounds[1]["stack"], "mixed");
        assert_eq!(inbounds[1]["mtu"], 9000);
        assert_eq!(inbounds[1]["strict_route"], true);
        assert_eq!(inbounds[1]["auto_route"], true);
        // Should not overwrite route.auto_detect_interface when default_interface is explicitly set
        assert!(parsed["route"].get("auto_detect_interface").is_none());
    }

    #[test]
    fn persists_and_loads_proxy_settings_via_settings_manager() {
        let tmp_dir = std::env::temp_dir().join(format!(
            "singland-proxy-settings-test-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let mgr = SettingsManager::new(&tmp_dir).unwrap();
        assert_eq!(load_proxy_settings(&mgr), ProxySettings::default());

        let custom = ProxySettings {
            port: 10808,
            allow_lan: true,
            system_proxy: true,
            tun: TunSettings {
                enabled: true,
                stack: "system".to_string(),
                strict_route: false,
                mtu: 1500,
            },
        };
        persist_proxy_settings(&mgr, &custom).unwrap();
        assert_eq!(load_proxy_settings(&mgr), custom);

        // Reload from disk to verify persistence across restarts.
        let reloaded = SettingsManager::new(&tmp_dir).unwrap();
        assert_eq!(load_proxy_settings(&reloaded), custom);

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn generated_configs_pass_bundled_singbox_check_if_available() {
        let singbox_bin = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../controller/resources/sing-box")
            .join(if cfg!(windows) { "sing-box.exe" } else { "sing-box" });
        if !singbox_bin.is_file() {
            return;
        }

        let tmp_dir = std::env::temp_dir().join(format!(
            "singland-singbox-check-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&tmp_dir).unwrap();

        let base_profile = r#"{
            "inbounds": [
                { "type": "tun", "tag": "tun-in", "address": ["172.19.0.1/30"], "auto_route": true }
            ],
            "outbounds": [{ "type": "direct", "tag": "direct" }]
        }"#;

        let scenarios = [
            ProxySettings::default(),
            ProxySettings {
                port: 10809,
                allow_lan: true,
                system_proxy: true,
                tun: TunSettings {
                    enabled: true,
                    stack: "mixed".to_string(),
                    strict_route: true,
                    mtu: 9000,
                },
            },
            ProxySettings {
                port: 7891,
                allow_lan: false,
                system_proxy: false,
                tun: TunSettings {
                    enabled: true,
                    stack: "gvisor".to_string(),
                    strict_route: false,
                    mtu: 1500,
                },
            },
        ];

        for (idx, scenario) in scenarios.iter().enumerate() {
            let applied = apply_proxy_settings_to_config(base_profile, scenario).unwrap();
            let cfg_path = tmp_dir.join(format!("scenario-{idx}.json"));
            std::fs::write(&cfg_path, applied).unwrap();

            let output = std::process::Command::new(&singbox_bin)
                .args(["check", "-c", cfg_path.to_str().unwrap()])
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "sing-box check failed for scenario {idx}: {}",
                String::from_utf8_lossy(&output.stderr)
            );
        }

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }
}
