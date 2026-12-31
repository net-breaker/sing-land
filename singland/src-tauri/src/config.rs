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

        Ok(Self {
            raw,
            version,
            singbox_version_in_package,
            log_level,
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

fn resolve_resource_singbox_path(app: &AppHandle, bin_name: &str) -> PathBuf {
    if let Ok(path) = app
        .path()
        .resolve(format!("sing-box/{bin_name}"), BaseDirectory::Resource)
    {
        if path.exists() {
            return to_absolute_path(path);
        }
    }

    let dev_candidates = [
        PathBuf::from(format!("../resources/sing-box/{bin_name}")),
        PathBuf::from(format!("resources/sing-box/{bin_name}")),
    ];
    for candidate in dev_candidates {
        if candidate.exists() {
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

#[tauri::command]
pub fn get_app_config(config: State<'_, AppConfig>) -> AppConfigDto {
    config.to_dto()
}
