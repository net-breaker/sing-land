//! One-click installation and removal of the `singland-ctl` CLI symlink into PATH (macOS / Linux).

use crate::config::AppConfig;
use serde::Serialize;
use std::path::Path;
use tauri::State;

#[cfg(unix)]
use std::fs;
#[cfg(unix)]
use std::io::ErrorKind;
#[cfg(unix)]
use std::path::PathBuf;

#[cfg_attr(not(unix), allow(dead_code))]
pub const CLI_BIN_NAME: &str = "singland-ctl";

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CliInstallStatusDto {
    /// True on macOS and Linux; false on Windows.
    pub supported: bool,
    /// True when `singland-ctl` is symlinked in PATH and points to the current bundled binary.
    pub installed: bool,
    /// True when a Singland CLI symlink exists in PATH but points to a stale/different path.
    pub needs_update: bool,
    /// Path of the detected Singland CLI symlink (e.g. `/opt/homebrew/bin/singland-ctl`).
    pub installed_path: Option<String>,
    /// Target symlink path that will be written when clicking Install/Update.
    pub target_path: Option<String>,
    /// Resolved bundled `singland-ctl` binary path.
    pub source_path: Option<String>,
    /// Whether the bundled `singland-ctl` executable exists and is ready to link.
    pub binary_available: bool,
}

#[cfg_attr(not(unix), allow(dead_code))]
pub(crate) fn is_singland_ctl_link_target(target: &Path) -> bool {
    target
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|name| name == CLI_BIN_NAME)
}

#[cfg(unix)]
fn is_executable_file(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    fs::metadata(path).is_ok_and(|meta| meta.is_file() && (meta.permissions().mode() & 0o111 != 0))
}

#[cfg(unix)]
fn candidate_link_paths() -> Vec<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        let mut dirs = Vec::new();
        let homebrew_bin = PathBuf::from("/opt/homebrew/bin");
        if homebrew_bin.is_dir() {
            dirs.push(homebrew_bin.join(CLI_BIN_NAME));
        }
        dirs.push(PathBuf::from("/usr/local/bin").join(CLI_BIN_NAME));
        dirs
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        vec![PathBuf::from("/usr/local/bin").join(CLI_BIN_NAME)]
    }
}

#[cfg(unix)]
fn paths_refer_to_same_file(a: &Path, b: &Path) -> bool {
    if a == b {
        return true;
    }
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(ca), Ok(cb)) => ca == cb,
        _ => false,
    }
}

#[cfg(unix)]
fn resolve_link_target(link_path: &Path, raw_target: &Path) -> PathBuf {
    if raw_target.is_absolute() {
        raw_target.to_path_buf()
    } else {
        link_path
            .parent()
            .map(|p| p.join(raw_target))
            .unwrap_or_else(|| raw_target.to_path_buf())
    }
}

#[cfg(unix)]
pub(crate) fn inspect_cli_status_with_candidates(
    source: &Path,
    candidates: &[PathBuf],
) -> CliInstallStatusDto {
    let binary_available = is_executable_file(source);
    let source_path = Some(source.to_string_lossy().to_string());

    let mut stale_link: Option<PathBuf> = None;
    let mut first_available_target: Option<PathBuf> = None;

    for candidate in candidates {
        match fs::symlink_metadata(candidate) {
            Ok(meta) if meta.file_type().is_symlink() => {
                if let Ok(raw_target) = fs::read_link(candidate) {
                    let resolved = resolve_link_target(candidate, &raw_target);
                    if binary_available && paths_refer_to_same_file(&resolved, source) {
                        return CliInstallStatusDto {
                            supported: true,
                            installed: true,
                            needs_update: false,
                            installed_path: Some(candidate.to_string_lossy().to_string()),
                            target_path: Some(candidate.to_string_lossy().to_string()),
                            source_path,
                            binary_available,
                        };
                    }
                    if is_singland_ctl_link_target(&resolved) && stale_link.is_none() {
                        stale_link = Some(candidate.clone());
                    }
                }
            }
            Ok(_) => {
                // Non-symlink file already exists here; do not claim or overwrite it.
            }
            Err(_) => {
                if first_available_target.is_none() {
                    first_available_target = Some(candidate.clone());
                }
            }
        }
    }

    if let Some(stale) = stale_link {
        let stale_str = stale.to_string_lossy().to_string();
        return CliInstallStatusDto {
            supported: true,
            installed: false,
            needs_update: true,
            installed_path: Some(stale_str.clone()),
            target_path: Some(stale_str),
            source_path,
            binary_available,
        };
    }

    let fallback_target = first_available_target.or_else(|| candidates.first().cloned());

    CliInstallStatusDto {
        supported: true,
        installed: false,
        needs_update: false,
        installed_path: None,
        target_path: fallback_target.map(|p| p.to_string_lossy().to_string()),
        source_path,
        binary_available,
    }
}

