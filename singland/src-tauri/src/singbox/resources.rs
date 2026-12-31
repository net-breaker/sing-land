#[allow(unused_imports)]
use super::*;

pub(super) fn singbox_binary_name() -> &'static str {
    if cfg!(target_os = "windows") {
        "sing-box.exe"
    } else {
        "sing-box"
    }
}

pub(super) fn singbox_runtime_path(config: &AppConfig) -> PathBuf {
    config.singbox_directory.join(singbox_binary_name())
}

pub(super) fn emit_status(app: &AppHandle, status: &str) {
    tracing::info!(
        category = "SingboxInfrastructure",
        "singbox status has been changed: {}",
        status
    );
    let _ = app.emit("singbox://status", status);
    crate::tray::on_core_status_changed(app, status);
}

pub(super) fn emit_backend(app: &AppHandle, backend: &str) {
    let _ = app.emit("singbox://backend", backend);
}

pub(super) fn ensure_geoip_installed(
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

pub(super) fn ensure_geosite_installed(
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

pub(super) fn ensure_singbox_installed(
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

pub(super) async fn spawn_service_event_listener(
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

pub(super) async fn apply_service_status_update(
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

