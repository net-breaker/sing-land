//! Cross-platform local application & running process discovery for split tunneling.
//!
//! Enumerates currently running OS processes (prioritizing desktop GUI apps), merges
//! active-connection apps and recently used applications, and reuses `app_metadata`
//! for icon and human-readable display name resolution.

use crate::app_metadata::{
    fallback_display_name_from_path, normalize_cache_key, resolve_one_blocking, AppMetadataCache,
};
use crate::connections;
use crate::settings::SettingsManager;
use crate::singbox::SingboxManager;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use tauri::State;

const RECENT_APP_PATHS_SETTING_KEY: &str = "rules.recentAppPaths";
const MAX_RECENT_APP_PATHS: usize = 24;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LocalAppCandidateDto {
    pub key: String,
    pub process_name: String,
    pub process_path: String,
    pub display_name: String,
    pub icon_data_url: Option<String>,
    pub is_running: bool,
    pub has_visible_window: bool,
    pub is_background_system: bool,
    pub is_recent: bool,
    pub has_active_connection: bool,
    pub metadata_resolved: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct RawRunningProcess {
    process_path: String,
    has_visible_window: bool,
    is_background_system: bool,
}

fn extract_process_name(process_path: &str) -> String {
    let trimmed = process_path.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    trimmed
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(trimmed)
        .trim()
        .to_string()
}

#[cfg_attr(not(any(windows, test)), allow(dead_code))]
fn classify_windows_background_path(path: &str, has_visible_window: bool) -> bool {
    if has_visible_window {
        return false;
    }
    let lower = path.replace('/', "\\").to_ascii_lowercase();
    lower.contains("\\windows\\system32\\")
        || lower.contains("\\windows\\syswow64\\")
        || lower.contains("\\windows\\systemapps\\")
        || lower.contains("\\windows\\servicing\\")
        || lower.contains("\\windows\\winsxs\\")
        || lower.contains("\\windows\\immersivecontrolpanel\\")
}

#[cfg_attr(not(any(target_os = "macos", test)), allow(dead_code))]
fn classify_macos_path(path: &str) -> (bool, bool) {
    let trimmed = path.trim();
    let is_nested_helper = trimmed.contains(".app/Contents/Frameworks/")
        || trimmed.contains(".app/Contents/Helpers/")
        || trimmed.contains(".app/Contents/PlugIns/")
        || trimmed.contains(".app/Contents/XPCServices/");
    let is_system_dir = trimmed.starts_with("/System/")
        || trimmed.starts_with("/usr/libexec/")
        || trimmed.starts_with("/usr/sbin/")
        || trimmed.starts_with("/sbin/")
        || trimmed.starts_with("/Library/Apple/");

    if trimmed.contains(".app/Contents/MacOS/") && !is_nested_helper && !is_system_dir {
        (true, false)
    } else if is_nested_helper || is_system_dir {
        (false, true)
    } else {
        (false, false)
    }
}

#[cfg_attr(not(any(all(unix, not(target_os = "macos")), test)), allow(dead_code))]
fn classify_linux_background_path(path: &str, has_desktop_entry: bool) -> bool {
    if has_desktop_entry {
        return false;
    }
    let trimmed = path.trim();
    trimmed.starts_with("/usr/libexec/")
        || trimmed.starts_with("/usr/lib/systemd/")
        || trimmed.starts_with("/lib/systemd/")
        || trimmed.starts_with("/sbin/")
        || trimmed.starts_with("/usr/sbin/")
}

fn load_recent_app_paths(settings: &SettingsManager) -> Vec<String> {
    let Some(val) = settings.get_value(RECENT_APP_PATHS_SETTING_KEY) else {
        return Vec::new();
    };
    let Ok(paths) = serde_json::from_value::<Vec<String>>(val) else {
        return Vec::new();
    };
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for raw in paths {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let key = normalize_cache_key(trimmed);
        if key.is_empty() || !seen.insert(key) {
            continue;
        }
        out.push(trimmed.to_string());
        if out.len() >= MAX_RECENT_APP_PATHS {
            break;
        }
    }
    out
}

fn merge_recent_app_paths(existing: &[String], incoming: &[String]) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut merged = Vec::with_capacity(MAX_RECENT_APP_PATHS);

    for raw in incoming.iter().chain(existing.iter()) {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let key = normalize_cache_key(trimmed);
        if key.is_empty() || !seen.insert(key) {
            continue;
        }
        merged.push(trimmed.to_string());
        if merged.len() >= MAX_RECENT_APP_PATHS {
            break;
        }
    }
    merged
}

