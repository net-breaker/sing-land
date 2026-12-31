use crate::platform;
use serde::Serialize;
use singland_service_protocol::paths;
use singland_service_protocol::protocol::ServiceMetadata;
use singland_service_protocol::security::{
    generate_secure_secret, geoip_dir_fingerprint, geosite_dir_fingerprint, is_valid_windows_sid,
    sha256_file, sync_geoip_dir, sync_geosite_dir,
};
use singland_service_protocol::{SERVICE_VERSION, TOKEN_HEX_LEN};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Default)]
pub struct InstallOptions {
    pub singbox_src: Option<PathBuf>,
    pub singbox_version: String,
    pub geoip_src: Option<PathBuf>,
    pub geosite_src: Option<PathBuf>,
    pub default_config: Option<PathBuf>,
    pub token_out: Option<PathBuf>,
    pub owner_sid: Option<String>,
    pub owner_uid: Option<u32>,
    pub owner_gid: Option<u32>,
    pub result_file: Option<PathBuf>,
}

#[derive(Debug, Default)]
pub struct UninstallOptions {
    pub token_path: Option<PathBuf>,
    pub result_file: Option<PathBuf>,
}

#[derive(Serialize)]
struct InstallerResultPayload {
    ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

pub fn write_result_file(path: Option<&Path>, result: Result<(), &str>) {
    let Some(path) = path else {
        return;
    };
    let payload = match result {
        Ok(()) => InstallerResultPayload {
            ok: true,
            error: None,
        },
        Err(msg) => InstallerResultPayload {
            ok: false,
            error: Some(msg.to_string()),
        },
    };
    if let Ok(serialized) = serde_json::to_string(&payload) {
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::write(path, serialized);
    }
}

pub fn install_service(opts: &InstallOptions) -> Result<(), String> {
    let singbox_src = opts
        .singbox_src
        .as_deref()
        .ok_or_else(|| "Missing required argument --singbox-src".to_string())?;

    let src_meta = fs::symlink_metadata(singbox_src)
        .map_err(|e| format!("Cannot inspect sing-box binary {}: {e}", singbox_src.display()))?;
    if !src_meta.file_type().is_file() {
        return Err(format!(
            "sing-box source path must be a regular file (symlinks are not allowed): {}",
            singbox_src.display()
        ));
    }

    if let Some(sid) = opts.owner_sid.as_deref() {
        if !is_valid_windows_sid(sid) {
            return Err(format!("Invalid Windows SID format: {sid}"));
        }
    }

    let current_exe = std::env::current_exe()
        .map_err(|e| format!("Failed to locate current executable: {e}"))?;

    // Stop any previously installed service before replacing binaries (critical on Windows).
    platform::stop_existing_service_if_present()?;

    let install_dir = paths::service_install_dir();
    let data_dir = paths::service_data_dir();
    let runtime_dir = paths::service_runtime_dir();
    let log_dir = paths::service_log_dir();

    fs::create_dir_all(&install_dir)
        .map_err(|e| format!("Failed to create {}: {e}", install_dir.display()))?;
    fs::create_dir_all(&runtime_dir)
        .map_err(|e| format!("Failed to create {}: {e}", runtime_dir.display()))?;
    fs::create_dir_all(&log_dir)
        .map_err(|e| format!("Failed to create {}: {e}", log_dir.display()))?;

    let installed_service_bin = paths::installed_service_binary_path();
    let installed_singbox_bin = paths::installed_singbox_binary_path();

    copy_binary_safely(&current_exe, &installed_service_bin)?;
    copy_binary_safely(singbox_src, &installed_singbox_bin)?;

    let installed_geoip_dir = paths::service_geoip_dir();
    if let Some(geoip_src) = resolve_geoip_source(opts, singbox_src) {
        let count = sync_geoip_dir(&geoip_src, &installed_geoip_dir)?;
        tracing::info!(
            "Synchronized {} bundled GeoIP rule-set files into {}",
            count,
            installed_geoip_dir.display()
        );
    }

    let installed_geosite_dir = paths::service_geosite_dir();
    if let Some(geosite_src) = resolve_geosite_source(opts, singbox_src) {
        let count = sync_geosite_dir(&geosite_src, &installed_geosite_dir)?;
        tracing::info!(
            "Synchronized {} bundled Geosite rule-set files into {}",
            count,
            installed_geosite_dir.display()
        );
    }

    let singbox_sha256 = sha256_file(&installed_singbox_bin)?;
    let geoip_sha256 = geoip_dir_fingerprint(&installed_geoip_dir);
    let geosite_sha256 = geosite_dir_fingerprint(&installed_geosite_dir);
    let singbox_version = resolve_singbox_version(opts, &installed_singbox_bin);

    // Preserve an existing valid secret token on upgrade so running sessions stay consistent,
    // or generate a fresh 256-bit secret on clean install.
    let service_token_file = paths::service_token_path();
    let token = load_existing_token(&service_token_file)
        .unwrap_or(generate_secure_secret()?);

    write_atomic(&service_token_file, token.as_bytes())?;

    if let Some(token_out) = opts.token_out.as_deref() {
        if let Some(parent) = token_out.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create token directory {}: {e}", parent.display()))?;
        }
        write_atomic(token_out, token.as_bytes())?;
    }

