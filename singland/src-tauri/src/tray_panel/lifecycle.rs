#[allow(unused_imports)]
use super::*;

/// Handles a right-click release on the tray icon when `TrayMenuStyle::Panel` is active.
pub fn toggle_panel_at(app: &AppHandle, rect: Rect, position: PhysicalPosition<f64>) {
    let now = Instant::now();
    let should_close = app
        .try_state::<TrayPanelManager>()
        .and_then(|m| {
            m.inner.lock().ok().map(|g| {
                let panel_visible = g.visible && g.active_kind == Some(FlyoutKind::Panel);
                was_panel_open_at_press(
                    panel_visible,
                    g.last_panel_dismissed_at,
                    g.last_right_down_at,
                    now,
                )
            })
        })
        .unwrap_or(false);

    if should_close {
        hide_panel(app);
        return;
    }

    let anchor = resolve_anchor(app, &rect, position);
    let was_already_panel_ready = match app.try_state::<TrayPanelManager>() {
        Some(mgr) => match mgr.inner.lock() {
            Ok(mut guard) => {
                // Cancel any hover timer / live card metrics loop immediately.
                guard.hover_active = false;
                guard.hover_generation = guard.hover_generation.wrapping_add(1);
                guard.metrics_generation = guard.metrics_generation.wrapping_add(1);
                guard.last_anchor = Some(anchor);
                guard.idle_generation = guard.idle_generation.wrapping_add(1);

                let switching_from_card = guard.desired_view_mode == FlyoutKind::Card
                    || guard.active_kind == Some(FlyoutKind::Card);
                guard.desired_view_mode = FlyoutKind::Panel;

                let has_window = app.get_webview_window(TRAY_PANEL_LABEL).is_some();
                let ready_now = guard.ready && has_window && !switching_from_card;
                if switching_from_card {
                    // Wait for the frontend to lay out the 360px panel before revealing.
                    guard.visible = false;
                    guard.active_kind = None;
                }
                guard.pending_kind = if ready_now {
                    None
                } else {
                    Some(FlyoutKind::Panel)
                };
                ready_now
            }
            Err(_) => false,
        },
        None => false,
    };

    tray::trigger_tray_nodes_refresh(app);

    let app_clone = app.clone();
    let _ = app.run_on_main_thread(move || match ensure_panel_window(&app_clone) {
        Ok(win) => {
            #[cfg(target_os = "windows")]
            if !was_already_panel_ready {
                crate::tray_panel_win::set_window_alpha(&win, Some(0));
            }
            let snapshot = build_panel_state(&app_clone);
            let _ = win.emit(TRAY_PANEL_STATE_EVENT, snapshot);
            let _ = win.emit(TRAY_PANEL_SHOWN_EVENT, FlyoutKind::Panel.as_str());
            if was_already_panel_ready {
                reveal_flyout(&app_clone, &win, FlyoutKind::Panel, anchor);
            }
        }
        Err(err) => {
            tracing::error!(
                category = "TrayPanel",
                "Failed to open tray panel window: {}",
                err
            );
            if let Some(mgr) = app_clone.try_state::<TrayPanelManager>() {
                if let Ok(mut guard) = mgr.inner.lock() {
                    guard.pending_kind = None;
                }
            }
        }
    });
}

pub(super) fn compute_flyout_geometry(
    kind: FlyoutKind,
    anchor: TrayAnchor,
    desired_height_logical: f64,
) -> (i32, i32, i32, i32) {
    let scale = anchor.scale.max(1.0);
    let gap_phys = (PANEL_GAP_LOGICAL * scale).round() as i32;
    let (min_h, max_h) = kind.height_bounds();
    let max_h_logical = (anchor.max_height(gap_phys) as f64 / scale)
        .min(max_h)
        .max(min_h);
    let clamped_h_logical = desired_height_logical.clamp(min_h, max_h_logical);

    let phys_w = (kind.width_logical() * scale).round() as i32;
    let phys_h = (clamped_h_logical * scale).round() as i32;
    let (x, y) = anchor.place(phys_w, phys_h, gap_phys);
    (x, y, phys_w, phys_h)
}

