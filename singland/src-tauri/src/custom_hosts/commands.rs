#[allow(unused_imports)]
use super::*;

#[tauri::command]
pub fn get_custom_hosts(settings: State<'_, SettingsManager>) -> Vec<CustomHostEntry> {
    load_custom_hosts(&settings)
}

#[tauri::command]
pub async fn save_custom_hosts(
    app: AppHandle,
    entries: Vec<CustomHostEntry>,
    settings: State<'_, SettingsManager>,
    singbox: State<'_, SingboxManager>,
) -> Result<Vec<CustomHostEntry>, String> {
    let prev = load_custom_hosts(&settings);
    let saved = persist_custom_hosts(&settings, &entries)?;
    let _ = app.emit("custom-hosts://updated", &saved);

    if prev != saved && singbox.status().await == "running" {
        if let Some(profile_path) = singbox.current_profile_path().await {
            if let Err(err) = singbox.restart(app.clone(), profile_path).await {
                tracing::error!(
                    category = "CustomHosts",
                    "Failed to restart sing-box after saving custom hosts: {}",
                    err
                );
                return Err(err);
            }
        }
    }

    Ok(saved)
}

#[tauri::command]
pub fn parse_hosts_text(content: String) -> Result<Vec<CustomHostEntry>, String> {
    parse_hosts_text_entries(&content)
}
