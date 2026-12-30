use singland_service_protocol::paths;
use singland_service_protocol::LINUX_SYSTEMD_UNIT;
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

fn render_systemd_unit(service_bin: &Path) -> String {
    format!(
        r#"[Unit]
Description=Singland Privileged Service
After=network-online.target
Wants=network-online.target

[Service]
Type=simple
ExecStart={bin} run
Restart=on-failure
RestartSec=3
RuntimeDirectory=singland
RuntimeDirectoryMode=0755
StateDirectory=singland
StateDirectoryMode=0700
NoNewPrivileges=yes
ProtectSystem=strict
ProtectHome=read-only
PrivateTmp=yes
ReadWritePaths=/var/lib/singland /run/singland
CapabilityBoundingSet=CAP_NET_ADMIN CAP_NET_BIND_SERVICE CAP_NET_RAW CAP_DAC_OVERRIDE CAP_CHOWN CAP_FOWNER
AmbientCapabilities=CAP_NET_ADMIN CAP_NET_BIND_SERVICE CAP_NET_RAW

[Install]
WantedBy=multi-user.target
"#,
        bin = service_bin.display()
    )
}

fn run_systemctl(args: &[&str]) -> Result<(), String> {
    let output = Command::new("systemctl")
        .args(args)
        .output()
        .map_err(|e| format!("Failed to invoke systemctl: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "systemctl {:?} failed: {}",
            args,
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(())
}

pub fn stop_existing_service_if_present() -> Result<(), String> {
    let _ = Command::new("systemctl")
        .args(["stop", LINUX_SYSTEMD_UNIT])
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
    let unit_path = paths::linux_systemd_unit_path();
    let unit_content = render_systemd_unit(service_bin);
    fs::write(&unit_path, unit_content)
        .map_err(|e| format!("Failed to write {}: {e}", unit_path.display()))?;
    chown_path(&unit_path, 0, 0)?;
    chmod_path(&unit_path, 0o644)?;

    run_systemctl(&["daemon-reload"])?;
    run_systemctl(&["enable", "--now", LINUX_SYSTEMD_UNIT])?;
    run_systemctl(&["restart", LINUX_SYSTEMD_UNIT])?;
    Ok(())
}

pub fn unregister_and_stop_service() -> Result<(), String> {
    let _ = Command::new("systemctl")
        .args(["disable", "--now", LINUX_SYSTEMD_UNIT])
        .output();

    let unit_path = paths::linux_systemd_unit_path();
    if unit_path.exists() {
        let _ = fs::remove_file(&unit_path);
    }

    let _ = Command::new("systemctl").args(["daemon-reload"]).output();
    let _ = fs::remove_file(paths::default_ipc_endpoint());
    Ok(())
}
