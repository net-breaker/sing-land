use crate::config::AppConfig;
use crate::privileged_service::{read_next_daemon_event, PrivilegedServiceClient};
use crate::settings::SettingsManager;
use serde::Serialize;
use serde_json::{Map, Value};
use singland_service_protocol::protocol::{
    parse_singbox_log_line as proto_parse_singbox_log_line, ClashApiInfo, DaemonEvent,
    SingboxLogEntry,
};
use singland_service_protocol::security::{
    generate_secure_secret, inspect_config_privileges,
    parse_external_controller as proto_parse_external_controller,
};
use std::fs;
use std::future::Future;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::process::Stdio;
use std::sync::Arc;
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

impl From<SingboxLogEntry> for SingboxLog {
    fn from(entry: SingboxLogEntry) -> Self {
        Self {
            level: entry.level,
            time: entry.time,
            message: entry.message,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ClashApiEndpoint {
    pub base_url: String,
    pub secret: Option<String>,
    pub cache_file_enabled: bool,
}

impl From<ClashApiInfo> for ClashApiEndpoint {
    fn from(info: ClashApiInfo) -> Self {
        Self {
            base_url: info.base_url,
            secret: info.secret,
            cache_file_enabled: info.cache_file_enabled,
        }
    }
}

struct SingboxRuntime {
    status: String,
    /// Active execution backend: "none", "service" (privileged daemon), or "direct" (user child process).
    active_backend: String,
    current_profile_path: Option<String>,
    clash_api: Option<ClashApiEndpoint>,
    stop_tx: Option<oneshot::Sender<()>>,
    service_sub_cancel: Option<oneshot::Sender<()>>,
    shutting_down: bool,
    stopped_notify: Arc<Notify>,
}

pub struct SingboxManager {
    inner: Arc<SingboxInner>,
}

struct SingboxInner {
    config: AppConfig,
    service_client: PrivilegedServiceClient,
    runtime: Mutex<SingboxRuntime>,
}

impl SingboxManager {
    pub fn new(config: AppConfig, service_client: PrivilegedServiceClient) -> Self {
        Self {
            inner: Arc::new(SingboxInner {
                config,
                service_client,
                runtime: Mutex::new(SingboxRuntime {
                    status: "stopped".to_string(),
                    active_backend: "none".to_string(),
                    current_profile_path: None,
                    clash_api: None,
                    stop_tx: None,
                    service_sub_cancel: None,
                    shutting_down: false,
                    stopped_notify: Arc::new(Notify::new()),
                }),
            }),
        }
    }

    pub async fn status(&self) -> String {
        self.inner.runtime.lock().await.status.clone()
    }

    pub async fn clash_api_endpoint(&self) -> Option<ClashApiEndpoint> {
        let rt = self.inner.runtime.lock().await;
        if rt.status == "running" {
            rt.clash_api.clone()
        } else {
            None
        }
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

    /// Always stops the proxy core when the application exits (both service and direct modes).
    pub async fn shutdown(&self) {
        let (backend, stop_tx, notify, sub_cancel) = {
            let mut rt = self.inner.runtime.lock().await;
            rt.shutting_down = true;
            rt.status = "stopping".to_string();
            (
                rt.active_backend.clone(),
                rt.stop_tx.take(),
                rt.stopped_notify.clone(),
                rt.service_sub_cancel.take(),
            )
        };

        if let Some(cancel) = sub_cancel {
            let _ = cancel.send(());
        }

        if backend == "service" {
            let _ = tokio::time::timeout(
                Duration::from_secs(5),
                self.inner.service_client.stop_core(),
            )
            .await;
            return;
        }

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
    tracing::info!(
        category = "SingboxInfrastructure",
        "singbox status has been changed: {}",
        status
    );
    let _ = app.emit("singbox://status", status);
}

fn emit_backend(app: &AppHandle, backend: &str) {
    let _ = app.emit("singbox://backend", backend);
}

fn ensure_singbox_installed(app: &AppHandle, config: &AppConfig) -> Result<PathBuf, String> {
    let runtime_path = singbox_runtime_path(config);
    let settings = app.state::<SettingsManager>();
    let installed_version = settings.get_string("singbox-version");
    let version_matched =
        installed_version.as_deref() == Some(config.singbox_version_in_package.as_str());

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

async fn spawn_service_event_listener(
    inner: Arc<SingboxInner>,
    app: AppHandle,
    include_recent_logs: bool,
) {
    let (cancel_tx, mut cancel_rx) = oneshot::channel::<()>();
    {
        let mut rt = inner.runtime.lock().await;
        if let Some(prev) = rt.service_sub_cancel.replace(cancel_tx) {
            let _ = prev.send(());
        }
    }

    let client = inner.service_client.clone();
    tauri::async_runtime::spawn(async move {
        let Ok((initial_status, recent_logs, mut reader)) =
            client.subscribe(include_recent_logs).await
        else {
            tracing::warn!(
                category = "SingboxInfrastructure",
                "Failed to open event subscription to privileged service"
            );
            return;
        };

        for entry in recent_logs {
            let _ = app.emit("singbox://log", SingboxLog::from(entry));
        }

        apply_service_status_update(&inner, &app, &initial_status.state, initial_status.clash_api)
            .await;

        loop {
            tokio::select! {
                _ = &mut cancel_rx => break,
                res = read_next_daemon_event(&mut reader) => {
                    match res {
                        Ok(Some(DaemonEvent::Log(entry))) => {
                            let log = SingboxLog::from(entry);
                            let _ = app.emit("singbox://log", &log);
                            record_singbox_log(&log);
                        }
                        Ok(Some(DaemonEvent::StatusChanged(payload))) => {
                            apply_service_status_update(
                                &inner,
                                &app,
                                &payload.state,
                                payload.clash_api,
                            )
                            .await;
                            if payload.state == "stopped" {
                                break;
                            }
                        }
                        Ok(None) | Err(_) => {
                            // Daemon disconnected or restarted.
                            let was_service = {
                                let mut rt = inner.runtime.lock().await;
                                if rt.active_backend == "service" && !rt.shutting_down {
                                    rt.status = "stopped".to_string();
                                    rt.active_backend = "none".to_string();
                                    rt.clash_api = None;
                                    true
                                } else {
                                    false
                                }
                            };
                            if was_service {
                                emit_status(&app, "stopped");
                                emit_backend(&app, "none");
                            }
                            break;
                        }
                    }
                }
            }
        }
    });
}

async fn apply_service_status_update(
    inner: &Arc<SingboxInner>,
    app: &AppHandle,
    new_state: &str,
    clash_api: Option<ClashApiInfo>,
) {
    let changed = {
        let mut rt = inner.runtime.lock().await;
        if rt.active_backend != "service" {
            return;
        }
        let status_changed = rt.status != new_state;
        rt.status = new_state.to_string();
        if new_state == "running" {
            if let Some(ep) = clash_api {
                rt.clash_api = Some(ClashApiEndpoint::from(ep));
            }
        } else if new_state == "stopped" {
            rt.clash_api = None;
            rt.active_backend = "none".to_string();
        }
        status_changed
    };

    if changed {
        emit_status(app, new_state);
        if new_state == "stopped" {
            emit_backend(app, "none");
        }
    }
}

async fn stop_singbox_internal(inner: &Arc<SingboxInner>, app: &AppHandle) -> Result<(), String> {
    let (backend, stop_tx, notify, sub_cancel) = {
        let mut rt = inner.runtime.lock().await;
        if rt.status != "running" && rt.status != "starting" {
            return Ok(());
        }
        rt.status = "stopping".to_string();
        emit_status(app, "stopping");
        (
            rt.active_backend.clone(),
            rt.stop_tx.take(),
            rt.stopped_notify.clone(),
            rt.service_sub_cancel.take(),
        )
    };

    if let Some(cancel) = sub_cancel {
        let _ = cancel.send(());
    }

    if backend == "service" {
        let stop_res = inner.service_client.stop_core().await;
        {
            let mut rt = inner.runtime.lock().await;
            rt.status = "stopped".to_string();
            rt.active_backend = "none".to_string();
            rt.clash_api = None;
        }
        emit_status(app, "stopped");
        emit_backend(app, "none");
        return stop_res;
    }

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
                tracing::error!(
                    category = "SingboxInfrastructure",
                    "Singbox is already running"
                );
                return Err("Singbox is already running".to_string());
            }
        }

        let config_content = fs::read_to_string(&profile_path)
            .map_err(|e| format!("Failed to read profile {profile_path}: {e}"))?;
        let priv_req = inspect_config_privileges(&config_content);

        // Transparently ensure the privileged daemon and its sing-box binary are installed and
        // up to date. When installed via the OS package installer this is a silent IPC check.
        let service_ready = match inner
            .service_client
            .ensure_service_ready(&inner.config, priv_req.required)
            .await
        {
            Ok(ready) => ready,
            Err(_) => inner.service_client.ping().await.is_ok(),
        };

        if service_ready {
            return start_via_privileged_service(inner, app, profile_path, config_content).await;
        }

        // If the profile requires elevated privileges (e.g. TUN/redirect/tproxy) and the
        // privileged daemon is unavailable, fail fast instead of spawning an unprivileged process.
        if priv_req.required {
            let reasons = priv_req.reasons.join(",");
            tracing::warn!(
                category = "SingboxInfrastructure",
                "Profile requires elevated privileges ({}), but privileged service is unavailable",
                reasons
            );
            let _ = app.emit("singbox://privilege-required", &priv_req);
            return Err(format!("PRIVILEGE_REQUIRED:{reasons}"));
        }

        start_via_direct_process(inner, app, profile_path).await
    })
}

async fn start_via_privileged_service(
    inner: Arc<SingboxInner>,
    app: AppHandle,
    profile_path: String,
    config_content: String,
) -> Result<(), String> {
    {
        let mut rt = inner.runtime.lock().await;
        rt.status = "starting".to_string();
        rt.active_backend = "service".to_string();
        rt.current_profile_path = Some(profile_path.clone());
        rt.clash_api = None;
    }
    emit_status(&app, "starting");
    emit_backend(&app, "service");

    // Open subscription before starting so we capture startup logs from the very first line.
    spawn_service_event_listener(inner.clone(), app.clone(), false).await;

    match inner
        .service_client
        .start_core(config_content, Some(profile_path), Some(std::process::id()))
        .await
    {
        Ok(clash_api) => {
            {
                let mut rt = inner.runtime.lock().await;
                rt.clash_api = clash_api.map(ClashApiEndpoint::from);
                rt.status = "running".to_string();
                rt.active_backend = "service".to_string();
            }
            emit_status(&app, "running");
            emit_backend(&app, "service");
            Ok(())
        }
        Err(err) => {
            let sub_cancel = {
                let mut rt = inner.runtime.lock().await;
                rt.status = "stopped".to_string();
                rt.active_backend = "none".to_string();
                rt.clash_api = None;
                rt.service_sub_cancel.take()
            };
            if let Some(cancel) = sub_cancel {
                let _ = cancel.send(());
            }
            emit_status(&app, "stopped");
            emit_backend(&app, "none");
            tracing::error!(
                category = "SingboxInfrastructure",
                "Start singbox via privileged service failed: {}",
                err
            );
            Err(err)
        }
    }
}

async fn start_via_direct_process(
    inner: Arc<SingboxInner>,
    app: AppHandle,
    profile_path: String,
) -> Result<(), String> {
    let singbox_path = ensure_singbox_installed(&app, &inner.config)?;
    let singbox_dir = inner.config.singbox_directory.clone();
    let (effective_config_path, clash_api) = prepare_runtime_config(&profile_path, &singbox_dir)?;

    {
        let mut rt = inner.runtime.lock().await;
        rt.status = "starting".to_string();
        rt.active_backend = "direct".to_string();
        rt.current_profile_path = Some(profile_path.clone());
        rt.clash_api = clash_api;
    }
    emit_status(&app, "starting");
    emit_backend(&app, "direct");

    let args = vec![
        "run".to_string(),
        "--directory".to_string(),
        singbox_dir.to_string_lossy().to_string(),
        "--config".to_string(),
        effective_config_path,
        "--disable-color".to_string(),
    ];

    tracing::info!(
        category = "SingboxInfrastructure",
        "The sing-box configuration directory is: {}",
        singbox_dir.display()
    );
    tracing::info!(
        category = "SingboxInfrastructure",
        "Start sing-box (direct mode) with command: {} {}",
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
                rt.active_backend = "none".to_string();
                rt.clash_api = None;
            }
            emit_status(&app, "stopped");
            emit_backend(&app, "none");
            tracing::error!(
                category = "SingboxInfrastructure",
                "Start singbox failed: {}",
                e
            );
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
        rt.active_backend = "direct".to_string();
    }
    emit_status(&app, "running");
    emit_backend(&app, "direct");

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
            rt.clash_api = None;
            rt.status = "stopped".to_string();
            rt.active_backend = "none".to_string();
            !was_stopping
        };

