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

static BUNDLED_RULESET_FINGERPRINTS: OnceLock<std::sync::Mutex<HashMap<PathBuf, Option<String>>>> =
    OnceLock::new();
static VERIFIED_RULESET_SYNC_DIRS: OnceLock<std::sync::Mutex<HashSet<(PathBuf, PathBuf)>>> =
    OnceLock::new();

fn cached_bundled_fingerprint(
    src_dir: &Path,
    compute_fp: fn(&Path) -> Option<String>,
) -> Option<String> {
    let cache = BUNDLED_RULESET_FINGERPRINTS.get_or_init(|| std::sync::Mutex::new(HashMap::new()));
    if let Ok(guard) = cache.lock() {
        if let Some(cached) = guard.get(src_dir) {
            return cached.clone();
        }
    }
    let computed = compute_fp(src_dir);
    if let Ok(mut guard) = cache.lock() {
        guard.insert(src_dir.to_path_buf(), computed.clone());
    }
    computed
}

#[allow(clippy::too_many_arguments)]
fn ensure_ruleset_installed(
    app: &AppHandle,
    src_dir: &Path,
    dst_dir: &Path,
    setting_key: &str,
    label: &str,
    compute_fp: fn(&Path) -> Option<String>,
    sync_fn: fn(&Path, &Path) -> Result<usize, String>,
    force_refresh: bool,
) -> Result<(), String> {
    let verified = VERIFIED_RULESET_SYNC_DIRS.get_or_init(|| std::sync::Mutex::new(HashSet::new()));
    let pair = (src_dir.to_path_buf(), dst_dir.to_path_buf());

    if !force_refresh && dst_dir.is_dir() {
        if let Ok(guard) = verified.lock() {
            if guard.contains(&pair) {
                return Ok(());
            }
        }
    }

    let Some(expected_hash) = cached_bundled_fingerprint(src_dir, compute_fp) else {
        tracing::debug!(
            category = "SingboxInfrastructure",
            "No bundled {} rule-sets found at {}; skipping sync",
            label,
            src_dir.display()
        );
        return Ok(());
    };

    let settings = app.state::<SettingsManager>();
    let installed_hash = settings.get_string(setting_key);
    let runtime_hash = compute_fp(dst_dir);

    if force_refresh
        || installed_hash.as_deref() != Some(expected_hash.as_str())
        || runtime_hash.as_deref() != Some(expected_hash.as_str())
    {
        let count = sync_fn(src_dir, dst_dir)?;
        tracing::info!(
            category = "SingboxInfrastructure",
            "Synchronized {} bundled {} rule-set files into {}",
            count,
            label,
            dst_dir.display()
        );
        settings.set(setting_key, Value::String(expected_hash))?;
    }

    if let Ok(mut guard) = verified.lock() {
        guard.insert(pair);
    }

    Ok(())
}

pub(super) fn ensure_geoip_installed(
    app: &AppHandle,
    config: &AppConfig,
    force_refresh: bool,
) -> Result<(), String> {
    ensure_ruleset_installed(
        app,
        &config.resource_geoip_dir,
        &config.geoip_directory,
        "geoip-sha256",
        "GeoIP",
        geoip_dir_fingerprint,
        sync_geoip_dir,
        force_refresh,
    )
}

pub(super) fn ensure_geosite_installed(
    app: &AppHandle,
    config: &AppConfig,
    force_refresh: bool,
) -> Result<(), String> {
    ensure_ruleset_installed(
        app,
        &config.resource_geosite_dir,
        &config.geosite_directory,
        "geosite-sha256",
        "Geosite",
        geosite_dir_fingerprint,
        sync_geosite_dir,
        force_refresh,
    )
}

pub(super) fn is_singbox_ready_log(message: &str) -> bool {
    message.contains("sing-box started") || message.contains("restful api listening")
}

pub(super) async fn mark_clash_api_ready(
    inner: &Arc<SingboxInner>,
    backend: &str,
    generation: u64,
) {
    let rt = inner.runtime.lock().await;
    let matches_gen = match backend {
        "service" => rt.active_backend == "service" && rt.service_start_generation == generation,
        "direct" => rt.active_backend == "direct" && rt.direct_start_generation == generation,
        _ => false,
    };
    if matches_gen {
        if let Some(tx) = &rt.clash_api_ready_tx {
            tx.send_replace(true);
        }
    }
}

/// Fallback readiness detector for profiles with `log.disabled: true` or log levels above `info`
/// where `sing-box started` is never emitted to stdout/stderr.
///
/// Waits briefly so the zero-cost log signal wins in the common case; if still not ready,
/// probes loopback TCP with a short connect timeout so Windows never stalls on multi-second
/// SYN retransmissions.
pub(super) fn spawn_clash_api_readiness_fallback(
    inner: Arc<SingboxInner>,
    endpoint: ClashApiEndpoint,
    backend: &'static str,
    generation: u64,
    mut ready_rx: watch::Receiver<bool>,
) {
    let Ok(parsed) = Url::parse(&endpoint.base_url) else {
        return;
    };
    let Some(host) = parsed.host_str().map(str::to_string) else {
        return;
    };
    let Some(port) = parsed.port_or_known_default() else {
        return;
    };

    tauri::async_runtime::spawn(async move {
        if *ready_rx.borrow() {
            return;
        }

        // Give the startup log line first chance before doing any TCP probe.
        tokio::select! {
            _ = tokio::time::sleep(Duration::from_millis(150)) => {}
            _ = ready_rx.wait_for(|&r| r) => return,
        }

        for _ in 0..45 {
            if *ready_rx.borrow() {
                return;
            }
            if ready_rx.has_changed().is_err() {
                return;
            }

            let connect_res = tokio::time::timeout(
                Duration::from_millis(150),
                TcpStream::connect((host.as_str(), port)),
            )
            .await;

            if matches!(connect_res, Ok(Ok(_))) {
                mark_clash_api_ready(&inner, backend, generation).await;
                return;
            }

            tokio::select! {
                _ = tokio::time::sleep(Duration::from_millis(80)) => {}
                res = ready_rx.wait_for(|&r| r) => {
                    if res.is_ok() || res.is_err() {
                        return;
                    }
                }
            }
        }
    });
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
                            if is_singbox_ready_log(&log.message) {
                                mark_clash_api_ready(&inner, "service", start_generation).await;
                            }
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
                                        rt.clash_api_ready_tx = None;
                                        rt.clash_api_ready_rx = None;
                                        rt.delay_probe = None;
                                        (true, rt.restart_depth == 0)
                                    }
                                } else {
                                    (false, false)
                                }
                            };
                            if was_service {
                                let _ = disable_system_proxy_async(&inner, false).await;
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
            rt.clash_api_ready_tx = None;
            rt.clash_api_ready_rx = None;
            rt.delay_probe = None;
            rt.active_backend = "none".to_string();
        }
        (status_changed, rt.restart_depth == 0)
    };

    if changed.0 {
        if new_state == "stopped" {
            let _ = disable_system_proxy_async(inner, false).await;
        }
        if changed.1 {
            emit_status(app, new_state);
            if new_state == "stopped" {
                emit_backend(app, "none");
            }
        }
    }
}

