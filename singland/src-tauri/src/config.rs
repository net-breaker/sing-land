use serde::Serialize;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use tauri::path::BaseDirectory;
use tauri::{AppHandle, Manager, State};

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub raw: Value,
    pub version: String,
    pub singbox_version_in_package: String,
    pub log_level: String,
    #[cfg_attr(not(unix), allow(dead_code))]
    pub app_home: PathBuf,
    pub logger_directory: PathBuf,
    pub singbox_directory: PathBuf,
    pub geoip_directory: PathBuf,
    pub geosite_directory: PathBuf,
    pub profiles_directory: PathBuf,
    pub setting_directory: PathBuf,
    pub service_directory: PathBuf,
    pub resource_singbox_path: PathBuf,
    pub resource_geoip_dir: PathBuf,
    pub resource_geosite_dir: PathBuf,
    pub resource_service_path: PathBuf,
    #[cfg_attr(not(unix), allow(dead_code))]
    pub resource_ctl_path: PathBuf,
    pub platform: String,
    pub arch: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppConfigDto {
    pub raw: Value,
    pub version: String,
    pub singbox_version_in_package: String,
    pub log_level: String,
    pub logger_directory: String,
    pub singbox_directory: String,
    pub geoip_directory: String,
    pub geosite_directory: String,
    pub profiles_directory: String,
    pub setting_directory: String,
    pub platform: String,
    pub arch: String,
}

impl AppConfig {
    pub fn load(app: &AppHandle) -> Result<Self, Box<dyn std::error::Error>> {
        let config_path = resolve_default_config_path(app)?;
        let content = fs::read_to_string(&config_path)?;
        let raw: Value = serde_json::from_str(&content)?;

        let home_base = dirs::home_dir().ok_or("Unable to determine user home directory")?;
        let app_home_name = get_dot_str(&raw, "home.directory").unwrap_or(".singland");
        let app_home = home_base.join(app_home_name);

        let logger_directory = ensure_dir(
            &app_home.join(get_dot_str(&raw, "logger.directory").unwrap_or("log")),
        )?;
        let singbox_directory = ensure_dir(
            &app_home.join(get_dot_str(&raw, "home.singbox.directory").unwrap_or("sing-box")),
        )?;
        let geoip_directory = ensure_dir(
            &singbox_directory.join(singland_service_protocol::paths::GEOIP_DIR_NAME),
        )?;
        let geosite_directory = ensure_dir(
            &singbox_directory.join(singland_service_protocol::paths::GEOSITE_DIR_NAME),
        )?;
        let profiles_directory = ensure_dir(
            &app_home.join(
                get_dot_str(&raw, "home.data.profiles.directory").unwrap_or("data/profiles"),
            ),
        )?;
        let setting_directory = ensure_dir(
            &app_home.join(get_dot_str(&raw, "home.setting.directory").unwrap_or("setting")),
        )?;
        let service_directory = ensure_dir(&app_home.join("service"))?;

        let version = app.package_info().version.to_string();
        let singbox_version_in_package = get_dot_str(&raw, "singbox-version")
            .unwrap_or("unknown")
            .to_string();
        let log_level = get_dot_str(&raw, "logger.level")
            .unwrap_or("info")
            .to_string();

        let singbox_bin = if cfg!(target_os = "windows") {
            "sing-box.exe"
        } else {
            "sing-box"
        };
        let resource_singbox_path = resolve_resource_singbox_path(app, singbox_bin);
        let resource_geoip_dir = resolve_resource_geoip_dir(app);
        let resource_geosite_dir = resolve_resource_geosite_dir(app);
        let service_bin = singland_service_protocol::paths::service_binary_name();
        let resource_service_path = resolve_resource_service_path(app, service_bin);
        let resource_ctl_path = resolve_resource_ctl_path(app);

        Ok(Self {
            raw,
            version,
            singbox_version_in_package,
            log_level,
            app_home,
            logger_directory,
            singbox_directory,
            geoip_directory,
            geosite_directory,
            profiles_directory,
            setting_directory,
            service_directory,
            resource_singbox_path,
            resource_geoip_dir,
            resource_geosite_dir,
            resource_service_path,
            resource_ctl_path,
            platform: node_compat_platform().to_string(),
            arch: std::env::consts::ARCH.to_string(),
        })
    }

