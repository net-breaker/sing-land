#[allow(unused_imports)]
use super::*;

pub(super) struct PreparedStartConfig {
    pub(super) profile_path: String,
    pub(super) root: Value,
    pub(super) delay_probe: Option<nodes::DelayProbeConfig>,
    pub(super) priv_req: PrivilegeRequirement,
    pub(super) proxy_settings: ProxySettings,
}

pub(super) async fn enable_system_proxy_async(
    inner: &Arc<SingboxInner>,
    port: u16,
    custom_bypass: Vec<String>,
) -> Result<(), String> {
    if inner.system_proxy.is_enabled_with(port, &custom_bypass) {
        return Ok(());
    }
    let guard = Arc::clone(&inner.system_proxy);
    tokio::task::spawn_blocking(move || guard.enable(port, &custom_bypass))
        .await
        .map_err(|e| format!("Failed joining system proxy enable task: {e}"))?
}

pub(super) async fn disable_system_proxy_async(
    inner: &Arc<SingboxInner>,
    force: bool,
) -> Result<(), String> {
    if !force && !inner.system_proxy.is_enabled() {
        return Ok(());
    }
    let guard = Arc::clone(&inner.system_proxy);
    tokio::task::spawn_blocking(move || guard.disable(force))
        .await
        .map_err(|e| format!("Failed joining system proxy disable task: {e}"))?
}

pub(super) async fn prepare_singbox_runtime_config(
    app: &AppHandle,
    profile_path: String,
) -> Result<PreparedStartConfig, String> {
    let settings_manager = app.state::<SettingsManager>();
    let proxy_settings = load_proxy_settings(&settings_manager);
    let dns_settings = load_dns_settings(&settings_manager);
    let managed_endpoints = load_managed_endpoints(&settings_manager);
    let custom_hosts = load_custom_hosts(&settings_manager);
    let custom_rules = load_custom_rules(&settings_manager);

    let path_for_task = profile_path.clone();
    let proxy_for_task = proxy_settings.clone();
    let built = tokio::task::spawn_blocking(move || {
        let raw_config_content = fs::read_to_string(&path_for_task)
            .map_err(|e| format!("Failed to read profile {path_for_task}: {e}"))?;
        crate::config_pipeline::build_runtime_config_value(
            &raw_config_content,
            &proxy_for_task,
            &dns_settings,
            &managed_endpoints,
            &custom_hosts,
            &custom_rules,
        )
    })
    .await
    .map_err(|e| format!("Config pipeline worker failed: {e}"))??;

    if built.migrated {
        tracing::info!(
            category = "SingboxInfrastructure",
            "Auto-migrated legacy sing-box config at runtime ({} changes)",
            built.migration_warnings.len()
        );
    }

    Ok(PreparedStartConfig {
        profile_path,
        root: built.root,
        delay_probe: built.delay_probe,
        priv_req: built.privilege_req,
        proxy_settings,
    })
}

