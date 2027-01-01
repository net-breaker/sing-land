use crate::tray;
use serde_json::{Map, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use tauri::{AppHandle, State};

static SETTINGS_TMP_SEQ: AtomicU64 = AtomicU64::new(0);

pub struct SettingsManager {
    file_path: PathBuf,
    data: Mutex<Value>,
}

impl SettingsManager {
    pub fn new(setting_dir: &Path) -> Result<Self, Box<dyn std::error::Error>> {
        if !setting_dir.exists() {
            fs::create_dir_all(setting_dir)?;
        }
        let file_path = setting_dir.join("config.json");
        let data = if file_path.exists() {
            let content = fs::read_to_string(&file_path)?;
            serde_json::from_str(&content).unwrap_or_else(|_| Value::Object(Map::new()))
        } else {
            Value::Object(Map::new())
        };

        Ok(Self {
            file_path,
            data: Mutex::new(data),
        })
    }

    pub fn get_all(&self) -> Value {
        self.data
            .lock()
            .map(|guard| guard.clone())
            .unwrap_or_else(|_| Value::Object(Map::new()))
    }

    pub fn get_value(&self, key: &str) -> Option<Value> {
        let guard = self.data.lock().ok()?;
        get_dot_value(&guard, key).cloned()
    }

    pub fn get_string(&self, key: &str) -> Option<String> {
        let guard = self.data.lock().ok()?;
        get_dot_value(&guard, key)?.as_str().map(|s| s.to_string())
    }

    pub fn set(&self, key: &str, value: Value) -> Result<(), String> {
        let _ = self.set_checked(key, value)?;
        Ok(())
    }

    /// Updates `key` and persists to disk only when the effective value changes.
    /// Returns `Ok(true)` if the setting changed and was persisted, `Ok(false)` on a no-op.
    pub fn set_checked(&self, key: &str, value: Value) -> Result<bool, String> {
        let mut guard = self.data.lock().map_err(|e| e.to_string())?;
        let mut next = guard.clone();
        if value.is_null() {
            delete_dot_value(&mut next, key);
        } else {
            set_dot_value(&mut next, key, value);
        }
        if next == *guard {
            return Ok(false);
        }
        persist_atomic(&self.file_path, &next)?;
        *guard = next;
        Ok(true)
    }

    /// Applies multiple key updates atomically with a single disk write.
    /// Returns `Ok(true)` if any value changed.
    #[allow(dead_code)]
    pub fn set_batch(&self, entries: &[(&str, Value)]) -> Result<bool, String> {
        let mut guard = self.data.lock().map_err(|e| e.to_string())?;
        let mut next = guard.clone();
        for (key, value) in entries {
            if value.is_null() {
                delete_dot_value(&mut next, key);
            } else {
                set_dot_value(&mut next, key, value.clone());
            }
        }
        if next == *guard {
            return Ok(false);
        }
        persist_atomic(&self.file_path, &next)?;
        *guard = next;
        Ok(true)
    }

    pub fn delete(&self, key: &str) -> Result<(), String> {
        let _ = self.delete_checked(key)?;
        Ok(())
    }

    /// Deletes `key` and persists to disk only when the key existed.
    /// Returns `Ok(true)` if a key was removed, `Ok(false)` if it was already absent.
    pub fn delete_checked(&self, key: &str) -> Result<bool, String> {
        let mut guard = self.data.lock().map_err(|e| e.to_string())?;
        let mut next = guard.clone();
        delete_dot_value(&mut next, key);
        if next == *guard {
            return Ok(false);
        }
        persist_atomic(&self.file_path, &next)?;
        *guard = next;
        Ok(true)
    }
}

fn persist_atomic(path: &Path, data: &Value) -> Result<(), String> {
    let serialized = serde_json::to_string_pretty(data).map_err(|e| e.to_string())?;
    let parent = path
        .parent()
        .ok_or_else(|| "Settings path has no parent directory".to_string())?;
    let seq = SETTINGS_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp_path = parent.join(format!(".config-{}-{seq}.json.tmp", std::process::id()));
    if let Err(e) = fs::write(&tmp_path, serialized) {
        let _ = fs::remove_file(&tmp_path);
        return Err(e.to_string());
    }
    if let Err(e) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(e.to_string());
    }
    Ok(())
}

pub fn get_dot_value<'a>(root: &'a Value, key: &str) -> Option<&'a Value> {
    let mut current = root;
    for segment in key.split('.') {
        current = current.get(segment)?;
    }
    Some(current)
}