fn persist_recent_app_paths(settings: &SettingsManager, incoming: &[String]) -> Result<(), String> {
    if incoming.is_empty() {
        return Ok(());
    }
    let existing = load_recent_app_paths(settings);
    let merged = merge_recent_app_paths(&existing, incoming);
    let val = serde_json::to_value(&merged).map_err(|e| e.to_string())?;
    let _ = settings.set_checked(RECENT_APP_PATHS_SETTING_KEY, val)?;
    Ok(())
}

fn sort_priority_rank(item: &LocalAppCandidateDto) -> u8 {
    if item.is_running && item.has_visible_window {
        0
    } else if item.has_active_connection {
        1
    } else if item.is_running && !item.is_background_system {
        2
    } else if item.is_recent {
        3
    } else {
        4
    }
}

fn build_candidates(
    running: Vec<RawRunningProcess>,
    active_connection_paths: &[String],
    recent_paths: &[String],
    cache: &AppMetadataCache,
) -> Vec<LocalAppCandidateDto> {
    let mut by_key: HashMap<String, LocalAppCandidateDto> = HashMap::new();

    for proc_item in running {
        let trimmed = proc_item.process_path.trim();
        if trimmed.is_empty() {
            continue;
        }
        let key = normalize_cache_key(trimmed);
        if key.is_empty() {
            continue;
        }

        if let Some(existing) = by_key.get_mut(&key) {
            existing.is_running = true;
            existing.has_visible_window |= proc_item.has_visible_window;
            existing.is_background_system &= proc_item.is_background_system;
            if existing.has_visible_window {
                existing.is_background_system = false;
            }
            continue;
        }

        let cached = cache.get(&key);
        let metadata_resolved = cached.is_some();
        let process_name = extract_process_name(trimmed);
        let display_name = cached
            .as_ref()
            .map(|m| m.display_name.clone())
            .filter(|n| !n.trim().is_empty())
            .unwrap_or_else(|| fallback_display_name_from_path(trimmed));
        let icon_data_url = cached.and_then(|m| m.icon_data_url);

        by_key.insert(
            key.clone(),
            LocalAppCandidateDto {
                key,
                process_name,
                process_path: trimmed.to_string(),
                display_name,
                icon_data_url,
                is_running: true,
                has_visible_window: proc_item.has_visible_window,
                is_background_system: proc_item.is_background_system && !proc_item.has_visible_window,
                is_recent: false,
                has_active_connection: false,
                metadata_resolved,
            },
        );
    }

    let mut upsert_secondary = |raw_path: &str, mark_active: bool, mark_recent: bool| {
        let trimmed = raw_path.trim();
        if trimmed.is_empty() {
            return;
        }
        let key = normalize_cache_key(trimmed);
        if key.is_empty() {
            return;
        }

        if let Some(existing) = by_key.get_mut(&key) {
            if mark_active {
                existing.has_active_connection = true;
                existing.is_recent = true;
            }
            if mark_recent {
                existing.is_recent = true;
            }
            return;
        }

        let cached = cache.get(&key);
        let metadata_resolved = cached.is_some();
        let process_name = extract_process_name(trimmed);
        if process_name.is_empty() {
            return;
        }
        let display_name = cached
            .as_ref()
            .map(|m| m.display_name.clone())
            .filter(|n| !n.trim().is_empty())
            .unwrap_or_else(|| fallback_display_name_from_path(trimmed));
        let icon_data_url = cached.and_then(|m| m.icon_data_url);

        by_key.insert(
            key.clone(),
            LocalAppCandidateDto {
                key,
                process_name,
                process_path: trimmed.to_string(),
                display_name,
                icon_data_url,
                is_running: false,
                has_visible_window: false,
                is_background_system: false,
                is_recent: mark_recent || mark_active,
                has_active_connection: mark_active,
                metadata_resolved,
            },
        );
    };

    for path in active_connection_paths {
        upsert_secondary(path, true, true);
    }

    for path in recent_paths {
        upsert_secondary(path, false, true);
    }

    let mut list: Vec<LocalAppCandidateDto> = by_key.into_values().collect();
    list.sort_by(|a, b| {
        sort_priority_rank(a)
            .cmp(&sort_priority_rank(b))
            .then_with(|| {
                a.display_name
                    .to_ascii_lowercase()
                    .cmp(&b.display_name.to_ascii_lowercase())
            })
            .then_with(|| {
                a.process_name
                    .to_ascii_lowercase()
                    .cmp(&b.process_name.to_ascii_lowercase())
            })
    });
    list
}