    let metadata = ServiceMetadata {
        service_version: SERVICE_VERSION.to_string(),
        singbox_version,
        singbox_sha256: Some(singbox_sha256),
        geoip_sha256,
        geosite_sha256,
        owner_sid: opts.owner_sid.clone(),
        owner_uid: opts.owner_uid,
        owner_gid: opts.owner_gid,
    };
    let meta_json = serde_json::to_string_pretty(&metadata).map_err(|e| e.to_string())?;
    write_atomic(&paths::service_metadata_path(), meta_json.as_bytes())?;

    // Harden OS permissions before registering/starting the privileged service.
    platform::harden_installed_paths(
        &install_dir,
        &data_dir,
        &installed_service_bin,
        &installed_singbox_bin,
        &service_token_file,
        opts.token_out.as_deref(),
        opts.owner_sid.as_deref(),
        opts.owner_uid,
        opts.owner_gid,
    )?;

    platform::register_and_start_service(&installed_service_bin)?;
    tracing::info!(
        "Privileged service installed and started successfully at {}",
        installed_service_bin.display()
    );
    Ok(())
}

pub fn uninstall_service(opts: &UninstallOptions) -> Result<(), String> {
    platform::unregister_and_stop_service()?;

    if let Some(token_path) = opts.token_path.as_deref() {
        if token_path.exists() {
            let _ = fs::remove_file(token_path);
        }
    }

    let install_dir = paths::service_install_dir();
    if install_dir.exists() {
        let _ = fs::remove_dir_all(&install_dir);
    }

    let data_dir = paths::service_data_dir();
    if data_dir.exists() {
        let _ = fs::remove_dir_all(&data_dir);
    }

    tracing::info!("Privileged service uninstalled successfully");
    Ok(())
}

fn resolve_geoip_source(opts: &InstallOptions, singbox_src: &Path) -> Option<PathBuf> {
    if let Some(explicit) = opts.geoip_src.as_deref() {
        if explicit.is_dir() {
            return Some(explicit.to_path_buf());
        }
    }
    let sibling = singbox_src
        .parent()
        .and_then(|p| p.parent())
        .map(|p| p.join(paths::GEOIP_DIR_NAME));
    sibling.filter(|p| p.is_dir())
}

fn resolve_geosite_source(opts: &InstallOptions, singbox_src: &Path) -> Option<PathBuf> {
    if let Some(explicit) = opts.geosite_src.as_deref() {
        if explicit.is_dir() {
            return Some(explicit.to_path_buf());
        }
    }
    let sibling = singbox_src
        .parent()
        .and_then(|p| p.parent())
        .map(|p| p.join(paths::GEOSITE_DIR_NAME));
    sibling.filter(|p| p.is_dir())
}

fn resolve_singbox_version(opts: &InstallOptions, singbox_bin: &Path) -> String {
    if !opts.singbox_version.trim().is_empty() {
        return opts.singbox_version.trim().to_string();
    }

    if let Some(cfg_path) = opts.default_config.as_deref() {
        if let Ok(content) = fs::read_to_string(cfg_path) {
            if let Ok(json) = serde_json::from_str::<serde_json::Value>(&content) {
                if let Some(ver) = json
                    .get("singbox-version")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    return ver.to_string();
                }
            }
        }
    }

    if let Ok(output) = std::process::Command::new(singbox_bin)
        .arg("version")
        .output()
    {
        if output.status.success() {
            let stdout = String::from_utf8_lossy(&output.stdout);
            if let Some(first_line) = stdout.lines().next() {
                if let Some(ver) = first_line.strip_prefix("sing-box version ") {
                    let trimmed = ver.trim();
                    if !trimmed.is_empty() {
                        return trimmed.to_string();
                    }
                }
            }
        }
    }

    "unknown".to_string()
}

fn load_existing_token(path: &Path) -> Option<String> {
    let raw = fs::read_to_string(path).ok()?;
    let trimmed = raw.trim().to_string();
    if trimmed.len() == TOKEN_HEX_LEN && trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
        Some(trimmed)
    } else {
        None
    }
}

fn copy_binary_safely(src: &Path, dst: &Path) -> Result<(), String> {
    let same_file = match (fs::canonicalize(src), fs::canonicalize(dst)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    };
    if same_file {
        return Ok(());
    }

    let tmp = dst.with_extension("tmp");
    fs::copy(src, &tmp).map_err(|e| {
        format!(
            "Failed to copy {} to {}: {e}",
            src.display(),
            tmp.display()
        )
    })?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&tmp, fs::Permissions::from_mode(0o755))
            .map_err(|e| format!("Failed to chmod {}: {e}", tmp.display()))?;
    }

    if dst.exists() {
        let _ = fs::remove_file(dst);
    }
    fs::rename(&tmp, dst)
        .map_err(|e| format!("Failed to move {} into {}: {e}", tmp.display(), dst.display()))?;
    Ok(())
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, bytes).map_err(|e| format!("Failed to write {}: {e}", tmp.display()))?;
    if path.exists() {
        let _ = fs::remove_file(path);
    }
    fs::rename(&tmp, path).map_err(|e| format!("Failed to rename {}: {e}", path.display()))?;
    Ok(())
}
