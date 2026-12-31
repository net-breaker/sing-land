#[allow(unused_imports)]
use super::*;

pub(super) fn is_busy_status(status: &str) -> bool {
    matches!(status, "checking" | "downloading" | "installing")
}

pub(super) async fn run_check_for_updates(app: &AppHandle, manual: bool) -> Result<UpdaterStateDto, String> {
    let manager = app.state::<UpdaterManager>();
    let settings_mgr = app.state::<SettingsManager>();
    let updater_settings = load_updater_settings(&settings_mgr);

    let (current_version, previous_available, previous_last_checked, already_busy) = {
        let mut state = manager.inner.state.lock().await;
        if is_busy_status(&state.status) {
            return Ok(state.clone());
        }
        let prev_available = state.available.clone();
        let prev_checked = state.last_checked_at;
        let current_version = state.current_version.clone();
        state.status = "checking".to_string();
        state.error = None;
        state.is_manual = manual;
        let snapshot = state.clone();
        let _ = app.emit("updater://state", &snapshot);
        (current_version, prev_available, prev_checked, false)
    };
    let _ = already_busy;

    let proxy = current_local_proxy(app).await;
    let checked_at = now_epoch_millis();

    let mut manifest_endpoint = Url::parse(GITHUB_LATEST_MANIFEST_URL).ok();
    let mut cached_releases: Option<Vec<GitHubRelease>> = None;

    if updater_settings.include_prerelease {
        match fetch_github_releases(proxy.as_ref()).await {
            Ok(releases) => {
                manifest_endpoint = select_github_release(&releases, true, true)
                    .and_then(find_manifest_asset_url)
                    .or(manifest_endpoint);
                cached_releases = Some(releases);
            }
            Err(err) => {
                tracing::warn!(
                    category = "Updater",
                    "Failed to query GitHub prereleases, falling back to latest manifest: {}",
                    err
                );
            }
        }
    }

    let check_result = match manifest_endpoint {
        Some(url) => check_updater_with_proxy_fallback(app, url, proxy.clone()).await,
        None => Err("Invalid updater endpoint URL".to_string()),
    };

    match check_result {
        Ok(Some(update)) => {
            let version = update.version.clone();
            let notes = update
                .body
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string);
            let pub_date = update.date.map(|d| d.to_string());
            let release_url = build_release_url(&version);

            if !manual && is_version_skipped(&updater_settings, &version) {
                tracing::info!(
                    category = "Updater",
                    "Skipping update v{} per user preference",
                    version
                );
                let mut pending = manager.inner.pending.lock().await;
                *pending = None;
                let state = UpdaterStateDto {
                    status: "upToDate".to_string(),
                    current_version,
                    available: None,
                    downloaded_bytes: 0,
                    total_bytes: None,
                    last_checked_at: Some(checked_at),
                    error: None,
                    is_manual: manual,
                };
                return Ok(update_and_emit_state(app, state).await);
            }

            {
                let mut pending = manager.inner.pending.lock().await;
                *pending = Some(PendingUpdate {
                    update,
                    downloaded_bytes: None,
                });
            }

            let available = AvailableUpdateDto {
                version: version.clone(),
                notes,
                pub_date,
                release_url,
                can_in_app_install: true,
            };

            let state = UpdaterStateDto {
                status: "available".to_string(),
                current_version,
                available: Some(available),
                downloaded_bytes: 0,
                total_bytes: None,
                last_checked_at: Some(checked_at),
                error: None,
                is_manual: manual,
            };
            let emitted = update_and_emit_state(app, state).await;

            if !manual && updater_settings.auto_download {
                let app_clone = app.clone();
                tauri::async_runtime::spawn(async move {
                    if let Err(err) = run_download_update(&app_clone).await {
                        tracing::warn!(
                            category = "Updater",
                            "Automatic background update download failed: {}",
                            err
                        );
                    }
                });
            }

            Ok(emitted)
        }
        Ok(None) => {
            {
                let mut pending = manager.inner.pending.lock().await;
                *pending = None;
            }
            let state = UpdaterStateDto {
                status: "upToDate".to_string(),
                current_version,
                available: None,
                downloaded_bytes: 0,
                total_bytes: None,
                last_checked_at: Some(checked_at),
                error: None,
                is_manual: manual,
            };
            Ok(update_and_emit_state(app, state).await)
        }
        Err(updater_err) => {
            tracing::warn!(
                category = "Updater",
                "Signed updater manifest check failed ({}), checking GitHub Releases API fallback",
                updater_err
            );

            let releases_res = match cached_releases {
                Some(releases) => Ok(releases),
                None => fetch_github_releases(proxy.as_ref()).await,
            };

            match releases_res {
                Ok(releases) => {
                    // First, if a matching release actually has a `latest.json` (for example,
                    // when `releases/latest` is not set yet because all releases are pre-releases),
                    // retry `tauri-plugin-updater` against that asset when appropriate.
                    if let Some(release) =
                        select_github_release(&releases, updater_settings.include_prerelease, false)
                    {
                        let tag_clean = release.tag_name.trim().trim_start_matches(['v', 'V']);
                        if is_newer_version(&current_version, tag_clean) {
                            if !manual && is_version_skipped(&updater_settings, tag_clean) {
                                let state = UpdaterStateDto {
                                    status: "upToDate".to_string(),
                                    current_version,
                                    available: None,
                                    downloaded_bytes: 0,
                                    total_bytes: None,
                                    last_checked_at: Some(checked_at),
                                    error: None,
                                    is_manual: manual,
                                };
                                return Ok(update_and_emit_state(app, state).await);
                            }

                            let release_url = if release.html_url.trim().is_empty() {
                                build_release_url(tag_clean)
                            } else {
                                release.html_url.clone()
                            };
                            let available = AvailableUpdateDto {
                                version: tag_clean.to_string(),
                                notes: release
                                    .body
                                    .as_deref()
                                    .map(str::trim)
                                    .filter(|s| !s.is_empty())
                                    .map(str::to_string),
                                pub_date: release.published_at.clone(),
                                release_url,
                                can_in_app_install: false,
                            };
                            {
                                let mut pending = manager.inner.pending.lock().await;
                                *pending = None;
                            }
                            let state = UpdaterStateDto {
                                status: "available".to_string(),
                                current_version,
                                available: Some(available),
                                downloaded_bytes: 0,
                                total_bytes: None,
                                last_checked_at: Some(checked_at),
                                error: None,
                                is_manual: manual,
                            };
                            return Ok(update_and_emit_state(app, state).await);
                        }
                    }

                    // No newer release found on GitHub Releases.
                    {
                        let mut pending = manager.inner.pending.lock().await;
                        *pending = None;
                    }
                    let state = UpdaterStateDto {
                        status: "upToDate".to_string(),
                        current_version,
                        available: None,
                        downloaded_bytes: 0,
                        total_bytes: None,
                        last_checked_at: Some(checked_at),
                        error: None,
                        is_manual: manual,
                    };
                    Ok(update_and_emit_state(app, state).await)
                }
                Err(api_err) => {
                    let message = format!("{updater_err} ({api_err})");
                    let state = UpdaterStateDto {
                        status: "error".to_string(),
                        current_version,
                        available: previous_available,
                        downloaded_bytes: 0,
                        total_bytes: None,
                        last_checked_at: previous_last_checked.or(Some(checked_at)),
                        error: Some(message.clone()),
                        is_manual: manual,
                    };
                    update_and_emit_state(app, state).await;
                    Err(message)
                }
            }
        }
    }
}