#[cfg(windows)]
mod platform {
    use super::{classify_windows_background_path, RawRunningProcess};
    use std::collections::HashSet;
    use std::mem::{size_of, zeroed};
    use windows_sys::Win32::Foundation::{
        CloseHandle, HANDLE, HWND, INVALID_HANDLE_VALUE, LPARAM,
    };
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    use windows_sys::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindow, GetWindowTextLengthW, GetWindowThreadProcessId, IsWindowVisible,
        GW_OWNER,
    };

    struct HandleGuard(HANDLE);
    impl Drop for HandleGuard {
        fn drop(&mut self) {
            if !self.0.is_null() && self.0 != INVALID_HANDLE_VALUE {
                // SAFETY: Owns the Win32 handle returned by OpenProcess or CreateToolhelp32Snapshot.
                unsafe {
                    CloseHandle(self.0);
                }
            }
        }
    }

    unsafe extern "system" fn collect_visible_window_pid(hwnd: HWND, lparam: LPARAM) -> i32 {
        // SAFETY: `lparam` points to a valid `HashSet<u32>` owned by `visible_window_pids`
        // for the synchronous duration of `EnumWindows`.
        unsafe {
            if IsWindowVisible(hwnd) != 0
                && GetWindowTextLengthW(hwnd) > 0
                && GetWindow(hwnd, GW_OWNER).is_null()
            {
                let mut pid: u32 = 0;
                GetWindowThreadProcessId(hwnd, &mut pid);
                if pid != 0 {
                    let set = &mut *(lparam as *mut HashSet<u32>);
                    set.insert(pid);
                }
            }
        }
        1
    }

    fn visible_window_pids() -> HashSet<u32> {
        let mut pids = HashSet::new();
        // SAFETY: `EnumWindows` synchronously invokes `collect_visible_window_pid` with
        // a pointer to `pids`, which outlives the call.
        unsafe {
            EnumWindows(
                Some(collect_visible_window_pid),
                (&mut pids as *mut HashSet<u32>) as LPARAM,
            );
        }
        pids
    }

    fn query_process_image_path(pid: u32) -> Option<String> {
        // SAFETY: Opens a limited query handle for reading the executable image path.
        let handle = HandleGuard(unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) });
        if handle.0.is_null() || handle.0 == INVALID_HANDLE_VALUE {
            return None;
        }

        let mut buf = vec![0u16; 1024];
        let mut len = buf.len() as u32;
        // SAFETY: `buf` has capacity `len` UTF-16 code units.
        let ok = unsafe { QueryFullProcessImageNameW(handle.0, 0, buf.as_mut_ptr(), &mut len) };
        if ok == 0 || len == 0 {
            return None;
        }

        let path = String::from_utf16_lossy(&buf[..len as usize])
            .trim()
            .to_string();
        if path.is_empty() {
            None
        } else {
            Some(path)
        }
    }

    pub fn scan_running_processes() -> Vec<RawRunningProcess> {
        let self_pid = std::process::id();
        let window_pids = visible_window_pids();

        // SAFETY: Creates a snapshot of currently running system processes.
        let snapshot = HandleGuard(unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) });
        if snapshot.0.is_null() || snapshot.0 == INVALID_HANDLE_VALUE {
            return Vec::new();
        }

        let mut entry: PROCESSENTRY32W = unsafe { zeroed() };
        entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;

        // SAFETY: `entry.dwSize` is initialized before calling `Process32FirstW`.
        if unsafe { Process32FirstW(snapshot.0, &mut entry) } == 0 {
            return Vec::new();
        }

        let mut results = Vec::new();
        loop {
            let pid = entry.th32ProcessID;
            if pid > 4 && pid != self_pid {
                if let Some(process_path) = query_process_image_path(pid) {
                    let has_visible_window = window_pids.contains(&pid);
                    let is_background_system =
                        classify_windows_background_path(&process_path, has_visible_window);
                    results.push(RawRunningProcess {
                        process_path,
                        has_visible_window,
                        is_background_system,
                    });
                }
            }

            // SAFETY: Advances iteration over the valid ToolHelp process snapshot.
            if unsafe { Process32NextW(snapshot.0, &mut entry) } == 0 {
                break;
            }
        }

        results
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use super::{classify_macos_path, RawRunningProcess};
    use std::process::Command;

    pub fn scan_running_processes() -> Vec<RawRunningProcess> {
        let self_pid = std::process::id();
        let Ok(output) = Command::new("/bin/ps")
            .args(["-axo", "pid=,comm="])
            .output()
        else {
            return Vec::new();
        };
        if !output.status.success() {
            return Vec::new();
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        let mut results = Vec::new();
        for line in stdout.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let Some((pid_str, comm)) = trimmed.split_once(char::is_whitespace) else {
                continue;
            };
            let Ok(pid) = pid_str.trim().parse::<u32>() else {
                continue;
            };
            if pid == 0 || pid == self_pid {
                continue;
            }
            let process_path = comm.trim();
            if !process_path.starts_with('/') {
                continue;
            }
            let (has_visible_window, is_background_system) = classify_macos_path(process_path);
            results.push(RawRunningProcess {
                process_path: process_path.to_string(),
                has_visible_window,
                is_background_system,
            });
        }
        results
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
mod platform {
    use super::{classify_linux_background_path, RawRunningProcess};
    use crate::app_metadata::is_known_desktop_binary;
    use std::fs;

    pub fn scan_running_processes() -> Vec<RawRunningProcess> {
        let self_pid = std::process::id();
        let Ok(entries) = fs::read_dir("/proc") else {
            return Vec::new();
        };

        let mut results = Vec::new();
        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(pid_str) = name.to_str() else {
                continue;
            };
            let Ok(pid) = pid_str.parse::<u32>() else {
                continue;
            };
            if pid == 0 || pid == self_pid {
                continue;
            }

            let Ok(exe_path) = fs::read_link(entry.path().join("exe")) else {
                continue;
            };
            let raw = exe_path.to_string_lossy();
            let cleaned = raw.trim().trim_end_matches(" (deleted)").trim();
            if cleaned.is_empty() || !cleaned.starts_with('/') {
                continue;
            }

            let has_visible_window = is_known_desktop_binary(cleaned);
            let is_background_system = classify_linux_background_path(cleaned, has_visible_window);
            results.push(RawRunningProcess {
                process_path: cleaned.to_string(),
                has_visible_window,
                is_background_system,
            });
        }

        results
    }
}

