#[allow(unused_imports)]
use super::*;

/// Starts a hover dwell timer when the pointer enters the tray icon.
pub fn on_tray_hover_enter(app: &AppHandle, rect: Rect, position: PhysicalPosition<f64>) {
    warm_panel(app);
    if !current_tray_hover_card(app) {
        return;
    }

    let anchor = resolve_anchor(app, &rect, position);

    let hover_gen = match app.try_state::<TrayPanelManager>() {
        Some(mgr) => match mgr.inner.lock() {
            Ok(mut guard) => {
                // Never replace an active or pending Quick Panel.
                if (guard.visible && guard.active_kind == Some(FlyoutKind::Panel))
                    || guard.pending_kind == Some(FlyoutKind::Panel)
                {
                    return;
                }
                guard.hover_anchor = Some(anchor);
                if guard.visible && guard.active_kind == Some(FlyoutKind::Card) {
                    guard.last_anchor = Some(anchor);
                    return;
                }
                if guard.hover_active {
                    // Already waiting for dwell timer — keep original schedule.
                    return;
                }
                guard.hover_active = true;
                guard.hover_generation = guard.hover_generation.wrapping_add(1);
                guard.hover_generation
            }
            Err(_) => return,
        },
        None => return,
    };

    let app_clone = app.clone();
    tauri::async_runtime::spawn(async move {
        // Sample a fast baseline snapshot during the dwell delay so the card
        // can show instant download/upload speed on its very first frame.
        let baseline = sample_connections_raw(&app_clone).await;

        tokio::time::sleep(HOVER_DWELL_DELAY).await;

        let anchor_opt = app_clone.try_state::<TrayPanelManager>().and_then(|m| {
            m.inner.lock().ok().and_then(|g| {
                let panel_active = (g.visible && g.active_kind == Some(FlyoutKind::Panel))
                    || g.pending_kind == Some(FlyoutKind::Panel);
                if g.hover_active && g.hover_generation == hover_gen && !panel_active {
                    g.hover_anchor
                } else {
                    None
                }
            })
        });
        let Some(anchor) = anchor_opt else {
            return;
        };

        #[cfg(target_os = "windows")]
        {
            if !is_cursor_inside_icon(&anchor) {
                cancel_hover_state(&app_clone, hover_gen);
                return;
            }
        }

        // Compute immediate live metrics from baseline + current sample.
        let latest = sample_connections_raw(&app_clone).await;
        let initial_metrics = match (&baseline, &latest) {
            (Some((prev_sample, _)), Some((curr_sample, snap))) => Some(TrayLiveMetricsDto {
                download_speed: compute_speed_bps(
                    prev_sample.download_total,
                    curr_sample.download_total,
                    curr_sample.at.saturating_duration_since(prev_sample.at),
                ),
                upload_speed: compute_speed_bps(
                    prev_sample.upload_total,
                    curr_sample.upload_total,
                    curr_sample.at.saturating_duration_since(prev_sample.at),
                ),
                download_total: snap.download_total,
                upload_total: snap.upload_total,
                active_connections: snap.connections.len(),
                memory_bytes: snap.memory,
            }),
            (_, Some((_, snap))) => Some(TrayLiveMetricsDto {
                download_speed: 0,
                upload_speed: 0,
                download_total: snap.download_total,
                upload_total: snap.upload_total,
                active_connections: snap.connections.len(),
                memory_bytes: snap.memory,
            }),
            _ => None,
        };

        // Re-check after async fetch in case cursor left or panel opened.
        let still_valid = app_clone
            .try_state::<TrayPanelManager>()
            .and_then(|m| {
                m.inner.lock().ok().map(|g| {
                    let panel_active = (g.visible && g.active_kind == Some(FlyoutKind::Panel))
                        || g.pending_kind == Some(FlyoutKind::Panel);
                    g.hover_active && g.hover_generation == hover_gen && !panel_active
                })
            })
            .unwrap_or(false);
        if !still_valid {
            return;
        }

        open_hover_card(&app_clone, anchor, initial_metrics, latest.map(|(s, _)| s));
    });
}