    pub fn to_dto(&self) -> AppConfigDto {
        AppConfigDto {
            raw: self.raw.clone(),
            version: self.version.clone(),
            singbox_version_in_package: self.singbox_version_in_package.clone(),
            log_level: self.log_level.clone(),
            logger_directory: self.logger_directory.to_string_lossy().to_string(),
            singbox_directory: self.singbox_directory.to_string_lossy().to_string(),
            geoip_directory: self.geoip_directory.to_string_lossy().to_string(),
            geosite_directory: self.geosite_directory.to_string_lossy().to_string(),
            profiles_directory: self.profiles_directory.to_string_lossy().to_string(),
            setting_directory: self.setting_directory.to_string_lossy().to_string(),
            platform: self.platform.clone(),
            arch: self.arch.clone(),
        }
    }

    /// Resolves a usable `sing-box` binary across all known locations:
    /// 1. Bundled resource binary (`resource_singbox_path`)
    /// 2. Privileged service installed binary (`installed_singbox_binary_path`)
    /// 3. User direct-mode runtime binary (`singbox_directory/sing-box(.exe)`)
    /// 4. System `PATH` fallback
    pub fn resolve_singbox_binary(&self) -> Result<PathBuf, String> {
        let bin_name = singland_service_protocol::paths::singbox_binary_name();
        let installed_path = singland_service_protocol::paths::installed_singbox_binary_path();
        let runtime_path = self.singbox_directory.join(bin_name);
        let candidates = [
            self.resource_singbox_path.clone(),
            installed_path,
            runtime_path,
        ];
        let path_env = std::env::var_os("PATH");
        resolve_singbox_binary_from_candidates(&candidates, bin_name, path_env.as_deref())
            .ok_or_else(|| "sing-box binary not found".to_string())
    }
}

/// Maps Rust OS identifier to Node.js `os.platform()` names so existing CSS classes
/// (`.platform-darwin`, `.platform-win32`, `.platform-linux`) remain 100% compatible.
fn node_compat_platform() -> &'static str {
    match std::env::consts::OS {
        "macos" => "darwin",
        "windows" => "win32",
        other => other,
    }
}

fn ensure_dir(path: &Path) -> Result<PathBuf, std::io::Error> {
    if !path.exists() {
        fs::create_dir_all(path)?;
    }
    Ok(path.to_path_buf())
}

fn get_dot_str<'a>(value: &'a Value, path: &str) -> Option<&'a str> {
    let mut cur = value;
    for part in path.split('.') {
        cur = cur.get(part)?;
    }
    cur.as_str()
}

fn resolve_default_config_path(app: &AppHandle) -> Result<PathBuf, Box<dyn std::error::Error>> {
    if let Ok(path) = app
        .path()
        .resolve("config/default.json", BaseDirectory::Resource)
    {
        if path.exists() {
            return Ok(path);
        }
    }

    let dev_candidates = [
        PathBuf::from("../resources/config/default.json"),
        PathBuf::from("resources/config/default.json"),
        PathBuf::from("resources/config/default.json"),
    ];
    for candidate in dev_candidates {
        if candidate.exists() {
            return Ok(candidate);
        }
    }

    Err("Could not locate default.json configuration file".into())
}

fn to_absolute_path(path: PathBuf) -> PathBuf {
    std::path::absolute(&path).unwrap_or(path)
}

fn is_usable_binary(path: &Path) -> bool {
    let Ok(meta) = fs::metadata(path) else {
        return false;
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        meta.is_file() && (meta.permissions().mode() & 0o111 != 0)
    }
    #[cfg(not(unix))]
    {
        meta.is_file()
    }
}

fn resolve_singbox_binary_from_candidates(
    candidates: &[PathBuf],
    bin_name: &str,
    path_env: Option<&std::ffi::OsStr>,
) -> Option<PathBuf> {
    for candidate in candidates {
        if is_usable_binary(candidate) {
            return Some(candidate.clone());
        }
    }

    let path_var = path_env?;
    for dir in std::env::split_paths(path_var) {
        if dir.as_os_str().is_empty() {
            continue;
        }
        let candidate = dir.join(bin_name);
        if is_usable_binary(&candidate) {
            return Some(candidate);
        }
    }

    None
}