pub(super) async fn stop_singbox_internal(
    inner: &Arc<SingboxInner>,
    app: &AppHandle,
    preserve_system_proxy: bool,
) -> Result<(), String> {
    if !preserve_system_proxy {
        let _ = disable_system_proxy_async(inner, false).await;
    }
    reset_runtime_hints(app);

    let (backend, stop_tx, notify, sub_cancel) = {
        let mut rt = inner.runtime.lock().await;
        if rt.status != "running" && rt.status != "starting" {
            return Ok(());
        }
        rt.status = "stopping".to_string();
        rt.clash_api_ready_tx = None;
        rt.clash_api_ready_rx = None;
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
            rt.clash_api_ready_tx = None;
            rt.clash_api_ready_rx = None;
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

/// Restarts `sing-box` while holding `lifecycle_lock`:
/// 1. Validates and builds the new runtime configuration *before* tearing down the running core.
/// 2. Preserves OS system proxy across the restart to avoid redundant OS reconfigurations.
/// 3. In privileged service mode, sends a single atomic `Reload` RPC instead of `Stop` + `Ping` + `Start`.
pub(super) async fn restart_singbox_locked(
    inner: Arc<SingboxInner>,
    app: AppHandle,
    profile_path: String,
) -> Result<(), String> {
    let prepared = prepare_singbox_runtime_config(&app, profile_path).await?;

    let (was_active, prev_backend) = {
        let rt = inner.runtime.lock().await;
        (
            matches!(rt.status.as_str(), "running" | "starting"),
            rt.active_backend.clone(),
        )
    };

    if !was_active {
        return start_with_prepared_config(inner, app, prepared, false, false).await;
    }

    // Fast path: atomic daemon Reload when already running under the verified privileged service.
    if prev_backend == "service" && inner.service_client.is_verified_ready() {
        reset_runtime_hints(&app);
        let config_json = serde_json::to_string(&prepared.root).map_err(|e| e.to_string())?;
        let reload_res = start_via_privileged_service(
            inner.clone(),
            app.clone(),
            prepared.profile_path.clone(),
            config_json,
            prepared.proxy_settings.clone(),
            prepared.delay_probe.clone(),
            true,
        )
        .await;

        match reload_res {
            Ok(()) => return Ok(()),
            Err(err) => {
                // If the daemon IPC failed (e.g. daemon restarted/stopped externally),
                // fall back cleanly to the full readiness check + start path.
                if !inner.service_client.is_verified_ready() {
                    tracing::warn!(
                        category = "SingboxInfrastructure",
                        "Privileged service reload IPC failed ({}); falling back to full start",
                        err
                    );
                    let res = start_with_prepared_config(inner.clone(), app, prepared, false, true).await;
                    if res.is_err() {
                        let _ = disable_system_proxy_async(&inner, false).await;
                    }
                    return res;
                }
                let _ = disable_system_proxy_async(&inner, false).await;
                return Err(err);
            }
        }
    }

    // Direct mode (or unverified service): stop while preserving OS system proxy, then start.
    if let Err(err) = stop_singbox_internal(&inner, &app, true).await {
        let _ = disable_system_proxy_async(&inner, false).await;
        return Err(err);
    }

    let res = start_with_prepared_config(inner.clone(), app, prepared, false, true).await;
    if res.is_err() {
        let _ = disable_system_proxy_async(&inner, false).await;
    }
    res
}

pub(super) fn start_singbox_internal(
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

        let result: Result<(), String> = async {
            let prepared = prepare_singbox_runtime_config(&app, profile_path).await?;
            start_prepared_after_starting(inner.clone(), app.clone(), prepared).await
        }
        .await;

        if result.is_err() {
            reset_starting_to_stopped(&inner, &app).await;
        }

        result
    })
}

async fn start_with_prepared_config(
    inner: Arc<SingboxInner>,
    app: AppHandle,
    prepared: PreparedStartConfig,
    is_auto_restart: bool,
    preserve_system_proxy_on_start: bool,
) -> Result<(), String> {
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

    let result = start_prepared_after_starting(inner.clone(), app.clone(), prepared).await;
    if result.is_err() {
        reset_starting_to_stopped(&inner, &app).await;
        if preserve_system_proxy_on_start {
            let _ = disable_system_proxy_async(&inner, false).await;
        }
    }
    result
}

async fn reset_starting_to_stopped(inner: &Arc<SingboxInner>, app: &AppHandle) {
    let should_emit = {
        let mut rt = inner.runtime.lock().await;
        if rt.status == "starting" {
            rt.status = "stopped".to_string();
            rt.active_backend = "none".to_string();
            rt.clash_api = None;
            rt.clash_api_ready_tx = None;
            rt.clash_api_ready_rx = None;
            rt.delay_probe = None;
            rt.restart_depth == 0
        } else {
            false
        }
    };
    if should_emit {
        emit_status(app, "stopped");
        emit_backend(app, "none");
    }
}

