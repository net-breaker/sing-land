use crate::nodes;
use crate::settings::SettingsManager;
use crate::singbox::{self, SingboxManager};
use crate::system_proxy::{sanitize_custom_bypass_list, validate_custom_bypass_for_current_os};
use crate::tray;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use tauri::{AppHandle, Emitter, Manager, State};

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

fn default_proxy_mode() -> String {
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

fn inbound_type(inbound: &Value) -> Option<&str> {
    inbound.get("type").and_then(Value::as_str)
}

fn inbound_listen_port(inbound: &Value) -> Option<u16> {
    inbound
        .get("listen_port")
        .and_then(Value::as_u64)
        .and_then(|p| u16::try_from(p).ok())
}

fn unique_tag(items: &[Value], preferred: &str, fallback_prefix: &str) -> String {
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

fn unique_inbound_tag(inbounds: &[Value], preferred: &str, fallback_prefix: &str) -> String {
    unique_tag(inbounds, preferred, fallback_prefix)
}

fn outbound_type(outbound: &Value) -> Option<&str> {
    outbound.get("type").and_then(Value::as_str)
}

fn outbound_tag(outbound: &Value) -> Option<&str> {
    outbound
        .get("tag")
        .and_then(Value::as_str)
        .filter(|t| !t.trim().is_empty())
}

fn find_clash_mode_in_rule(rule: &Value, expected_mode: &str) -> Option<String> {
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

fn find_clash_mode_in_rules(rules: &[Value], expected_mode: &str) -> Option<String> {
    for rule in rules {
        if let Some(found) = find_clash_mode_in_rule(rule, expected_mode) {
            return Some(found);
        }
    }
    None
}

fn is_dns_protocol_rule(rule: &Value) -> bool {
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

fn ensure_direct_outbound(outbounds: &mut Vec<Value>) -> String {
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

fn ensure_global_outbound(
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
fn apply_proxy_mode_to_root(root_obj: &mut Map<String, Value>, mode: &str) {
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

    // 3. Apply proxy routing mode (rule / global / direct) and ensure compatible clash_mode rules.
    apply_proxy_mode_to_root(root_obj, &settings.mode);

    // 4. Enable process discovery by default so Connections ("By App") and process quick rules
    //    populate process metadata out of the box, while respecting an explicit `find_process: false`.
    if let Some(route_obj) = root_obj.get_mut("route").and_then(Value::as_object_mut) {
        if route_obj.get("find_process").and_then(Value::as_bool).is_none() {
            route_obj.insert("find_process".to_string(), Value::Bool(true));
        }
    }

    serde_json::to_string_pretty(&root).map_err(|e| e.to_string())
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveProxySettingsResult {
    pub settings: ProxySettings,
    pub core_restart_required: bool,
}

pub async fn apply_proxy_mode_change(app: &AppHandle, mode: &str) -> Result<ProxySettings, String> {
    let normalized = normalize_proxy_mode(mode).ok_or_else(|| {
        format!(
            "Invalid proxy mode '{}'; expected one of: {}",
            mode,
            VALID_PROXY_MODES.join(", ")
        )
    })?;

    let settings = app.state::<SettingsManager>();
    let singbox = app.state::<SingboxManager>();
    let mut current = load_proxy_settings(&settings);

    if current.mode != normalized {
        nodes::set_clash_mode(&singbox, normalized).await?;
        current.mode = normalized.to_string();
        let saved = persist_proxy_settings(&settings, &current)?;
        let _ = tray::update_tray_menu_current(app);
        let _ = app.emit("proxy://settings-changed", &saved);
        return Ok(saved);
    }

    // Even if persisted mode matches, still sync the live core in case it drifted.
    let _ = nodes::set_clash_mode(&singbox, normalized).await;
    Ok(current)
}

pub async fn apply_system_proxy_change(
    app: &AppHandle,
    enabled: bool,
) -> Result<ProxySettings, String> {
    let settings = app.state::<SettingsManager>();
    let singbox = app.state::<SingboxManager>();
    let current = load_proxy_settings(&settings);

    let mut next = current.clone();
    next.system_proxy = enabled;

    let force_disable = current.system_proxy && !enabled;
    singbox.sync_system_proxy(&next, force_disable).await?;

    if current.system_proxy != enabled {
        let saved = persist_proxy_settings(&settings, &next)?;
        let _ = tray::update_tray_menu_current(app);
        let _ = app.emit("proxy://settings-changed", &saved);
        return Ok(saved);
    }

    let _ = tray::update_tray_menu_current(app);
    Ok(current)
}

pub async fn apply_tun_enabled_change(
    app: &AppHandle,
    enabled: bool,
) -> Result<ProxySettings, String> {
    let settings = app.state::<SettingsManager>();
    let singbox = app.state::<SingboxManager>();
    let current = load_proxy_settings(&settings);

    if current.tun.enabled == enabled {
        let _ = tray::update_tray_menu_current(app);
        return Ok(current);
    }

    let mut next = current.clone();
    next.tun.enabled = enabled;
    let saved = persist_proxy_settings(&settings, &next)?;
    let _ = tray::update_tray_menu_current(app);
    let _ = app.emit("proxy://settings-changed", &saved);

    let status = singbox.status().await;
    if matches!(
        status.as_str(),
        "running" | "starting" | "installing" | "restarting"
    ) {
        singbox::restart_active_profile(app).await?;
    }

    Ok(saved)
}

#[tauri::command]
pub fn get_proxy_settings(settings: State<'_, SettingsManager>) -> ProxySettings {
    load_proxy_settings(&settings)
}

#[tauri::command]
pub async fn set_proxy_mode(
    mode: String,
    app: AppHandle,
) -> Result<ProxySettings, String> {
    apply_proxy_mode_change(&app, &mode).await
}

#[tauri::command]
pub async fn set_system_proxy(
    enabled: bool,
    app: AppHandle,
) -> Result<ProxySettings, String> {
    apply_system_proxy_change(&app, enabled).await
}

#[tauri::command]
pub async fn set_tun_enabled(
    enabled: bool,
    app: AppHandle,
) -> Result<ProxySettings, String> {
    apply_tun_enabled_change(&app, enabled).await
}

#[tauri::command]
pub async fn save_proxy_settings(
    proxy_settings: ProxySettings,
    app: AppHandle,
    settings: State<'_, SettingsManager>,
    singbox: State<'_, SingboxManager>,
) -> Result<SaveProxySettingsResult, String> {
    proxy_settings.validate()?;
    let normalized_mode = normalize_proxy_mode(&proxy_settings.mode)
        .unwrap_or(DEFAULT_PROXY_MODE)
        .to_string();

    let previous = load_proxy_settings(&settings);
    let core_restart_required = previous.port != proxy_settings.port
        || previous.allow_lan != proxy_settings.allow_lan
        || previous.tun != proxy_settings.tun;

    if !core_restart_required && previous.mode != normalized_mode {
        nodes::set_clash_mode(&singbox, &normalized_mode).await?;
    }

    let saved = persist_proxy_settings(&settings, &proxy_settings)?;

    if !core_restart_required {
        let force_disable = previous.system_proxy && !saved.system_proxy;
        singbox.sync_system_proxy(&saved, force_disable).await?;
    } else if previous.system_proxy && !saved.system_proxy {
        let _ = singbox.disable_system_proxy(true);
    }

    if previous.mode != saved.mode
        || previous.system_proxy != saved.system_proxy
        || previous.port != saved.port
        || previous.tun.enabled != saved.tun.enabled
    {
        let _ = tray::update_tray_menu_current(&app);
    }
    let _ = app.emit("proxy://settings-changed", &saved);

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

        let mut bad_mode = ProxySettings::default();
        bad_mode.mode = "invalid".to_string();
        assert!(bad_mode.validate().is_err());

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
            mode: "rule".to_string(),
            port: 10809,
            allow_lan: true,
            system_proxy: true,
            system_proxy_bypass: Vec::new(),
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
        assert_eq!(parsed["experimental"]["clash_api"]["default_mode"], "rule");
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
            mode: "global".to_string(),
            port: 8888,
            allow_lan: false,
            system_proxy: false,
            system_proxy_bypass: Vec::new(),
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
        assert_eq!(parsed["experimental"]["clash_api"]["default_mode"], "global");
    }

    #[test]
    fn injects_tun_inbound_when_missing_and_preserves_explicit_default_interface() {
        let raw = r#"{
            "outbounds": [{ "type": "direct", "tag": "direct" }],
            "route": { "default_interface": "en0" }
        }"#;

        let settings = ProxySettings {
            mode: "rule".to_string(),
            port: 7890,
            allow_lan: false,
            system_proxy: false,
            system_proxy_bypass: Vec::new(),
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
    fn injects_clash_mode_rules_and_global_selector_after_infra_rules() {
        let raw = r#"{
            "outbounds": [
                { "type": "selector", "tag": "Proxy", "outbounds": ["Auto", "HK-01"] },
                { "type": "urltest", "tag": "Auto", "outbounds": ["HK-01"] },
                { "type": "socks", "tag": "HK-01", "server": "127.0.0.1", "server_port": 1080 },
                { "type": "direct", "tag": "direct-out" }
            ],
            "route": {
                "rules": [
                    { "action": "sniff" },
                    { "protocol": "dns", "action": "hijack-dns" },
                    { "ip_is_private": true, "outbound": "direct-out" },
                    { "domain_suffix": ["cn"], "outbound": "direct-out" }
                ],
                "final": "Proxy"
            }
        }"#;

        let settings = ProxySettings {
            mode: "direct".to_string(),
            ..ProxySettings::default()
        };
        let applied = apply_proxy_settings_to_config(raw, &settings).unwrap();
        let parsed: Value = serde_json::from_str(&applied).unwrap();

        assert_eq!(parsed["experimental"]["clash_api"]["default_mode"], "direct");

        let outbounds = parsed["outbounds"].as_array().unwrap();
        let global_ob = outbounds
            .iter()
            .find(|ob| ob["tag"] == "GLOBAL")
            .expect("GLOBAL selector injected");
        assert_eq!(global_ob["type"], "selector");
        assert_eq!(global_ob["default"], "Proxy");
        assert_eq!(
            global_ob["outbounds"],
            json!(["Proxy", "Auto", "HK-01", "direct-out"])
        );

        let rules = parsed["route"]["rules"].as_array().unwrap();
        // Leading infra rules remain at indices 0, 1, 2
        assert_eq!(rules[0]["action"], "sniff");
        assert_eq!(rules[1]["action"], "hijack-dns");
        assert_eq!(rules[2]["ip_is_private"], true);
        // Injected clash_mode rules follow immediately at indices 3, 4
        assert_eq!(rules[3]["clash_mode"], "direct");
        assert_eq!(rules[3]["outbound"], "direct-out");
        assert_eq!(rules[4]["clash_mode"], "global");
        assert_eq!(rules[4]["outbound"], "GLOBAL");
        // User routing rule follows at index 5
        assert_eq!(rules[5]["domain_suffix"], json!(["cn"]));
        // Non-matching logical rule appended at the end to register "rule" in mode-list
        let last = rules.last().unwrap();
        assert_eq!(last["type"], "logical");
        assert_eq!(last["mode"], "and");
    }

    #[test]
    fn preserves_existing_clash_mode_rules_and_casing() {
        let raw = r#"{
            "outbounds": [
                { "type": "selector", "tag": "Proxy", "outbounds": ["direct"] },
                { "type": "direct", "tag": "direct" }
            ],
            "route": {
                "rules": [
                    { "clash_mode": "Direct", "outbound": "direct" },
                    { "clash_mode": "Global", "outbound": "Proxy" }
                ],
                "final": "Proxy"
            }
        }"#;

        let settings = ProxySettings {
            mode: "global".to_string(),
            ..ProxySettings::default()
        };
        let applied = apply_proxy_settings_to_config(raw, &settings).unwrap();
        let parsed: Value = serde_json::from_str(&applied).unwrap();

        // Reuses existing "Global" casing and does not inject duplicate rules or GLOBAL selector
        assert_eq!(parsed["experimental"]["clash_api"]["default_mode"], "Global");
        let outbounds = parsed["outbounds"].as_array().unwrap();
        assert!(outbounds.iter().all(|ob| ob["tag"] != "GLOBAL"));

        let rules = parsed["route"]["rules"].as_array().unwrap();
        assert_eq!(rules.len(), 3); // Direct, Global, and the "rule" mode registration rule
        assert_eq!(rules[0]["clash_mode"], "Direct");
        assert_eq!(rules[1]["clash_mode"], "Global");
        assert_eq!(rules[2]["type"], "logical");
        assert_eq!(rules[2]["rules"][1]["clash_mode"], "Direct");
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
            mode: "global".to_string(),
            port: 10808,
            allow_lan: true,
            system_proxy: true,
            system_proxy_bypass: vec!["*.corp.internal".to_string(), "100.64.*".to_string()],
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
    fn enables_find_process_by_default_and_respects_explicit_false() {
        let settings = ProxySettings::default();

        let without_flag = r#"{
            "outbounds": [{ "type": "direct", "tag": "direct" }],
            "route": { "rules": [] }
        }"#;
        let applied = apply_proxy_settings_to_config(without_flag, &settings).unwrap();
        let parsed: Value = serde_json::from_str(&applied).unwrap();
        assert_eq!(parsed["route"]["find_process"], Value::Bool(true));

        let explicit_false = r#"{
            "outbounds": [{ "type": "direct", "tag": "direct" }],
            "route": { "find_process": false, "rules": [] }
        }"#;
        let applied_false = apply_proxy_settings_to_config(explicit_false, &settings).unwrap();
        let parsed_false: Value = serde_json::from_str(&applied_false).unwrap();
        assert_eq!(parsed_false["route"]["find_process"], Value::Bool(false));
    }

    #[test]
    fn generated_configs_pass_bundled_singbox_check_if_available() {
        let singbox_bin = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../resources/sing-box")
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
            "outbounds": [
                { "type": "selector", "tag": "Proxy", "outbounds": ["direct"] },
                { "type": "direct", "tag": "direct" }
            ],
            "route": {
                "rules": [
                    { "action": "sniff" },
                    { "protocol": "dns", "action": "hijack-dns" }
                ],
                "final": "Proxy"
            }
        }"#;

        let scenarios = [
            ProxySettings::default(),
            ProxySettings {
                mode: "global".to_string(),
                port: 10809,
                allow_lan: true,
                system_proxy: true,
                system_proxy_bypass: Vec::new(),
                tun: TunSettings {
                    enabled: true,
                    stack: "mixed".to_string(),
                    strict_route: true,
                    mtu: 9000,
                },
            },
            ProxySettings {
                mode: "direct".to_string(),
                port: 7891,
                allow_lan: false,
                system_proxy: false,
                system_proxy_bypass: Vec::new(),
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