        emit_status(&app_supervisor, "stopped");
        emit_backend(&app_supervisor, "none");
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
}

fn record_singbox_log(log: &SingboxLog) {
    match log.level.as_str() {
        "INFO" | "PANIC" | "UNKNOWN" => tracing::info!(category = "sing-box", "{}", log.message),
        "WARN" => tracing::warn!(category = "sing-box", "{}", log.message),
        "ERROR" => tracing::error!(category = "sing-box", "{}", log.message),
        "TRACE" => tracing::trace!(category = "sing-box", "{}", log.message),
        "DEBUG" => tracing::debug!(category = "sing-box", "{}", log.message),
        "FATAL" => tracing::error!(category = "sing-box", "FATAL: {}", log.message),
        _ => tracing::warn!(category = "sing-box", "{}", log.message),
    }
}

async fn handle_singbox_log_line(app: &AppHandle, inner: &Arc<SingboxInner>, line: &str) {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return;
    }

    let log = parse_singbox_log_line(trimmed);
    let _ = app.emit("singbox://log", &log);
    record_singbox_log(&log);

    if log.level == "FATAL" {
        {
            let mut rt = inner.runtime.lock().await;
            rt.status = "stopping".to_string();
        }
        emit_status(app, "stopping");
    }
}

pub fn parse_singbox_log_line(line: &str) -> SingboxLog {
    SingboxLog::from(proto_parse_singbox_log_line(line))
}