async fn start_prepared_after_starting(
    inner: Arc<SingboxInner>,
    app: AppHandle,
    prepared: PreparedStartConfig,
) -> Result<(), String> {
    reset_runtime_hints(&app);

    // Transparently ensure the privileged daemon and its sing-box binary are installed and
    // up to date. When already verified in this session this is an instant zero-IPC check.
    let service_ready = inner
        .service_client
        .ensure_service_ready(&inner.config, prepared.priv_req.required)
        .await
        .unwrap_or(false);

    if service_ready {
        let config_json = serde_json::to_string(&prepared.root).map_err(|e| e.to_string())?;
        let res = start_via_privileged_service(
            inner.clone(),
            app.clone(),
            prepared.profile_path.clone(),
            config_json,
            prepared.proxy_settings.clone(),
            prepared.delay_probe.clone(),
            false,
        )
        .await;

        // If a cached-ready service call failed due to IPC disconnect, retry once with a fresh
        // readiness check (and allow fallback to direct mode when privileges aren't required).
        if res.is_err() && !inner.service_client.is_verified_ready() {
            let rechecked = inner
                .service_client
                .ensure_service_ready(&inner.config, prepared.priv_req.required)
                .await
                .unwrap_or(false);
            if rechecked {
                let config_json =
                    serde_json::to_string(&prepared.root).map_err(|e| e.to_string())?;
                return start_via_privileged_service(
                    inner,
                    app,
                    prepared.profile_path,
                    config_json,
                    prepared.proxy_settings,
                    prepared.delay_probe,
                    false,
                )
                .await;
            }
            if !prepared.priv_req.required {
                return start_via_direct_process(
                    inner,
                    app,
                    prepared.profile_path,
                    prepared.root,
                    prepared.proxy_settings,
                    prepared.delay_probe,
                )
                .await;
            }
        }
        return res;
    }

    // If the profile requires elevated privileges (e.g. TUN/redirect/tproxy) and the
    // privileged daemon is unavailable, fail fast instead of spawning an unprivileged process.
    if prepared.priv_req.required {
        let reasons = prepared.priv_req.reasons.join(",");
        tracing::warn!(
            category = "SingboxInfrastructure",
            "Profile requires elevated privileges ({}), but privileged service is unavailable",
            reasons
        );
        let _ = app.emit("singbox://privilege-required", &prepared.priv_req);
        return Err(crate::errors::privilege_required_error(reasons));
    }

    start_via_direct_process(
        inner,
        app,
        prepared.profile_path,
        prepared.root,
        prepared.proxy_settings,
        prepared.delay_probe,
    )
    .await
}

pub(super) async fn apply_system_proxy_after_start(
    inner: &Arc<SingboxInner>,
    proxy_settings: &ProxySettings,
) {
    let res = if proxy_settings.system_proxy {
        enable_system_proxy_async(
            inner,
            proxy_settings.port,
            proxy_settings.system_proxy_bypass.clone(),
        )
        .await
    } else {
        disable_system_proxy_async(inner, false).await
    };
    if let Err(err) = res {
        tracing::warn!(
            category = "SystemProxy",
            "Failed to sync OS system proxy state: {}",
            err
        );
    }
}

