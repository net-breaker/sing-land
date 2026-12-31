#[allow(unused_imports)]
use super::*;

pub(super) fn ensure_panel_window(app: &AppHandle) -> Result<WebviewWindow, String> {
    if let Some(existing) = app.get_webview_window(TRAY_PANEL_LABEL) {
        return Ok(existing);
    }

    let (initial_width, initial_height) = app
        .try_state::<TrayPanelManager>()
        .and_then(|m| {
            m.inner.lock().ok().map(|g| {
                let kind = g.desired_view_mode;
                (kind.width_logical(), g.height_for(kind))
            })
        })
        .unwrap_or((PANEL_WIDTH_LOGICAL, PANEL_DEFAULT_HEIGHT_LOGICAL));

    let url = panel_window_url()?;
    let dark = resolved_is_dark(app);
    let bg = if dark {
        tauri::window::Color(25, 26, 32, 255)
    } else {
        tauri::window::Color(242, 242, 245, 255)
    };

    let window = WebviewWindowBuilder::new(app, TRAY_PANEL_LABEL, url)
        .title("Singland Tray")
        .inner_size(initial_width, initial_height)
        .decorations(false)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .visible(false)
        .shadow(true)
        .background_color(bg)
        .build()
        .map_err(|e| e.to_string())?;

    #[cfg(target_os = "windows")]
    {
        crate::tray_panel_win::install_flyout_window(app, &window, dark);
        crate::tray_panel_win::set_window_alpha(&window, Some(0));
    }

    let app_for_event = app.clone();
    window.on_window_event(move |event| match event {
        WindowEvent::Focused(false) => {
            let should_hide = app_for_event
                .try_state::<TrayPanelManager>()
                .and_then(|m| {
                    m.inner.lock().ok().map(|g| {
                        g.visible && g.active_kind == Some(FlyoutKind::Panel) && !g.passive
                    })
                })
                .unwrap_or(false);
            if should_hide {
                hide_panel(&app_for_event);
            }
        }
        WindowEvent::CloseRequested { api, .. } => {
            api.prevent_close();
            hide_panel(&app_for_event);
        }
        WindowEvent::Destroyed => {
            #[cfg(target_os = "windows")]
            crate::tray_panel_win::clear_dismiss_hook();
            if let Some(mgr) = app_for_event.try_state::<TrayPanelManager>() {
                if let Ok(mut guard) = mgr.inner.lock() {
                    guard.visible = false;
                    guard.active_kind = None;
                    guard.pending_kind = None;
                    guard.passive = false;
                    guard.ready = false;
                    guard.hover_active = false;
                    guard.hover_generation = guard.hover_generation.wrapping_add(1);
                    guard.metrics_generation = guard.metrics_generation.wrapping_add(1);
                    guard.live_metrics = None;
                }
            }
        }
        _ => {}
    });

    Ok(window)
}

/// Lazily pre-warms the hidden tray flyout window when the pointer hovers the
/// tray icon, throttled so rapid mouse motion never spams creation checks.
pub fn warm_panel(app: &AppHandle) {
    if !any_flyout_enabled(app) {
        return;
    }
    if app.get_webview_window(TRAY_PANEL_LABEL).is_some() {
        return;
    }
    let should_warm = app
        .try_state::<TrayPanelManager>()
        .and_then(|m| {
            m.inner.lock().ok().map(|mut g| {
                if g.last_warm_at.is_some_and(|t| t.elapsed() < WARM_THROTTLE) {
                    return false;
                }
                g.last_warm_at = Some(Instant::now());
                true
            })
        })
        .unwrap_or(false);

    if should_warm {
        let app_clone = app.clone();
        let _ = app.run_on_main_thread(move || {
            if let Err(err) = ensure_panel_window(&app_clone) {
                tracing::warn!(category = "TrayPanel", "Failed to warm tray panel: {}", err);
            } else {
                schedule_idle_destroy(&app_clone);
            }
        });
    }
}

/// Records the timestamp of a right mouse button press on the tray icon.
pub fn record_right_button_down(app: &AppHandle) {
    if let Some(mgr) = app.try_state::<TrayPanelManager>() {
        if let Ok(mut guard) = mgr.inner.lock() {
            guard.last_right_down_at = Some(Instant::now());
        }
    }
}

pub(super) fn rect_to_physical_bounds(rect: &Rect, fallback_pos: PhysicalPosition<f64>) -> [i32; 4] {
    let (x, y) = match rect.position {
        tauri::Position::Physical(p) => (p.x, p.y),
        tauri::Position::Logical(p) => (p.x.round() as i32, p.y.round() as i32),
    };
    let (w, h) = match rect.size {
        tauri::Size::Physical(s) => (s.width as i32, s.height as i32),
        tauri::Size::Logical(s) => (s.width.round() as i32, s.height.round() as i32),
    };
    if w > 0 && h > 0 {
        [x, y, x + w, y + h]
    } else {
        let px = fallback_pos.x.round() as i32;
        let py = fallback_pos.y.round() as i32;
        [px, py, px + 1, py + 1]
    }
}

pub(super) fn resolve_anchor(
    app: &AppHandle,
    rect: &Rect,
    click_pos: PhysicalPosition<f64>,
) -> TrayAnchor {
    let icon = rect_to_physical_bounds(rect, click_pos);

    #[cfg(target_os = "windows")]
    {
        let _ = app;
        return crate::tray_panel_win::anchor_from_icon_rect(icon);
    }

    #[cfg(not(target_os = "windows"))]
    {
        let cx = (icon[0] + icon[2]) / 2;
        let cy = (icon[1] + icon[3]) / 2;

        let monitors = app.available_monitors().ok().unwrap_or_default();
        let chosen = monitors
            .iter()
            .find(|m| {
                let pos = m.position();
                let size = m.size();
                cx >= pos.x
                    && cx < pos.x + size.width as i32
                    && cy >= pos.y
                    && cy < pos.y + size.height as i32
            })
            .cloned()
            .or_else(|| app.primary_monitor().ok().flatten());

        if let Some(m) = chosen {
            let pos = m.position();
            let size = m.size();
            let scale = m.scale_factor().max(1.0);
            let mon = [
                pos.x,
                pos.y,
                pos.x + size.width as i32,
                pos.y + size.height as i32,
            ];
            let wa = m.work_area();
            let work = [
                wa.position.x,
                wa.position.y,
                wa.position.x + wa.size.width as i32,
                wa.position.y + wa.size.height as i32,
            ];
            TrayAnchor {
                icon,
                work,
                monitor: mon,
                scale,
                overflow: None,
            }
        } else {
            TrayAnchor {
                icon,
                work: [0, 28, 1440, 900],
                monitor: [0, 0, 1440, 900],
                scale: 1.0,
                overflow: None,
            }
        }
    }
}

