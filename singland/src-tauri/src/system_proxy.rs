//! Cross-platform OS system proxy management with automatic local/private bypass lists.
//!
//! Managing the OS system proxy directly from the desktop user session guarantees that:
//! 1. Local and private-network bypass / ignore addresses (loopback, RFC1918 LAN, link-local,
//!    IPv6 link-local/ULA, and private-use local domains) are always configured automatically
//!    whenever system proxy is enabled.
//! 2. System proxy works reliably even when `sing-box` runs inside the privileged system daemon
//!    (`LocalSystem` on Windows / `root` on Linux), where `sing-box`'s own `set_system_proxy`
//!    would otherwise target the wrong user session or lack bypass configuration.

use std::collections::HashSet;
use std::net::Ipv4Addr;
use std::sync::Mutex;

/// Maximum `ProxyOverride` string length enforced by Windows WinINet / Internet Settings.
pub const WINDOWS_PROXY_OVERRIDE_MAX_LEN: usize = 2064;
const MAX_BYPASS_ENTRY_LEN: usize = 256;

/// Standard Windows `ProxyOverride` entries (WinINet / WinHTTP wildcard syntax,
/// semicolon-separated) covering local and private networks only.
///
/// Notes on Windows syntax constraints:
/// - WinINet/WinHTTP do not accept IPv4/IPv6 CIDR notation (`/xx`) or unbracketed IPv6 literals
///   (`::1` triggers `ERROR_INVALID_PARAMETER` in `WinHttpOpen`), so private IPv4 ranges use
///   octet wildcards and IPv6 ranges use bracketed wildcards.
/// - The joined string must stay below [`WINDOWS_PROXY_OVERRIDE_MAX_LEN`] (2064 chars).
pub const WINDOWS_BYPASS_ENTRIES: &[&str] = &[
    // Loopback
    "localhost",
    "*.localhost",
    "127.*",
    "[::1]",
    // RFC 1918 private IPv4 networks
    "10.*",
    "172.16.*",
    "172.17.*",
    "172.18.*",
    "172.19.*",
    "172.20.*",
    "172.21.*",
    "172.22.*",
    "172.23.*",
    "172.24.*",
    "172.25.*",
    "172.26.*",
    "172.27.*",
    "172.28.*",
    "172.29.*",
    "172.30.*",
    "172.31.*",
    "192.168.*",
    // RFC 3927 IPv4 link-local (APIPA)
    "169.254.*",
    // IPv6 link-local (fe80::/10) & unique local addresses (fc00::/7)
    "[fe80::*]",
    "[fc*]",
    "[fd*]",
    // Local & private-use intranet domains
    "*.local",
    "*.lan",
    "*.home.arpa",
    "*.internal",
    // Single-label intranet hostnames
    "<local>",
];

/// Standard macOS `networksetup -setproxybypassdomains` entries covering local and private
/// networks only.
#[cfg_attr(not(any(target_os = "macos", test)), allow(dead_code))]
pub const MACOS_BYPASS_ENTRIES: &[&str] = &[
    // Loopback
    "localhost",
    "*.localhost",
    "127.0.0.1",
    "127.0.0.0/8",
    "::1",
    // RFC 1918 private IPv4 networks
    "10.0.0.0/8",
    "172.16.0.0/12",
    "192.168.0.0/16",
    // RFC 3927 link-local & RFC 6598 shared address space / CGNAT
    "169.254/16",
    "100.64.0.0/10",
    // IPv6 link-local & unique local addresses
    "fe80::/10",
    "fc00::/7",
    // Local & private-use intranet domains
    "*.local",
    "*.lan",
    "*.home.arpa",
    "*.internal",
];

/// Standard Linux (GNOME/KDE) bypass / ignore host entries covering local and private networks
/// only.
#[cfg_attr(not(any(all(unix, not(target_os = "macos")), test)), allow(dead_code))]
pub const LINUX_BYPASS_ENTRIES: &[&str] = &[
    // Loopback
    "localhost",
    "*.localhost",
    "127.0.0.1",
    "127.0.0.0/8",
    "::1",
    // RFC 1918 private IPv4 networks
    "10.0.0.0/8",
    "172.16.0.0/12",
    "192.168.0.0/16",
    // RFC 3927 link-local & RFC 6598 shared address space / CGNAT
    "169.254.0.0/16",
    "100.64.0.0/10",
    // IPv6 link-local & unique local addresses
    "fe80::/10",
    "fc00::/7",
    // Local & private-use intranet domains
    "*.local",
    "*.lan",
    "*.home.arpa",
    "*.internal",
];

