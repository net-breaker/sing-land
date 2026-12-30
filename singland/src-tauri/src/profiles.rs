use crate::config::AppConfig;
use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use base64::Engine;
use chrono::Utc;
use notify::{RecommendedWatcher, RecursiveMode};
use notify_debouncer_mini::{new_debouncer, DebounceEventResult, Debouncer};
use serde::Deserialize;
use serde_json::Value;
use std::fs;
use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Emitter, State};

pub struct ProfileWatcherState(#[allow(dead_code)] pub Mutex<Option<Debouncer<RecommendedWatcher>>>);

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum SubscribeAuthorization {
    Basic { username: String, password: String },
    Bearer { token: String },
}

pub fn start_profiles_watcher(
    app: AppHandle,
    profiles_dir: &Path,
) -> Result<Debouncer<RecommendedWatcher>, Box<dyn std::error::Error>> {
    let mut debouncer = new_debouncer(Duration::from_millis(300), move |res: DebounceEventResult| {
        if let Ok(events) = res {
            for event in events {
                let changed = event.path.to_string_lossy().to_string();
                let _ = app.emit("profiles://file-changed", changed);
            }
        }
    })?;

    debouncer
        .watcher()
        .watch(profiles_dir, RecursiveMode::NonRecursive)?;

    Ok(debouncer)
}

#[tauri::command]
pub fn file_exists(path: String) -> bool {
    Path::new(&path).exists()
}

#[tauri::command]
pub fn is_file(path: String) -> bool {
    Path::new(&path).is_file()
}

#[tauri::command]
pub fn read_text_file(path: String) -> Result<String, String> {
    fs::read_to_string(&path).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn write_text_file(path: String, content: String) -> Result<(), String> {
    fs::write(&path, content).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn delete_file(path: String) -> Result<(), String> {
    let p = Path::new(&path);
    if p.exists() {
        fs::remove_file(p).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
pub fn copy_profile_file(src_path: String, config: State<'_, AppConfig>) -> Result<String, String> {
    let filename = format!("{}.json", Utc::now().timestamp_millis());
    let target_path = config.profiles_directory.join(filename);
    fs::copy(&src_path, &target_path).map_err(|e| e.to_string())?;
    Ok(target_path.to_string_lossy().to_string())
}

#[tauri::command]
pub async fn fetch_remote_profile(
    url: String,
    authorization: Option<SubscribeAuthorization>,
    timeout_ms: Option<u64>,
    config: State<'_, AppConfig>,
) -> Result<String, String> {
    let timeout = Duration::from_millis(timeout_ms.unwrap_or(10_000));
    let client = reqwest::Client::builder()
        .timeout(timeout)
        .build()
        .map_err(|e| e.to_string())?;

    let mut req = client.get(&url);
    if let Some(auth) = authorization {
        match auth {
            SubscribeAuthorization::Basic { username, password } => {
                let encoded = BASE64_STANDARD.encode(format!("{username}:{password}"));
                req = req.header("Authorization", format!("Basic {encoded}"));
            }
            SubscribeAuthorization::Bearer { token } => {
                req = req.header("Authorization", format!("Bearer {token}"));
            }
        }
    }

    let response = req
        .send()
        .await
        .map_err(|e| e.to_string())?
        .error_for_status()
        .map_err(|e| e.to_string())?;

    let bytes = response.bytes().await.map_err(|e| e.to_string())?;
    let filename = format!("{}.json", Utc::now().timestamp_millis());
    let target_path = config.profiles_directory.join(filename);
    fs::write(&target_path, &bytes).map_err(|e| e.to_string())?;
    Ok(target_path.to_string_lossy().to_string())
}

#[tauri::command]
pub async fn test_remote_connection(
    schema: String,
    host: String,
    port: u16,
    authorization: String,
) -> Result<String, String> {
    let url = format!("{schema}{host}:{port}/version");
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
        .map_err(|e| e.to_string())?;

    let response = client
        .get(&url)
        .header("Authorization", format!("Bearer {authorization}"))
        .send()
        .await
        .map_err(|e| e.to_string())?
        .error_for_status()
        .map_err(|e| e.to_string())?;

    let payload: Value = response.json().await.map_err(|e| e.to_string())?;
    payload
        .get("version")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .ok_or_else(|| "Invalid version".to_string())
}
