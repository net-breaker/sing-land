use crate::config::AppConfig;
use chrono::Utc;
use notify::{RecommendedWatcher, RecursiveMode};
use notify_debouncer_mini::{new_debouncer, DebounceEventResult, Debouncer};
use std::fs;
use std::io;
use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Emitter, State};

pub struct ProfileWatcherState(#[allow(dead_code)] pub Mutex<Option<Debouncer<RecommendedWatcher>>>);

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
    let mut src = fs::File::open(&src_path).map_err(|e| e.to_string())?;
    let base_ts = Utc::now().timestamp_millis();
    let mut suffix: u64 = 0;
    let (target_path, mut dst) = loop {
        let filename = if suffix == 0 {
            format!("{}.json", base_ts)
        } else {
            format!("{}-{}.json", base_ts, suffix)
        };
        let candidate = config.profiles_directory.join(filename);
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(file) => break (candidate, file),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                suffix += 1;
                continue;
            }
            Err(e) => return Err(e.to_string()),
        }
    };
    if let Err(e) = io::copy(&mut src, &mut dst) {
        let _ = fs::remove_file(&target_path);
        return Err(e.to_string());
    }
    Ok(target_path.to_string_lossy().to_string())
}