fn resolve_resource_singbox_path(app: &AppHandle, bin_name: &str) -> PathBuf {
    if let Ok(path) = app
        .path()
        .resolve(format!("sing-box/{bin_name}"), BaseDirectory::Resource)
    {
        if path.is_file() {
            return to_absolute_path(path);
        }
    }

    let mut dev_candidates = Vec::new();
    if let Ok(current_exe) = std::env::current_exe() {
        if let Some(dir) = current_exe.parent() {
            dev_candidates.push(dir.join("sing-box").join(bin_name));
        }
    }
    dev_candidates.extend([
        PathBuf::from(format!("../resources/sing-box/{bin_name}")),
        PathBuf::from(format!("resources/sing-box/{bin_name}")),
        PathBuf::from(format!("singland/resources/sing-box/{bin_name}")),
    ]);
    for candidate in dev_candidates {
        if candidate.is_file() {
            return to_absolute_path(candidate);
        }
    }

    to_absolute_path(PathBuf::from(format!("../resources/sing-box/{bin_name}")))
}

fn resolve_resource_geoip_dir(app: &AppHandle) -> PathBuf {
    resolve_resource_ruleset_dir(app, singland_service_protocol::paths::GEOIP_DIR_NAME)
}

fn resolve_resource_geosite_dir(app: &AppHandle) -> PathBuf {
    resolve_resource_ruleset_dir(app, singland_service_protocol::paths::GEOSITE_DIR_NAME)
}

fn resolve_resource_ruleset_dir(app: &AppHandle, dir_name: &str) -> PathBuf {
    if let Ok(path) = app.path().resolve(dir_name, BaseDirectory::Resource) {
        if path.is_dir() {
            return to_absolute_path(path);
        }
    }

    let dev_candidates = [
        PathBuf::from(format!("../resources/{dir_name}")),
        PathBuf::from(format!("resources/{dir_name}")),
    ];
    for candidate in dev_candidates {
        if candidate.is_dir() {
            return to_absolute_path(candidate);
        }
    }

    to_absolute_path(PathBuf::from(format!("../resources/{dir_name}")))
}

fn resolve_resource_service_path(app: &AppHandle, bin_name: &str) -> PathBuf {
    if let Ok(path) = app
        .path()
        .resolve(format!("service/{bin_name}"), BaseDirectory::Resource)
    {
        if path.exists() {
            return to_absolute_path(path);
        }
    }

    let mut candidates = Vec::new();
    if let Ok(current_exe) = std::env::current_exe() {
        if let Some(dir) = current_exe.parent() {
            candidates.push(dir.join(bin_name));
            candidates.push(dir.join("service").join(bin_name));
        }
    }

    candidates.extend([
        PathBuf::from(format!("../resources/service/{bin_name}")),
        PathBuf::from(format!("target/debug/{bin_name}")),
        PathBuf::from(format!("target/release/{bin_name}")),
        PathBuf::from(format!("resources/service/{bin_name}")),
        PathBuf::from(format!("src-tauri/target/debug/{bin_name}")),
        PathBuf::from(format!("src-tauri/target/release/{bin_name}")),
        PathBuf::from(format!("src-tauri/resources/service/{bin_name}")),
    ]);

    for candidate in candidates {
        if candidate.is_file() {
            return to_absolute_path(candidate);
        }
    }

    to_absolute_path(PathBuf::from(format!("../resources/service/{bin_name}")))
}

