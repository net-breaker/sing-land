use crate::protocol::CtlConnectionInfo;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

pub const ENV_SINGLAND_HOME: &str = "SINGLAND_HOME";
pub const ENV_CTL_INFO: &str = "SINGLAND_CTL_INFO";
pub const ENV_CTL_ENDPOINT: &str = "SINGLAND_CTL_ENDPOINT";
pub const ENV_CTL_TOKEN: &str = "SINGLAND_CTL_TOKEN";

pub const CTL_INFO_FILENAME: &str = "ctl.json";
pub const CTL_SOCKET_FILENAME: &str = "ctl.sock";

static TMP_SEQ: AtomicU64 = AtomicU64::new(0);

fn non_empty_env(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// Resolves Singland's per-user home directory (`$SINGLAND_HOME` or `~/.singland`).
pub fn resolve_app_home() -> Option<PathBuf> {
    if let Some(custom) = non_empty_env(ENV_SINGLAND_HOME) {
        return Some(PathBuf::from(custom));
    }
    dirs::home_dir().map(|home| home.join(".singland"))
}

pub fn ctl_info_path_in(app_home: &Path) -> PathBuf {
    app_home.join(CTL_INFO_FILENAME)
}

pub fn ctl_socket_path_in(app_home: &Path) -> PathBuf {
    app_home.join(CTL_SOCKET_FILENAME)
}

/// Resolves the `ctl.json` discovery file path, honoring `SINGLAND_CTL_INFO` and `SINGLAND_HOME`.
pub fn resolve_ctl_info_path() -> Option<PathBuf> {
    if let Some(custom) = non_empty_env(ENV_CTL_INFO) {
        return Some(PathBuf::from(custom));
    }
    resolve_app_home().map(|home| ctl_info_path_in(&home))
}

/// Resolves the control IPC endpoint for a given `app_home`, honoring `SINGLAND_CTL_ENDPOINT`.
pub fn resolve_ctl_endpoint_in(app_home: &Path) -> String {
    if let Some(custom) = non_empty_env(ENV_CTL_ENDPOINT) {
        return custom;
    }
    ctl_socket_path_in(app_home).to_string_lossy().to_string()
}

/// Resolves an explicit `(endpoint, token)` override pair when both env vars are set.
pub fn explicit_env_endpoint_and_token() -> Option<(String, String)> {
    let endpoint = non_empty_env(ENV_CTL_ENDPOINT)?;
    let token = non_empty_env(ENV_CTL_TOKEN)?;
    Some((endpoint, token))
}

/// Atomically writes `ctl.json` with strict owner-only permissions (`0o600` on Unix) set before
/// secret token bytes are written.
pub fn write_ctl_info_atomic(path: &Path, info: &CtlConnectionInfo) -> Result<(), String> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .ok_or_else(|| format!("ctl info path has no parent directory: {}", path.display()))?;
    fs::create_dir_all(parent)
        .map_err(|e| format!("Failed to create directory {}: {e}", parent.display()))?;

    let payload = serde_json::to_string_pretty(info)
        .map_err(|e| format!("Failed to serialize ctl metadata: {e}"))?;

    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp_path = parent.join(format!(".ctl-{}-{seq}.json.tmp", std::process::id()));

    let write_res = write_owner_only_file(&tmp_path, payload.as_bytes());
    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!("Failed to write temp ctl metadata: {err}"));
    }

    if let Err(err) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!(
            "Failed to persist ctl metadata to {}: {err}",
            path.display()
        ));
    }

    Ok(())
}

fn write_owner_only_file(path: &Path, bytes: &[u8]) -> io::Result<()> {
    use std::io::Write;

    #[cfg(unix)]
    let mut file = {
        use std::os::unix::fs::OpenOptionsExt;
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(path)?
    };

    #[cfg(not(unix))]
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
    }

    file.write_all(bytes)?;
    file.sync_all()?;
    Ok(())
}

pub fn read_ctl_info(path: &Path) -> io::Result<CtlConnectionInfo> {
    let raw = fs::read_to_string(path)?;
    serde_json::from_str(&raw).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

/// Removes `ctl.json` only if it still belongs to `expected_pid`, avoiding races with a newly
/// started Singland instance.
pub fn remove_ctl_info_if_owned(path: &Path, expected_pid: u32) {
    if let Ok(info) = read_ctl_info(path) {
        if info.pid == expected_pid {
            let _ = fs::remove_file(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "singland-ctl-paths-{tag}-{}-{seq}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn writes_reads_and_removes_ctl_info_only_for_owning_pid() {
        let dir = temp_dir("atomic");
        let path = ctl_info_path_in(&dir);
        let info = CtlConnectionInfo {
            protocol_version: 1,
            pid: 4242,
            app_version: "0.3.0".to_string(),
            endpoint: "/tmp/singland-test.sock".to_string(),
            token: "a".repeat(64),
        };

        write_ctl_info_atomic(&path, &info).unwrap();
        let loaded = read_ctl_info(&path).unwrap();
        assert_eq!(loaded, info);

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }

        // Different PID must not delete the file.
        remove_ctl_info_if_owned(&path, 9999);
        assert!(path.exists());

        // Matching PID cleans up the file.
        remove_ctl_info_if_owned(&path, 4242);
        assert!(!path.exists());

        let _ = fs::remove_dir_all(&dir);
    }
}