fn pick_free_local_port() -> Result<u16, String> {
    let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    listener
        .local_addr()
        .map(|addr| addr.port())
        .map_err(|e| e.to_string())
}

pub fn parse_external_controller(raw: &str) -> Result<String, String> {
    proto_parse_external_controller(raw)
}

pub fn prepare_runtime_config(
    profile_path: &str,
    singbox_dir: &Path,
) -> Result<(String, Option<ClashApiEndpoint>), String> {
    let content = fs::read_to_string(profile_path).map_err(|e| e.to_string())?;
    let mut root: Value = match serde_json::from_str(&content) {
        Ok(v) => v,
        Err(_) => return Ok((profile_path.to_string(), None)),
    };

    let cache_file_enabled = root
        .get("experimental")
        .and_then(|e| e.get("cache_file"))
        .and_then(|c| c.get("enabled"))
        .and_then(|v| v.as_bool())
        .unwrap_or(false);

    let existing_controller = root
        .get("experimental")
        .and_then(|e| e.get("clash_api"))
        .and_then(|c| c.get("external_controller"))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    if let Some(controller) = existing_controller {
        let base_url = parse_external_controller(&controller)?;
        let secret = root
            .get("experimental")
            .and_then(|e| e.get("clash_api"))
            .and_then(|c| c.get("secret"))
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .map(str::to_string);

        return Ok((
            profile_path.to_string(),
            Some(ClashApiEndpoint {
                base_url,
                secret,
                cache_file_enabled,
            }),
        ));
    }

    let Some(root_obj) = root.as_object_mut() else {
        return Ok((profile_path.to_string(), None));
    };

    let port = pick_free_local_port()?;
    let secret = generate_secure_secret()?;
    let controller_addr = format!("127.0.0.1:{port}");

    let experimental = root_obj
        .entry("experimental".to_string())
        .or_insert_with(|| Value::Object(Map::new()));
    if !experimental.is_object() {
        *experimental = Value::Object(Map::new());
    }
    let exp_obj = experimental.as_object_mut().expect("experimental is object");

    let clash_api = exp_obj
        .entry("clash_api".to_string())
        .or_insert_with(|| Value::Object(Map::new()));
    if !clash_api.is_object() {
        *clash_api = Value::Object(Map::new());
    }
    let clash_obj = clash_api.as_object_mut().expect("clash_api is object");
    clash_obj.insert(
        "external_controller".to_string(),
        Value::String(controller_addr.clone()),
    );
    clash_obj.insert("secret".to_string(), Value::String(secret.clone()));

    let runtime_config_path = singbox_dir.join("runtime-config.json");
    let tmp_path = singbox_dir.join("runtime-config.json.tmp");
    let serialized = serde_json::to_string_pretty(&root).map_err(|e| e.to_string())?;
    fs::write(&tmp_path, serialized).map_err(|e| e.to_string())?;
    fs::rename(&tmp_path, &runtime_config_path).map_err(|e| e.to_string())?;

    tracing::info!(
        category = "SingboxInfrastructure",
        "Injected local Clash API controller at {}",
        controller_addr
    );

    Ok((
        runtime_config_path.to_string_lossy().to_string(),
        Some(ClashApiEndpoint {
            base_url: format!("http://{controller_addr}"),
            secret: Some(secret),
            cache_file_enabled,
        }),
    ))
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
    use std::time::{SystemTime, UNIX_EPOCH};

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
    }

    #[test]
    fn parses_external_controller_addresses() {
        assert_eq!(
            parse_external_controller("127.0.0.1:9090").unwrap(),
            "http://127.0.0.1:9090"
        );
        assert_eq!(
            parse_external_controller(":9090").unwrap(),
            "http://127.0.0.1:9090"
        );
        assert_eq!(
            parse_external_controller("0.0.0.0:9090").unwrap(),
            "http://127.0.0.1:9090"
        );
        assert_eq!(
            parse_external_controller("[::]:9090").unwrap(),
            "http://127.0.0.1:9090"
        );
        assert_eq!(
            parse_external_controller("[::1]:9090").unwrap(),
            "http://[::1]:9090"
        );
        assert_eq!(
            parse_external_controller("localhost:9090").unwrap(),
            "http://localhost:9090"
        );
        assert_eq!(
            parse_external_controller("https://127.0.0.1:9443/").unwrap(),
            "https://127.0.0.1:9443"
        );
    }

    #[test]
    fn prepares_runtime_config_with_and_without_clash_api() {
        let tmp_dir = std::env::temp_dir().join(format!(
            "singland-test-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&tmp_dir).unwrap();

        let with_api_path = tmp_dir.join("with-api.json");
        fs::write(
            &with_api_path,
            r#"{
                "experimental": {
                    "clash_api": { "external_controller": "0.0.0.0:9099", "secret": "s3cr3t" },
                    "cache_file": { "enabled": true }
                },
                "outbounds": []
            }"#,
        )
        .unwrap();

        let (cfg_path, ep) =
            prepare_runtime_config(with_api_path.to_str().unwrap(), &tmp_dir).unwrap();
        assert_eq!(cfg_path, with_api_path.to_str().unwrap());
        let ep = ep.expect("endpoint present");
        assert_eq!(ep.base_url, "http://127.0.0.1:9099");
        assert_eq!(ep.secret.as_deref(), Some("s3cr3t"));
        assert!(ep.cache_file_enabled);

        let without_api_path = tmp_dir.join("without-api.json");
        fs::write(&without_api_path, r#"{"outbounds": []}"#).unwrap();

        let (runtime_path, ep2) =
            prepare_runtime_config(without_api_path.to_str().unwrap(), &tmp_dir).unwrap();
        assert_ne!(runtime_path, without_api_path.to_str().unwrap());
        let ep2 = ep2.expect("injected endpoint present");
        assert!(ep2.base_url.starts_with("http://127.0.0.1:"));
        assert!(ep2.secret.as_deref().is_some_and(|s| s.len() == 64));
        assert!(!ep2.cache_file_enabled);

        let injected: Value =
            serde_json::from_str(&fs::read_to_string(&runtime_path).unwrap()).unwrap();
        assert!(injected["experimental"]["clash_api"]["external_controller"]
            .as_str()
            .unwrap()
            .starts_with("127.0.0.1:"));

        let _ = fs::remove_dir_all(&tmp_dir);
    }
}
