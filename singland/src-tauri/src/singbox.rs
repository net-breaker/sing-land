use crate::config::AppConfig;
use crate::settings::SettingsManager;
use chrono::Local;
use regex::Regex;
use serde::Serialize;
use serde_json::Value;
use std::fs;
use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::process::Stdio;
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio::sync::{oneshot, Mutex, Notify};

#[derive(Debug, Clone, Serialize)]
pub struct SingboxLog {
    pub level: String,
    pub time: String,
    pub message: String,
}

struct SingboxRuntime {
    status: String,
    current_profile_path: Option<String>,
    stop_tx: Option<oneshot::Sender<()>>,
    shutting_down: bool,
    stopped_notify: Arc<Notify>,
}

pub struct SingboxManager {
    inner: Arc<SingboxInner>,
}

struct SingboxInner {
    config: AppConfig,
    runtime: Mutex<SingboxRuntime>,
}

impl SingboxManager {
    pub fn new(config: AppConfig) -> Self {
        Self {
            inner: Arc::new(SingboxInner {
                config,
                runtime: Mutex::new(SingboxRuntime {
                    status: "stopped".to_string(),
                    current_profile_path: None,
                    stop_tx: None,
                    shutting_down: false,
                    stopped_notify: Arc::new(Notify::new()),
                }),
            }),
        }
    }

    pub async fn status(&self) -> String {
        self.inner.runtime.lock().await.status.clone()
    }

    pub async fn start(&self, app: AppHandle, profile_path: String) -> Result<(), String> {
        start_singbox_internal(self.inner.clone(), app, profile_path).await
    }

    pub async fn stop(&self, app: &AppHandle) -> Result<(), String> {
        stop_singbox_internal(&self.inner, app).await
    }

    pub async fn restart(&self, app: AppHandle, profile_path: String) -> Result<(), String> {
        self.stop(&app).await?;
        self.start(app, profile_path).await
    }

    pub async fn shutdown(&self) {
        let (stop_tx, notify) = {
            let mut rt = self.inner.runtime.lock().await;
            rt.shutting_down = true;
            rt.status = "stopping".to_string();
            (rt.stop_tx.take(), rt.stopped_notify.clone())
        };
        if let Some(tx) = stop_tx {
            let _ = tx.send(());
            let _ = tokio::time::timeout(Duration::from_secs(5), notify.notified()).await;
        }
    }
}

fn singbox_binary_name() -> &'static str {
    if cfg!(target_os = "windows") {
        "sing-box.exe"
    } else {
        "sing-box"
    }
}

fn singbox_runtime_path(config: &AppConfig) -> PathBuf {
    config.singbox_directory.join(singbox_binary_name())
}

fn emit_status(app: &AppHandle, status: &str) {
    tracing::info!(category = "SingboxInfrastructure", "singbox status has been changed: {}", status);
    let _ = app.emit("singbox://status", status);
}

fn ensure_singbox_installed(app: &AppHandle, config: &AppConfig) -> Result<PathBuf, String> {
    let runtime_path = singbox_runtime_path(config);
    let settings = app.state::<SettingsManager>();
    let installed_version = settings.get_string("singbox-version");
    let version_matched = installed_version.as_deref() == Some(config.singbox_version_in_package.as_str());

    if !runtime_path.exists() || !version_matched {
        if !config.resource_singbox_path.exists() {
            return Err(format!(
                "Bundled sing-box binary not found at: {}",
                config.resource_singbox_path.display()
            ));
        }
        emit_status(app, "installing");
        if let Ok(entries) = fs::read_dir(&config.singbox_directory) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_file() {
                    let _ = fs::remove_file(path);
                }
            }
        }
        fs::copy(&config.resource_singbox_path, &runtime_path).map_err(|e| e.to_string())?;

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = fs::metadata(&runtime_path)
                .map_err(|e| e.to_string())?
                .permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&runtime_path, perms).map_err(|e| e.to_string())?;
        }

        settings.set(
            "singbox-version",
            Value::String(config.singbox_version_in_package.clone()),
        )?;
    }

    Ok(runtime_path)
}

async fn stop_singbox_internal(inner: &Arc<SingboxInner>, app: &AppHandle) -> Result<(), String> {
    let (stop_tx, notify) = {
        let mut rt = inner.runtime.lock().await;
        if rt.status != "running" && rt.status != "starting" {
            return Ok(());
        }
        rt.status = "stopping".to_string();
        emit_status(app, "stopping");
        (rt.stop_tx.take(), rt.stopped_notify.clone())
    };

    if let Some(tx) = stop_tx {
        let _ = tx.send(());
        let _ = tokio::time::timeout(Duration::from_secs(10), notify.notified()).await;
    }

    Ok(())
}

