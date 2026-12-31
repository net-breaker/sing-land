//! Global shortcut registration, persistence, and action dispatch.

use crate::i18n::I18nState;
use crate::proxy_settings::{
    apply_proxy_mode_change, apply_system_proxy_change, apply_tun_enabled_change,
    load_proxy_settings,
};
use crate::settings::SettingsManager;
use crate::singbox::{self, SingboxManager};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::str::FromStr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState as GsState};
use tauri_plugin_notification::NotificationExt;

pub const SHORTCUT_SETTINGS_KEY: &str = "shortcuts";
const TRIGGER_DEBOUNCE: Duration = Duration::from_millis(350);

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShortcutAction {
    ToggleSystemProxy,
    ToggleTun,
    ToggleMode,
    ToggleCore,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ShortcutSettings {
    #[serde(default)]
    pub toggle_system_proxy: Option<String>,
    #[serde(default)]
    pub toggle_tun: Option<String>,
    #[serde(default)]
    pub toggle_mode: Option<String>,
    #[serde(default)]
    pub toggle_core: Option<String>,
    #[serde(default = "default_true")]
    pub notify_on_trigger: bool,
}

impl Default for ShortcutSettings {
    fn default() -> Self {
        Self {
            toggle_system_proxy: None,
            toggle_tun: None,
            toggle_mode: None,
            toggle_core: None,
            notify_on_trigger: true,
        }
    }
}

impl ShortcutSettings {
    fn normalized_opt(raw: Option<String>) -> Option<String> {
        raw.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
    }

    pub fn normalized(self) -> Self {
        Self {
            toggle_system_proxy: Self::normalized_opt(self.toggle_system_proxy),
            toggle_tun: Self::normalized_opt(self.toggle_tun),
            toggle_mode: Self::normalized_opt(self.toggle_mode),
            toggle_core: Self::normalized_opt(self.toggle_core),
            notify_on_trigger: self.notify_on_trigger,
        }
    }

    pub fn entries(&self) -> [(ShortcutAction, Option<&str>); 4] {
        [
            (
                ShortcutAction::ToggleSystemProxy,
                self.toggle_system_proxy.as_deref(),
            ),
            (ShortcutAction::ToggleTun, self.toggle_tun.as_deref()),
            (ShortcutAction::ToggleMode, self.toggle_mode.as_deref()),
            (ShortcutAction::ToggleCore, self.toggle_core.as_deref()),
        ]
    }
}

#[derive(Default)]
pub struct ShortcutManagerState {
    bindings: Mutex<HashMap<Shortcut, ShortcutAction>>,
    paused: AtomicBool,
    last_triggered: Mutex<HashMap<ShortcutAction, Instant>>,
}

impl ShortcutManagerState {
    pub fn set_paused(&self, paused: bool) {
        self.paused.store(paused, Ordering::Relaxed);
    }

    pub fn is_paused(&self) -> bool {
        self.paused.load(Ordering::Relaxed)
    }

    fn set_bindings(&self, next: HashMap<Shortcut, ShortcutAction>) {
        if let Ok(mut guard) = self.bindings.lock() {
            *guard = next;
        }
    }

    fn lookup_action(&self, shortcut: &Shortcut) -> Option<ShortcutAction> {
        self.bindings
            .lock()
            .ok()
            .and_then(|guard| guard.get(shortcut).copied())
    }

    fn allow_trigger(&self, action: ShortcutAction) -> bool {
        let Ok(mut guard) = self.last_triggered.lock() else {
            return true;
        };
        let now = Instant::now();
        if let Some(prev) = guard.get(&action) {
            if now.duration_since(*prev) < TRIGGER_DEBOUNCE {
                return false;
            }
        }
        guard.insert(action, now);
        true
    }
}

pub fn parse_and_validate_shortcut(raw: &str) -> Result<Shortcut, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Shortcut cannot be empty".to_string());
    }
    let parsed = Shortcut::from_str(trimmed)
        .map_err(|e| format!("Invalid shortcut '{trimmed}': {e}"))?;
    if parsed.mods.is_empty() {
        return Err(format!(
            "Global shortcut '{trimmed}' must include at least one modifier key (Ctrl/Cmd, Alt, or Shift)"
        ));
    }
    Ok(parsed)
}

pub fn parse_shortcut_bindings(
    settings: &ShortcutSettings,
) -> Result<Vec<(Shortcut, ShortcutAction, String)>, String> {
    let mut parsed = Vec::new();
    let mut seen = HashSet::new();

    for (action, opt_raw) in settings.entries() {
        let Some(raw) = opt_raw else {
            continue;
        };
        let shortcut = parse_and_validate_shortcut(raw)?;
        if !seen.insert(shortcut) {
            return Err(format!(
                "Duplicate global shortcut '{raw}': each action must use a unique key combination"
            ));
        }
        parsed.push((shortcut, action, raw.to_string()));
    }

    Ok(parsed)
}