fn normalize_inspected_executable_path(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Executable path cannot be empty".to_string());
    }

    let path = Path::new(trimmed);

    #[cfg(target_os = "macos")]
    {
        if let Some(bundle_exec) = crate::app_metadata::resolve_macos_bundle_executable(path) {
            return Ok(bundle_exec.to_string_lossy().to_string());
        }
    }

    if !path.exists() {
        return Err(format!("Selected file does not exist: {trimmed}"));
    }

    Ok(trimmed.to_string())
}

#[tauri::command]
pub async fn list_local_apps(
    extra_recent_paths: Option<Vec<String>>,
    cache: State<'_, AppMetadataCache>,
    settings: State<'_, SettingsManager>,
    singbox_manager: State<'_, SingboxManager>,
) -> Result<Vec<LocalAppCandidateDto>, String> {
    let running = tokio::task::spawn_blocking(platform::scan_running_processes)
        .await
        .map_err(|e| format!("Failed to scan running processes: {e}"))?;

    let mut active_connection_paths: Vec<String> = Vec::new();
    if let Ok(snapshot) = connections::fetch_connections_snapshot(&singbox_manager).await {
        for conn in snapshot.connections {
            let p = conn.metadata.process_path.trim();
            if !p.is_empty() {
                active_connection_paths.push(p.to_string());
            }
        }
    }

    let mut recent_paths = load_recent_app_paths(&settings);
    if let Some(extra) = extra_recent_paths {
        recent_paths.extend(extra);
    }
    for cached in cache.snapshot_values() {
        let p = cached.process_path.trim();
        if !p.is_empty() {
            recent_paths.push(p.to_string());
        }
    }

    Ok(build_candidates(
        running,
        &active_connection_paths,
        &recent_paths,
        &cache,
    ))
}

