//! Cross-platform launch-at-startup (autostart on login) management.
//!
//! - **Windows**: Manages `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` (and clears or
//!   reconciles `Explorer\StartupApproved\Run` so toggling works even after Task Manager changes).
//! - **macOS**: Manages a per-user LaunchAgent plist at
//!   `~/Library/LaunchAgents/com.anonysoul.singland.plist`.
//! - **Linux**: Manages an XDG autostart desktop entry at
//!   `$XDG_CONFIG_HOME/autostart/com.anonysoul.singland.desktop` (respecting `$APPIMAGE` when
//!   packaged as an AppImage).

use crate::settings::SettingsManager;
use serde_json::Value;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter, Manager, State};

pub const AUTOSTART_SETTINGS_KEY: &str = "autostart";
pub const AUTOSTART_ARG: &str = "--autostart";

#[cfg_attr(not(windows), allow(dead_code))]
pub const WINDOWS_RUN_VALUE_NAME: &str = "Singland";

#[cfg_attr(not(any(target_os = "macos", test)), allow(dead_code))]
pub const MACOS_LAUNCH_AGENT_LABEL: &str = "com.anonysoul.singland";

#[cfg_attr(not(all(unix, not(target_os = "macos"))), allow(dead_code))]
pub const LINUX_DESKTOP_FILE_NAME: &str = "com.anonysoul.singland.desktop";

/// Returns `true` when the current process was started with the `--autostart` flag.
pub fn is_autostart_launch() -> bool {
    has_autostart_arg(std::env::args_os())
}

pub fn has_autostart_arg<I, S>(args: I) -> bool
where
    I: IntoIterator<Item = S>,
    S: AsRef<std::ffi::OsStr>,
{
    args.into_iter()
        .any(|arg| arg.as_ref() == std::ffi::OsStr::new(AUTOSTART_ARG))
}

fn current_executable_path() -> Result<PathBuf, String> {
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if let Some(appimage) = std::env::var_os("APPIMAGE") {
            if !appimage.is_empty() {
                return Ok(PathBuf::from(appimage));
            }
        }
    }

    let exe = std::env::current_exe()
        .map_err(|e| format!("Failed to locate current executable path: {e}"))?;

    #[cfg(windows)]
    {
        // Strip extended-length verbatim prefix (`\\?\`) if present so Windows Run registry
        // entries remain clean and compatible with Explorer / Task Manager.
        let s = exe.to_string_lossy();
        if let Some(stripped) = s.strip_prefix(r"\\?\") {
            return Ok(PathBuf::from(stripped));
        }
    }

    Ok(exe)
}

#[cfg_attr(not(any(windows, test)), allow(dead_code))]
pub fn format_windows_run_command(exe_path: &Path) -> String {
    let raw = exe_path.to_string_lossy();
    let escaped = raw.replace('"', r#"\""#);
    format!("\"{escaped}\" {AUTOSTART_ARG}")
}

#[cfg_attr(not(any(windows, test)), allow(dead_code))]
pub fn is_windows_startup_approved_disabled(data: &[u8]) -> bool {
    // Windows Explorer StartupApproved\Run stores a 12-byte REG_BINARY blob whose first byte
    // has its lowest bit set (0x03, 0x07, ...) when disabled by the user in Task Manager,
    // and cleared (0x02, 0x06, ...) when enabled.
    data.first().is_some_and(|b| (b & 1) == 1)
}

#[cfg_attr(not(any(target_os = "macos", test)), allow(dead_code))]
fn escape_xml(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

#[cfg_attr(not(any(target_os = "macos", test)), allow(dead_code))]
pub fn build_macos_launch_agent_plist(exe_path: &Path) -> String {
    let escaped_exe = escape_xml(&exe_path.to_string_lossy());
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key>
  <string>{MACOS_LAUNCH_AGENT_LABEL}</string>
  <key>ProgramArguments</key>
  <array>
    <string>{escaped_exe}</string>
    <string>{AUTOSTART_ARG}</string>
  </array>
  <key>RunAtLoad</key>
  <true/>
  <key>KeepAlive</key>
  <false/>
</dict>
</plist>
"#
    )
}

#[cfg_attr(not(any(all(unix, not(target_os = "macos")), test)), allow(dead_code))]
fn escape_desktop_exec_arg(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 2);
    out.push('"');
    for ch in input.chars() {
        match ch {
            '"' | '`' | '$' | '\\' => {
                out.push('\\');
                out.push(ch);
            }
            '%' => out.push_str("%%"),
            _ => out.push(ch),
        }
    }
    out.push('"');
    out
}

