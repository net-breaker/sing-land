#[allow(unused_imports)]
use super::*;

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

pub(super) const MAX_AUTO_RESTART_ATTEMPTS: u32 = 3;
pub(super) const AUTO_RESTART_BASE_DELAY_SECS: u64 = 3;
pub(super) const AUTO_RESTART_STABLE_WINDOW_SECS: u64 = 30;

pub(super) struct SingboxRuntime {
    pub(super) status: String,
    /// Active execution backend: "none", "service" (privileged daemon), or "direct" (user child process).
    pub(super) active_backend: String,
    pub(super) current_profile_path: Option<String>,
    pub(super) clash_api: Option<ClashApiEndpoint>,
    pub(super) clash_api_ready_tx: Option<watch::Sender<bool>>,
    pub(super) clash_api_ready_rx: Option<watch::Receiver<bool>>,
    pub(super) delay_probe: Option<nodes::DelayProbeConfig>,
    pub(super) stop_tx: Option<oneshot::Sender<()>>,
    pub(super) service_sub_cancel: Option<oneshot::Sender<()>>,
    pub(super) service_start_generation: u64,
    pub(super) direct_start_generation: u64,
    pub(super) service_early_exit_generation: Option<u64>,
    pub(super) consecutive_auto_restarts: u32,
    pub(super) last_direct_started_at: Option<std::time::Instant>,
    pub(super) restart_depth: u32,
    pub(super) shutting_down: bool,
    pub(super) stopped_notify: Arc<Notify>,
}

pub struct SingboxManager {
    pub(super) inner: Arc<SingboxInner>,
}

pub(super) struct SingboxInner {
    pub(super) config: AppConfig,
    pub(super) service_client: PrivilegedServiceClient,
    pub(super) system_proxy: Arc<SystemProxyGuard>,
    pub(super) lifecycle_lock: Mutex<()>,
    pub(super) runtime: Mutex<SingboxRuntime>,
}

impl SingboxManager {
    pub fn new(config: AppConfig, service_client: PrivilegedServiceClient) -> Self {
        Self {
            inner: Arc::new(SingboxInner {
                config,
                service_client,
                system_proxy: Arc::new(SystemProxyGuard::default()),
                lifecycle_lock: Mutex::new(()),
                runtime: Mutex::new(SingboxRuntime {
                    status: "stopped".to_string(),
                    active_backend: "none".to_string(),
                    current_profile_path: None,
                    clash_api: None,
                    clash_api_ready_tx: None,
                    clash_api_ready_rx: None,
                    delay_probe: None,
                    stop_tx: None,
                    service_sub_cancel: None,
                    service_start_generation: 0,
                    direct_start_generation: 0,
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
            enable_system_proxy_async(
                &self.inner,
                settings.port,
                settings.system_proxy_bypass.clone(),
            )
            .await
        } else {
            disable_system_proxy_async(&self.inner, force_disable).await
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

    /// Waits briefly for the freshly-spawned `sing-box` process to announce readiness
    /// (via its startup log or fast loopback probe) so Clash API requests avoid hitting an
    /// unbound loopback port (which stalls ~1–2s per attempt on Windows TCP SYN retries).
    pub async fn wait_until_clash_api_ready(&self, timeout: Duration) {
        let ready_rx = {
            let rt = self.inner.runtime.lock().await;
            if rt.status != "running" {
                return;
            }
            rt.clash_api_ready_rx.clone()
        };
        if let Some(mut rx) = ready_rx {
            if *rx.borrow() {
                return;
            }
            let _ = tokio::time::timeout(timeout, rx.wait_for(|&ready| ready)).await;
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
        stop_singbox_internal(&self.inner, app, false).await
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
            restart_singbox_locked(self.inner.clone(), app.clone(), profile_path).await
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
                stop_singbox_internal(&self.inner, &app, false).await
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
            rt.clash_api_ready_tx = None;
            rt.clash_api_ready_rx = None;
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