#[cfg(unix)]
fn install_symlink_direct(source: &Path, target: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::symlink;

    if let Some(parent) = target.parent().filter(|p| !p.exists()) {
        fs::create_dir_all(parent)?;
    }

    if let Ok(meta) = fs::symlink_metadata(target) {
        if !meta.file_type().is_symlink() {
            return Err(std::io::Error::new(
                ErrorKind::AlreadyExists,
                format!(
                    "A non-symlink file already exists at {}",
                    target.display()
                ),
            ));
        }
        let existing_target = fs::read_link(target)?;
        let resolved = resolve_link_target(target, &existing_target);
        if !is_singland_ctl_link_target(&resolved) {
            return Err(std::io::Error::new(
                ErrorKind::AlreadyExists,
                format!(
                    "An unrelated symlink already exists at {}",
                    target.display()
                ),
            ));
        }
        fs::remove_file(target)?;
    }

    symlink(source, target)
}

#[cfg(target_os = "macos")]
fn shell_single_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', r"'\''"))
}

#[cfg(target_os = "macos")]
fn run_macos_admin_shell(shell_cmd: &str) -> Result<(), String> {
    use std::process::Command;

    let escaped = shell_cmd.replace('\\', "\\\\").replace('"', "\\\"");
    let script = format!("do shell script \"{escaped}\" with administrator privileges");

    let output = Command::new("osascript")
        .args(["-e", &script])
        .output()
        .map_err(|e| format!("Failed to invoke osascript: {e}"))?;

    if output.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        if stderr.contains("User canceled") || stderr.contains("-128") {
            return Err("Administrator authorization was cancelled".to_string());
        }
        Err(if stderr.is_empty() {
            "Administrator command failed".to_string()
        } else {
            stderr
        })
    }
}

#[cfg(unix)]
fn install_symlink_elevated(source: &Path, target: &Path) -> Result<(), String> {
    let parent = target
        .parent()
        .ok_or_else(|| format!("Invalid target path: {}", target.display()))?;

    #[cfg(target_os = "macos")]
    {
        let cmd = format!(
            "/bin/mkdir -p {} && /bin/ln -sf {} {}",
            shell_single_quote(&parent.to_string_lossy()),
            shell_single_quote(&source.to_string_lossy()),
            shell_single_quote(&target.to_string_lossy()),
        );
        run_macos_admin_shell(&cmd)
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        use std::process::Command;
        let output = Command::new("pkexec")
            .args([
                "/bin/sh",
                "-c",
                "mkdir -p \"$1\" && ln -sf \"$2\" \"$3\"",
                "_",
                &parent.to_string_lossy(),
                &source.to_string_lossy(),
                &target.to_string_lossy(),
            ])
            .output()
            .map_err(|e| {
                format!("Failed to invoke pkexec ({e}). Please ensure PolicyKit is installed.")
            })?;

        if output.status.success() {
            Ok(())
        } else {
            let code = output.status.code().unwrap_or(1);
            if code == 126 || code == 127 {
                return Err("Administrator authorization was cancelled or pkexec is unavailable".to_string());
            }
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            Err(if stderr.is_empty() {
                format!("Privileged CLI installation failed with exit code {code}")
            } else {
                stderr
            })
        }
    }
}