pub fn load_shortcut_settings(settings: &SettingsManager) -> ShortcutSettings {
    settings
        .get_value(SHORTCUT_SETTINGS_KEY)
        .and_then(|v| serde_json::from_value::<ShortcutSettings>(v).ok())
        .map(ShortcutSettings::normalized)
        .unwrap_or_default()
}

fn persist_shortcut_settings(
    settings: &SettingsManager,
    shortcuts: &ShortcutSettings,
) -> Result<(), String> {
    let value = serde_json::to_value(shortcuts).map_err(|e| e.to_string())?;
    settings.set(SHORTCUT_SETTINGS_KEY, value)
}

pub fn setup_shortcuts(app: &AppHandle) {
    let settings = app.state::<SettingsManager>();
    let saved = load_shortcut_settings(&settings);
    let state = app.state::<ShortcutManagerState>();

    let gs = app.global_shortcut();
    let mut active = HashMap::new();
    for (action, opt_raw) in saved.entries() {
        let Some(raw) = opt_raw else {
            continue;
        };
        match parse_and_validate_shortcut(raw) {
            Ok(shortcut) => {
                if let Err(err) = gs.register(shortcut) {
                    tracing::warn!(
                        category = "Shortcuts",
                        "Failed to register global shortcut '{}' on startup: {}",
                        raw,
                        err
                    );
                } else {
                    active.insert(shortcut, action);
                }
            }
            Err(err) => {
                tracing::warn!(
                    category = "Shortcuts",
                    "Ignoring invalid saved shortcut '{}': {}",
                    raw,
                    err
                );
            }
        }
    }

    state.set_bindings(active);
}

pub fn send_notification(app: &AppHandle, title: &str, body: &str) {
    let _ = app.notification().builder().title(title).body(body).show();
}

pub fn handle_shortcut_event(app: &AppHandle, shortcut: &Shortcut, event_state: GsState) {
    if event_state != GsState::Pressed {
        return;
    }

    let Some(state) = app.try_state::<ShortcutManagerState>() else {
        return;
    };
    if state.is_paused() {
        return;
    }
    let Some(action) = state.lookup_action(shortcut) else {
        return;
    };
    if !state.allow_trigger(action) {
        return;
    }

    let app_handle = app.clone();
    tauri::async_runtime::spawn(async move {
        execute_shortcut_action(&app_handle, action).await;
    });
}

async fn execute_shortcut_action(app: &AppHandle, action: ShortcutAction) {
    let settings = app.state::<SettingsManager>();
    let notify = load_shortcut_settings(&settings).notify_on_trigger;
    let strings = app
        .try_state::<I18nState>()
        .map(|s| s.current().strings())
        .unwrap_or_else(|| crate::i18n::Locale::En.strings());

    match action {
        ShortcutAction::ToggleSystemProxy => {
            let next_enabled = !load_proxy_settings(&settings).system_proxy;
            match apply_system_proxy_change(app, next_enabled).await {
                Ok(saved) => {
                    if notify {
                        let state_label = if saved.system_proxy {
                            strings.notify_state_on
                        } else {
                            strings.notify_state_off
                        };
                        send_notification(
                            app,
                            "Singland",
                            &format!("{}: {}", strings.tray_system_proxy, state_label),
                        );
                    }
                }
                Err(err) => {
                    tracing::error!(
                        category = "Shortcuts",
                        "Failed to toggle system proxy via shortcut: {}",
                        err
                    );
                    send_notification(app, strings.tray_system_proxy, &err);
                }
            }
        }
        ShortcutAction::ToggleTun => {
            let next_enabled = !load_proxy_settings(&settings).tun.enabled;
            match apply_tun_enabled_change(app, next_enabled).await {
                Ok(saved) => {
                    if notify {
                        let state_label = if saved.tun.enabled {
                            strings.notify_state_on
                        } else {
                            strings.notify_state_off
                        };
                        send_notification(
                            app,
                            "Singland",
                            &format!("{}: {}", strings.tray_tun_mode, state_label),
                        );
                    }
                }
                Err(err) => {
                    tracing::error!(
                        category = "Shortcuts",
                        "Failed to toggle TUN mode via shortcut: {}",
                        err
                    );
                    if !err.starts_with("PRIVILEGE_REQUIRED:") {
                        send_notification(app, strings.tray_tun_mode, &err);
                    }
                }
            }
        }
        ShortcutAction::ToggleMode => {
            let current_mode = load_proxy_settings(&settings).mode;
            let next_mode = if current_mode == "global" {
                "rule"
            } else {
                "global"
            };
            match apply_proxy_mode_change(app, next_mode).await {
                Ok(saved) => {
                    if notify {
                        let mode_label = match saved.mode.as_str() {
                            "global" => strings.tray_mode_global,
                            "direct" => strings.tray_mode_direct,
                            _ => strings.tray_mode_rule,
                        };
                        send_notification(
                            app,
                            "Singland",
                            &format!("{}: {}", strings.tray_mode_menu, mode_label),
                        );
                    }
                }
                Err(err) => {
                    tracing::error!(
                        category = "Shortcuts",
                        "Failed to switch proxy mode via shortcut: {}",
                        err
                    );
                    send_notification(app, strings.tray_mode_menu, &err);
                }
            }
        }
        ShortcutAction::ToggleCore => {
            let singbox = app.state::<SingboxManager>();
            let status = singbox.status().await;
            let is_active = matches!(
                status.as_str(),
                "running" | "starting" | "installing" | "restarting"
            );
            let res = if is_active {
                singbox::stop_core_and_persist(app).await.map(|_| false)
            } else {
                singbox::start_selected_profile(app).await.map(|_| true)
            };
            match res {
                Ok(started) => {
                    if notify {
                        let label = if started {
                            strings.tray_status_running
                        } else {
                            strings.tray_status_stopped
                        };
                        send_notification(app, "Singland", &format!("sing-box: {label}"));
                    }
                }
                Err(err) => {
                    tracing::error!(
                        category = "Shortcuts",
                        "Failed to toggle sing-box core via shortcut: {}",
                        err
                    );
                    if !err.starts_with("PRIVILEGE_REQUIRED:") {
                        let body = if err == "NO_PROFILE_SELECTED" {
                            strings.tray_no_profiles
                        } else {
                            &err
                        };
                        send_notification(app, "Singland", body);
                    }
                }
            }
        }
    }
}

