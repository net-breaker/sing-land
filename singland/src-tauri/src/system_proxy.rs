//! Cross-platform OS system proxy management with automatic local/private bypass lists.
//!
//! Managing the OS system proxy directly from the desktop user session guarantees that:
//! 1. Local and private-network bypass / ignore addresses (loopback, RFC1918 LAN, link-local,
//!    IPv6 link-local/ULA, and private-use local domains) are always configured automatically
//!    whenever system proxy is enabled.
//! 2. System proxy works reliably even when `sing-box` runs inside the privileged system daemon
//!    (`LocalSystem` on Windows / `root` on Linux), where `sing-box`'s own `set_system_proxy`
//!    would otherwise target the wrong user session or lack bypass configuration.

use std::sync::Mutex;

/// Maximum `ProxyOverride` string length enforced by Windows WinINet / Internet Settings.
#[cfg_attr(not(test), allow(dead_code))]
pub const WINDOWS_PROXY_OVERRIDE_MAX_LEN: usize = 2064;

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

#[cfg_attr(not(any(windows, test)), allow(dead_code))]
pub fn windows_bypass_string() -> String {
    WINDOWS_BYPASS_ENTRIES.join(";")
}

#[cfg_attr(not(any(all(unix, not(target_os = "macos")), test)), allow(dead_code))]
pub fn linux_gnome_ignore_hosts_gvariant() -> String {
    let quoted: Vec<String> = LINUX_BYPASS_ENTRIES
        .iter()
        .map(|entry| format!("'{entry}'"))
        .collect();
    format!("[{}]", quoted.join(", "))
}

#[derive(Default)]
struct AppliedState {
    enabled: bool,
    port: Option<u16>,
}

/// Tracks whether Singland currently owns the OS system proxy so it is cleanly enabled,
/// updated, and torn down without clobbering unrelated user proxy configurations.
#[derive(Default)]
pub struct SystemProxyGuard {
    state: Mutex<AppliedState>,
}

impl SystemProxyGuard {
    pub fn enable(&self, port: u16) -> Result<(), String> {
        let mut guard = self.state.lock().map_err(|e| e.to_string())?;
        enable_os_system_proxy("127.0.0.1", port)?;
        guard.enabled = true;
        guard.port = Some(port);
        tracing::info!(
            category = "SystemProxy",
            "Enabled OS system proxy at 127.0.0.1:{} with automatic bypass addresses",
            port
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
fn enable_os_system_proxy(host: &str, port: u16) -> Result<(), String> {
    use std::ptr;
    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::Networking::WinInet::{
        InternetSetOptionW, INTERNET_OPTION_REFRESH, INTERNET_OPTION_SETTINGS_CHANGED,
    };
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE,
        REG_DWORD, REG_SZ,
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

        let bypass_value = windows_bypass_string();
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
fn enable_os_system_proxy(host: &str, port: u16) -> Result<(), String> {
    use std::process::Command;

    let port_str = port.to_string();
    let services = list_macos_network_services()?;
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

            let mut bypass_args = vec!["-setproxybypassdomains", service];
            bypass_args.extend(MACOS_BYPASS_ENTRIES.iter().copied());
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
fn enable_os_system_proxy(host: &str, port: u16) -> Result<(), String> {
    use std::process::Command;

    let port_str = port.to_string();
    let ignore_gvariant = linux_gnome_ignore_hosts_gvariant();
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
            let bypass_csv = LINUX_BYPASS_ENTRIES.join(",");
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
                    &bypass_csv,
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
        let gvariant = linux_gnome_ignore_hosts_gvariant();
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
}
