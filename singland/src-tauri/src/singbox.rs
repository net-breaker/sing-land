use crate::config::AppConfig;
use crate::dns_settings::{apply_dns_settings_to_config, load_dns_settings};
use crate::endpoints::{
    apply_endpoints_to_config, load_managed_endpoints, observe_singbox_log, reset_runtime_hints,
};
use crate::nodes;
use crate::privileged_service::{read_next_daemon_event, PrivilegedServiceClient};
use crate::proxy_settings::{apply_proxy_settings_to_config, load_proxy_settings, ProxySettings};
use crate::rules::{apply_custom_rules_to_config, load_custom_rules};
use crate::settings::SettingsManager;
use crate::singbox_migrator::migrate_legacy_singbox_config;
use crate::system_proxy::SystemProxyGuard;
use serde::Serialize;
use serde_json::Value;
use singland_service_protocol::protocol::{
    parse_singbox_log_line as proto_parse_singbox_log_line, ClashApiInfo, DaemonEvent,
    SingboxLogEntry,
};
#[cfg(test)]
use singland_service_protocol::security::parse_external_controller as proto_parse_external_controller;
use singland_service_protocol::security::{
    clear_cache_file, geoip_dir_fingerprint, geosite_dir_fingerprint, inspect_config_privileges,
    prepare_runtime_config_json, sync_geoip_dir, sync_geosite_dir,
};
use std::fs;
use std::future::Future;
use std::path::PathBuf;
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

#[derive(Debug, Clone, Default)]
pub struct ClearCacheResult {
    pub removed_bytes: u64,
    pub removed_files: u32,
    pub restarted: bool,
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

const MAX_AUTO_RESTART_ATTEMPTS: u32 = 3;
const AUTO_RESTART_BASE_DELAY_SECS: u64 = 3;
const AUTO_RESTART_STABLE_WINDOW_SECS: u64 = 30;

struct SingboxRuntime {
    status: String,
    /// Active execution backend: "none", "service" (privileged daemon), or "direct" (user child process).
    active_backend: String,
    current_profile_path: Option<String>,
    clash_api: Option<ClashApiEndpoint>,
    delay_probe: Option<nodes::DelayProbeConfig>,
    stop_tx: Option<oneshot::Sender<()>>,
    service_sub_cancel: Option<oneshot::Sender<()>>,
    service_start_generation: u64,
    service_early_exit_generation: Option<u64>,
    consecutive_auto_restarts: u32,
    last_direct_started_at: Option<std::time::Instant>,
    restart_depth: u32,
    shutting_down: bool,
    stopped_notify: Arc<Notify>,
}

pub struct SingboxManager {
    inner: Arc<SingboxInner>,
}

struct SingboxInner {
    config: AppConfig,
    service_client: PrivilegedServiceClient,
    system_proxy: SystemProxyGuard,
    lifecycle_lock: Mutex<()>,
    runtime: Mutex<SingboxRuntime>,
}

impl SingboxManager {
    pub fn new(config: AppConfig, service_client: PrivilegedServiceClient) -> Self {
        Self {
            inner: Arc::new(SingboxInner {
                config,
                service_client,
                system_proxy: SystemProxyGuard::default(),
                lifecycle_lock: Mutex::new(()),
                runtime: Mutex::new(SingboxRuntime {
                    status: "stopped".to_string(),
                    active_backend: "none".to_string(),
                    current_profile_path: None,
                    clash_api: None,
                    delay_probe: None,
                    stop_tx: None,
                    service_sub_cancel: None,
                    service_start_generation: 0,
                    service_early_exit_generation: None,
                    consecutive_auto_restarts: 0,
                    last_direct_started_at: None,
                    restart_depth: 0,
                    shutting_down: false,
                    stopped_notify: Arc::new(Notify::new()),
                }),
            }),
        }
    }

    pub async fn status(&self) -> String {
        let rt = self.inner.runtime.lock().await;
        if rt.restart_depth > 0 {
            "restarting".to_string()
        } else {
            rt.status.clone()
        }
    }

    pub async fn current_profile_path(&self) -> Option<String> {
        self.inner.runtime.lock().await.current_profile_path.clone()
    }

    pub async fn active_backend(&self) -> String {
        self.inner.runtime.lock().await.active_backend.clone()
    }

    pub async fn sync_system_proxy(
        &self,
        settings: &ProxySettings,
        force_disable: bool,
    ) -> Result<(), String> {
        let is_running = self.status().await == "running";
        if is_running && settings.system_proxy {
            self.inner
                .system_proxy
                .enable(settings.port, &settings.system_proxy_bypass)
        } else {
            self.inner.system_proxy.disable(force_disable)
        }
    }

    pub fn disable_system_proxy(&self, force: bool) -> Result<(), String> {
        self.inner.system_proxy.disable(force)
    }