pub fn validate_custom_bypass_entry(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Bypass entry cannot be empty".to_string());
    }
    if trimmed.len() > MAX_BYPASS_ENTRY_LEN {
        return Err(format!(
            "Bypass entry '{trimmed}' exceeds maximum length ({MAX_BYPASS_ENTRY_LEN} characters)"
        ));
    }
    if trimmed.chars().any(|c| {
        c.is_control()
            || c.is_whitespace()
            || matches!(c, ';' | ',' | '\'' | '"' | '\\')
    }) {
        return Err(format!(
            "Bypass entry '{trimmed}' contains invalid characters (whitespace, quotes, backslashes, commas, or semicolons are not allowed)"
        ));
    }
    Ok(trimmed.to_string())
}

pub fn normalize_custom_bypass_list(entries: &[String]) -> Result<Vec<String>, String> {
    let mut normalized = Vec::with_capacity(entries.len());
    let mut seen = HashSet::new();

    for raw in entries {
        if raw.trim().is_empty() {
            continue;
        }
        let valid = validate_custom_bypass_entry(raw)?;
        let key = valid.to_ascii_lowercase();
        if seen.insert(key) {
            normalized.push(valid);
        }
    }
    Ok(normalized)
}

pub fn sanitize_custom_bypass_list(entries: &[String]) -> Vec<String> {
    let mut sanitized = Vec::with_capacity(entries.len());
    let mut seen = HashSet::new();

    for raw in entries {
        if let Ok(valid) = validate_custom_bypass_entry(raw) {
            let key = valid.to_ascii_lowercase();
            if seen.insert(key) {
                sanitized.push(valid);
            }
        }
    }
    sanitized
}

#[cfg_attr(not(any(windows, test)), allow(dead_code))]
fn normalize_windows_bypass_entry(entry: &str) -> Result<String, String> {
    let valid = validate_custom_bypass_entry(entry)?;
    if valid.eq_ignore_ascii_case("<local>") {
        return Ok("<local>".to_string());
    }
    if let Some((ip_part, prefix_part)) = valid.split_once('/') {
        if let (Ok(ipv4), Ok(prefix)) = (ip_part.parse::<Ipv4Addr>(), prefix_part.parse::<u8>()) {
            let [a, b, c, d] = ipv4.octets();
            return match prefix {
                8 => Ok(format!("{a}.*")),
                16 => Ok(format!("{a}.{b}.*")),
                24 => Ok(format!("{a}.{b}.{c}.*")),
                32 => Ok(format!("{a}.{b}.{c}.{d}")),
                _ => Err(format!(
                    "Windows system proxy does not support CIDR '{valid}'; use wildcard syntax (e.g. '{a}.{b}.*') or /8, /16, /24"
                )),
            };
        }
        return Err(format!(
            "Windows system proxy does not support CIDR notation '{valid}'; use wildcard patterns instead"
        ));
    }
    if valid.contains(':') && !(valid.starts_with('[') && valid.ends_with(']')) {
        return Ok(format!("[{valid}]"));
    }
    Ok(valid)
}

#[cfg_attr(not(any(windows, test)), allow(dead_code))]
pub fn build_windows_bypass_string(custom: &[String]) -> Result<String, String> {
    let mut merged: Vec<String> = Vec::with_capacity(WINDOWS_BYPASS_ENTRIES.len() + custom.len());
    let mut seen: HashSet<String> = HashSet::new();

    for &builtin in WINDOWS_BYPASS_ENTRIES {
        if builtin.eq_ignore_ascii_case("<local>") {
            continue;
        }
        if seen.insert(builtin.to_ascii_lowercase()) {
            merged.push(builtin.to_string());
        }
    }

    for raw in custom {
        if raw.trim().is_empty() {
            continue;
        }
        let adapted = normalize_windows_bypass_entry(raw)?;
        if adapted.eq_ignore_ascii_case("<local>") {
            continue;
        }
        if seen.insert(adapted.to_ascii_lowercase()) {
            merged.push(adapted);
        }
    }

    merged.push("<local>".to_string());
    let joined = merged.join(";");
    if joined.len() > WINDOWS_PROXY_OVERRIDE_MAX_LEN {
        return Err(format!(
            "System proxy bypass list is too long for Windows ({} / {} characters); remove some custom entries",
            joined.len(),
            WINDOWS_PROXY_OVERRIDE_MAX_LEN
        ));
    }
    Ok(joined)
}

