use std::path::PathBuf;

/// Returns the default IPC endpoint address for the current platform:
/// - Windows: Named Pipe `\\.\pipe\com.anonysoul.singland.service`
/// - macOS: Unix domain socket `/var/run/singland/service.sock`
/// - Linux: Unix domain socket `/run/singland/service.sock`
pub fn default_ipc_endpoint() -> String {
    if let Ok(custom) = std::env::var("SINGLAND_SERVICE_ENDPOINT") {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }

    #[cfg(windows)]
    {
        r"\\.\pipe\com.anonysoul.singland.service".to_string()
    }
    #[cfg(target_os = "macos")]
    {
        "/var/run/singland/service.sock".to_string()
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        "/run/singland/service.sock".to_string()
    }
}

/// Directory storing the privileged service binaries (`singland-service` and `sing-box`).
/// Always lives in a root/Administrator write-protected location so unprivileged local users
/// cannot swap executables run by the privileged service.
pub fn service_install_dir() -> PathBuf {
    #[cfg(windows)]
    {
        let base = std::env::var_os("ProgramFiles")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\Program Files"));
        base.join("Singland").join("service")
    }
    #[cfg(target_os = "macos")]
    {
        PathBuf::from("/Library/PrivilegedHelperTools/com.anonysoul.singland.service")
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        PathBuf::from("/usr/local/lib/singland")
    }
}

/// Directory storing service-owned runtime state, config snapshots, logs, and the service copy of
/// the IPC secret token. Writable only by SYSTEM/root.
pub fn service_data_dir() -> PathBuf {
    #[cfg(windows)]
    {
        let base = std::env::var_os("ProgramData")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\ProgramData"));
        base.join("Singland").join("service")
    }
    #[cfg(target_os = "macos")]
    {
        PathBuf::from("/Library/Application Support/Singland/service")
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        PathBuf::from("/var/lib/singland")
    }
}

pub fn service_binary_name() -> &'static str {
    if cfg!(windows) {
        "singland-service.exe"
    } else {
        "singland-service"
    }
}

pub fn singbox_binary_name() -> &'static str {
    if cfg!(windows) {
        "sing-box.exe"
    } else {
        "sing-box"
    }
}

pub fn installed_service_binary_path() -> PathBuf {
    service_install_dir().join(service_binary_name())
}

pub fn installed_singbox_binary_path() -> PathBuf {
    service_install_dir().join(singbox_binary_name())
}

pub const GEOIP_DIR_NAME: &str = "geoip";
pub const GEOSITE_DIR_NAME: &str = "geosite";

pub fn service_runtime_dir() -> PathBuf {
    service_data_dir().join("runtime")
}

pub fn service_geoip_dir() -> PathBuf {
    service_runtime_dir().join(GEOIP_DIR_NAME)
}

pub fn service_geosite_dir() -> PathBuf {
    service_runtime_dir().join(GEOSITE_DIR_NAME)
}

pub fn service_log_dir() -> PathBuf {
    service_data_dir().join("log")
}

pub fn service_token_path() -> PathBuf {
    service_data_dir().join("ipc.token")
}

pub fn service_metadata_path() -> PathBuf {
    service_data_dir().join("service-meta.json")
}

#[cfg(target_os = "macos")]
pub fn macos_launchd_plist_path() -> PathBuf {
    PathBuf::from(format!(
        "/Library/LaunchDaemons/{}.plist",
        crate::MACOS_LAUNCHD_LABEL
    ))
}

#[cfg(all(unix, not(target_os = "macos")))]
pub fn linux_systemd_unit_path() -> PathBuf {
    PathBuf::from(format!(
        "/etc/systemd/system/{}",
        crate::LINUX_SYSTEMD_UNIT
    ))
}
