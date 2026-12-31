#[allow(unused_imports)]
use super::*;

pub(super) async fn stop_singbox_internal(inner: &Arc<SingboxInner>, app: &AppHandle) -> Result<(), String> {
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

pub(super) async fn apply_system_proxy_after_start(inner: &Arc<SingboxInner>, proxy_settings: &ProxySettings) {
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

pub(super) async fn start_via_privileged_service(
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

pub(super) async fn start_via_direct_process(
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

