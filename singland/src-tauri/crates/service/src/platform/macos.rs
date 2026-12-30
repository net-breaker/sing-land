use singland_service_protocol::paths;
use singland_service_protocol::MACOS_LAUNCHD_LABEL;
use std::ffi::CString;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

fn chown_path(path: &Path, uid: u32, gid: u32) -> Result<(), String> {
    let c_path = CString::new(path.to_string_lossy().as_bytes())
        .map_err(|_| format!("Invalid path for chown: {}", path.display()))?;
    let rc = unsafe { libc::chown(c_path.as_ptr(), uid, gid) };
    if rc != 0 {
        return Err(format!(
            "chown({}, {uid}:{gid}) failed: {}",
            path.display(),
            std::io::Error::last_os_error()
        ));
    }
    Ok(())
}

fn chmod_path(path: &Path, mode: u32) -> Result<(), String> {
    fs::set_permissions(path, fs::Permissions::from_mode(mode))
        .map_err(|e| format!("chmod({}, {:o}) failed: {e}", path.display(), mode))
}

fn render_launchd_plist(service_bin: &Path, log_dir: &Path) -> String {
    let stdout_log = log_dir.join("launchd-stdout.log");
    let stderr_log = log_dir.join("launchd-stderr.log");
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>{label}</string>
    <key>ProgramArguments</key>
    <array>
        <string>{bin}</string>
        <string>run</string>
    </array>
    <key>RunAtLoad</key>
    <true/>
    <key>KeepAlive</key>
    <true/>
    <key>StandardOutPath</key>
    <string>{stdout}</string>
    <key>StandardErrorPath</key>
    <string>{stderr}</string>
</dict>
</plist>
"#,
        label = MACOS_LAUNCHD_LABEL,
        bin = service_bin.display(),
        stdout = stdout_log.display(),
        stderr = stderr_log.display(),
    )
}

pub fn stop_existing_service_if_present() -> Result<(), String> {
    let target = format!("system/{MACOS_LAUNCHD_LABEL}");
    let _ = Command::new("launchctl")
        .args(["bootout", &target])
        .output();
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub fn harden_installed_paths(
    install_dir: &Path,
    data_dir: &Path,
    service_bin: &Path,
    singbox_bin: &Path,
    service_token: &Path,
    user_token: Option<&Path>,
    owner_uid: Option<u32>,
    owner_gid: Option<u32>,
) -> Result<(), String> {
    // root:wheel = 0:0 on macOS
    chown_path(install_dir, 0, 0)?;
    chmod_path(install_dir, 0o755)?;
    chown_path(service_bin, 0, 0)?;
    chmod_path(service_bin, 0o755)?;
    chown_path(singbox_bin, 0, 0)?;
    chmod_path(singbox_bin, 0o755)?;

    chown_path(data_dir, 0, 0)?;
    let runtime_dir = data_dir.join("runtime");
    if runtime_dir.exists() {
        chown_path(&runtime_dir, 0, 0)?;
        chmod_path(&runtime_dir, 0o700)?;
    }
    chown_path(service_token, 0, 0)?;

    if let Some(u_token) = user_token {
        chmod_path(data_dir, 0o700)?;
        chmod_path(service_token, 0o600)?;
        if let (Some(uid), Some(gid)) = (owner_uid, owner_gid) {
            chown_path(u_token, uid, gid)?;
        }
        chmod_path(u_token, 0o600)?;
    } else {
        chmod_path(data_dir, 0o755)?;
        chmod_path(service_token, 0o644)?;
    }

    Ok(())
}

pub fn register_and_start_service(service_bin: &Path) -> Result<(), String> {
    let plist_path = paths::macos_launchd_plist_path();
    let plist_xml = render_launchd_plist(service_bin, &paths::service_log_dir());
    fs::write(&plist_path, plist_xml)
        .map_err(|e| format!("Failed to write {}: {e}", plist_path.display()))?;
    chown_path(&plist_path, 0, 0)?;
    chmod_path(&plist_path, 0o644)?;

    let target = format!("system/{MACOS_LAUNCHD_LABEL}");
    let _ = Command::new("launchctl")
        .args(["bootout", &target])
        .output();

    let bootstrap = Command::new("launchctl")
        .args(["bootstrap", "system", &plist_path.to_string_lossy()])
        .output()
        .map_err(|e| format!("Failed to execute launchctl bootstrap: {e}"))?;
    if !bootstrap.status.success() {
        return Err(format!(
            "launchctl bootstrap failed: {}",
            String::from_utf8_lossy(&bootstrap.stderr).trim()
        ));
    }

    let _ = Command::new("launchctl")
        .args(["kickstart", "-k", &target])
        .output();
    Ok(())
}

pub fn unregister_and_stop_service() -> Result<(), String> {
    let target = format!("system/{MACOS_LAUNCHD_LABEL}");
    let _ = Command::new("launchctl")
        .args(["bootout", &target])
        .output();

    let plist_path = paths::macos_launchd_plist_path();
    if plist_path.exists() {
        let _ = fs::remove_file(&plist_path);
    }

    let sock = paths::default_ipc_endpoint();
    let _ = fs::remove_file(&sock);
    Ok(())
}