fn start_singbox_internal(
    inner: Arc<SingboxInner>,
    app: AppHandle,
    profile_path: String,
) -> Pin<Box<dyn Future<Output = Result<(), String>> + Send>> {
    Box::pin(async move {
        {
            let rt = inner.runtime.lock().await;
            if rt.status == "running" {
                tracing::error!(category = "SingboxInfrastructure", "Singbox is already running");
                return Err("Singbox is already running".to_string());
            }
        }

    let singbox_path = ensure_singbox_installed(&app, &inner.config)?;
    {
        let mut rt = inner.runtime.lock().await;
        rt.status = "starting".to_string();
        rt.current_profile_path = Some(profile_path.clone());
    }
    emit_status(&app, "starting");

    let singbox_dir = inner.config.singbox_directory.clone();
    let args = vec![
        "run".to_string(),
        "--directory".to_string(),
        singbox_dir.to_string_lossy().to_string(),
        "--config".to_string(),
        profile_path.clone(),
        "--disable-color".to_string(),
    ];

    tracing::info!(
        category = "SingboxInfrastructure",
        "The sing-box configuration directory is: {}",
        singbox_dir.display()
    );
    tracing::info!(
        category = "SingboxInfrastructure",
        "Start sing-box with command: {} {}",
        singbox_path.display(),
        args.join(" ")
    );

    let mut cmd = Command::new(&singbox_path);
    cmd.args(&args)
        .current_dir(&singbox_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    #[cfg(target_os = "windows")]
    {
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            {
                let mut rt = inner.runtime.lock().await;
                rt.status = "stopped".to_string();
            }
            emit_status(&app, "stopped");
            tracing::error!(category = "SingboxInfrastructure", "Start singbox failed: {}", e);
            return Err(e.to_string());
        }
    };

    if let Some(stdout) = child.stdout.take() {
        let app_clone = app.clone();
        let inner_clone = inner.clone();
        tauri::async_runtime::spawn(async move {
            let mut lines = BufReader::new(stdout).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                handle_singbox_log_line(&app_clone, &inner_clone, &line).await;
            }
        });
    }

    if let Some(stderr) = child.stderr.take() {
        let app_clone = app.clone();
        let inner_clone = inner.clone();
        tauri::async_runtime::spawn(async move {
            let mut lines = BufReader::new(stderr).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                handle_singbox_log_line(&app_clone, &inner_clone, &line).await;
            }
        });
    }

    let (stop_tx, stop_rx) = oneshot::channel::<()>();
    let stopped_notify = Arc::new(Notify::new());
    {
        let mut rt = inner.runtime.lock().await;
        rt.stop_tx = Some(stop_tx);
        rt.stopped_notify = stopped_notify.clone();
        rt.status = "running".to_string();
    }
    emit_status(&app, "running");

    let inner_supervisor = inner.clone();
    let app_supervisor = app.clone();
    tauri::async_runtime::spawn(async move {
        let manual_stop = tokio::select! {
            wait_res = child.wait() => {
                if let Ok(exit_status) = wait_res {
                    if !exit_status.success() {
                        tracing::error!(
                            category = "SingboxInfrastructure",
                            "Singbox exited with status: {:?}",
                            exit_status.code()
                        );
                    }
                }
                false
            }
            _ = stop_rx => {
                let _ = child.kill().await;
                let _ = child.wait().await;
                true
            }
        };

        let should_auto_restart = {
            let mut rt = inner_supervisor.runtime.lock().await;
            let was_stopping = manual_stop || rt.status == "stopping" || rt.shutting_down;
            rt.stop_tx = None;
            rt.status = "stopped".to_string();
            !was_stopping
        };

        emit_status(&app_supervisor, "stopped");
        stopped_notify.notify_waiters();

        if should_auto_restart {
            tracing::error!(
                category = "SingboxInfrastructure",
                "singbox exited unexpectedly, will restart it after 3 seconds"
            );
            tokio::time::sleep(Duration::from_secs(3)).await;
            let restart_profile = {
                let rt = inner_supervisor.runtime.lock().await;
                if rt.status == "stopped" && !rt.shutting_down {
                    rt.current_profile_path.clone()
                } else {
                    None
                }
            };
            if let Some(path) = restart_profile {
                tauri::async_runtime::spawn(async move {
                    let _ = start_singbox_internal(inner_supervisor, app_supervisor, path).await;
                });
            }
        }
    });

        Ok(())
    })
}