#[cfg(test)]
pub fn windows_bypass_string() -> String {
    build_windows_bypass_string(&[]).expect("built-in Windows bypass entries must be valid")
}

#[cfg_attr(not(any(target_os = "macos", test)), allow(dead_code))]
pub fn build_macos_bypass_entries(custom: &[String]) -> Vec<String> {
    let mut merged: Vec<String> = Vec::with_capacity(MACOS_BYPASS_ENTRIES.len() + custom.len());
    let mut seen: HashSet<String> = HashSet::new();

    for &builtin in MACOS_BYPASS_ENTRIES {
        if seen.insert(builtin.to_ascii_lowercase()) {
            merged.push(builtin.to_string());
        }
    }
    for item in sanitize_custom_bypass_list(custom) {
        if seen.insert(item.to_ascii_lowercase()) {
            merged.push(item);
        }
    }
    merged
}

#[cfg_attr(not(any(all(unix, not(target_os = "macos")), test)), allow(dead_code))]
pub fn build_linux_bypass_entries(custom: &[String]) -> Vec<String> {
    let mut merged: Vec<String> = Vec::with_capacity(LINUX_BYPASS_ENTRIES.len() + custom.len());
    let mut seen: HashSet<String> = HashSet::new();

    for &builtin in LINUX_BYPASS_ENTRIES {
        if seen.insert(builtin.to_ascii_lowercase()) {
            merged.push(builtin.to_string());
        }
    }
    for item in sanitize_custom_bypass_list(custom) {
        if seen.insert(item.to_ascii_lowercase()) {
            merged.push(item);
        }
    }
    merged
}

#[cfg_attr(not(any(all(unix, not(target_os = "macos")), test)), allow(dead_code))]
pub fn build_linux_gnome_ignore_hosts_gvariant(custom: &[String]) -> String {
    let entries = build_linux_bypass_entries(custom);
    let quoted: Vec<String> = entries.iter().map(|entry| format!("'{entry}'")).collect();
    format!("[{}]", quoted.join(", "))
}

pub fn validate_custom_bypass_for_current_os(entries: &[String]) -> Result<Vec<String>, String> {
    let normalized = normalize_custom_bypass_list(entries)?;
    #[cfg(windows)]
    {
        let _ = build_windows_bypass_string(&normalized)?;
    }
    Ok(normalized)
}

#[derive(Default)]
struct AppliedState {
    enabled: bool,
    port: Option<u16>,
    custom_bypass: Vec<String>,
}

/// Tracks whether Singland currently owns the OS system proxy so it is cleanly enabled,
/// updated, and torn down without clobbering unrelated user proxy configurations.
#[derive(Default)]
pub struct SystemProxyGuard {
    state: Mutex<AppliedState>,
}

impl SystemProxyGuard {
    pub fn is_enabled(&self) -> bool {
        self.state.lock().map(|g| g.enabled).unwrap_or(false)
    }

    pub fn is_enabled_with(&self, port: u16, custom_bypass: &[String]) -> bool {
        self.state
            .lock()
            .map(|g| g.enabled && g.port == Some(port) && g.custom_bypass == custom_bypass)
            .unwrap_or(false)
    }

    pub fn enable(&self, port: u16, custom_bypass: &[String]) -> Result<(), String> {
        let mut guard = self.state.lock().map_err(|e| e.to_string())?;
        if guard.enabled && guard.port == Some(port) && guard.custom_bypass == custom_bypass {
            return Ok(());
        }
        enable_os_system_proxy("127.0.0.1", port, custom_bypass)?;
        guard.enabled = true;
        guard.port = Some(port);
        guard.custom_bypass = custom_bypass.to_vec();
        tracing::info!(
            category = "SystemProxy",
            "Enabled OS system proxy at 127.0.0.1:{} with automatic bypass addresses (+{} custom)",
            port,
            custom_bypass.len()
        );
        Ok(())
    }

    /// Disables the OS system proxy. If `force` is false, only disables when Singland
    /// previously enabled it in this session.
    pub fn disable(&self, force: bool) -> Result<(), String> {
        let mut guard = self.state.lock().map_err(|e| e.to_string())?;
        if !force && !guard.enabled {
            return Ok(());
        }
        disable_os_system_proxy()?;
        guard.enabled = false;
        guard.port = None;
        guard.custom_bypass.clear();
        tracing::info!(category = "SystemProxy", "Disabled OS system proxy");
        Ok(())
    }
}