pub fn set_dot_value(root: &mut Value, key: &str, value: Value) {
    if !root.is_object() {
        *root = Value::Object(Map::new());
    }
    let segments: Vec<&str> = key.split('.').collect();
    let mut current = root;
    for (idx, segment) in segments.iter().enumerate() {
        if idx == segments.len() - 1 {
            if let Some(obj) = current.as_object_mut() {
                obj.insert((*segment).to_string(), value);
            }
            return;
        }
        let obj = current.as_object_mut().expect("root is object");
        let entry = obj
            .entry((*segment).to_string())
            .or_insert_with(|| Value::Object(Map::new()));
        if !entry.is_object() {
            *entry = Value::Object(Map::new());
        }
        current = entry;
    }
}

pub fn delete_dot_value(root: &mut Value, key: &str) {
    let segments: Vec<&str> = key.split('.').collect();
    let mut current = root;
    for (idx, segment) in segments.iter().enumerate() {
        if idx == segments.len() - 1 {
            if let Some(obj) = current.as_object_mut() {
                obj.remove(*segment);
            }
            return;
        }
        match current.get_mut(*segment) {
            Some(next) if next.is_object() => current = next,
            _ => return,
        }
    }
}

#[tauri::command]
pub fn get_all_settings(settings: State<'_, SettingsManager>) -> Value {
    settings.get_all()
}

fn should_refresh_tray_for_setting(key: &str) -> bool {
    key == "profile"
        || key.starts_with("profile.")
        || key == "singbox.enabled"
        || key == "developer.terminalShell"
        || key == "theme"
        || key == "tray.menuStyle"
        || key == "tray.hoverCard"
}

#[tauri::command]
pub fn set_setting(
    key: String,
    value: Value,
    app: AppHandle,
    settings: State<'_, SettingsManager>,
) -> Result<(), String> {
    let changed = settings.set_checked(&key, value)?;
    if changed && should_refresh_tray_for_setting(&key) {
        let _ = tray::update_tray_menu_current(&app);
    }
    Ok(())
}

#[tauri::command]
pub fn delete_setting(
    key: String,
    app: AppHandle,
    settings: State<'_, SettingsManager>,
) -> Result<(), String> {
    let changed = settings.delete_checked(&key)?;
    if changed && should_refresh_tray_for_setting(&key) {
        let _ = tray::update_tray_menu_current(&app);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn dot_path_get_set_delete() {
        let mut root = json!({});
        set_dot_value(&mut root, "profile.selected", json!("abc123"));
        set_dot_value(&mut root, "profile.all", json!([{"id": "abc123"}]));
        set_dot_value(&mut root, "singbox-version", json!("1.14.12"));

        assert_eq!(get_dot_value(&root, "profile.selected"), Some(&json!("abc123")));
        assert_eq!(get_dot_value(&root, "singbox-version"), Some(&json!("1.14.12")));

        delete_dot_value(&mut root, "profile.selected");
        assert_eq!(get_dot_value(&root, "profile.selected"), None);
        assert!(get_dot_value(&root, "profile.all").is_some());
    }

    #[test]
    fn set_keeps_memory_unchanged_when_persist_fails() {
        let dir = std::env::temp_dir().join(format!(
            "singland-settings-test-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let manager = SettingsManager::new(&dir).unwrap();
        manager.set("a", json!("initial")).unwrap();

        // Remove the backing directory so persist_atomic fails.
        fs::remove_dir_all(&dir).unwrap();
        assert!(manager.set("a", json!("corrupted")).is_err());
        assert_eq!(manager.get_string("a").as_deref(), Some("initial"));
        assert!(manager.delete("a").is_err());
        assert_eq!(manager.get_string("a").as_deref(), Some("initial"));
    }

    #[test]
    fn noop_set_and_delete_skip_disk_write() {
        let dir = std::env::temp_dir().join(format!(
            "singland-settings-noop-test-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let manager = SettingsManager::new(&dir).unwrap();

        assert!(manager.set_checked("theme", json!("dark")).unwrap());
        assert!(!manager.set_checked("theme", json!("dark")).unwrap());
        assert!(!manager.delete_checked("missing.key").unwrap());
        assert!(manager.delete_checked("theme").unwrap());
        assert!(!manager.delete_checked("theme").unwrap());

        assert!(manager
            .set_batch(&[("a", json!(1)), ("b", json!("two"))])
            .unwrap());
        assert!(!manager
            .set_batch(&[("a", json!(1)), ("b", json!("two"))])
            .unwrap());

        let _ = fs::remove_dir_all(&dir);
    }
}