#[cfg_attr(not(any(all(unix, not(target_os = "macos")), test)), allow(dead_code))]
pub fn build_linux_desktop_entry(exe_path: &Path) -> String {
    let escaped_exe = escape_desktop_exec_arg(&exe_path.to_string_lossy());
    format!(
        "[Desktop Entry]\n\
Type=Application\n\
Version=1.0\n\
Name=Singland\n\
Comment=A GUI for sing-box\n\
Exec={escaped_exe} {AUTOSTART_ARG}\n\
StartupNotify=false\n\
Terminal=false\n\
X-GNOME-Autostart-enabled=true\n"
    )
}

#[cfg_attr(not(any(all(unix, not(target_os = "macos")), test)), allow(dead_code))]
pub fn is_linux_desktop_entry_enabled(content: &str) -> bool {
    let mut hidden = false;
    let mut gnome_enabled = true;
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some((key, value)) = trimmed.split_once('=') {
            let k = key.trim();
            let v = value.trim();
            if k.eq_ignore_ascii_case("Hidden") {
                hidden = v.eq_ignore_ascii_case("true");
            } else if k.eq_ignore_ascii_case("X-GNOME-Autostart-enabled") {
                gnome_enabled = !v.eq_ignore_ascii_case("false");
            }
        }
    }
    !hidden && gnome_enabled
}

pub fn is_os_autostart_enabled() -> Result<bool, String> {
    os_is_enabled()
}

pub fn set_os_autostart_enabled(enabled: bool) -> Result<(), String> {
    if enabled {
        let exe = current_executable_path()?;
        os_enable(&exe)?;
        tracing::info!(
            category = "Autostart",
            "Enabled launch at startup for {}",
            exe.display()
        );
    } else {
        os_disable()?;
        tracing::info!(category = "Autostart", "Disabled launch at startup");
    }
    Ok(())
}

/// Spawns `sync_on_startup` on a blocking worker thread so OS registry / LaunchAgent / XDG
/// checks never delay window creation during app startup.
pub fn spawn_sync_on_startup(app: AppHandle) {
    tauri::async_runtime::spawn_blocking(move || {
        let settings = app.state::<SettingsManager>();
        sync_on_startup(&settings);
    });
}

/// Keeps the OS autostart entry aligned with the current executable path on release builds
/// (for example after moving an AppImage or upgrading the installed binary), while respecting
/// any manual disable performed through OS settings.
pub fn sync_on_startup(settings: &SettingsManager) {
    let os_enabled = match is_os_autostart_enabled() {
        Ok(state) => state,
        Err(err) => {
            tracing::warn!(
                category = "Autostart",
                "Failed to query OS autostart state on startup: {}",
                err
            );
            return;
        }
    };

    #[cfg(not(debug_assertions))]
    if os_enabled {
        if let Ok(exe) = current_executable_path() {
            if !os_entry_matches_exe(&exe) {
                if let Err(err) = set_os_autostart_enabled(true) {
                    tracing::warn!(
                        category = "Autostart",
                        "Failed to refresh OS autostart entry on startup: {}",
                        err
                    );
                }
            }
        }
    }

    if settings
        .get_value(AUTOSTART_SETTINGS_KEY)
        .and_then(|v| v.as_bool())
        != Some(os_enabled)
    {
        let _ = settings.set(AUTOSTART_SETTINGS_KEY, Value::Bool(os_enabled));
    }
}

#[cfg(not(debug_assertions))]
fn os_entry_matches_exe(exe_path: &Path) -> bool {
    #[cfg(windows)]
    {
        use std::ptr;
        use windows_sys::Win32::Foundation::ERROR_SUCCESS;
        use windows_sys::Win32::System::Registry::{
            RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE,
            REG_SZ,
        };

        let expected = format_windows_run_command(exe_path);
        let subkey_w = to_wide_null(WINDOWS_RUN_SUBKEY);
        let mut hkey: HKEY = ptr::null_mut();
        let open_status = unsafe {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                subkey_w.as_ptr(),
                0,
                KEY_QUERY_VALUE,
                &mut hkey,
            )
        };
        if open_status != ERROR_SUCCESS {
            return false;
        }

        let value_name = to_wide_null(WINDOWS_RUN_VALUE_NAME);
        let mut value_type: u32 = 0;
        let mut data_len: u32 = 0;
        let rc = unsafe {
            RegQueryValueExW(
                hkey,
                value_name.as_ptr(),
                ptr::null_mut(),
                &mut value_type,
                ptr::null_mut(),
                &mut data_len,
            )
        };
        if rc != ERROR_SUCCESS || value_type != REG_SZ || data_len < 2 {
            unsafe { RegCloseKey(hkey) };
            return false;
        }

        let mut buf = vec![0u16; (data_len as usize).div_ceil(2)];
        let rc2 = unsafe {
            RegQueryValueExW(
                hkey,
                value_name.as_ptr(),
                ptr::null_mut(),
                &mut value_type,
                buf.as_mut_ptr() as *mut u8,
                &mut data_len,
            )
        };
        unsafe { RegCloseKey(hkey) };
        if rc2 != ERROR_SUCCESS {
            return false;
        }
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        let actual = String::from_utf16_lossy(&buf[..end]);
        actual == expected
    }

    #[cfg(target_os = "macos")]
    {
        let Ok(path) = macos_plist_path() else {
            return false;
        };
        std::fs::read_to_string(path).ok().as_deref()
            == Some(build_macos_launch_agent_plist(exe_path).as_str())
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let Ok(path) = linux_desktop_entry_path() else {
            return false;
        };
        std::fs::read_to_string(path).ok().as_deref()
            == Some(build_linux_desktop_entry(exe_path).as_str())
    }
}

