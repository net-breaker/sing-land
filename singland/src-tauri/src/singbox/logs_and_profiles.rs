#[allow(unused_imports)]
use super::*;

pub(super) fn record_singbox_log(log: &SingboxLog) {
    match log.level.as_str() {
        "INFO" | "PANIC" | "UNKNOWN" => tracing::info!(category = "sing-box", "{}", log.message),
        "WARN" => tracing::warn!(category = "sing-box", "{}", log.message),
        "ERROR" => tracing::error!(category = "sing-box", "{}", log.message),
        "TRACE" => tracing::trace!(category = "sing-box", "{}", log.message),
        "DEBUG" => tracing::debug!(category = "sing-box", "{}", log.message),
        "FATAL" => tracing::error!(category = "sing-box", "FATAL: {}", log.message),
        _ => tracing::warn!(category = "sing-box", "{}", log.message),
    }
}

pub(super) async fn handle_singbox_log_line(
    app: &AppHandle,
    inner: &Arc<SingboxInner>,
    direct_generation: u64,
    line: &str,
) {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return;
    }

    let log = parse_singbox_log_line(trimmed);
    if is_singbox_ready_log(&log.message) {
        mark_clash_api_ready(inner, "direct", direct_generation).await;
    }
    observe_singbox_log(app, &log.level, &log.message);
    let _ = app.emit("singbox://log", &log);
    record_singbox_log(&log);

    if log.level == "FATAL" {
        let should_emit = {
            let mut rt = inner.runtime.lock().await;
            rt.status = "stopping".to_string();
            rt.clash_api_ready_tx = None;
            rt.clash_api_ready_rx = None;
            rt.restart_depth == 0
        };
        if should_emit {
            emit_status(app, "stopping");
        }
    }
}

pub fn parse_singbox_log_line(line: &str) -> SingboxLog {
    SingboxLog::from(proto_parse_singbox_log_line(line))
}

#[cfg(test)]
pub fn parse_external_controller(raw: &str) -> Result<String, String> {
    proto_parse_external_controller(raw)
}