#[cfg(windows)]
fn to_wide_null(s: &str) -> Vec<u16> {
    let mut wide: Vec<u16> = s.encode_utf16().collect();
    wide.push(0);
    wide
}

#[cfg(windows)]
fn enable_os_system_proxy(host: &str, port: u16, custom_bypass: &[String]) -> Result<(), String> {
    use std::ptr;
    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::Networking::WinInet::{
        InternetSetOptionW, INTERNET_OPTION_REFRESH, INTERNET_OPTION_SETTINGS_CHANGED,
    };
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE,
        REG_DWORD, REG_SZ,
    };

    let bypass_value = build_windows_bypass_string(custom_bypass)?;

    const SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Internet Settings";
    let subkey_w = to_wide_null(SUBKEY);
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
    if open_status != ERROR_SUCCESS {
        return Err(format!(
            "Failed to open Windows Internet Settings registry key (error {open_status})"
        ));
    }

    let set_result = (|| -> Result<(), String> {
        let server_value = format!("{host}:{port}");
        let server_name = to_wide_null("ProxyServer");
        let server_w = to_wide_null(&server_value);
        let rc = unsafe {
            RegSetValueExW(
                hkey,
                server_name.as_ptr(),
                0,
                REG_SZ,
                server_w.as_ptr() as *const u8,
                (server_w.len() * std::mem::size_of::<u16>()) as u32,
            )
        };
        if rc != ERROR_SUCCESS {
            return Err(format!("Failed to set ProxyServer (error {rc})"));
        }

        let bypass_name = to_wide_null("ProxyOverride");
        let bypass_w = to_wide_null(&bypass_value);
        let rc = unsafe {
            RegSetValueExW(
                hkey,
                bypass_name.as_ptr(),
                0,
                REG_SZ,
                bypass_w.as_ptr() as *const u8,
                (bypass_w.len() * std::mem::size_of::<u16>()) as u32,
            )
        };
        if rc != ERROR_SUCCESS {
            return Err(format!("Failed to set ProxyOverride (error {rc})"));
        }

        let enable_name = to_wide_null("ProxyEnable");
        let enable_val: u32 = 1;
        let rc = unsafe {
            RegSetValueExW(
                hkey,
                enable_name.as_ptr(),
                0,
                REG_DWORD,
                &enable_val as *const u32 as *const u8,
                std::mem::size_of::<u32>() as u32,
            )
        };
        if rc != ERROR_SUCCESS {
            return Err(format!("Failed to set ProxyEnable (error {rc})"));
        }

        Ok(())
    })();

    unsafe {
        RegCloseKey(hkey);
    }

    set_result?;

    unsafe {
        InternetSetOptionW(
            ptr::null_mut(),
            INTERNET_OPTION_SETTINGS_CHANGED,
            ptr::null_mut(),
            0,
        );
        InternetSetOptionW(ptr::null_mut(), INTERNET_OPTION_REFRESH, ptr::null_mut(), 0);
    }

    Ok(())
}

#[cfg(windows)]
fn disable_os_system_proxy() -> Result<(), String> {
    use std::ptr;
    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::Networking::WinInet::{
        InternetSetOptionW, INTERNET_OPTION_REFRESH, INTERNET_OPTION_SETTINGS_CHANGED,
    };
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE,
        REG_DWORD,
    };

    const SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Internet Settings";
    let subkey_w = to_wide_null(SUBKEY);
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
    if open_status != ERROR_SUCCESS {
        return Err(format!(
            "Failed to open Windows Internet Settings registry key (error {open_status})"
        ));
    }

    let enable_name = to_wide_null("ProxyEnable");
    let enable_val: u32 = 0;
    let rc = unsafe {
        RegSetValueExW(
            hkey,
            enable_name.as_ptr(),
            0,
            REG_DWORD,
            &enable_val as *const u32 as *const u8,
            std::mem::size_of::<u32>() as u32,
        )
    };
    unsafe {
        RegCloseKey(hkey);
    }
    if rc != ERROR_SUCCESS {
        return Err(format!("Failed to clear ProxyEnable (error {rc})"));
    }

    unsafe {
        InternetSetOptionW(
            ptr::null_mut(),
            INTERNET_OPTION_SETTINGS_CHANGED,
            ptr::null_mut(),
            0,
        );
        InternetSetOptionW(ptr::null_mut(), INTERNET_OPTION_REFRESH, ptr::null_mut(), 0);
    }

    Ok(())
}