/// Keeps the hover anchor fresh on pointer move; also triggers hover entry if
/// the pointer moved into the icon after a panel dismissed.
pub fn on_tray_hover_move(app: &AppHandle, rect: Rect, position: PhysicalPosition<f64>) {
    if !current_tray_hover_card(app) {
        return;
    }
    let needs_enter = app
        .try_state::<TrayPanelManager>()
        .and_then(|m| {
            m.inner.lock().ok().map(|g| {
                !g.hover_active
                    && !(g.visible && g.active_kind == Some(FlyoutKind::Card))
                    && !(g.visible && g.active_kind == Some(FlyoutKind::Panel))
                    && g.pending_kind != Some(FlyoutKind::Panel)
            })
        })
        .unwrap_or(false);

    if needs_enter {
        on_tray_hover_enter(app, rect, position);
    } else if let Some(mgr) = app.try_state::<TrayPanelManager>() {
        let anchor = resolve_anchor(app, &rect, position);
        if let Ok(mut guard) = mgr.inner.lock() {
            guard.hover_anchor = Some(anchor);
        }
    }
}

/// Cancels any pending hover timer and hides the hover card when the pointer
/// leaves the tray icon (never dismisses an open Quick Panel).
pub fn on_tray_hover_leave(app: &AppHandle) {
    let should_hide_card = match app.try_state::<TrayPanelManager>() {
        Some(mgr) => match mgr.inner.lock() {
            Ok(mut guard) => {
                guard.hover_active = false;
                guard.hover_generation = guard.hover_generation.wrapping_add(1);
                let is_card = (guard.visible && guard.active_kind == Some(FlyoutKind::Card))
                    || guard.pending_kind == Some(FlyoutKind::Card);
                if is_card {
                    guard.metrics_generation = guard.metrics_generation.wrapping_add(1);
                }
                is_card
            }
            Err(_) => false,
        },
        None => false,
    };

    if should_hide_card {
        hide_panel_internal(app, false);
    }
}

#[cfg(target_os = "windows")]
pub(super) fn is_cursor_inside_icon(anchor: &TrayAnchor) -> bool {
    let Some((cx, cy)) = crate::tray_panel_win::cursor_position() else {
        return false;
    };
    let [left, top, right, bottom] = anchor.icon;
    cx >= left - HOVER_CURSOR_SLOP_PX
        && cx <= right + HOVER_CURSOR_SLOP_PX
        && cy >= top - HOVER_CURSOR_SLOP_PX
        && cy <= bottom + HOVER_CURSOR_SLOP_PX
}

#[cfg(target_os = "windows")]
pub(super) fn cancel_hover_state(app: &AppHandle, expected_gen: u64) {
    if let Some(mgr) = app.try_state::<TrayPanelManager>() {
        if let Ok(mut guard) = mgr.inner.lock() {
            if guard.hover_generation == expected_gen {
                guard.hover_active = false;
            }
        }
    }
}

pub(super) async fn sample_connections_raw(
    app: &AppHandle,
) -> Option<(TrafficSample, connections::ConnectionsSnapshotDto)> {
    let is_running = app
        .try_state::<TrayState>()
        .map(|s| s.core_status_snapshot() == "running")
        .unwrap_or(false);
    if !is_running {
        return None;
    }
    let manager = app.try_state::<SingboxManager>()?;
    let snap = connections::fetch_connections_snapshot(&manager).await.ok()?;
    let sample = TrafficSample {
        download_total: snap.download_total,
        upload_total: snap.upload_total,
        at: Instant::now(),
    };
    Some((sample, snap))
}

