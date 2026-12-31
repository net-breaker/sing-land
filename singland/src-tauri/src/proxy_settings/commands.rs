#[allow(unused_imports)]
use super::*;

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