#[cfg(unix)]
fn remove_symlink_elevated(target: &Path) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        let cmd = format!("/bin/rm -f {}", shell_single_quote(&target.to_string_lossy()));
        run_macos_admin_shell(&cmd)
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        use std::process::Command;
        let output = Command::new("pkexec")
            .args(["/bin/rm", "-f", &target.to_string_lossy()])
            .output()
            .map_err(|e| {
                format!("Failed to invoke pkexec ({e}). Please ensure PolicyKit is installed.")
            })?;

        if output.status.success() {
            Ok(())
        } else {
            let code = output.status.code().unwrap_or(1);
            if code == 126 || code == 127 {
                return Err("Administrator authorization was cancelled or pkexec is unavailable".to_string());
            }
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            Err(if stderr.is_empty() {
                format!("Privileged CLI removal failed with exit code {code}")
            } else {
                stderr
            })
        }
    }
}

#[cfg(unix)]
fn perform_install(source: &Path) -> Result<CliInstallStatusDto, String> {
    if !is_executable_file(source) {
        return Err(format!(
            "Bundled singland-ctl binary not found at {}",
            source.display()
        ));
    }

    let candidates = candidate_link_paths();
    let current = inspect_cli_status_with_candidates(source, &candidates);
    if current.installed {
        return Ok(current);
    }

    let target = current
        .target_path
        .as_deref()
        .map(PathBuf::from)
        .ok_or_else(|| "No writable PATH directory candidate available".to_string())?;

    // Guard against overwriting any non-Singland file before elevating.
    if let Ok(meta) = fs::symlink_metadata(&target) {
        if !meta.file_type().is_symlink() {
            return Err(format!(
                "Cannot install CLI: a non-symlink file already exists at {}",
                target.display()
            ));
        }
        let existing_target = fs::read_link(&target)
            .map_err(|e| format!("Failed to inspect existing symlink {}: {e}", target.display()))?;
        let resolved = resolve_link_target(&target, &existing_target);
        if !is_singland_ctl_link_target(&resolved) {
            return Err(format!(
                "Cannot install CLI: an unrelated symlink exists at {}",
                target.display()
            ));
        }
    }

    match install_symlink_direct(source, &target) {
        Ok(()) => {}
        Err(err) if err.kind() == ErrorKind::PermissionDenied => {
            install_symlink_elevated(source, &target)?;
        }
        Err(err) => {
            return Err(format!(
                "Failed to install singland-ctl at {}: {err}",
                target.display()
            ));
        }
    }

    Ok(inspect_cli_status_with_candidates(source, &candidates))
}

#[cfg(unix)]
fn perform_uninstall(source: &Path) -> Result<CliInstallStatusDto, String> {
    let candidates = candidate_link_paths();
    let current = inspect_cli_status_with_candidates(source, &candidates);

    let Some(installed_str) = current.installed_path else {
        return Ok(current);
    };
    let target = PathBuf::from(&installed_str);

    let meta = fs::symlink_metadata(&target)
        .map_err(|e| format!("Failed to inspect {}: {e}", target.display()))?;
    if !meta.file_type().is_symlink() {
        return Err(format!(
            "Refusing to remove {}: not a symlink",
            target.display()
        ));
    }
    let existing = fs::read_link(&target)
        .map_err(|e| format!("Failed to read symlink {}: {e}", target.display()))?;
    let resolved = resolve_link_target(&target, &existing);
    if !is_singland_ctl_link_target(&resolved) {
        return Err(format!(
            "Refusing to remove {}: symlink does not point to singland-ctl",
            target.display()
        ));
    }

    match fs::remove_file(&target) {
        Ok(()) => {}
        Err(err) if err.kind() == ErrorKind::PermissionDenied => {
            remove_symlink_elevated(&target)?;
        }
        Err(err) => {
            return Err(format!("Failed to remove {}: {err}", target.display()));
        }
    }

    Ok(inspect_cli_status_with_candidates(source, &candidates))
}