pub(super) fn reveal_flyout(
    app: &AppHandle,
    window: &WebviewWindow,
    kind: FlyoutKind,
    anchor: TrayAnchor,
) {
    let is_card = kind == FlyoutKind::Card;
    let passive = is_card || anchor.overflow.is_some();

    let (height_logical, fade_gen) = match app.try_state::<TrayPanelManager>() {
        Some(mgr) => match mgr.inner.lock() {
            Ok(mut guard) => {
                guard.visible = true;
                guard.active_kind = Some(kind);
                guard.pending_kind = None;
                guard.passive = passive;
                guard.fade_generation = guard.fade_generation.wrapping_add(1);
                (guard.height_for(kind), guard.fade_generation)
            }
            Err(_) => (PANEL_DEFAULT_HEIGHT_LOGICAL, 0),
        },
        None => (PANEL_DEFAULT_HEIGHT_LOGICAL, 0),
    };

    let (x, y, phys_w, phys_h) = compute_flyout_geometry(kind, anchor, height_logical);

    #[cfg(target_os = "windows")]
    {
        let dark = resolved_is_dark(app);
        crate::tray_panel_win::apply_dark_mode(window, dark);
        crate::tray_panel_win::set_passive(passive);
        crate::tray_panel_win::set_no_activate(window, is_card);

        let animate = crate::tray_panel_win::animations_enabled();
        if animate {
            crate::tray_panel_win::set_window_alpha(window, Some(0));
            crate::tray_panel_win::place_and_show_noactivate(window, x, y, phys_w, phys_h);
            spawn_windows_fade_in(app.clone(), fade_gen);
        } else {
            crate::tray_panel_win::set_window_alpha(window, None);
            crate::tray_panel_win::place_and_show_noactivate(window, x, y, phys_w, phys_h);
        }

        if is_card {
            crate::tray_panel_win::clear_dismiss_hook();
        } else if let Some(ov) = anchor.overflow {
            crate::tray_panel_win::watch_foreground_dismiss(window, ov.window);
        } else {
            crate::tray_panel_win::clear_dismiss_hook();
            crate::tray_panel_win::activate_window(window);
            let _ = window.set_focus();
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = fade_gen;
        let _ = window.set_size(PhysicalSize::new(phys_w.max(1) as u32, phys_h.max(1) as u32));
        let _ = window.set_position(PhysicalPosition::new(x, y));
        let _ = window.show();
        if !is_card {
            let _ = window.set_focus();
        }
    }
}

#[cfg(target_os = "windows")]
pub(super) fn spawn_windows_fade_in(app: AppHandle, generation: u64) {
    tauri::async_runtime::spawn(async move {
        const STEPS: u32 = 8;
        const STEP_MS: u64 = 14;
        for step in 1..=STEPS {
            tokio::time::sleep(Duration::from_millis(STEP_MS)).await;
            let still_active = app
                .try_state::<TrayPanelManager>()
                .and_then(|m| {
                    m.inner
                        .lock()
                        .ok()
                        .map(|g| g.visible && g.fade_generation == generation)
                })
                .unwrap_or(false);
            if !still_active {
                return;
            }
            let t = f32::from(step as u16) / f32::from(STEPS as u16);
            let eased = 1.0 - (1.0 - t).powi(3);
            let alpha = if step == STEPS {
                None
            } else {
                Some((eased * 255.0).round() as u8)
            };
            let app_step = app.clone();
            let _ = app.run_on_main_thread(move || {
                if let Some(win) = app_step.get_webview_window(TRAY_PANEL_LABEL) {
                    crate::tray_panel_win::set_window_alpha(&win, alpha);
                }
            });
        }
    });
}

pub(super) fn reposition_visible_flyout(app: &AppHandle, kind: FlyoutKind, height_logical: f64) {
    let anchor = app.try_state::<TrayPanelManager>().and_then(|m| {
        m.inner.lock().ok().and_then(|g| {
            if g.visible && g.active_kind == Some(kind) {
                g.last_anchor
            } else {
                None
            }
        })
    });
    let Some(anchor) = anchor else {
        return;
    };
    let (x, y, phys_w, phys_h) = compute_flyout_geometry(kind, anchor, height_logical);
    let app_clone = app.clone();
    let _ = app.run_on_main_thread(move || {
        let Some(win) = app_clone.get_webview_window(TRAY_PANEL_LABEL) else {
            return;
        };
        #[cfg(target_os = "windows")]
        crate::tray_panel_win::place_and_show_noactivate(&win, x, y, phys_w, phys_h);
        #[cfg(not(target_os = "windows"))]
        {
            let _ = win.set_size(PhysicalSize::new(phys_w.max(1) as u32, phys_h.max(1) as u32));
            let _ = win.set_position(PhysicalPosition::new(x, y));
        }
    });
}

pub fn hide_panel(app: &AppHandle) {
    hide_panel_internal(app, true);
}

pub(super) fn hide_panel_internal(app: &AppHandle, cancel_hover: bool) {
    let was_open = if let Some(mgr) = app.try_state::<TrayPanelManager>() {
        if let Ok(mut guard) = mgr.inner.lock() {
            let open = guard.visible || guard.pending_kind.is_some();
            let was_panel = guard.active_kind == Some(FlyoutKind::Panel)
                || guard.pending_kind == Some(FlyoutKind::Panel);
            guard.visible = false;
            guard.active_kind = None;
            guard.pending_kind = None;
            guard.passive = false;
            guard.fade_generation = guard.fade_generation.wrapping_add(1);
            guard.metrics_generation = guard.metrics_generation.wrapping_add(1);
            if cancel_hover {
                guard.hover_active = false;
                guard.hover_generation = guard.hover_generation.wrapping_add(1);
            }
            if open && was_panel {
                guard.last_panel_dismissed_at = Some(Instant::now());
            }
            open
        } else {
            false
        }
    } else {
        false
    };

    #[cfg(target_os = "windows")]
    {
        crate::tray_panel_win::clear_dismiss_hook();
        crate::tray_panel_win::set_passive(false);
    }

    let app_clone = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(win) = app_clone.get_webview_window(TRAY_PANEL_LABEL) {
            #[cfg(target_os = "windows")]
            {
                crate::tray_panel_win::set_window_alpha(&win, Some(0));
                crate::tray_panel_win::hide_window_noactivate(&win);
            }
            #[cfg(not(target_os = "windows"))]
            {
                let _ = win.hide();
            }
        }
    });

    if was_open {
        schedule_idle_destroy(app);
    }
}

/// Destroys the tray flyout window immediately (e.g. when both custom modes
/// are disabled or after the hidden idle timeout).
pub fn destroy_panel(app: &AppHandle) {
    hide_panel(app);
    let app_clone = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(win) = app_clone.get_webview_window(TRAY_PANEL_LABEL) {
            let _ = win.destroy();
        }
    });
}

pub(super) fn schedule_idle_destroy(app: &AppHandle) {
    let generation = match app.try_state::<TrayPanelManager>() {
        Some(mgr) => match mgr.inner.lock() {
            Ok(mut guard) => {
                guard.idle_generation = guard.idle_generation.wrapping_add(1);
                guard.idle_generation
            }
            Err(_) => return,
        },
        None => return,
    };

    let app_clone = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(IDLE_DESTROY_DELAY).await;
        let should_destroy = app_clone
            .try_state::<TrayPanelManager>()
            .and_then(|m| {
                m.inner.lock().ok().map(|g| {
                    !g.visible
                        && g.pending_kind.is_none()
                        && !g.hover_active
                        && g.idle_generation == generation
                })
            })
            .unwrap_or(false);
        if should_destroy {
            destroy_panel(&app_clone);
        }
    });
}

