#[allow(unused_imports)]
use super::*;

#[tauri::command]
pub async fn start_singbox(
    profile_path: String,
    app: AppHandle,
    manager: State<'_, SingboxManager>,
) -> Result<(), String> {
    manager.start(app, profile_path).await
}

#[tauri::command]
pub async fn stop_singbox(
    app: AppHandle,
    manager: State<'_, SingboxManager>,
) -> Result<(), String> {
    manager.stop(&app).await
}

#[tauri::command]
pub async fn restart_singbox(
    profile_path: String,
    app: AppHandle,
    manager: State<'_, SingboxManager>,
) -> Result<(), String> {
    manager.restart(app, profile_path).await
}

#[tauri::command]
pub async fn get_singbox_status(manager: State<'_, SingboxManager>) -> Result<String, String> {
    Ok(manager.status().await)
}