#[tauri::command]
pub fn get_cli_install_status(config: State<'_, AppConfig>) -> CliInstallStatusDto {
    #[cfg(unix)]
    {
        let candidates = candidate_link_paths();
        inspect_cli_status_with_candidates(&config.resource_ctl_path, &candidates)
    }

    #[cfg(not(unix))]
    {
        let _ = config;
        CliInstallStatusDto {
            supported: false,
            installed: false,
            needs_update: false,
            installed_path: None,
            target_path: None,
            source_path: None,
            binary_available: false,
        }
    }
}

#[tauri::command]
pub async fn install_cli_tool(config: State<'_, AppConfig>) -> Result<CliInstallStatusDto, String> {
    #[cfg(unix)]
    {
        let source = config.resource_ctl_path.clone();
        tokio::task::spawn_blocking(move || perform_install(&source))
            .await
            .map_err(|e| format!("CLI install worker failed: {e}"))?
    }

    #[cfg(not(unix))]
    {
        let _ = config;
        Err("Command-line tool installation is only supported on macOS and Linux".to_string())
    }
}

#[tauri::command]
pub async fn uninstall_cli_tool(
    config: State<'_, AppConfig>,
) -> Result<CliInstallStatusDto, String> {
    #[cfg(unix)]
    {
        let source = config.resource_ctl_path.clone();
        tokio::task::spawn_blocking(move || perform_uninstall(&source))
            .await
            .map_err(|e| format!("CLI uninstall worker failed: {e}"))?
    }

    #[cfg(not(unix))]
    {
        let _ = config;
        Err("Command-line tool removal is only supported on macOS and Linux".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_singland_ctl_targets_strictly() {
        assert!(is_singland_ctl_link_target(Path::new(
            "/Applications/Singland.app/Contents/Resources/ctl/singland-ctl"
        )));
        assert!(is_singland_ctl_link_target(Path::new("singland-ctl")));
        assert!(!is_singland_ctl_link_target(Path::new("/usr/bin/singland")));
        assert!(!is_singland_ctl_link_target(Path::new("/usr/bin/other-cli")));
    }

    #[cfg(unix)]
    #[test]
    fn inspects_installs_updates_and_uninstalls_symlink_cleanly() {
        use std::os::unix::fs::{symlink, PermissionsExt};
        use std::time::{SystemTime, UNIX_EPOCH};

        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("singland-cli-inst-{nanos}"));
        let src_dir = root.join("app/ctl");
        let old_dir = root.join("old/ctl");
        let bin_dir = root.join("bin");
        fs::create_dir_all(&src_dir).unwrap();
        fs::create_dir_all(&old_dir).unwrap();
        fs::create_dir_all(&bin_dir).unwrap();

        let src = src_dir.join(CLI_BIN_NAME);
        let old = old_dir.join(CLI_BIN_NAME);
        fs::write(&src, b"#!/bin/sh\n").unwrap();
        fs::write(&old, b"#!/bin/sh\n").unwrap();
        fs::set_permissions(&src, fs::Permissions::from_mode(0o755)).unwrap();
        fs::set_permissions(&old, fs::Permissions::from_mode(0o755)).unwrap();

        let link = bin_dir.join(CLI_BIN_NAME);
        let candidates = vec![link.clone()];

        // Not installed initially
        let s0 = inspect_cli_status_with_candidates(&src, &candidates);
        assert!(s0.supported && s0.binary_available && !s0.installed && !s0.needs_update);
        assert_eq!(s0.target_path.as_deref(), Some(link.to_string_lossy().as_ref()));

        // Stale link pointing to old binary -> needs_update = true
        symlink(&old, &link).unwrap();
        let s1 = inspect_cli_status_with_candidates(&src, &candidates);
        assert!(!s1.installed && s1.needs_update);

        // Install updates symlink to point to current src
        install_symlink_direct(&src, &link).unwrap();
        let s2 = inspect_cli_status_with_candidates(&src, &candidates);
        assert!(s2.installed && !s2.needs_update);

        // Remove cleans up
        fs::remove_file(&link).unwrap();
        let s3 = inspect_cli_status_with_candidates(&src, &candidates);
        assert!(!s3.installed && !s3.needs_update);

        let _ = fs::remove_dir_all(&root);
    }
}
