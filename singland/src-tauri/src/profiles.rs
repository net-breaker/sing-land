use crate::config::AppConfig;
use chrono::Utc;
use notify::{RecommendedWatcher, RecursiveMode};
use notify_debouncer_mini::{new_debouncer, DebounceEventResult, Debouncer};
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Emitter, State};

const MAX_WIREGUARD_CONF_BYTES: u64 = 1024 * 1024;
static TMP_WRITE_SEQ: AtomicU64 = AtomicU64::new(0);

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

fn canonicalize_allowed_dir(allowed_dir: &Path) -> Result<PathBuf, String> {
    fs::canonicalize(allowed_dir)
        .map_err(|e| format!("Failed to resolve profiles directory: {e}"))
}

/// Validates that `raw_path` resolves strictly inside `allowed_dir` (preventing path traversal and
/// symlink escape). When `allow_nonexistent` is true, the parent directory must exist inside
/// `allowed_dir` and the final path component must be a normal file name.
pub(crate) fn resolve_profile_path(
    raw_path: &str,
    allowed_dir: &Path,
    allow_nonexistent: bool,
) -> Result<PathBuf, String> {
    let allowed_root = canonicalize_allowed_dir(allowed_dir)?;
    let target = Path::new(raw_path);

    if target.exists() {
        let canonical = fs::canonicalize(target)
            .map_err(|e| format!("Failed to resolve path {raw_path}: {e}"))?;
        if !canonical.starts_with(&allowed_root) || canonical == allowed_root {
            return Err("Access denied: path is outside the profiles directory".to_string());
        }
        return Ok(canonical);
    }

    if !allow_nonexistent {
        return Err(format!("File not found: {raw_path}"));
    }

    let file_name = target
        .file_name()
        .ok_or_else(|| "Access denied: invalid file path".to_string())?;
    let mut name_components = Path::new(file_name).components();
    match (name_components.next(), name_components.next()) {
        (Some(Component::Normal(_)), None) => {}
        _ => return Err("Access denied: invalid file name".to_string()),
    }

    let parent = target
        .parent()
        .ok_or_else(|| "Access denied: missing parent directory".to_string())?;
    let canonical_parent = fs::canonicalize(parent)
        .map_err(|e| format!("Failed to resolve parent directory: {e}"))?;
    if !canonical_parent.starts_with(&allowed_root) {
        return Err("Access denied: path is outside the profiles directory".to_string());
    }

    Ok(canonical_parent.join(file_name))
}

pub(crate) fn write_file_atomic(target: &Path, content: &str) -> Result<(), String> {
    let parent = target
        .parent()
        .ok_or_else(|| "Target path has no parent directory".to_string())?;
    let seq = TMP_WRITE_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp_name = format!(".singland-write-{}-{}.tmp", std::process::id(), seq);
    let tmp_path = parent.join(tmp_name);

    if let Err(e) = fs::write(&tmp_path, content) {
        let _ = fs::remove_file(&tmp_path);
        return Err(e.to_string());
    }

    if let Err(e) = fs::rename(&tmp_path, target) {
        let _ = fs::remove_file(&tmp_path);
        return Err(e.to_string());
    }

    Ok(())
}

fn read_wireguard_conf_from_path(raw_path: &str) -> Result<String, String> {
    let path = Path::new(raw_path);
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();
    if ext != "conf" && ext != "txt" {
        return Err("Only .conf and .txt WireGuard configuration files are allowed".to_string());
    }

    let meta = fs::metadata(path).map_err(|e| e.to_string())?;
    if !meta.is_file() {
        return Err("Selected path is not a regular file".to_string());
    }
    if meta.len() > MAX_WIREGUARD_CONF_BYTES {
        return Err("WireGuard configuration file is too large (max 1 MB)".to_string());
    }

    fs::read_to_string(path).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn file_exists(path: String, config: State<'_, AppConfig>) -> bool {
    resolve_profile_path(&path, &config.profiles_directory, false).is_ok()
}

#[tauri::command]
pub fn is_file(path: String) -> bool {
    Path::new(&path).is_file()
}

#[tauri::command]
pub fn read_text_file(path: String, config: State<'_, AppConfig>) -> Result<String, String> {
    let resolved = resolve_profile_path(&path, &config.profiles_directory, false)?;
    fs::read_to_string(&resolved).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn read_wireguard_conf_file(path: String) -> Result<String, String> {
    read_wireguard_conf_from_path(&path)
}

#[tauri::command]
pub fn write_text_file(
    path: String,
    content: String,
    config: State<'_, AppConfig>,
) -> Result<(), String> {
    let resolved = resolve_profile_path(&path, &config.profiles_directory, true)?;
    write_file_atomic(&resolved, &content)
}

#[tauri::command]
pub fn delete_file(path: String, config: State<'_, AppConfig>) -> Result<(), String> {
    let resolved = match resolve_profile_path(&path, &config.profiles_directory, false) {
        Ok(p) => p,
        Err(e) if e.starts_with("File not found:") => return Ok(()),
        Err(e) => return Err(e),
    };
    if !resolved.is_file() {
        return Err("Access denied: target is not a file".to_string());
    }
    fs::remove_file(&resolved).map_err(|e| e.to_string())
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

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "singland-profiles-test-{}-{}-{}",
            name,
            std::process::id(),
            Utc::now().timestamp_nanos_opt().unwrap_or_default()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn resolve_profile_path_blocks_traversal_outside_allowed_dir() {
        let base = temp_dir("traversal");
        let allowed = base.join("profiles");
        fs::create_dir_all(&allowed).unwrap();
        let outside = base.join("secret.json");
        fs::write(&outside, "{}").unwrap();

        let err = resolve_profile_path(outside.to_str().unwrap(), &allowed, false).unwrap_err();
        assert!(err.contains("outside the profiles directory"));

        let traversal = allowed.join("..").join("secret.json");
        let err = resolve_profile_path(traversal.to_str().unwrap(), &allowed, true).unwrap_err();
        assert!(err.contains("outside the profiles directory"));

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn write_file_atomic_and_resolve_inside_allowed_dir() {
        let allowed = temp_dir("atomic");
        let target = allowed.join("profile.json");

        let resolved = resolve_profile_path(target.to_str().unwrap(), &allowed, true).unwrap();
        write_file_atomic(&resolved, r#"{"log":{}}"#).unwrap();
        assert_eq!(fs::read_to_string(&resolved).unwrap(), r#"{"log":{}}"#);

        let _ = fs::remove_dir_all(&allowed);
    }

    #[test]
    fn read_wireguard_conf_rejects_disallowed_extensions() {
        let dir = temp_dir("wg-ext");
        let bad = dir.join("secret.json");
        fs::write(&bad, "{}").unwrap();

        let err = read_wireguard_conf_from_path(bad.to_str().unwrap()).unwrap_err();
        assert!(err.contains("Only .conf and .txt"));

        let good = dir.join("wg0.conf");
        fs::write(&good, "[Interface]\nPrivateKey = abc\n").unwrap();
        let content = read_wireguard_conf_from_path(good.to_str().unwrap()).unwrap();
        assert!(content.contains("[Interface]"));

        let _ = fs::remove_dir_all(&dir);
    }
}