async fn handle_singbox_log_line(app: &AppHandle, inner: &Arc<SingboxInner>, line: &str) {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return;
    }

    let log = parse_singbox_log_line(trimmed);
    let _ = app.emit("singbox://log", &log);

    match log.level.as_str() {
        "INFO" | "PANIC" | "UNKNOWN" => tracing::info!(category = "sing-box", "{}", log.message),
        "WARN" => tracing::warn!(category = "sing-box", "{}", log.message),
        "ERROR" => tracing::error!(category = "sing-box", "{}", log.message),
        "TRACE" => tracing::trace!(category = "sing-box", "{}", log.message),
        "DEBUG" => tracing::debug!(category = "sing-box", "{}", log.message),
        "FATAL" => {
            tracing::error!(category = "sing-box", "FATAL: {}", log.message);
            {
                let mut rt = inner.runtime.lock().await;
                rt.status = "stopping".to_string();
            }
            emit_status(app, "stopping");
        }
        _ => tracing::warn!(category = "sing-box", "{}", log.message),
    }
}

pub fn parse_singbox_log_line(line: &str) -> SingboxLog {
    static LOG_REGEX: OnceLock<Regex> = OnceLock::new();
    let re = LOG_REGEX.get_or_init(|| {
        Regex::new(r"^([+-]\d{4})?\s?(\d{4}-\d{2}-\d{2}\s\d{2}:\d{2}:\d{2})?\s?([A-Z]+)(\s?\[\d*\]\s?)?\s(.*)$")
            .expect("valid sing-box log regex")
    });

    let now_str = || Local::now().format("%Y-%m-%d %H:%M:%S").to_string();

    if let Some(caps) = re.captures(line) {
        let time = caps
            .get(2)
            .map(|m| m.as_str().to_string())
            .unwrap_or_else(now_str);
        let level = caps
            .get(3)
            .map(|m| m.as_str().to_string())
            .unwrap_or_else(|| "UNKNOWN".to_string());
        let message = caps
            .get(5)
            .map(|m| m.as_str().to_string())
            .unwrap_or_default();
        SingboxLog {
            level,
            time,
            message,
        }
    } else {
        SingboxLog {
            level: "UNKNOWN".to_string(),
            time: now_str(),
            message: line.to_string(),
        }
    }
}

#[tauri::command]
pub async fn start_singbox(
    profile_path: String,
    app: AppHandle,
    manager: State<'_, SingboxManager>,
) -> Result<(), String> {
    manager.start(app, profile_path).await
}

#[tauri::command]
pub async fn stop_singbox(
    app: AppHandle,
    manager: State<'_, SingboxManager>,
) -> Result<(), String> {
    manager.stop(&app).await
}

#[tauri::command]
pub async fn restart_singbox(
    profile_path: String,
    app: AppHandle,
    manager: State<'_, SingboxManager>,
) -> Result<(), String> {
    manager.restart(app, profile_path).await
}

#[tauri::command]
pub async fn get_singbox_status(manager: State<'_, SingboxManager>) -> Result<String, String> {
    Ok(manager.status().await)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_standard_singbox_logs() {
        let line1 = "+0800 2023-03-11 23:08:57 INFO sing-box started (0.99s)";
        let parsed1 = parse_singbox_log_line(line1);
        assert_eq!(parsed1.level, "INFO");
        assert_eq!(parsed1.time, "2023-03-11 23:08:57");
        assert_eq!(parsed1.message, "sing-box started (0.99s)");

        let line2 = "+0800 2023-03-11 23:08:57 INFO [417259650] inbound/tun[tun-sing-box]: inbound packet connection";
        let parsed2 = parse_singbox_log_line(line2);
        assert_eq!(parsed2.level, "INFO");
        assert_eq!(parsed2.time, "2023-03-11 23:08:57");
        assert_eq!(
            parsed2.message,
            "inbound/tun[tun-sing-box]: inbound packet connection"
        );

        let line3 = "FATAL[0000] decode config: json: unknown field \"encrypted\"";
        let parsed3 = parse_singbox_log_line(line3);
        assert_eq!(parsed3.level, "FATAL");
        assert_eq!(
            parsed3.message,
            "decode config: json: unknown field \"encrypted\""
        );

        let line4 = "WARN[0000] independent_cache DNS option is deprecated in sing-box 1.14.0";
        let parsed4 = parse_singbox_log_line(line4);
        assert_eq!(parsed4.level, "WARN");
        assert_eq!(
            parsed4.message,
            "independent_cache DNS option is deprecated in sing-box 1.14.0"
        );

        let line5 = "INFO[0172] [1457806280 0ms] inbound/tun[tun-in]: inbound connection to 34.160.111.145:443";
        let parsed5 = parse_singbox_log_line(line5);
        assert_eq!(parsed5.level, "INFO");
        assert_eq!(
            parsed5.message,
            "[1457806280 0ms] inbound/tun[tun-in]: inbound connection to 34.160.111.145:443"
        );
    }
}
