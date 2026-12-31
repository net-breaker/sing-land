#[allow(unused_imports)]
use super::*;

#[tauri::command]
pub async fn get_updater_state(manager: State<'_, UpdaterManager>) -> Result<UpdaterStateDto, String> {
    Ok(manager.snapshot().await)
}

#[tauri::command]
pub fn get_updater_settings(settings: State<'_, SettingsManager>) -> UpdaterSettings {
    load_updater_settings(&settings)
}

#[tauri::command]
pub fn save_updater_settings(
    updater_settings: UpdaterSettings,
    app: AppHandle,
    settings: State<'_, SettingsManager>,
) -> Result<UpdaterSettings, String> {
    let saved = persist_updater_settings(&settings, &updater_settings)?;
    let _ = app.emit("updater://settings-changed", &saved);
    Ok(saved)
}

#[tauri::command]
pub async fn check_for_updates(
    manual: bool,
    app: AppHandle,
) -> Result<UpdaterStateDto, String> {
    run_check_for_updates(&app, manual).await
}

#[tauri::command]
pub async fn download_update(app: AppHandle) -> Result<UpdaterStateDto, String> {
    run_download_update(&app).await
}

#[tauri::command]
pub async fn install_update_and_restart(app: AppHandle) -> Result<(), String> {
    run_install_and_restart(&app).await
}

#[tauri::command]
pub async fn skip_update_version(
    version: String,
    app: AppHandle,
    settings: State<'_, SettingsManager>,
    manager: State<'_, UpdaterManager>,
) -> Result<UpdaterSettings, String> {
    let mut current = load_updater_settings(&settings);
    let trimmed = version.trim();
    current.skipped_version = if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    };
    let saved = persist_updater_settings(&settings, &current)?;
    {
        let mut pending = manager.inner.pending.lock().await;
        *pending = None;
    }
    let next_state = {
        let mut state = manager.inner.state.lock().await;
        if state
            .available
            .as_ref()
            .is_some_and(|a| is_version_skipped(&saved, &a.version))
        {
            state.status = "idle".to_string();
            state.available = None;
            state.downloaded_bytes = 0;
            state.total_bytes = None;
            state.error = None;
        }
        state.clone()
    };
    let _ = app.emit("updater://settings-changed", &saved);
    let _ = app.emit("updater://state", &next_state);
    Ok(saved)
}