#[tauri::command]
pub async fn inspect_local_app(
    path: String,
    cache: State<'_, AppMetadataCache>,
    settings: State<'_, SettingsManager>,
) -> Result<LocalAppCandidateDto, String> {
    let resolved_path = normalize_inspected_executable_path(&path)?;
    let key = normalize_cache_key(&resolved_path);

    let meta = if let Some(cached) = cache.get(&key) {
        cached
    } else {
        let path_for_blocking = resolved_path.clone();
        let resolved = tokio::task::spawn_blocking(move || resolve_one_blocking(&path_for_blocking))
            .await
            .map_err(|e| format!("Failed to inspect local application: {e}"))?;
        cache.insert(key.clone(), resolved.clone());
        resolved
    };

    let _ = persist_recent_app_paths(&settings, std::slice::from_ref(&resolved_path));

    let process_name = extract_process_name(&resolved_path);
    let display_name = if meta.display_name.trim().is_empty() {
        fallback_display_name_from_path(&resolved_path)
    } else {
        meta.display_name
    };

    Ok(LocalAppCandidateDto {
        key,
        process_name,
        process_path: resolved_path,
        display_name,
        icon_data_url: meta.icon_data_url,
        is_running: false,
        has_visible_window: false,
        is_background_system: false,
        is_recent: true,
        has_active_connection: false,
        metadata_resolved: true,
    })
}