pub(super) async fn start_via_privileged_service(
    inner: Arc<SingboxInner>,
    app: AppHandle,
    profile_path: String,
    config_content: String,
    proxy_settings: ProxySettings,
    delay_probe: Option<nodes::DelayProbeConfig>,
    use_reload: bool,
) -> Result<(), String> {
    let (ready_tx, ready_rx) = watch::channel(false);
    let (start_generation, should_emit_starting) = {
        let mut rt = inner.runtime.lock().await;
        rt.service_start_generation = rt.service_start_generation.wrapping_add(1);
        rt.service_early_exit_generation = None;
        rt.status = "starting".to_string();
        rt.active_backend = "service".to_string();
        rt.current_profile_path = Some(profile_path.clone());
        rt.clash_api = None;
        rt.clash_api_ready_tx = Some(ready_tx);
        rt.clash_api_ready_rx = Some(ready_rx.clone());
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

    let rpc_result = if use_reload {
        inner
            .service_client
            .reload_core(config_content, Some(profile_path), Some(std::process::id()))
            .await
    } else {
        inner
            .service_client
            .start_core(config_content, Some(profile_path), Some(std::process::id()))
            .await
    };

    match rpc_result {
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
                    rt.clash_api_ready_tx = None;
                    rt.clash_api_ready_rx = None;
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
                let _ = disable_system_proxy_async(&inner, false).await;
                if should_emit {
                    emit_status(&app, "stopped");
                    emit_backend(&app, "none");
                }
                return Ok(());
            }
            apply_system_proxy_after_start(&inner, &proxy_settings).await;
            if let Some(ep) = endpoint {
                spawn_clash_api_readiness_fallback(
                    inner.clone(),
                    ep.clone(),
                    "service",
                    start_generation,
                    ready_rx.clone(),
                );
                let expected_mode = proxy_settings.mode.clone();
                tauri::async_runtime::spawn(async move {
                    nodes::reconcile_clash_mode_after_start(ep, expected_mode, ready_rx).await;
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
                    rt.clash_api_ready_tx = None;
                    rt.clash_api_ready_rx = None;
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

pub(super) async fn start_via_direct_process(
    inner: Arc<SingboxInner>,
    app: AppHandle,
    profile_path: String,
    mut config_root: Value,
    proxy_settings: ProxySettings,
    delay_probe: Option<nodes::DelayProbeConfig>,
) -> Result<(), String> {
    let suppress_install_status = {
        let rt = inner.runtime.lock().await;
        rt.restart_depth > 0
    };
    let app_for_prep = app.clone();
    let config_for_prep = inner.config.clone();
    let singbox_dir = inner.config.singbox_directory.clone();
    let singbox_dir_for_prep = singbox_dir.clone();

    let (singbox_path, runtime_config_path, clash_api_info) =
        tokio::task::spawn_blocking(move || -> Result<_, String> {
            let bin =
                ensure_singbox_installed(&app_for_prep, &config_for_prep, suppress_install_status)?;
            let (cfg_path, clash_info) =
                prepare_runtime_config_value(&mut config_root, &singbox_dir_for_prep)?;
            Ok((bin, cfg_path, clash_info))
        })
        .await
        .map_err(|e| format!("Failed joining direct-mode prep task: {e}"))??;

    let effective_config_path = runtime_config_path.to_string_lossy().to_string();
    let clash_api = clash_api_info.map(ClashApiEndpoint::from);
    let (ready_tx, ready_rx) = watch::channel(false);

    let (direct_generation, should_emit_starting) = {
        let mut rt = inner.runtime.lock().await;
        rt.direct_start_generation = rt.direct_start_generation.wrapping_add(1);
        rt.status = "starting".to_string();
        rt.active_backend = "direct".to_string();
        rt.current_profile_path = Some(profile_path.clone());
        rt.clash_api = clash_api.clone();
        rt.clash_api_ready_tx = Some(ready_tx);
        rt.clash_api_ready_rx = Some(ready_rx.clone());
        rt.delay_probe = delay_probe;
        rt.last_direct_started_at = Some(std::time::Instant::now());
        (rt.direct_start_generation, rt.restart_depth == 0)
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
                rt.clash_api_ready_tx = None;
                rt.clash_api_ready_rx = None;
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
                handle_singbox_log_line(&app_clone, &inner_clone, direct_generation, &line).await;
            }
        });
    }

    if let Some(stderr) = child.stderr.take() {
        let app_clone = app.clone();
        let inner_clone = inner.clone();
        tauri::async_runtime::spawn(async move {
            let mut lines = BufReader::new(stderr).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                handle_singbox_log_line(&app_clone, &inner_clone, direct_generation, &line).await;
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
        spawn_clash_api_readiness_fallback(
            inner.clone(),
            ep.clone(),
            "direct",
            direct_generation,
            ready_rx.clone(),
        );
        let expected_mode = proxy_settings.mode.clone();
        tauri::async_runtime::spawn(async move {
            nodes::reconcile_clash_mode_after_start(ep, expected_mode, ready_rx).await;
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

        let (auto_restart_plan, should_emit_stopped, should_disable_proxy) = {
            let mut rt = inner_supervisor.runtime.lock().await;
            let was_stopping = manual_stop || rt.status == "stopping" || rt.shutting_down;
            let in_restart = rt.restart_depth > 0;
            rt.stop_tx = None;
            rt.clash_api = None;
            rt.clash_api_ready_tx = None;
            rt.clash_api_ready_rx = None;
            rt.delay_probe = None;
            rt.status = "stopped".to_string();
            rt.active_backend = "none".to_string();
            let should_emit = !in_restart;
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
            (plan, should_emit, !in_restart)
        };

        if should_disable_proxy {
            let _ = disable_system_proxy_async(&inner_supervisor, false).await;
        }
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
