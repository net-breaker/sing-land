use crate::clash_converter::{
    convert_clash_yaml_to_singbox, is_likely_singbox_json, try_convert_clash_yaml, ConversionStats,
};
use crate::config::AppConfig;
use crate::singbox_migrator::migrate_legacy_singbox_config;
use chrono::Utc;
use notify::{RecommendedWatcher, RecursiveMode};
use notify_debouncer_mini::{new_debouncer, DebounceEventResult, Debouncer};
use serde::Serialize;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Emitter, State};

const MAX_WIREGUARD_CONF_BYTES: u64 = 1024 * 1024;
const MAX_PROFILE_FILE_BYTES: u64 = 20 * 1024 * 1024; // 20 MB
static TMP_WRITE_SEQ: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportProfileFileResult {
    pub path: String,
    pub detected_format: String,
    pub warnings: Vec<String>,
    pub stats: Option<ConversionStats>,
}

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

fn allocate_unique_profile_path(profiles_dir: &Path) -> Result<(PathBuf, fs::File), String> {
    let base_ts = Utc::now().timestamp_millis();
    let mut suffix: u64 = 0;
    loop {
        let filename = if suffix == 0 {
            format!("{}.json", base_ts)
        } else {
            format!("{}-{}.json", base_ts, suffix)
        };
        let candidate = profiles_dir.join(filename);
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(file) => return Ok((candidate, file)),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                suffix += 1;
                continue;
            }
            Err(e) => return Err(e.to_string()),
        }
    }
}

pub(crate) fn import_profile_file_into_dir(
    src_path: &str,
    profiles_dir: &Path,
) -> Result<ImportProfileFileResult, String> {
    let path = Path::new(src_path);
    let meta = fs::metadata(path).map_err(|e| format!("Failed to read profile file: {e}"))?;
    if !meta.is_file() {
        return Err("Selected path is not a regular file".to_string());
    }
    if meta.len() > MAX_PROFILE_FILE_BYTES {
        return Err("Profile file exceeds maximum allowed size (20 MB)".to_string());
    }

    let raw_content = fs::read_to_string(path)
        .map_err(|e| format!("Failed to read profile as UTF-8 text: {e}"))?;

    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();

    let (final_content, detected_format, warnings, stats) = if is_likely_singbox_json(&raw_content)
    {
        let migrated = migrate_legacy_singbox_config(&raw_content)?;
        (
            migrated.config_json,
            "singbox".to_string(),
            migrated.warnings,
            None,
        )
    } else if matches!(ext.as_str(), "yaml" | "yml") {
        let converted = convert_clash_yaml_to_singbox(&raw_content)?;
        (
            converted.singbox_json,
            "clash".to_string(),
            converted.warnings,
            Some(converted.stats),
        )
    } else if let Some(converted) = try_convert_clash_yaml(&raw_content)? {
        (
            converted.singbox_json,
            "clash".to_string(),
            converted.warnings,
            Some(converted.stats),
        )
    } else {
        return Err(
            "Unsupported profile format: expected a valid sing-box JSON or Clash YAML configuration"
                .to_string(),
        );
    };

    let (target_path, file) = allocate_unique_profile_path(profiles_dir)?;
    drop(file);
    if let Err(e) = write_file_atomic(&target_path, &final_content) {
        let _ = fs::remove_file(&target_path);
        return Err(e);
    }

    Ok(ImportProfileFileResult {
        path: target_path.to_string_lossy().to_string(),
        detected_format,
        warnings,
        stats,
    })
}

#[tauri::command]
pub async fn import_profile_file(
    src_path: String,
    config: State<'_, AppConfig>,
) -> Result<ImportProfileFileResult, String> {
    let profiles_dir = config.profiles_directory.clone();
    tokio::task::spawn_blocking(move || import_profile_file_into_dir(&src_path, &profiles_dir))
        .await
        .map_err(|e| format!("Profile import worker failed: {e}"))?
}

#[tauri::command]
pub fn copy_profile_file(src_path: String, config: State<'_, AppConfig>) -> Result<String, String> {
    let mut src = fs::File::open(&src_path).map_err(|e| e.to_string())?;
    let (target_path, mut dst) = allocate_unique_profile_path(&config.profiles_directory)?;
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

    #[test]
    fn import_profile_file_handles_json_clash_yaml_and_invalid_input() {
        let base = temp_dir("import-profile");
        let profiles_dir = base.join("profiles");
        fs::create_dir_all(&profiles_dir).unwrap();

        let sb_src = base.join("native.json");
        fs::write(&sb_src, r#"{"outbounds":[{"type":"direct","tag":"direct"}]}"#).unwrap();
        let sb_res = import_profile_file_into_dir(sb_src.to_str().unwrap(), &profiles_dir).unwrap();
        assert_eq!(sb_res.detected_format, "singbox");
        assert!(sb_res.warnings.is_empty());
        assert!(Path::new(&sb_res.path).is_file());

        let clash_src = base.join("airport.yaml");
        fs::write(
            &clash_src,
            "proxies:\n  - name: NodeA\n    type: ss\n    server: 1.2.3.4\n    port: 8388\n    cipher: aes-256-gcm\n    password: pass\nrules:\n  - MATCH,NodeA\n",
        )
        .unwrap();
        let clash_res =
            import_profile_file_into_dir(clash_src.to_str().unwrap(), &profiles_dir).unwrap();
        assert_eq!(clash_res.detected_format, "clash");
        let converted_json: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&clash_res.path).unwrap()).unwrap();
        assert!(converted_json["outbounds"].is_array());

        let invalid_src = base.join("garbage.txt");
        fs::write(&invalid_src, "not json and not clash").unwrap();
        assert!(import_profile_file_into_dir(invalid_src.to_str().unwrap(), &profiles_dir).is_err());

        let legacy_sb = base.join("legacy-sb.json");
        fs::write(
            &legacy_sb,
            r#"{
                "dns": {
                    "servers": [
                        { "tag": "local", "address": "https://223.5.5.5/dns-query", "detour": "direct" }
                    ],
                    "rules": [
                        { "outbound": ["any"], "server": "local" }
                    ]
                },
                "outbounds": [{ "type": "direct", "tag": "direct" }]
            }"#,
        )
        .unwrap();
        let legacy_res =
            import_profile_file_into_dir(legacy_sb.to_str().unwrap(), &profiles_dir).unwrap();
        assert_eq!(legacy_res.detected_format, "singbox");
        assert!(!legacy_res.warnings.is_empty());
        let migrated_json: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&legacy_res.path).unwrap()).unwrap();
        assert_eq!(migrated_json["dns"]["servers"][0]["type"], "https");
        assert_eq!(migrated_json["dns"]["servers"][0]["server"], "223.5.5.5");
        assert!(migrated_json["dns"]["servers"][0].get("detour").is_none());
        assert_eq!(migrated_json["route"]["default_domain_resolver"], "local");

        let _ = fs::remove_dir_all(&base);
    }
}