#[tauri::command]
pub fn record_recent_app_paths(
    paths: Vec<String>,
    settings: State<'_, SettingsManager>,
) -> Result<(), String> {
    // Filter out non-path entries (such as bare process names without directory separators)
    // while keeping valid absolute paths recorded in MRU order.
    let valid_paths: Vec<String> = paths
        .into_iter()
        .map(|p| p.trim().to_string())
        .filter(|p| !p.is_empty() && (p.contains('/') || p.contains('\\')))
        .collect();
    if valid_paths.is_empty() {
        return Ok(());
    }
    persist_recent_app_paths(&settings, &valid_paths)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app_metadata::AppMetadataDto;
    use std::fs;

    #[test]
    fn deduplicates_running_processes_and_prioritizes_visible_and_active() {
        let cache = AppMetadataCache::default();
        let chrome_path = if cfg!(windows) {
            r"C:\Program Files\Google\Chrome\Application\chrome.exe"
        } else {
            "/usr/bin/chrome"
        };
        let curl_path = if cfg!(windows) {
            r"C:\Tools\curl.exe"
        } else {
            "/usr/bin/curl"
        };
        let svchost_path = if cfg!(windows) {
            r"C:\Windows\System32\svchost.exe"
        } else {
            "/usr/libexec/daemon"
        };
        let recent_closed_path = if cfg!(windows) {
            r"C:\Apps\Telegram\Telegram.exe"
        } else {
            "/opt/telegram/Telegram"
        };

        cache.insert(
            normalize_cache_key(chrome_path),
            AppMetadataDto {
                process_path: chrome_path.to_string(),
                display_name: "Google Chrome".to_string(),
                icon_data_url: Some("data:image/png;base64,AAA".to_string()),
            },
        );

        let running = vec![
            RawRunningProcess {
                process_path: svchost_path.to_string(),
                has_visible_window: false,
                is_background_system: true,
            },
            RawRunningProcess {
                process_path: chrome_path.to_string(),
                has_visible_window: false,
                is_background_system: false,
            },
            RawRunningProcess {
                process_path: chrome_path.to_string(),
                has_visible_window: true,
                is_background_system: false,
            },
            RawRunningProcess {
                process_path: curl_path.to_string(),
                has_visible_window: false,
                is_background_system: false,
            },
        ];

        let candidates = build_candidates(
            running,
            &[curl_path.to_string()],
            &[recent_closed_path.to_string()],
            &cache,
        );

        assert_eq!(candidates.len(), 4);
        // 1. Visible GUI app first (merged from 2 running Chrome instances)
        assert_eq!(candidates[0].display_name, "Google Chrome");
        assert!(candidates[0].is_running);
        assert!(candidates[0].has_visible_window);
        assert_eq!(
            candidates[0].icon_data_url.as_deref(),
            Some("data:image/png;base64,AAA")
        );

        // 2. Active-connection CLI tool second
        assert_eq!(candidates[1].process_path, curl_path);
        assert!(candidates[1].has_active_connection);
        assert!(candidates[1].is_recent);

        // 3. Recent closed app third
        assert_eq!(candidates[2].process_path, recent_closed_path);
        assert!(!candidates[2].is_running);
        assert!(candidates[2].is_recent);

        // 4. Background system process last
        assert_eq!(candidates[3].process_path, svchost_path);
        assert!(candidates[3].is_background_system);
    }

    #[test]
    fn classifies_platform_background_paths() {
        assert!(classify_windows_background_path(
            r"C:\Windows\System32\svchost.exe",
            false
        ));
        assert!(!classify_windows_background_path(
            r"C:\Windows\System32\notepad.exe",
            true
        ));
        assert!(!classify_windows_background_path(
            r"C:\Program Files\WeChat\WeChat.exe",
            false
        ));

        assert_eq!(
            classify_macos_path("/Applications/Telegram.app/Contents/MacOS/Telegram"),
            (true, false)
        );
        assert_eq!(
            classify_macos_path(
                "/Applications/Google Chrome.app/Contents/Frameworks/Helper.app/Contents/MacOS/Helper"
            ),
            (false, true)
        );
        assert_eq!(classify_macos_path("/usr/sbin/mDNSResponder"), (false, true));

        assert!(classify_linux_background_path(
            "/usr/libexec/gvfsd",
            false
        ));
        assert!(!classify_linux_background_path(
            "/usr/bin/firefox",
            true
        ));
    }

    #[test]
    fn merges_and_caps_recent_app_paths_in_mru_order() {
        let dir = std::env::temp_dir().join(format!(
            "singland-local-apps-test-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let settings = SettingsManager::new(&dir).unwrap();
        let initial: Vec<String> = (0..30)
            .map(|i| format!("/apps/app-{i}/bin"))
            .collect();
        persist_recent_app_paths(&settings, &initial).unwrap();

        let loaded = load_recent_app_paths(&settings);
        assert_eq!(loaded.len(), MAX_RECENT_APP_PATHS);
        assert_eq!(loaded[0], "/apps/app-0/bin");

        // Recording an existing path moves it to the front without duplicating.
        persist_recent_app_paths(&settings, &["/apps/app-5/bin".to_string()]).unwrap();
        let updated = load_recent_app_paths(&settings);
        assert_eq!(updated.len(), MAX_RECENT_APP_PATHS);
        assert_eq!(updated[0], "/apps/app-5/bin");
        assert_eq!(
            updated.iter().filter(|p| p.as_str() == "/apps/app-5/bin").count(),
            1
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn scans_live_os_processes_without_error() {
        let running = platform::scan_running_processes();
        assert!(
            !running.is_empty(),
            "expected at least one running process on host OS"
        );
        assert!(running.iter().all(|p| !p.process_path.trim().is_empty()));
    }
}