#[tauri::command]
pub fn get_autostart(settings: State<'_, SettingsManager>) -> Result<bool, String> {
    let enabled = is_os_autostart_enabled()?;
    if settings
        .get_value(AUTOSTART_SETTINGS_KEY)
        .and_then(|v| v.as_bool())
        != Some(enabled)
    {
        let _ = settings.set(AUTOSTART_SETTINGS_KEY, Value::Bool(enabled));
    }
    Ok(enabled)
}

#[tauri::command]
pub fn set_autostart(
    enabled: bool,
    app: AppHandle,
    settings: State<'_, SettingsManager>,
) -> Result<bool, String> {
    set_os_autostart_enabled(enabled)?;
    settings.set(AUTOSTART_SETTINGS_KEY, Value::Bool(enabled))?;
    let _ = app.emit("app://autostart-changed", enabled);
    Ok(enabled)
}

#[cfg(windows)]
fn to_wide_null(s: &str) -> Vec<u16> {
    let mut wide: Vec<u16> = s.encode_utf16().collect();
    wide.push(0);
    wide
}

#[cfg(windows)]
const WINDOWS_RUN_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
#[cfg(windows)]
const WINDOWS_STARTUP_APPROVED_SUBKEY: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";

#[cfg(windows)]
fn os_is_enabled() -> Result<bool, String> {
    use std::ptr;
    use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_MORE_DATA, ERROR_SUCCESS};
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE,
    };

    let subkey_w = to_wide_null(WINDOWS_RUN_SUBKEY);
    let mut hkey: HKEY = ptr::null_mut();
    let open_status = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            subkey_w.as_ptr(),
            0,
            KEY_QUERY_VALUE,
            &mut hkey,
        )
    };
    if open_status == ERROR_FILE_NOT_FOUND {
        return Ok(false);
    }
    if open_status != ERROR_SUCCESS {
        return Err(format!(
            "Failed to open Windows Run registry key (error {open_status})"
        ));
    }

    let value_name = to_wide_null(WINDOWS_RUN_VALUE_NAME);
    let mut data_len: u32 = 0;
    let query_status = unsafe {
        RegQueryValueExW(
            hkey,
            value_name.as_ptr(),
            ptr::null_mut(),
            ptr::null_mut(),
            ptr::null_mut(),
            &mut data_len,
        )
    };
    unsafe {
        RegCloseKey(hkey);
    }

    if query_status == ERROR_FILE_NOT_FOUND {
        return Ok(false);
    }
    if query_status != ERROR_SUCCESS && query_status != ERROR_MORE_DATA {
        return Err(format!(
            "Failed to query Windows Run registry value (error {query_status})"
        ));
    }
    if data_len <= std::mem::size_of::<u16>() as u32 {
        return Ok(false);
    }

    // Also respect Windows Task Manager's StartupApproved override if the user disabled it there.
    let approved_subkey_w = to_wide_null(WINDOWS_STARTUP_APPROVED_SUBKEY);
    let mut approved_key: HKEY = ptr::null_mut();
    let approved_open = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            approved_subkey_w.as_ptr(),
            0,
            KEY_QUERY_VALUE,
            &mut approved_key,
        )
    };
    if approved_open == ERROR_SUCCESS {
        let mut buf = [0u8; 32];
        let mut buf_len = buf.len() as u32;
        let rc = unsafe {
            RegQueryValueExW(
                approved_key,
                value_name.as_ptr(),
                ptr::null_mut(),
                ptr::null_mut(),
                buf.as_mut_ptr(),
                &mut buf_len,
            )
        };
        unsafe {
            RegCloseKey(approved_key);
        }
        if (rc == ERROR_SUCCESS || rc == ERROR_MORE_DATA) && buf_len > 0 {
            let slice_len = (buf_len as usize).min(buf.len());
            if is_windows_startup_approved_disabled(&buf[..slice_len]) {
                return Ok(false);
            }
        }
    }

    Ok(true)
}

