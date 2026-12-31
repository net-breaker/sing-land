#[allow(unused_imports)]
use super::*;

/// Computes bytes-per-second from two cumulative byte counters, guarding
/// against counter resets and sub-50ms sample jitter.
pub(super) fn compute_speed_bps(prev_bytes: u64, next_bytes: u64, elapsed: Duration) -> u64 {
    let secs = elapsed.as_secs_f64();
    if secs < 0.05 || next_bytes <= prev_bytes {
        return 0;
    }
    ((next_bytes - prev_bytes) as f64 / secs).round() as u64
}

/// Decides whether the **Quick Panel** was open when the right-click gesture
/// started, matching Argus's `open_at_press` debounce. Note that a visible
/// **Hover Card** never counts as an open panel — right-clicking while the
/// hover card is showing smoothly upgrades to the Quick Panel instead.
pub(super) fn was_panel_open_at_press(
    panel_visible: bool,
    panel_dismissed: Option<Instant>,
    press: Option<Instant>,
    now: Instant,
) -> bool {
    if panel_visible {
        return true;
    }
    let Some(dismissed) = panel_dismissed else {
        return false;
    };
    match press.filter(|p| now.saturating_duration_since(*p) < PRESS_SPAN) {
        Some(press) => dismissed + PRESS_SLACK >= press,
        None => now.saturating_duration_since(dismissed) < UNPRESSED_SLACK,
    }
}

pub(super) fn current_theme_preference(app: &AppHandle) -> String {
    app.try_state::<SettingsManager>()
        .and_then(|s| s.get_string("theme"))
        .map(|t| {
            let trimmed = t.trim().to_ascii_lowercase();
            if trimmed == "light" || trimmed == "dark" {
                trimmed
            } else {
                "system".to_string()
            }
        })
        .unwrap_or_else(|| "system".to_string())
}

pub(super) fn resolved_is_dark(app: &AppHandle) -> bool {
    match current_theme_preference(app).as_str() {
        "dark" => true,
        "light" => false,
        _ => {
            #[cfg(target_os = "windows")]
            {
                crate::tray_panel_win::system_uses_dark_theme()
            }
            #[cfg(not(target_os = "windows"))]
            {
                false
            }
        }
    }
}

pub(super) fn panel_window_url() -> Result<WebviewUrl, String> {
    if cfg!(debug_assertions) {
        let dev_url = std::env::var("SINGLAND_TRAY_PANEL_URL")
            .unwrap_or_else(|_| "http://localhost:8030".to_string());
        let parsed = url::Url::parse(&dev_url).map_err(|e| e.to_string())?;
        Ok(WebviewUrl::External(parsed))
    } else {
        Ok(WebviewUrl::App("tray-panel/index.html".into()))
    }
}

pub fn build_panel_state(app: &AppHandle) -> TrayPanelStateDto {
    let locale = app
        .try_state::<I18nState>()
        .map(|s| s.current())
        .unwrap_or(Locale::En);
    let theme = current_theme_preference(app);
    let version = app
        .try_state::<AppConfig>()
        .map(|c| c.version.clone())
        .unwrap_or_default();
    let proxy = app
        .try_state::<SettingsManager>()
        .map(|s| load_proxy_settings(&s))
        .unwrap_or_default();
    let menu_style = current_tray_menu_style(app);

    let (view_mode, live_metrics) = app
        .try_state::<TrayPanelManager>()
        .and_then(|m| {
            m.inner
                .lock()
                .ok()
                .map(|g| (g.desired_view_mode, g.live_metrics))
        })
        .unwrap_or((FlyoutKind::Panel, None));

    let (core_status, groups) = match app.try_state::<TrayState>() {
        Some(state) => {
            let status = state.core_status_snapshot();
            let full_groups = state
                .all_selector_groups(&proxy.mode)
                .into_iter()
                .map(|g| TrayPanelGroupItem {
                    name: g.name,
                    now: g.now,
                    nodes: g
                        .nodes
                        .into_iter()
                        .map(|n| TrayPanelNodeItem {
                            name: n.name,
                            delay_ms: n.delay_ms,
                            delay_tested: n.delay_tested,
                        })
                        .collect(),
                })
                .collect();
            (status, full_groups)
        }
        None => ("stopped".to_string(), Vec::new()),
    };

    let effective_metrics = if core_status == "running" {
        live_metrics
    } else {
        None
    };

    let (saved_profiles, selected_id) = match app.try_state::<SettingsManager>() {
        Some(settings) => (
            singbox::list_saved_profiles(&settings),
            settings.get_string("profile.selected"),
        ),
        None => (Vec::new(), None),
    };

    let profiles = saved_profiles
        .into_iter()
        .map(|p| {
            let selected = selected_id.as_deref() == Some(p.id.as_str());
            TrayPanelProfileItem {
                id: p.id,
                name: p.name,
                selected,
            }
        })
        .collect();

    let preferred_shell = app
        .try_state::<SettingsManager>()
        .map(|s| dev_tools::load_preferred_shell(&s))
        .unwrap_or_else(dev_tools::TerminalShell::default_for_os);
    let shell = preferred_shell.as_str().to_string();
    let shell_label = preferred_shell.display_label().to_string();

    TrayPanelStateDto {
        view_mode: view_mode.as_str().to_string(),
        menu_style: menu_style.as_str().to_string(),
        locale: locale.as_code().to_string(),
        theme,
        version,
        core_status,
        proxy_mode: proxy.mode,
        proxy_port: proxy.port,
        system_proxy: proxy.system_proxy,
        tun_enabled: proxy.tun.enabled,
        shell,
        shell_label,
        profiles,
        groups,
        live_metrics: effective_metrics,
    }
}

/// Pushes a single progressive node delay measurement to the tray flyout.
pub fn notify_panel_delay_result(app: &AppHandle, name: &str, delay_ms: Option<u64>) {
    let Some(win) = app.get_webview_window(TRAY_PANEL_LABEL) else {
        return;
    };
    let _ = win.emit(
        TRAY_PANEL_DELAY_EVENT,
        TrayPanelDelayEvent {
            name: name.to_string(),
            delay_ms,
        },
    );
}

/// Pushes the latest state snapshot to the tray flyout if the window exists.
pub fn notify_panel_state_changed(app: &AppHandle) {
    let Some(win) = app.get_webview_window(TRAY_PANEL_LABEL) else {
        return;
    };
    let snapshot = build_panel_state(app);
    #[cfg(target_os = "windows")]
    crate::tray_panel_win::apply_dark_mode(&win, resolved_is_dark(app));
    let _ = win.emit(TRAY_PANEL_STATE_EVENT, snapshot);
}