#[tauri::command]
pub fn get_shortcut_settings(settings: State<'_, SettingsManager>) -> ShortcutSettings {
    load_shortcut_settings(&settings)
}

#[tauri::command]
pub fn save_shortcut_settings(
    shortcut_settings: ShortcutSettings,
    app: AppHandle,
    settings: State<'_, SettingsManager>,
    state: State<'_, ShortcutManagerState>,
) -> Result<ShortcutSettings, String> {
    let normalized = shortcut_settings.normalized();
    let parsed_entries = parse_shortcut_bindings(&normalized)?;

    let previous_settings = load_shortcut_settings(&settings);
    let previous_entries = parse_shortcut_bindings(&previous_settings).unwrap_or_default();

    let gs = app.global_shortcut();
    let _ = gs.unregister_all();

    let mut registered_map = HashMap::with_capacity(parsed_entries.len());
    let mut register_error: Option<String> = None;

    for (shortcut, action, raw_label) in &parsed_entries {
        if let Err(err) = gs.register(*shortcut) {
            register_error = Some(format!(
                "Failed to register shortcut '{raw_label}' (it may already be in use by another application): {err}"
            ));
            break;
        }
        registered_map.insert(*shortcut, *action);
    }

    if let Some(err) = register_error {
        let _ = gs.unregister_all();
        let mut rollback_map = HashMap::new();
        for (shortcut, action, _) in previous_entries {
            if gs.register(shortcut).is_ok() {
                rollback_map.insert(shortcut, action);
            }
        }
        state.set_bindings(rollback_map);
        return Err(err);
    }

    persist_shortcut_settings(&settings, &normalized)?;
    state.set_bindings(registered_map);
    let _ = app.emit("shortcuts://settings-changed", &normalized);
    Ok(normalized)
}

#[tauri::command]
pub fn set_shortcuts_paused(paused: bool, state: State<'_, ShortcutManagerState>) {
    state.set_paused(paused);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_modifiers_and_duplicates() {
        assert!(parse_and_validate_shortcut("Ctrl+Alt+P").is_ok());
        assert!(parse_and_validate_shortcut("CommandOrControl+Shift+T").is_ok());
        assert!(parse_and_validate_shortcut("KeyA").is_err());
        assert!(parse_and_validate_shortcut("").is_err());

        let dup = ShortcutSettings {
            toggle_system_proxy: Some("Ctrl+Alt+P".to_string()),
            toggle_tun: Some("Control+Alt+P".to_string()),
            toggle_mode: None,
            toggle_core: None,
            notify_on_trigger: true,
        };
        assert!(parse_shortcut_bindings(&dup).is_err());

        let valid = ShortcutSettings {
            toggle_system_proxy: Some("Ctrl+Alt+P".to_string()),
            toggle_tun: Some("Ctrl+Alt+T".to_string()),
            toggle_mode: Some("Ctrl+Alt+M".to_string()),
            toggle_core: Some("Ctrl+Alt+K".to_string()),
            notify_on_trigger: false,
        };
        let bindings = parse_shortcut_bindings(&valid).unwrap();
        assert_eq!(bindings.len(), 4);
    }

    #[test]
    fn defaults_are_empty_with_notifications_enabled() {
        let def = ShortcutSettings::default();
        assert!(def.toggle_system_proxy.is_none());
        assert!(def.toggle_tun.is_none());
        assert!(def.toggle_mode.is_none());
        assert!(def.toggle_core.is_none());
        assert!(def.notify_on_trigger);

        let parsed: ShortcutSettings = serde_json::from_str("{}").unwrap();
        assert_eq!(parsed, def);
    }
}