#[cfg(windows)]
fn delete_registry_value_if_exists(subkey: &str, value_name: &str) -> Result<(), String> {
    use std::ptr;
    use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegDeleteValueW, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE,
    };

    let subkey_w = to_wide_null(subkey);
    let mut hkey: HKEY = ptr::null_mut();
    let open_status = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            subkey_w.as_ptr(),
            0,
            KEY_SET_VALUE,
            &mut hkey,
        )
    };
    if open_status == ERROR_FILE_NOT_FOUND {
        return Ok(());
    }
    if open_status != ERROR_SUCCESS {
        return Err(format!(
            "Failed to open Windows registry key '{subkey}' (error {open_status})"
        ));
    }

    let name_w = to_wide_null(value_name);
    let rc = unsafe { RegDeleteValueW(hkey, name_w.as_ptr()) };
    unsafe {
        RegCloseKey(hkey);
    }

    if rc != ERROR_SUCCESS && rc != ERROR_FILE_NOT_FOUND {
        return Err(format!(
            "Failed to delete Windows registry value '{value_name}' (error {rc})"
        ));
    }
    Ok(())
}

#[cfg(windows)]
fn os_enable(exe_path: &Path) -> Result<(), String> {
    use std::ptr;
    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE,
        REG_OPTION_NON_VOLATILE, REG_SZ,
    };

    let subkey_w = to_wide_null(WINDOWS_RUN_SUBKEY);
    let mut hkey: HKEY = ptr::null_mut();
    let open_status = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            subkey_w.as_ptr(),
            0,
            ptr::null_mut(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            ptr::null(),
            &mut hkey,
            ptr::null_mut(),
        )
    };
    if open_status != ERROR_SUCCESS {
        return Err(format!(
            "Failed to open Windows Run registry key (error {open_status})"
        ));
    }

    let value_name = to_wide_null(WINDOWS_RUN_VALUE_NAME);
    let cmd = format_windows_run_command(exe_path);
    let cmd_w = to_wide_null(&cmd);
    let rc = unsafe {
        RegSetValueExW(
            hkey,
            value_name.as_ptr(),
            0,
            REG_SZ,
            cmd_w.as_ptr() as *const u8,
            (cmd_w.len() * std::mem::size_of::<u16>()) as u32,
        )
    };
    unsafe {
        RegCloseKey(hkey);
    }

    if rc != ERROR_SUCCESS {
        return Err(format!(
            "Failed to write Windows Run registry value (error {rc})"
        ));
    }

    // Clear any stale disabled state in StartupApproved\Run so re-enabling always takes effect.
    let _ = delete_registry_value_if_exists(WINDOWS_STARTUP_APPROVED_SUBKEY, WINDOWS_RUN_VALUE_NAME);
    Ok(())
}

#[cfg(windows)]
fn os_disable() -> Result<(), String> {
    delete_registry_value_if_exists(WINDOWS_RUN_SUBKEY, WINDOWS_RUN_VALUE_NAME)?;
    let _ = delete_registry_value_if_exists(WINDOWS_STARTUP_APPROVED_SUBKEY, WINDOWS_RUN_VALUE_NAME);
    Ok(())
}

#[cfg(target_os = "macos")]
fn macos_plist_path() -> Result<PathBuf, String> {
    let home = dirs::home_dir().ok_or_else(|| "Unable to determine home directory".to_string())?;
    Ok(home
        .join("Library")
        .join("LaunchAgents")
        .join(format!("{MACOS_LAUNCH_AGENT_LABEL}.plist")))
}

#[cfg(target_os = "macos")]
fn os_is_enabled() -> Result<bool, String> {
    Ok(macos_plist_path()?.is_file())
}

#[cfg(target_os = "macos")]
fn os_enable(exe_path: &Path) -> Result<(), String> {
    use std::fs;

    let plist_path = macos_plist_path()?;
    if let Some(parent) = plist_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create LaunchAgents directory: {e}"))?;
    }
    let content = build_macos_launch_agent_plist(exe_path);
    let tmp_path = plist_path.with_extension("plist.tmp");
    fs::write(&tmp_path, content).map_err(|e| format!("Failed to write LaunchAgent plist: {e}"))?;
    fs::rename(&tmp_path, &plist_path)
        .map_err(|e| format!("Failed to save LaunchAgent plist: {e}"))?;
    Ok(())
}