fn resolve_resource_ctl_path(app: &AppHandle) -> PathBuf {
    let bin_name = "singland-ctl";
    if let Ok(path) = app
        .path()
        .resolve(format!("ctl/{bin_name}"), BaseDirectory::Resource)
    {
        if path.is_file() {
            return to_absolute_path(path);
        }
    }

    let mut candidates = Vec::new();
    if let Ok(current_exe) = std::env::current_exe() {
        if let Some(dir) = current_exe.parent() {
            candidates.push(dir.join(bin_name));
            candidates.push(dir.join("ctl").join(bin_name));
        }
    }

    candidates.extend([
        PathBuf::from(format!("../resources/ctl/{bin_name}")),
        PathBuf::from(format!("target/debug/{bin_name}")),
        PathBuf::from(format!("target/release/{bin_name}")),
        PathBuf::from(format!("resources/ctl/{bin_name}")),
        PathBuf::from(format!("src-tauri/target/debug/{bin_name}")),
        PathBuf::from(format!("src-tauri/target/release/{bin_name}")),
        PathBuf::from(format!("src-tauri/resources/ctl/{bin_name}")),
    ]);

    for candidate in candidates {
        if candidate.is_file() {
            return to_absolute_path(candidate);
        }
    }

    to_absolute_path(PathBuf::from(format!("../resources/ctl/{bin_name}")))
}

#[tauri::command]
pub fn get_app_config(config: State<'_, AppConfig>) -> AppConfigDto {
    config.to_dto()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEST_DIR_SEQ: AtomicU64 = AtomicU64::new(1);

    struct TempDirGuard(PathBuf);

    impl TempDirGuard {
        fn new(label: &str) -> Self {
            let seq = TEST_DIR_SEQ.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!(
                "singland-config-test-{label}-{}-{seq}",
                std::process::id()
            ));
            fs::create_dir_all(&dir).expect("create temp test dir");
            Self(dir)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn create_fake_binary(path: &Path) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("create parent dir");
        }
        fs::write(path, b"fake-sing-box").expect("write fake binary");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(path, fs::Permissions::from_mode(0o755))
                .expect("chmod fake binary");
        }
    }

    #[test]
    fn resolve_singbox_binary_respects_priority_and_falls_back_to_installed_and_runtime() {
        let tmp = TempDirGuard::new("priority");
        let bin_name = singland_service_protocol::paths::singbox_binary_name();
        let bundled = tmp.path().join("bundled").join(bin_name);
        let installed = tmp.path().join("service").join(bin_name);
        let runtime = tmp.path().join("runtime").join(bin_name);
        let path_dir = tmp.path().join("path-bin");
        let path_bin = path_dir.join(bin_name);
        let path_env = std::env::join_paths([&path_dir]).expect("join PATH");

        // Nothing exists yet
        let candidates = [bundled.clone(), installed.clone(), runtime.clone()];
        assert_eq!(
            resolve_singbox_binary_from_candidates(&candidates, bin_name, Some(path_env.as_os_str())),
            None
        );

        // Falls back to PATH when explicit candidates are missing
        create_fake_binary(&path_bin);
        assert_eq!(
            resolve_singbox_binary_from_candidates(&candidates, bin_name, Some(path_env.as_os_str())),
            Some(path_bin.clone())
        );

        // User runtime binary takes precedence over PATH
        create_fake_binary(&runtime);
        assert_eq!(
            resolve_singbox_binary_from_candidates(&candidates, bin_name, Some(path_env.as_os_str())),
            Some(runtime.clone())
        );

        // Privileged service installed binary takes precedence over user runtime binary
        create_fake_binary(&installed);
        assert_eq!(
            resolve_singbox_binary_from_candidates(&candidates, bin_name, Some(path_env.as_os_str())),
            Some(installed.clone())
        );

        // Bundled resource binary takes top precedence when present
        create_fake_binary(&bundled);
        assert_eq!(
            resolve_singbox_binary_from_candidates(&candidates, bin_name, Some(path_env.as_os_str())),
            Some(bundled)
        );
    }

    #[test]
    fn resolve_singbox_binary_ignores_directories_with_binary_name() {
        let tmp = TempDirGuard::new("dir-skip");
        let bin_name = singland_service_protocol::paths::singbox_binary_name();
        let fake_dir = tmp.path().join("bundled").join(bin_name);
        fs::create_dir_all(&fake_dir).expect("create dir with binary name");

        let installed = tmp.path().join("service").join(bin_name);
        create_fake_binary(&installed);

        let candidates = [fake_dir, installed.clone()];
        assert_eq!(
            resolve_singbox_binary_from_candidates(&candidates, bin_name, None),
            Some(installed)
        );
    }
}