pub(super) async fn run_download_update(app: &AppHandle) -> Result<UpdaterStateDto, String> {
    let manager = app.state::<UpdaterManager>();

    // Clone the `Update` handle if available, or return immediately if already downloaded.
    let update_to_download = {
        let state = manager.inner.state.lock().await;
        if state.status == "downloading" || state.status == "installing" {
            return Ok(state.clone());
        }
        drop(state);

        let pending = manager.inner.pending.lock().await;
        match pending.as_ref() {
            Some(entry) if entry.downloaded_bytes.is_some() => {
                let state = manager.inner.state.lock().await;
                return Ok(state.clone());
            }
            Some(entry) => entry.update.clone(),
            None => {
                return Err("No downloadable in-app update is currently available".to_string());
            }
        }
    };

    {
        let mut state = manager.inner.state.lock().await;
        state.status = "downloading".to_string();
        state.downloaded_bytes = 0;
        state.total_bytes = None;
        state.error = None;
        let snapshot = state.clone();
        let _ = app.emit("updater://state", &snapshot);
    }

    let downloaded_acc = Arc::new(AtomicU64::new(0));
    let last_emitted = Arc::new(AtomicU64::new(0));
    let total_acc = Arc::new(AtomicU64::new(0));
    let app_for_progress = app.clone();
    let downloaded_for_cb = downloaded_acc.clone();
    let last_emitted_for_cb = last_emitted.clone();
    let total_for_cb = total_acc.clone();

    let download_result = tokio::time::timeout(
        Duration::from_secs(DOWNLOAD_TIMEOUT_SECS),
        update_to_download.download(
            move |chunk_len, content_len| {
                let current =
                    downloaded_for_cb.fetch_add(chunk_len as u64, Ordering::Relaxed) + chunk_len as u64;
                if let Some(total) = content_len {
                    total_for_cb.store(total, Ordering::Relaxed);
                }
                let prev = last_emitted_for_cb.load(Ordering::Relaxed);
                let total_opt = content_len.or_else(|| {
                    let stored = total_for_cb.load(Ordering::Relaxed);
                    (stored > 0).then_some(stored)
                });
                let reached_end = total_opt.is_some_and(|t| current >= t);
                if current.saturating_sub(prev) >= PROGRESS_EMIT_MIN_BYTES || reached_end {
                    last_emitted_for_cb.store(current, Ordering::Relaxed);
                    let _ = app_for_progress.emit(
                        "updater://progress",
                        UpdaterProgressDto {
                            downloaded_bytes: current,
                            total_bytes: total_opt,
                        },
                    );
                }
            },
            || {},
        ),
    )
    .await;

    match download_result {
        Ok(Ok(bytes)) => {
            let final_size = bytes.len() as u64;
            {
                let mut pending = manager.inner.pending.lock().await;
                if let Some(entry) = pending.as_mut() {
                    entry.downloaded_bytes = Some(bytes);
                } else {
                    return Err("Update state cleared during download".to_string());
                }
            }

            let state = {
                let mut state = manager.inner.state.lock().await;
                state.status = "ready".to_string();
                state.downloaded_bytes = final_size;
                state.total_bytes = Some(final_size);
                state.error = None;
                state.clone()
            };
            let _ = app.emit("updater://state", &state);
            Ok(state)
        }
        Ok(Err(err)) => {
            let message = err.to_string();
            let state = {
                let mut state = manager.inner.state.lock().await;
                state.status = "error".to_string();
                state.error = Some(message.clone());
                state.clone()
            };
            let _ = app.emit("updater://state", &state);
            Err(message)
        }
        Err(_) => {
            let message = "Update download timed out".to_string();
            let state = {
                let mut state = manager.inner.state.lock().await;
                state.status = "error".to_string();
                state.error = Some(message.clone());
                state.clone()
            };
            let _ = app.emit("updater://state", &state);
            Err(message)
        }
    }
}