    pub async fn clash_api_endpoint(&self) -> Option<ClashApiEndpoint> {
        let rt = self.inner.runtime.lock().await;
        if rt.status == "running" {
            rt.clash_api.clone()
        } else {
            None
        }
    }

    pub async fn delay_probe_config(&self) -> Option<nodes::DelayProbeConfig> {
        let rt = self.inner.runtime.lock().await;
        if rt.status == "running" {
            rt.delay_probe.clone()
        } else {
            None
        }
    }

    pub async fn start(&self, app: AppHandle, profile_path: String) -> Result<(), String> {
        let _lifecycle = self.inner.lifecycle_lock.lock().await;
        start_singbox_internal(self.inner.clone(), app, profile_path, false).await
    }

    pub async fn stop(&self, app: &AppHandle) -> Result<(), String> {
        let _lifecycle = self.inner.lifecycle_lock.lock().await;
        stop_singbox_internal(&self.inner, app).await
    }

    pub async fn restart(&self, app: AppHandle, profile_path: String) -> Result<(), String> {
        let entered_restarting = {
            let mut rt = self.inner.runtime.lock().await;
            let was_active =
                rt.restart_depth > 0 || matches!(rt.status.as_str(), "running" | "starting");
            if was_active {
                let first_restart = rt.restart_depth == 0;
                rt.restart_depth += 1;
                Some(first_restart)
            } else {
                None
            }
        };

        if entered_restarting == Some(true) {
            emit_status(&app, "restarting");
        }

        let result = {
            let _lifecycle = self.inner.lifecycle_lock.lock().await;
            match stop_singbox_internal(&self.inner, &app).await {
                Ok(()) => {
                    start_singbox_internal(self.inner.clone(), app.clone(), profile_path, false)
                        .await
                }
                Err(err) => Err(err),
            }
        };

        if entered_restarting.is_some() {
            let final_emit = {
                let mut rt = self.inner.runtime.lock().await;
                rt.restart_depth = rt.restart_depth.saturating_sub(1);
                if rt.restart_depth == 0 && !rt.shutting_down {
                    Some((rt.status.clone(), rt.active_backend.clone()))
                } else {
                    None
                }
            };
            if let Some((status, backend)) = final_emit {
                emit_status(&app, &status);
                if status == "stopped" {
                    emit_backend(&app, "none");
                } else if backend != "none" {
                    emit_backend(&app, &backend);
                }
            }
        }

        result
    }

    /// Safely clears sing-box `cache.db` (FakeIP mappings, selected node state, and cached rule-sets)
    /// across both the direct runtime directory and the privileged service runtime directory.
    /// If sing-box is currently running, it is stopped first to release file locks and automatically
    /// restarted afterwards without flickering intermediate stopped status in the UI.
    pub async fn clear_cache_db(
        &self,
        app: AppHandle,
        relative_path: Option<String>,
    ) -> Result<ClearCacheResult, String> {
        let (entered_restarting, profile_to_restart, previous_backend) = {
            let mut rt = self.inner.runtime.lock().await;
            let was_active =
                rt.restart_depth > 0 || matches!(rt.status.as_str(), "running" | "starting");
            let profile = rt.current_profile_path.clone();
            let backend = rt.active_backend.clone();
            if was_active {
                let first_restart = rt.restart_depth == 0;
                rt.restart_depth += 1;
                (Some(first_restart), profile, backend)
            } else {
                (None, None, backend)
            }
        };

        if entered_restarting == Some(true) {
            emit_status(&app, "restarting");
        }

        let result: Result<ClearCacheResult, String> = {
            let _lifecycle = self.inner.lifecycle_lock.lock().await;

            let stop_res = if entered_restarting.is_some() {
                stop_singbox_internal(&self.inner, &app).await
            } else {
                Ok(())
            };

            match stop_res {
                Err(err) => Err(err),
                Ok(()) => {
                    let mut removed_bytes: u64 = 0;
                    let mut removed_files: u32 = 0;
                    let mut first_error: Option<String> = None;

                    match clear_cache_file(
                        &self.inner.config.singbox_directory,
                        relative_path.as_deref(),
                    ) {
                        Ok(stats) => {
                            removed_bytes = removed_bytes.saturating_add(stats.removed_bytes);
                            removed_files = removed_files.saturating_add(stats.removed_files);
                        }
                        Err(err) => {
                            tracing::warn!(
                                category = "SingboxInfrastructure",
                                "Failed to clear direct runtime cache.db: {}",
                                err
                            );
                            if previous_backend != "service" {
                                first_error = Some(err);
                            }
                        }
                    }

                    if self.inner.service_client.ping().await.is_ok() {
                        match self
                            .inner
                            .service_client
                            .clear_cache(relative_path.clone())
                            .await
                        {
                            Ok(stats) => {
                                removed_bytes = removed_bytes.saturating_add(stats.removed_bytes);
                                removed_files = removed_files.saturating_add(stats.removed_files);
                            }
                            Err(err) => {
                                tracing::warn!(
                                    category = "SingboxInfrastructure",
                                    "Failed to clear privileged service cache.db: {}",
                                    err
                                );
                                if previous_backend == "service" && first_error.is_none() {
                                    first_error = Some(err);
                                }
                            }
                        }
                    }

                    let mut restarted = false;
                    if let Some(profile_path) = profile_to_restart {
                        match start_singbox_internal(
                            self.inner.clone(),
                            app.clone(),
                            profile_path,
                            false,
                        )
                        .await
                        {
                            Ok(()) => {
                                restarted = true;
                            }
                            Err(err) => {
                                if first_error.is_none() {
                                    first_error = Some(err);
                                }
                            }
                        }
                    }

                    if let Some(err) = first_error {
                        Err(err)
                    } else {
                        tracing::info!(
                            category = "SingboxInfrastructure",
                            "Cleared sing-box cache.db ({} files, {} bytes, restarted={})",
                            removed_files,
                            removed_bytes,
                            restarted
                        );
                        Ok(ClearCacheResult {
                            removed_bytes,
                            removed_files,
                            restarted,
                        })
                    }
                }
            }
        };

        if entered_restarting.is_some() {
            let final_emit = {
                let mut rt = self.inner.runtime.lock().await;
                rt.restart_depth = rt.restart_depth.saturating_sub(1);
                if rt.restart_depth == 0 && !rt.shutting_down {
                    Some((rt.status.clone(), rt.active_backend.clone()))
                } else {
                    None
                }
            };
            if let Some((status, backend)) = final_emit {
                emit_status(&app, &status);
                if status == "stopped" {
                    emit_backend(&app, "none");
                } else if backend != "none" {
                    emit_backend(&app, &backend);
                }
            }
        }

        result
    }