#[cfg(target_os = "macos")]
fn os_disable() -> Result<(), String> {
    use std::fs;

    let plist_path = macos_plist_path()?;
    match fs::remove_file(&plist_path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("Failed to remove LaunchAgent plist: {e}")),
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
fn linux_desktop_entry_path() -> Result<PathBuf, String> {
    let config_root = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(dirs::config_dir)
        .or_else(|| dirs::home_dir().map(|h| h.join(".config")))
        .ok_or_else(|| "Unable to determine XDG config directory".to_string())?;
    Ok(config_root.join("autostart").join(LINUX_DESKTOP_FILE_NAME))
}

#[cfg(all(unix, not(target_os = "macos")))]
fn os_is_enabled() -> Result<bool, String> {
    use std::fs;

    let path = linux_desktop_entry_path()?;
    if !path.is_file() {
        return Ok(false);
    }
    let content = fs::read_to_string(&path)
        .map_err(|e| format!("Failed to read autostart desktop file: {e}"))?;
    Ok(is_linux_desktop_entry_enabled(&content))
}

#[cfg(all(unix, not(target_os = "macos")))]
fn os_enable(exe_path: &Path) -> Result<(), String> {
    use std::fs;

    let path = linux_desktop_entry_path()?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create XDG autostart directory: {e}"))?;
    }
    let content = build_linux_desktop_entry(exe_path);
    let tmp_path = path.with_extension("desktop.tmp");
    fs::write(&tmp_path, content)
        .map_err(|e| format!("Failed to write autostart desktop file: {e}"))?;
    fs::rename(&tmp_path, &path)
        .map_err(|e| format!("Failed to save autostart desktop file: {e}"))?;
    Ok(())
}

#[cfg(all(unix, not(target_os = "macos")))]
fn os_disable() -> Result<(), String> {
    use std::fs;

    let path = linux_desktop_entry_path()?;
    match fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("Failed to remove autostart desktop file: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_autostart_cli_argument() {
        assert!(has_autostart_arg(["singland", "--autostart"]));
        assert!(has_autostart_arg(["singland", "--foo", "--autostart"]));
        assert!(!has_autostart_arg(["singland"]));
        assert!(!has_autostart_arg(["singland", "--autostart=true"]));
    }

    #[test]
    fn formats_windows_run_command_with_quotes_and_flag() {
        let cmd = format_windows_run_command(Path::new(r"C:\Program Files\Singland\Singland.exe"));
        assert_eq!(
            cmd,
            r#""C:\Program Files\Singland\Singland.exe" --autostart"#
        );
    }

    #[test]
    fn parses_windows_startup_approved_flag() {
        assert!(!is_windows_startup_approved_disabled(&[]));
        assert!(!is_windows_startup_approved_disabled(&[
            0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00
        ]));
        assert!(is_windows_startup_approved_disabled(&[
            0x03, 0x00, 0x00, 0x00, 0x10, 0x20, 0x30, 0x40, 0x00, 0x00, 0x00, 0x00
        ]));
        assert!(is_windows_startup_approved_disabled(&[0x07]));
    }

    #[test]
    fn builds_valid_macos_launch_agent_plist_with_xml_escaping() {
        let plist = build_macos_launch_agent_plist(Path::new(
            "/Applications/Sing & Land's <App>/Contents/MacOS/Singland",
        ));
        assert!(plist.contains("<string>com.anonysoul.singland</string>"));
        assert!(plist.contains(
            "<string>/Applications/Sing &amp; Land&apos;s &lt;App&gt;/Contents/MacOS/Singland</string>"
        ));
        assert!(plist.contains("<string>--autostart</string>"));
        assert!(plist.contains("<key>RunAtLoad</key>\n  <true/>"));
    }

    #[test]
    fn builds_and_parses_linux_desktop_entry() {
        let desktop = build_linux_desktop_entry(Path::new("/opt/Singland $100%/singland"));
        assert!(desktop.contains("Type=Application"));
        assert!(desktop.contains("Name=Singland"));
        assert!(desktop.contains(r#"Exec="/opt/Singland \$100%%/singland" --autostart"#));
        assert!(is_linux_desktop_entry_enabled(&desktop));

        assert!(!is_linux_desktop_entry_enabled(
            "[Desktop Entry]\nType=Application\nHidden=true\n"
        ));
        assert!(!is_linux_desktop_entry_enabled(
            "[Desktop Entry]\nType=Application\nX-GNOME-Autostart-enabled=false\n"
        ));
    }
}