pub(super) fn open_hover_card(
    app: &AppHandle,
    anchor: TrayAnchor,
    initial_metrics: Option<TrayLiveMetricsDto>,
    initial_sample: Option<TrafficSample>,
) {
    let metrics_gen = match app.try_state::<TrayPanelManager>() {
        Some(mgr) => match mgr.inner.lock() {
            Ok(mut guard) => {
                if (guard.visible && guard.active_kind == Some(FlyoutKind::Panel))
                    || guard.pending_kind == Some(FlyoutKind::Panel)
                {
                    return;
                }
                guard.last_anchor = Some(anchor);
                guard.desired_view_mode = FlyoutKind::Card;
                guard.pending_kind = Some(FlyoutKind::Card);
                guard.live_metrics = initial_metrics;
                guard.idle_generation = guard.idle_generation.wrapping_add(1);
                guard.metrics_generation = guard.metrics_generation.wrapping_add(1);
                guard.metrics_generation
            }
            Err(_) => return,
        },
        None => return,
    };

    tray::trigger_tray_nodes_refresh(app);

    let app_clone = app.clone();
    let _ = app.run_on_main_thread(move || match ensure_panel_window(&app_clone) {
        Ok(win) => {
            let snapshot = build_panel_state(&app_clone);
            let _ = win.emit(TRAY_PANEL_STATE_EVENT, snapshot);
            let _ = win.emit(TRAY_PANEL_SHOWN_EVENT, FlyoutKind::Card.as_str());
        }
        Err(err) => {
            tracing::warn!(category = "TrayPanel", "Failed to open hover card: {}", err);
            if let Some(mgr) = app_clone.try_state::<TrayPanelManager>() {
                if let Ok(mut guard) = mgr.inner.lock() {
                    if guard.pending_kind == Some(FlyoutKind::Card) {
                        guard.pending_kind = None;
                    }
                }
            }
        }
    });

    spawn_card_live_metrics_loop(app.clone(), metrics_gen, initial_sample);

    #[cfg(target_os = "windows")]
    spawn_windows_hover_cursor_guard(app.clone(), metrics_gen, anchor);
}

pub(super) fn spawn_card_live_metrics_loop(
    app: AppHandle,
    generation: u64,
    mut prev: Option<TrafficSample>,
) {
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(LIVE_METRICS_INTERVAL).await;

            let still_card = app
                .try_state::<TrayPanelManager>()
                .and_then(|m| {
                    m.inner.lock().ok().map(|g| {
                        g.metrics_generation == generation
                            && (g.active_kind == Some(FlyoutKind::Card)
                                || g.pending_kind == Some(FlyoutKind::Card))
                    })
                })
                .unwrap_or(false);
            if !still_card {
                return;
            }

            if let Some((curr_sample, snap)) = sample_connections_raw(&app).await {
                let (dl_speed, ul_speed) = match &prev {
                    Some(p) => {
                        let dt = curr_sample.at.saturating_duration_since(p.at);
                        (
                            compute_speed_bps(p.download_total, curr_sample.download_total, dt),
                            compute_speed_bps(p.upload_total, curr_sample.upload_total, dt),
                        )
                    }
                    None => (0, 0),
                };
                prev = Some(curr_sample);

                let next_metrics = TrayLiveMetricsDto {
                    download_speed: dl_speed,
                    upload_speed: ul_speed,
                    download_total: snap.download_total,
                    upload_total: snap.upload_total,
                    active_connections: snap.connections.len(),
                    memory_bytes: snap.memory,
                };

                let updated = app
                    .try_state::<TrayPanelManager>()
                    .and_then(|m| {
                        m.inner.lock().ok().map(|mut g| {
                            if g.metrics_generation == generation {
                                g.live_metrics = Some(next_metrics);
                                true
                            } else {
                                false
                            }
                        })
                    })
                    .unwrap_or(false);
                if updated {
                    notify_panel_state_changed(&app);
                }
            } else {
                prev = None;
            }
        }
    });
}

#[cfg(target_os = "windows")]
pub(super) fn spawn_windows_hover_cursor_guard(app: AppHandle, generation: u64, anchor: TrayAnchor) {
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(HOVER_CURSOR_POLL_INTERVAL).await;
            let active_anchor = app.try_state::<TrayPanelManager>().and_then(|m| {
                m.inner.lock().ok().and_then(|g| {
                    if g.metrics_generation == generation
                        && (g.active_kind == Some(FlyoutKind::Card)
                            || g.pending_kind == Some(FlyoutKind::Card))
                    {
                        Some(g.hover_anchor.unwrap_or(anchor))
                    } else {
                        None
                    }
                })
            });
            let Some(current_anchor) = active_anchor else {
                return;
            };
            if !is_cursor_inside_icon(&current_anchor) {
                on_tray_hover_leave(&app);
                return;
            }
        }
    });
}