#[derive(Debug, Clone)]
pub struct SavedProfileInfo {
    pub id: String,
    pub name: String,
    pub path: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ExternalSettingChangedPayload {
    key: String,
    value: Value,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ExternalProfileSelectedPayload {
    id: String,
    already_restarted: bool,
}

pub fn list_saved_profiles(settings: &SettingsManager) -> Vec<SavedProfileInfo> {
    let Some(Value::Array(items)) = settings.get_value("profile.all") else {
        return Vec::new();
    };

    items
        .into_iter()
        .filter_map(|item| {
            let id = item.get("id")?.as_str()?.trim().to_string();
            let name = item.get("name")?.as_str()?.trim().to_string();
            let path = item.get("path")?.as_str()?.trim().to_string();
            if id.is_empty() || path.is_empty() {
                return None;
            }
            Some(SavedProfileInfo {
                id,
                name: if name.is_empty() {
                    "profile".to_string()
                } else {
                    name
                },
                path,
            })
        })
        .collect()
}

pub fn resolve_selected_profile(settings: &SettingsManager) -> Option<SavedProfileInfo> {
    let selected_id = settings.get_string("profile.selected")?;
    list_saved_profiles(settings)
        .into_iter()
        .find(|p| p.id == selected_id)
}

pub(super) fn resolve_existing_profile_path(
    config: &AppConfig,
    raw_path: &str,
) -> Result<String, String> {
    let resolved =
        crate::profiles::resolve_profile_path(raw_path, &config.profiles_directory, false)?;
    Ok(resolved.to_string_lossy().to_string())
}

pub(super) fn verify_profile_file(config: &AppConfig, raw_path: &str) -> Result<String, String> {
    let resolved = crate::profiles::resolve_profile_path(raw_path, &config.profiles_directory, false)?;
    let content = fs::read_to_string(&resolved)
        .map_err(|e| format!("Failed to read profile {}: {e}", resolved.display()))?;
    serde_json::from_str::<Value>(&content)
        .map_err(|e| format!("Invalid profile JSON: {e}"))?;
    Ok(resolved.to_string_lossy().to_string())
}

pub fn emit_external_setting_changed(app: &AppHandle, key: &str, value: Value) {
    let _ = app.emit(
        "settings://external-changed",
        ExternalSettingChangedPayload {
            key: key.to_string(),
            value,
        },
    );
}

pub async fn start_selected_profile(app: &AppHandle) -> Result<(), String> {
    let settings = app.state::<SettingsManager>();
    let config = app.state::<AppConfig>();
    let singbox = app.state::<SingboxManager>();

    let profile = resolve_selected_profile(&settings)
        .ok_or_else(|| "NO_PROFILE_SELECTED".to_string())?;
    let resolved_path = resolve_existing_profile_path(&config, &profile.path)?;

    singbox.start(app.clone(), resolved_path).await?;
    settings.set("singbox.enabled", Value::Bool(true))?;
    emit_external_setting_changed(app, "singbox.enabled", Value::Bool(true));
    Ok(())
}

/// Immediately spawns `sing-box` in the background during Tauri `setup()` when `singbox.enabled`
/// is persisted as `true` and a valid selected profile exists, overlapping core initialization
/// with WebView + Angular startup.
pub fn spawn_autostart_if_enabled(app: AppHandle) {
    let settings = app.state::<SettingsManager>();
    let enabled = settings
        .get_value("singbox.enabled")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    if !enabled {
        return;
    }

    let Some(profile) = resolve_selected_profile(&settings) else {
        return;
    };
    let config = app.state::<AppConfig>();
    let Ok(resolved_path) = resolve_existing_profile_path(&config, &profile.path) else {
        return;
    };

    tauri::async_runtime::spawn(async move {
        let manager = app.state::<SingboxManager>();
        if manager.status().await != "stopped" {
            return;
        }
        tracing::info!(
            category = "SingboxInfrastructure",
            "Auto-starting sing-box in background on launch for profile {}",
            profile.id
        );
        if let Err(err) = manager.start(app.clone(), resolved_path).await {
            tracing::error!(
                category = "SingboxInfrastructure",
                "Failed to auto-start sing-box on launch: {}",
                err
            );
        }
    });
}

pub async fn stop_core_and_persist(app: &AppHandle) -> Result<(), String> {
    let settings = app.state::<SettingsManager>();
    let singbox = app.state::<SingboxManager>();

    singbox.stop(app).await?;
    settings.set("singbox.enabled", Value::Bool(false))?;
    emit_external_setting_changed(app, "singbox.enabled", Value::Bool(false));
    Ok(())
}

pub async fn restart_active_profile(app: &AppHandle) -> Result<(), String> {
    let settings = app.state::<SettingsManager>();
    let config = app.state::<AppConfig>();
    let singbox = app.state::<SingboxManager>();

    let path = if let Some(current) = singbox.current_profile_path().await {
        current
    } else if let Some(selected) = resolve_selected_profile(&settings) {
        selected.path
    } else {
        return Err("NO_PROFILE_SELECTED".to_string());
    };

    let resolved_path = resolve_existing_profile_path(&config, &path)?;
    singbox.restart(app.clone(), resolved_path).await
}

pub async fn select_profile_from_backend(app: &AppHandle, profile_id: &str) -> Result<(), String> {
    let settings = app.state::<SettingsManager>();
    let config = app.state::<AppConfig>();
    let singbox = app.state::<SingboxManager>();

    let profile = list_saved_profiles(&settings)
        .into_iter()
        .find(|p| p.id == profile_id)
        .ok_or_else(|| "Profile not found".to_string())?;
    let verified_path = verify_profile_file(&config, &profile.path)?;

    settings.set("profile.selected", Value::String(profile.id.clone()))?;
    emit_external_setting_changed(app, "profile.selected", Value::String(profile.id.clone()));

    let status = singbox.status().await;
    let is_active = matches!(
        status.as_str(),
        "running" | "starting" | "installing" | "restarting"
    );

    let _ = app.emit(
        "profiles://external-selected",
        ExternalProfileSelectedPayload {
            id: profile.id.clone(),
            already_restarted: is_active,
        },
    );
    let _ = crate::tray::update_tray_menu_current(app);

    if is_active {
        singbox.restart(app.clone(), verified_path).await?;
    }

    Ok(())
}