    /// Always stops the proxy core when the application exits (both service and direct modes).
    pub async fn shutdown(&self) {
        let _ = self.inner.system_proxy.disable(false);

        let (backend, stop_tx, notify, sub_cancel) = {
            let mut rt = self.inner.runtime.lock().await;
            rt.shutting_down = true;
            rt.restart_depth = 0;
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
    crate::tray::on_core_status_changed(app, status);
}

fn emit_backend(app: &AppHandle, backend: &str) {
    let _ = app.emit("singbox://backend", backend);
}

fn ensure_geoip_installed(
    app: &AppHandle,
    config: &AppConfig,
    force_refresh: bool,
) -> Result<(), String> {
    let Some(expected_hash) = geoip_dir_fingerprint(&config.resource_geoip_dir) else {
        tracing::debug!(
            category = "SingboxInfrastructure",
            "No bundled GeoIP rule-sets found at {}; skipping sync",
            config.resource_geoip_dir.display()
        );
        return Ok(());
    };

    let settings = app.state::<SettingsManager>();
    let installed_hash = settings.get_string("geoip-sha256");
    let runtime_hash = geoip_dir_fingerprint(&config.geoip_directory);

    if force_refresh
        || installed_hash.as_deref() != Some(expected_hash.as_str())
        || runtime_hash.as_deref() != Some(expected_hash.as_str())
    {
        let count = sync_geoip_dir(&config.resource_geoip_dir, &config.geoip_directory)?;
        tracing::info!(
            category = "SingboxInfrastructure",
            "Synchronized {} bundled GeoIP rule-set files into {}",
            count,
            config.geoip_directory.display()
        );
        settings.set("geoip-sha256", Value::String(expected_hash))?;
    }

    Ok(())
}

fn ensure_geosite_installed(
    app: &AppHandle,
    config: &AppConfig,
    force_refresh: bool,
) -> Result<(), String> {
    let Some(expected_hash) = geosite_dir_fingerprint(&config.resource_geosite_dir) else {
        tracing::debug!(
            category = "SingboxInfrastructure",
            "No bundled Geosite rule-sets found at {}; skipping sync",
            config.resource_geosite_dir.display()
        );
        return Ok(());
    };

    let settings = app.state::<SettingsManager>();
    let installed_hash = settings.get_string("geosite-sha256");
    let runtime_hash = geosite_dir_fingerprint(&config.geosite_directory);

    if force_refresh
        || installed_hash.as_deref() != Some(expected_hash.as_str())
        || runtime_hash.as_deref() != Some(expected_hash.as_str())
    {
        let count = sync_geosite_dir(&config.resource_geosite_dir, &config.geosite_directory)?;
        tracing::info!(
            category = "SingboxInfrastructure",
            "Synchronized {} bundled Geosite rule-set files into {}",
            count,
            config.geosite_directory.display()
        );
        settings.set("geosite-sha256", Value::String(expected_hash))?;
    }

    Ok(())
}

fn ensure_singbox_installed(
    app: &AppHandle,
    config: &AppConfig,
    suppress_status: bool,
) -> Result<PathBuf, String> {
    let runtime_path = singbox_runtime_path(config);
    let settings = app.state::<SettingsManager>();
    let installed_version = settings.get_string("singbox-version");
    let version_matched =
        installed_version.as_deref() == Some(config.singbox_version_in_package.as_str());
    let mut upgraded = false;

    if !runtime_path.exists() || !version_matched {
        if !config.resource_singbox_path.exists() {
            return Err(format!(
                "Bundled sing-box binary not found at: {}",
                config.resource_singbox_path.display()
            ));
        }
        if !suppress_status {
            emit_status(app, "installing");
        }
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
        upgraded = true;
    }

    ensure_geoip_installed(app, config, upgraded)?;
    ensure_geosite_installed(app, config, upgraded)?;

    Ok(runtime_path)
}

async fn spawn_service_event_listener(
    inner: Arc<SingboxInner>,
    app: AppHandle,
    include_recent_logs: bool,
    start_generation: u64,
) {
    let (cancel_tx, mut cancel_rx) = oneshot::channel::<()>();
    {
        let mut rt = inner.runtime.lock().await;
        if let Some(prev) = rt.service_sub_cancel.replace(cancel_tx) {
            let _ = prev.send(());
        }
    }

    let Ok((_initial_status, recent_logs, mut reader)) =
        inner.service_client.subscribe(include_recent_logs).await
    else {
        tracing::warn!(
            category = "SingboxInfrastructure",
            "Failed to open event subscription to privileged service"
        );
        return;
    };

    if cancel_rx.try_recv().is_ok() {
        return;
    }

    for entry in recent_logs {
        let log = SingboxLog::from(entry);
        observe_singbox_log(&app, &log.level, &log.message);
        let _ = app.emit("singbox://log", log);
    }

    tauri::async_runtime::spawn(async move {
        // Track whether the daemon has announced the new sing-box instance as "running".
        // Before that point, the subscribe snapshot and any "stopping"/"stopped" events belong
        // to the pre-start state or tearing down a previous instance inside `CoreManager::start`,
        // so they must not overwrite our "starting" status or terminate the listener early.
        let mut seen_running = false;

        loop {
            tokio::select! {
                _ = &mut cancel_rx => break,
                res = read_next_daemon_event(&mut reader) => {
                    match res {
                        Ok(Some(DaemonEvent::Log(entry))) => {
                            let log = SingboxLog::from(entry);
                            observe_singbox_log(&app, &log.level, &log.message);
                            let _ = app.emit("singbox://log", &log);
                            record_singbox_log(&log);
                        }
                        Ok(Some(DaemonEvent::StatusChanged(payload))) => {
                            if payload.state == "running" {
                                seen_running = true;
                                continue;
                            }
                            if !seen_running {
                                continue;
                            }
                            apply_service_status_update(
                                &inner,
                                &app,
                                start_generation,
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
                            let (was_service, should_emit) = {
                                let mut rt = inner.runtime.lock().await;
                                if rt.active_backend == "service"
                                    && rt.service_start_generation == start_generation
                                    && !rt.shutting_down
                                {
                                    if rt.status == "starting" {
                                        rt.service_early_exit_generation = Some(start_generation);
                                        (false, false)
                                    } else {
                                        rt.status = "stopped".to_string();
                                        rt.active_backend = "none".to_string();
                                        rt.clash_api = None;
                                        rt.delay_probe = None;
                                        (true, rt.restart_depth == 0)
                                    }
                                } else {
                                    (false, false)
                                }
                            };
                            if was_service {
                                let _ = inner.system_proxy.disable(false);
                                if should_emit {
                                    emit_status(&app, "stopped");
                                    emit_backend(&app, "none");
                                }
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
    start_generation: u64,
    new_state: &str,
    clash_api: Option<ClashApiInfo>,
) {
    let changed = {
        let mut rt = inner.runtime.lock().await;
        if rt.active_backend != "service" || rt.service_start_generation != start_generation {
            return;
        }
        // If `start_core` has not returned yet and the newly spawned core already exited,
        // record the early exit so `start_via_privileged_service` finalizes cleanly to "stopped"
        // without emitting a spurious "running" after "stopped".
        if rt.status == "starting" {
            if new_state == "stopped" {
                rt.service_early_exit_generation = Some(start_generation);
            }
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
            rt.delay_probe = None;
            rt.active_backend = "none".to_string();
        }
        (status_changed, rt.restart_depth == 0)
    };

    if changed.0 {
        if new_state == "stopped" {
            let _ = inner.system_proxy.disable(false);
        }
        if changed.1 {
            emit_status(app, new_state);
            if new_state == "stopped" {
                emit_backend(app, "none");
            }
        }
    }
}

async fn stop_singbox_internal(inner: &Arc<SingboxInner>, app: &AppHandle) -> Result<(), String> {
    let _ = inner.system_proxy.disable(false);
    reset_runtime_hints(app);

    let (backend, stop_tx, notify, sub_cancel) = {
        let mut rt = inner.runtime.lock().await;
        if rt.status != "running" && rt.status != "starting" {
            return Ok(());
        }
        rt.status = "stopping".to_string();
        if rt.restart_depth == 0 {
            emit_status(app, "stopping");
        }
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
        let should_emit = {
            let mut rt = inner.runtime.lock().await;
            rt.status = "stopped".to_string();
            rt.active_backend = "none".to_string();
            rt.clash_api = None;
            rt.delay_probe = None;
            rt.restart_depth == 0
        };
        if should_emit {
            emit_status(app, "stopped");
            emit_backend(app, "none");
        }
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
    is_auto_restart: bool,
) -> Pin<Box<dyn Future<Output = Result<(), String>> + Send>> {
    Box::pin(async move {
        let should_emit_starting = {
            let mut rt = inner.runtime.lock().await;
            if rt.status != "stopped" {
                let current_status = rt.status.clone();
                tracing::error!(
                    category = "SingboxInfrastructure",
                    "Singbox cannot start while status is {}",
                    current_status
                );
                return Err(if current_status == "running" {
                    "Singbox is already running".to_string()
                } else {
                    format!("Singbox is currently {current_status}")
                });
            }
            if !is_auto_restart {
                rt.consecutive_auto_restarts = 0;
            }
            rt.status = "starting".to_string();
            rt.restart_depth == 0
        };
        if should_emit_starting {
            emit_status(&app, "starting");
        }

        let inner_ref = Arc::clone(&inner);
        let app_ref = app.clone();
        let result: Result<(), String> = async move {
            let raw_config_content = fs::read_to_string(&profile_path)
                .map_err(|e| format!("Failed to read profile {profile_path}: {e}"))?;
            let migrated = migrate_legacy_singbox_config(&raw_config_content)?;
            if migrated.migrated {
                tracing::info!(
                    category = "SingboxInfrastructure",
                    "Auto-migrated legacy sing-box config at runtime ({} changes)",
                    migrated.warnings.len()
                );
            }
            let settings_manager = app_ref.state::<SettingsManager>();
            let proxy_settings = load_proxy_settings(&settings_manager);
            let dns_settings = load_dns_settings(&settings_manager);
            let managed_endpoints = load_managed_endpoints(&settings_manager);
            let custom_rules = load_custom_rules(&settings_manager);
            let config_content =
                apply_proxy_settings_to_config(&migrated.config_json, &proxy_settings)?;
            let config_content = apply_dns_settings_to_config(&config_content, &dns_settings)?;
            let config_content = apply_endpoints_to_config(&config_content, &managed_endpoints)?;
            let config_content = apply_custom_rules_to_config(&config_content, &custom_rules)?;
            let (config_content, delay_probe) = nodes::inject_delay_probe_into_config(&config_content)?;
            let priv_req = inspect_config_privileges(&config_content);
            reset_runtime_hints(&app_ref);

            // Transparently ensure the privileged daemon and its sing-box binary are installed and
            // up to date. When installed via the OS package installer this is a silent IPC check.
            let service_ready = match inner_ref
                .service_client
                .ensure_service_ready(&inner_ref.config, priv_req.required)
                .await
            {
                Ok(ready) => ready,
                Err(_) => inner_ref.service_client.ping().await.is_ok(),
            };

            if service_ready {
                return start_via_privileged_service(
                    inner_ref,
                    app_ref,
                    profile_path,
                    config_content,
                    proxy_settings,
                    delay_probe,
                )
                .await;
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
                let _ = app_ref.emit("singbox://privilege-required", &priv_req);
                return Err(format!("PRIVILEGE_REQUIRED:{reasons}"));
            }

            start_via_direct_process(
                inner_ref,
                app_ref,
                profile_path,
                config_content,
                proxy_settings,
                delay_probe,
            )
            .await
        }
        .await;

        if result.is_err() {
            let mut should_emit = false;
            {
                let mut rt = inner.runtime.lock().await;
                if rt.status == "starting" {
                    rt.status = "stopped".to_string();
                    rt.active_backend = "none".to_string();
                    rt.clash_api = None;
                    rt.delay_probe = None;
                    should_emit = rt.restart_depth == 0;
                }
            }
            if should_emit {
                emit_status(&app, "stopped");
                emit_backend(&app, "none");
            }
        }

        result
    })
}

async fn apply_system_proxy_after_start(inner: &Arc<SingboxInner>, proxy_settings: &ProxySettings) {
    let res = if proxy_settings.system_proxy {
        inner
            .system_proxy
            .enable(proxy_settings.port, &proxy_settings.system_proxy_bypass)
    } else {
        inner.system_proxy.disable(false)
    };
    if let Err(err) = res {
        tracing::warn!(
            category = "SystemProxy",
            "Failed to sync OS system proxy state: {}",
            err
        );
    }
}

async fn start_via_privileged_service(
    inner: Arc<SingboxInner>,
    app: AppHandle,
    profile_path: String,
    config_content: String,
    proxy_settings: ProxySettings,
    delay_probe: Option<nodes::DelayProbeConfig>,
) -> Result<(), String> {
    let (start_generation, should_emit_starting) = {
        let mut rt = inner.runtime.lock().await;
        rt.service_start_generation = rt.service_start_generation.wrapping_add(1);
        rt.service_early_exit_generation = None;
        rt.status = "starting".to_string();
        rt.active_backend = "service".to_string();
        rt.current_profile_path = Some(profile_path.clone());
        rt.clash_api = None;
        rt.delay_probe = None;
        (rt.service_start_generation, rt.restart_depth == 0)
    };
    if should_emit_starting {
        emit_status(&app, "starting");
    }
    emit_backend(&app, "service");

    // Open subscription before starting so we capture startup logs from the very first line,
    // without letting the daemon's pre-start "stopped" snapshot overwrite our "starting" state.
    spawn_service_event_listener(inner.clone(), app.clone(), false, start_generation).await;

    match inner
        .service_client
        .start_core(config_content, Some(profile_path), Some(std::process::id()))
        .await
    {
        Ok(clash_api) => {
            let endpoint = clash_api.map(ClashApiEndpoint::from);
            let (exited_early, should_emit) = {
                let mut rt = inner.runtime.lock().await;
                if rt.service_start_generation != start_generation || rt.shutting_down {
                    return Ok(());
                }
                if rt.service_early_exit_generation == Some(start_generation) {
                    rt.status = "stopped".to_string();
                    rt.active_backend = "none".to_string();
                    rt.clash_api = None;
                    rt.delay_probe = None;
                    (true, rt.restart_depth == 0)
                } else {
                    rt.clash_api = endpoint.clone();
                    rt.delay_probe = delay_probe;
                    rt.status = "running".to_string();
                    rt.active_backend = "service".to_string();
                    (false, rt.restart_depth == 0)
                }
            };
            if exited_early {
                let _ = inner.system_proxy.disable(false);
                if should_emit {
                    emit_status(&app, "stopped");
                    emit_backend(&app, "none");
                }
                return Ok(());
            }
            apply_system_proxy_after_start(&inner, &proxy_settings).await;
            if let Some(ep) = endpoint {
                let expected_mode = proxy_settings.mode.clone();
                tauri::async_runtime::spawn(async move {
                    nodes::reconcile_clash_mode_after_start(ep, expected_mode).await;
                });
            }
            if should_emit {
                emit_status(&app, "running");
            }
            emit_backend(&app, "service");
            Ok(())
        }
        Err(err) => {
            let (sub_cancel, should_emit) = {
                let mut rt = inner.runtime.lock().await;
                let should_emit = rt.restart_depth == 0;
                if rt.service_start_generation == start_generation {
                    rt.status = "stopped".to_string();
                    rt.active_backend = "none".to_string();
                    rt.clash_api = None;
                    rt.delay_probe = None;
                    (rt.service_sub_cancel.take(), should_emit)
                } else {
                    (None, should_emit)
                }
            };
            if let Some(cancel) = sub_cancel {
                let _ = cancel.send(());
            }
            if should_emit {
                emit_status(&app, "stopped");
                emit_backend(&app, "none");
            }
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
    config_content: String,
    proxy_settings: ProxySettings,
    delay_probe: Option<nodes::DelayProbeConfig>,
) -> Result<(), String> {
    let suppress_install_status = {
        let rt = inner.runtime.lock().await;
        rt.restart_depth > 0
    };
    let singbox_path = ensure_singbox_installed(&app, &inner.config, suppress_install_status)?;
    let singbox_dir = inner.config.singbox_directory.clone();
    let (runtime_config_path, clash_api_info) =
        prepare_runtime_config_json(&config_content, &singbox_dir)?;
    let effective_config_path = runtime_config_path.to_string_lossy().to_string();
    let clash_api = clash_api_info.map(ClashApiEndpoint::from);

    let should_emit_starting = {
        let mut rt = inner.runtime.lock().await;
        rt.status = "starting".to_string();
        rt.active_backend = "direct".to_string();
        rt.current_profile_path = Some(profile_path.clone());
        rt.clash_api = clash_api.clone();
        rt.delay_probe = delay_probe;
        rt.last_direct_started_at = Some(std::time::Instant::now());
        rt.restart_depth == 0
    };
    if should_emit_starting {
        emit_status(&app, "starting");
    }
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
            let should_emit = {
                let mut rt = inner.runtime.lock().await;
                rt.status = "stopped".to_string();
                rt.active_backend = "none".to_string();
                rt.clash_api = None;
                rt.delay_probe = None;
                rt.restart_depth == 0
            };
            if should_emit {
                emit_status(&app, "stopped");
                emit_backend(&app, "none");
            }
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
    let should_emit_running = {
        let mut rt = inner.runtime.lock().await;
        rt.stop_tx = Some(stop_tx);
        rt.stopped_notify = stopped_notify.clone();
        rt.status = "running".to_string();
        rt.active_backend = "direct".to_string();
        rt.restart_depth == 0
    };
    apply_system_proxy_after_start(&inner, &proxy_settings).await;
    if let Some(ep) = clash_api {
        let expected_mode = proxy_settings.mode.clone();
        tauri::async_runtime::spawn(async move {
            nodes::reconcile_clash_mode_after_start(ep, expected_mode).await;
        });
    }
    if should_emit_running {
        emit_status(&app, "running");
    }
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

        let (auto_restart_plan, should_emit_stopped) = {
            let mut rt = inner_supervisor.runtime.lock().await;
            let was_stopping = manual_stop || rt.status == "stopping" || rt.shutting_down;
            rt.stop_tx = None;
            rt.clash_api = None;
            rt.delay_probe = None;
            rt.status = "stopped".to_string();
            rt.active_backend = "none".to_string();
            let should_emit = rt.restart_depth == 0;
            let ran_stably = rt
                .last_direct_started_at
                .take()
                .map(|t| t.elapsed() >= Duration::from_secs(AUTO_RESTART_STABLE_WINDOW_SECS))
                .unwrap_or(false);

            let plan = if was_stopping {
                rt.consecutive_auto_restarts = 0;
                None
            } else {
                if ran_stably {
                    rt.consecutive_auto_restarts = 0;
                }
                if rt.consecutive_auto_restarts >= MAX_AUTO_RESTART_ATTEMPTS {
                    tracing::error!(
                        category = "SingboxInfrastructure",
                        "singbox exited unexpectedly {} times consecutively; giving up auto-restart",
                        rt.consecutive_auto_restarts
                    );
                    None
                } else {
                    rt.consecutive_auto_restarts += 1;
                    let attempt = rt.consecutive_auto_restarts;
                    let delay_secs = AUTO_RESTART_BASE_DELAY_SECS
                        .saturating_mul(1u64 << attempt.saturating_sub(1));
                    Some((attempt, delay_secs))
                }
            };
            (plan, should_emit)
        };

        let _ = inner_supervisor.system_proxy.disable(false);
        if should_emit_stopped {
            emit_status(&app_supervisor, "stopped");
            emit_backend(&app_supervisor, "none");
        }
        stopped_notify.notify_waiters();

        if let Some((attempt, delay_secs)) = auto_restart_plan {
            tracing::error!(
                category = "SingboxInfrastructure",
                "singbox exited unexpectedly (attempt {}/{}), will restart after {} seconds",
                attempt,
                MAX_AUTO_RESTART_ATTEMPTS,
                delay_secs
            );
            tokio::time::sleep(Duration::from_secs(delay_secs)).await;
            let _lifecycle = inner_supervisor.lifecycle_lock.lock().await;
            let restart_profile = {
                let rt = inner_supervisor.runtime.lock().await;
                if rt.status == "stopped" && rt.restart_depth == 0 && !rt.shutting_down {
                    rt.current_profile_path.clone()
                } else {
                    None
                }
            };
            if let Some(path) = restart_profile {
                let _ =
                    start_singbox_internal(inner_supervisor.clone(), app_supervisor, path, true)
                        .await;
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
    observe_singbox_log(app, &log.level, &log.message);
    let _ = app.emit("singbox://log", &log);
    record_singbox_log(&log);

    if log.level == "FATAL" {
        let should_emit = {
            let mut rt = inner.runtime.lock().await;
            rt.status = "stopping".to_string();
            rt.restart_depth == 0
        };
        if should_emit {
            emit_status(app, "stopping");
        }
    }
}

pub fn parse_singbox_log_line(line: &str) -> SingboxLog {
    SingboxLog::from(proto_parse_singbox_log_line(line))
}

#[cfg(test)]
pub fn parse_external_controller(raw: &str) -> Result<String, String> {
    proto_parse_external_controller(raw)
}

#[derive(Debug, Clone)]
pub struct SavedProfileInfo {
    pub id: String,
    pub name: String,
    pub path: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ExternalSettingChangedPayload {
    key: String,
    value: Value,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ExternalProfileSelectedPayload {
    id: String,
    already_restarted: bool,
}

pub fn list_saved_profiles(settings: &SettingsManager) -> Vec<SavedProfileInfo> {
    let Some(Value::Array(items)) = settings.get_value("profile.all") else {
        return Vec::new();
    };

    items
        .into_iter()
        .filter_map(|item| {
            let id = item.get("id")?.as_str()?.trim().to_string();
            let name = item.get("name")?.as_str()?.trim().to_string();
            let path = item.get("path")?.as_str()?.trim().to_string();
            if id.is_empty() || path.is_empty() {
                return None;
            }
            Some(SavedProfileInfo {
                id,
                name: if name.is_empty() {
                    "profile".to_string()
                } else {
                    name
                },
                path,
            })
        })
        .collect()
}

pub fn resolve_selected_profile(settings: &SettingsManager) -> Option<SavedProfileInfo> {
    let selected_id = settings.get_string("profile.selected")?;
    list_saved_profiles(settings)
        .into_iter()
        .find(|p| p.id == selected_id)
}

fn verify_profile_file(config: &AppConfig, raw_path: &str) -> Result<String, String> {
    let resolved = crate::profiles::resolve_profile_path(raw_path, &config.profiles_directory, false)?;
    let content = fs::read_to_string(&resolved)
        .map_err(|e| format!("Failed to read profile {}: {e}", resolved.display()))?;
    serde_json::from_str::<Value>(&content)
        .map_err(|e| format!("Invalid profile JSON: {e}"))?;
    Ok(resolved.to_string_lossy().to_string())
}

pub fn emit_external_setting_changed(app: &AppHandle, key: &str, value: Value) {
    let _ = app.emit(
        "settings://external-changed",
        ExternalSettingChangedPayload {
            key: key.to_string(),
            value,
        },
    );
}

pub async fn start_selected_profile(app: &AppHandle) -> Result<(), String> {
    let settings = app.state::<SettingsManager>();
    let config = app.state::<AppConfig>();
    let singbox = app.state::<SingboxManager>();

    let profile = resolve_selected_profile(&settings)
        .ok_or_else(|| "NO_PROFILE_SELECTED".to_string())?;
    let verified_path = verify_profile_file(&config, &profile.path)?;

    singbox.start(app.clone(), verified_path).await?;
    settings.set("singbox.enabled", Value::Bool(true))?;
    emit_external_setting_changed(app, "singbox.enabled", Value::Bool(true));
    Ok(())
}

pub async fn stop_core_and_persist(app: &AppHandle) -> Result<(), String> {
    let settings = app.state::<SettingsManager>();
    let singbox = app.state::<SingboxManager>();

    singbox.stop(app).await?;
    settings.set("singbox.enabled", Value::Bool(false))?;
    emit_external_setting_changed(app, "singbox.enabled", Value::Bool(false));
    Ok(())
}

pub async fn restart_active_profile(app: &AppHandle) -> Result<(), String> {
    let settings = app.state::<SettingsManager>();
    let config = app.state::<AppConfig>();
    let singbox = app.state::<SingboxManager>();

    let path = if let Some(current) = singbox.current_profile_path().await {
        current
    } else if let Some(selected) = resolve_selected_profile(&settings) {
        selected.path
    } else {
        return Err("NO_PROFILE_SELECTED".to_string());
    };

    let verified_path = verify_profile_file(&config, &path)?;
    singbox.restart(app.clone(), verified_path).await
}

pub async fn select_profile_from_backend(app: &AppHandle, profile_id: &str) -> Result<(), String> {
    let settings = app.state::<SettingsManager>();
    let config = app.state::<AppConfig>();
    let singbox = app.state::<SingboxManager>();

    let profile = list_saved_profiles(&settings)
        .into_iter()
        .find(|p| p.id == profile_id)
        .ok_or_else(|| "Profile not found".to_string())?;
    let verified_path = verify_profile_file(&config, &profile.path)?;

    settings.set("profile.selected", Value::String(profile.id.clone()))?;
    emit_external_setting_changed(app, "profile.selected", Value::String(profile.id.clone()));

    let status = singbox.status().await;
    let is_active = matches!(
        status.as_str(),
        "running" | "starting" | "installing" | "restarting"
    );

    let _ = app.emit(
        "profiles://external-selected",
        ExternalProfileSelectedPayload {
            id: profile.id.clone(),
            already_restarted: is_active,
        },
    );
    let _ = crate::tray::update_tray_menu_current(app);

    if is_active {
        singbox.restart(app.clone(), verified_path).await?;
    }

    Ok(())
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

        let with_api_json = r#"{
            "experimental": {
                "clash_api": { "external_controller": "0.0.0.0:9099", "secret": "s3cr3t" },
                "cache_file": { "enabled": true }
            },
            "outbounds": []
        }"#;

        let (cfg_path, ep) = prepare_runtime_config_json(with_api_json, &tmp_dir).unwrap();
        assert!(cfg_path.exists());
        let ep = ep.expect("endpoint present");
        assert_eq!(ep.base_url, "http://127.0.0.1:9099");
        assert_eq!(ep.secret.as_deref(), Some("s3cr3t"));
        assert!(ep.cache_file_enabled);

        let (runtime_path, ep2) =
            prepare_runtime_config_json(r#"{"outbounds": []}"#, &tmp_dir).unwrap();
        assert!(runtime_path.exists());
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