pub(super) async fn run_install_and_restart(app: &AppHandle) -> Result<(), String> {
    let manager = app.state::<UpdaterManager>();

    // Ensure bytes are downloaded before installing.
    let needs_download = {
        let pending = manager.inner.pending.lock().await;
        match pending.as_ref() {
            Some(entry) => entry.downloaded_bytes.is_none(),
            None => return Err("No pending update to install".to_string()),
        }
    };
    if needs_download {
        run_download_update(app).await?;
    }

    let (update, bytes) = {
        let mut pending = manager.inner.pending.lock().await;
        let Some(entry) = pending.take() else {
            return Err("No pending update to install".to_string());
        };
        let Some(bytes) = entry.downloaded_bytes else {
            *pending = Some(entry);
            return Err("Update package has not been downloaded yet".to_string());
        };
        (entry.update, bytes)
    };

    {
        let mut state = manager.inner.state.lock().await;
        state.status = "installing".to_string();
        state.error = None;
        let snapshot = state.clone();
        let _ = app.emit("updater://state", &snapshot);
    }

    // Always cleanly stop sing-box and disable OS system proxy before replacing binaries or launching installer.
    if let Some(singbox) = app.try_state::<SingboxManager>() {
        tracing::info!(
            category = "Updater",
            "Shutting down sing-box and system proxy before installing update v{}",
            update.version
        );
        singbox.shutdown().await;
    }

    if let Err(err) = update.install(bytes) {
        let message = err.to_string();
        let state = {
            let mut state = manager.inner.state.lock().await;
            state.status = "error".to_string();
            state.error = Some(message.clone());
            state.clone()
        };
        let _ = app.emit("updater://state", &state);
        return Err(message);
    }

    tracing::info!(
        category = "Updater",
        "Update v{} installed successfully; restarting application",
        update.version
    );
    app.restart();
}

pub fn spawn_background_checker(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(STARTUP_CHECK_DELAY_SECS)).await;

        loop {
            let should_check = app
                .try_state::<SettingsManager>()
                .map(|s| load_updater_settings(&s).auto_check)
                .unwrap_or(true);

            if should_check {
                if let Err(err) = run_check_for_updates(&app, false).await {
                    tracing::debug!(
                        category = "Updater",
                        "Background update check did not succeed: {}",
                        err
                    );
                }
            }

            tokio::time::sleep(Duration::from_secs(BACKGROUND_CHECK_INTERVAL_SECS)).await;
        }
    });
}

pub fn trigger_tray_update_check(app: AppHandle) {
    tray::show_main_window(&app);
    let _ = app.emit("updater://open-modal", ());
    tauri::async_runtime::spawn(async move {
        if let Err(err) = run_check_for_updates(&app, true).await {
            tracing::warn!(
                category = "Updater",
                "Tray-initiated update check failed: {}",
                err
            );
        }
    });
}