#[cfg(target_os = "macos")]
fn list_macos_network_services() -> Result<Vec<String>, String> {
    use std::process::Command;

    let output = Command::new("networksetup")
        .arg("-listallnetworkservices")
        .output()
        .map_err(|e| format!("Failed to run networksetup: {e}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let services = stdout
        .lines()
        .skip(1)
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('*'))
        .map(str::to_string)
        .collect();
    Ok(services)
}

#[cfg(target_os = "macos")]
fn enable_os_system_proxy(host: &str, port: u16, custom_bypass: &[String]) -> Result<(), String> {
    use std::process::Command;

    let port_str = port.to_string();
    let services = list_macos_network_services()?;
    let merged_bypass = build_macos_bypass_entries(custom_bypass);
    let mut configured = 0usize;

    for service in &services {
        let ok_web = Command::new("networksetup")
            .args(["-setwebproxy", service, host, &port_str])
            .status()
            .is_ok_and(|s| s.success());
        let ok_sweb = Command::new("networksetup")
            .args(["-setsecurewebproxy", service, host, &port_str])
            .status()
            .is_ok_and(|s| s.success());
        let ok_socks = Command::new("networksetup")
            .args(["-setsocksfirewallproxy", service, host, &port_str])
            .status()
            .is_ok_and(|s| s.success());

        if ok_web || ok_sweb || ok_socks {
            let _ = Command::new("networksetup")
                .args(["-setwebproxystate", service, "on"])
                .status();
            let _ = Command::new("networksetup")
                .args(["-setsecurewebproxystate", service, "on"])
                .status();
            let _ = Command::new("networksetup")
                .args(["-setsocksfirewallproxystate", service, "on"])
                .status();

            let mut bypass_args: Vec<&str> = vec!["-setproxybypassdomains", service];
            bypass_args.extend(merged_bypass.iter().map(String::as_str));
            let _ = Command::new("networksetup").args(bypass_args).status();
            configured += 1;
        }
    }

    if configured == 0 && !services.is_empty() {
        return Err("Failed to configure macOS system proxy on any network service".to_string());
    }
    Ok(())
}

#[cfg(target_os = "macos")]
fn disable_os_system_proxy() -> Result<(), String> {
    use std::process::Command;

    let services = list_macos_network_services()?;
    for service in &services {
        let _ = Command::new("networksetup")
            .args(["-setwebproxystate", service, "off"])
            .status();
        let _ = Command::new("networksetup")
            .args(["-setsecurewebproxystate", service, "off"])
            .status();
        let _ = Command::new("networksetup")
            .args(["-setsocksfirewallproxystate", service, "off"])
            .status();
    }
    Ok(())
}

#[cfg(all(unix, not(target_os = "macos")))]
fn enable_os_system_proxy(host: &str, port: u16, custom_bypass: &[String]) -> Result<(), String> {
    use std::process::Command;

    let port_str = port.to_string();
    let ignore_gvariant = build_linux_gnome_ignore_hosts_gvariant(custom_bypass);
    let linux_bypass_csv = build_linux_bypass_entries(custom_bypass).join(",");
    let mut applied_any = false;

    // GNOME / GTK desktop environments
    let gnome_ok = Command::new("gsettings")
        .args(["set", "org.gnome.system.proxy", "mode", "manual"])
        .status()
        .is_ok_and(|s| s.success());
    if gnome_ok {
        let _ = Command::new("gsettings")
            .args(["set", "org.gnome.system.proxy.http", "host", host])
            .status();
        let _ = Command::new("gsettings")
            .args(["set", "org.gnome.system.proxy.http", "port", &port_str])
            .status();
        let _ = Command::new("gsettings")
            .args(["set", "org.gnome.system.proxy.https", "host", host])
            .status();
        let _ = Command::new("gsettings")
            .args(["set", "org.gnome.system.proxy.https", "port", &port_str])
            .status();
        let _ = Command::new("gsettings")
            .args(["set", "org.gnome.system.proxy.socks", "host", host])
            .status();
        let _ = Command::new("gsettings")
            .args(["set", "org.gnome.system.proxy.socks", "port", &port_str])
            .status();
        let _ = Command::new("gsettings")
            .args([
                "set",
                "org.gnome.system.proxy",
                "ignore-hosts",
                &ignore_gvariant,
            ])
            .status();
        applied_any = true;
    }

    // KDE Plasma desktop environments (kwriteconfig6 or kwriteconfig5)
    for kwrite in ["kwriteconfig6", "kwriteconfig5"] {
        let kde_ok = Command::new(kwrite)
            .args([
                "--file",
                "kioslaverc",
                "--group",
                "Proxy Settings",
                "--key",
                "ProxyType",
                "1",
            ])
            .status()
            .is_ok_and(|s| s.success());
        if kde_ok {
            let http_url = format!("http://{host}:{port}");
            let socks_url = format!("socks://{host}:{port}");
            let bypass_csv = &linux_bypass_csv;
            let _ = Command::new(kwrite)
                .args([
                    "--file",
                    "kioslaverc",
                    "--group",
                    "Proxy Settings",
                    "--key",
                    "httpProxy",
                    &http_url,
                ])
                .status();
            let _ = Command::new(kwrite)
                .args([
                    "--file",
                    "kioslaverc",
                    "--group",
                    "Proxy Settings",
                    "--key",
                    "httpsProxy",
                    &http_url,
                ])
                .status();
            let _ = Command::new(kwrite)
                .args([
                    "--file",
                    "kioslaverc",
                    "--group",
                    "Proxy Settings",
                    "--key",
                    "socksProxy",
                    &socks_url,
                ])
                .status();
            let _ = Command::new(kwrite)
                .args([
                    "--file",
                    "kioslaverc",
                    "--group",
                    "Proxy Settings",
                    "--key",
                    "NoProxyFor",
                    bypass_csv,
                ])
                .status();
            applied_any = true;
            break;
        }
    }

    if !applied_any {
        tracing::warn!(
            category = "SystemProxy",
            "Neither gsettings nor kwriteconfig found; could not configure Linux desktop proxy"
        );
    }
    Ok(())
}

#[cfg(all(unix, not(target_os = "macos")))]
fn disable_os_system_proxy() -> Result<(), String> {
    use std::process::Command;

    let _ = Command::new("gsettings")
        .args(["set", "org.gnome.system.proxy", "mode", "none"])
        .status();

    for kwrite in ["kwriteconfig6", "kwriteconfig5"] {
        if Command::new(kwrite)
            .args([
                "--file",
                "kioslaverc",
                "--group",
                "Proxy Settings",
                "--key",
                "ProxyType",
                "0",
            ])
            .status()
            .is_ok_and(|s| s.success())
        {
            break;
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn assert_unique(entries: &[&str], label: &str) {
        let mut seen = HashSet::new();
        for entry in entries {
            assert!(
                seen.insert(*entry),
                "Duplicate {label} bypass entry detected: {entry}"
            );
        }
    }

    #[test]
    fn windows_bypass_contains_local_and_private_ranges() {
        assert_unique(WINDOWS_BYPASS_ENTRIES, "Windows");
        let bypass = windows_bypass_string();
        assert!(
            bypass.len() <= WINDOWS_PROXY_OVERRIDE_MAX_LEN,
            "Windows ProxyOverride length ({}) exceeds WinINet limit ({WINDOWS_PROXY_OVERRIDE_MAX_LEN})",
            bypass.len()
        );
        assert_eq!(
            WINDOWS_BYPASS_ENTRIES.last().copied(),
            Some("<local>"),
            "Windows ProxyOverride should end with <local>"
        );

        let entries: Vec<&str> = bypass.split(';').collect();
        for entry in &entries {
            assert!(
                !entry.contains('/'),
                "Windows ProxyOverride must not contain CIDR slash: {entry}"
            );
            if entry.contains(':') {
                assert!(
                    entry.starts_with('[') && entry.ends_with(']'),
                    "Windows ProxyOverride IPv6 entry must be bracketed for WinHTTP compatibility: {entry}"
                );
            }
        }

        for required in [
            "localhost",
            "*.localhost",
            "127.*",
            "[::1]",
            "10.*",
            "172.16.*",
            "172.31.*",
            "192.168.*",
            "169.254.*",
            "[fe80::*]",
            "[fc*]",
            "[fd*]",
            "*.local",
            "*.lan",
            "*.home.arpa",
            "*.internal",
            "<local>",
        ] {
            assert!(
                entries.contains(&required),
                "Missing expected Windows bypass entry: {required}"
            );
        }

        for octet in 16..=31 {
            let expected = format!("172.{octet}.*");
            assert!(
                entries.contains(&expected.as_str()),
                "Missing RFC 1918 entry: {expected}"
            );
        }
    }

    #[test]
    fn linux_gnome_ignore_hosts_is_valid_gvariant_array() {
        assert_unique(LINUX_BYPASS_ENTRIES, "Linux");
        let gvariant = build_linux_gnome_ignore_hosts_gvariant(&[]);
        assert!(gvariant.starts_with('['));
        assert!(gvariant.ends_with(']'));

        for required in [
            "localhost",
            "*.localhost",
            "127.0.0.1",
            "127.0.0.0/8",
            "::1",
            "10.0.0.0/8",
            "172.16.0.0/12",
            "192.168.0.0/16",
            "169.254.0.0/16",
            "100.64.0.0/10",
            "fe80::/10",
            "fc00::/7",
            "*.local",
            "*.lan",
            "*.home.arpa",
            "*.internal",
        ] {
            assert!(
                LINUX_BYPASS_ENTRIES.contains(&required),
                "Missing expected Linux bypass entry: {required}"
            );
            assert!(
                gvariant.contains(&format!("'{required}'")),
                "Missing expected GNOME GVariant entry: {required}"
            );
        }
    }

    #[test]
    fn macos_bypass_contains_local_and_private_ranges() {
        assert_unique(MACOS_BYPASS_ENTRIES, "macOS");
        for required in [
            "localhost",
            "*.localhost",
            "127.0.0.1",
            "127.0.0.0/8",
            "::1",
            "10.0.0.0/8",
            "172.16.0.0/12",
            "192.168.0.0/16",
            "169.254/16",
            "100.64.0.0/10",
            "fe80::/10",
            "fc00::/7",
            "*.local",
            "*.lan",
            "*.home.arpa",
            "*.internal",
        ] {
            assert!(
                MACOS_BYPASS_ENTRIES.contains(&required),
                "Missing expected macOS bypass entry: {required}"
            );
        }
    }

    #[test]
    fn custom_bypass_merges_validates_and_respects_platform_rules() {
        let custom = vec![
            "*.corp.internal".to_string(),
            "LOCALHOST".to_string(),
            "10.20.0.0/16".to_string(),
            "fd12::1".to_string(),
            "gitlab.example.com".to_string(),
            "gitlab.example.com".to_string(),
        ];

        let win = build_windows_bypass_string(&custom).unwrap();
        let win_entries: Vec<&str> = win.split(';').collect();
        assert_eq!(win_entries.last().copied(), Some("<local>"));
        assert!(win_entries.contains(&"*.corp.internal"));
        assert!(win_entries.contains(&"10.20.*"));
        assert!(win_entries.contains(&"[fd12::1]"));
        assert!(win_entries.contains(&"gitlab.example.com"));
        assert_eq!(
            win_entries
                .iter()
                .filter(|e| e.eq_ignore_ascii_case("localhost"))
                .count(),
            1
        );
        assert_eq!(
            win_entries
                .iter()
                .filter(|e| e.eq_ignore_ascii_case("gitlab.example.com"))
                .count(),
            1
        );

        let mac = build_macos_bypass_entries(&custom);
        assert!(mac.contains(&"*.corp.internal".to_string()));
        assert!(mac.contains(&"10.20.0.0/16".to_string()));

        let linux = build_linux_gnome_ignore_hosts_gvariant(&custom);
        assert!(linux.contains("'*.corp.internal'"));
        assert!(linux.contains("'10.20.0.0/16'"));
    }

    #[test]
    fn custom_bypass_rejects_invalid_chars_unsupported_windows_cidr_and_overflow() {
        assert!(validate_custom_bypass_entry("bad host").is_err());
        assert!(validate_custom_bypass_entry("bad'host").is_err());
        assert!(validate_custom_bypass_entry("bad;host").is_err());
        assert!(build_windows_bypass_string(&["10.20.0.0/12".to_string()]).is_err());

        let too_many: Vec<String> = (0..120)
            .map(|i| format!("service-{i:03}.very-long-internal-domain.example.com"))
            .collect();
        assert!(build_windows_bypass_string(&too_many).is_err());
    }
}
