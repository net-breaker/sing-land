#[allow(unused_imports)]
use super::*;

#[tauri::command]
pub fn get_tray_panel_state(app: AppHandle) -> TrayPanelStateDto {
    build_panel_state(&app)
}

#[tauri::command]
pub fn tray_panel_resize(height: f64, mode: Option<String>, app: AppHandle) {
    if !height.is_finite() || height <= 0.0 {
        return;
    }

    let (reveal_target, anchor_opt, visible_kind, changed, clamped_height) =
        match app.try_state::<TrayPanelManager>() {
            Some(mgr) => match mgr.inner.lock() {
                Ok(mut guard) => {
                    let reported_kind =
                        FlyoutKind::parse_opt(mode.as_deref()).unwrap_or(guard.desired_view_mode);
                    let (min_h, max_h) = reported_kind.height_bounds();
                    let clamped = height.clamp(min_h, max_h);
                    let changed = guard.set_height_for(reported_kind, clamped);
                    guard.ready = true;

                    let reveal_target = if guard.pending_kind == Some(reported_kind) {
                        Some(reported_kind)
                    } else {
                        None
                    };
                    let visible_kind = if guard.visible && guard.active_kind == Some(reported_kind)
                    {
                        Some(reported_kind)
                    } else {
                        None
                    };
                    (reveal_target, guard.last_anchor, visible_kind, changed, clamped)
                }
                Err(_) => (None, None, None, false, height),
            },
            None => (None, None, None, false, height),
        };

    if let Some(kind) = reveal_target {
        if let Some(anchor) = anchor_opt {
            let app_clone = app.clone();
            let _ = app.run_on_main_thread(move || {
                if let Some(win) = app_clone.get_webview_window(TRAY_PANEL_LABEL) {
                    reveal_flyout(&app_clone, &win, kind, anchor);
                }
            });
        }
    } else if let Some(kind) = visible_kind {
        if changed {
            reposition_visible_flyout(&app, kind, clamped_height);
        }
    }
}

#[tauri::command]
pub fn tray_panel_hide(app: AppHandle) {
    hide_panel(&app);
}

#[tauri::command]
pub async fn tray_panel_action(
    action: TrayPanelAction,
    app: AppHandle,
) -> Result<TrayPanelActionResult, String> {
    match action {
        TrayPanelAction::CoreStart => {
            if let Err(err) = singbox::start_selected_profile(&app).await {
                if !crate::errors::is_privilege_required_error(&err) {
                    shortcuts::send_notification(&app, "Singland", &err);
                }
                let _ = tray::update_tray_menu_current(&app);
                return Err(err);
            }
            Ok(TrayPanelActionResult {
                ok: true,
                message: None,
            })
        }
        TrayPanelAction::CoreStop => {
            if let Err(err) = singbox::stop_core_and_persist(&app).await {
                shortcuts::send_notification(&app, "Singland", &err);
                let _ = tray::update_tray_menu_current(&app);
                return Err(err);
            }
            Ok(TrayPanelActionResult {
                ok: true,
                message: None,
            })
        }
        TrayPanelAction::CoreRestart => {
            if let Err(err) = singbox::restart_active_profile(&app).await {
                if !crate::errors::is_privilege_required_error(&err) {
                    shortcuts::send_notification(&app, "Singland", &err);
                }
                let _ = tray::update_tray_menu_current(&app);
                return Err(err);
            }
            Ok(TrayPanelActionResult {
                ok: true,
                message: None,
            })
        }
        TrayPanelAction::SetSystemProxy { enabled } => {
            if let Err(err) = apply_system_proxy_change(&app, enabled).await {
                shortcuts::send_notification(&app, "Singland", &err);
                let _ = tray::update_tray_menu_current(&app);
                return Err(err);
            }
            Ok(TrayPanelActionResult {
                ok: true,
                message: None,
            })
        }
        TrayPanelAction::SetTunEnabled { enabled } => {
            if let Err(err) = apply_tun_enabled_change(&app, enabled).await {
                if !crate::errors::is_privilege_required_error(&err) {
                    shortcuts::send_notification(&app, "Singland", &err);
                }
                let _ = tray::update_tray_menu_current(&app);
                return Err(err);
            }
            Ok(TrayPanelActionResult {
                ok: true,
                message: None,
            })
        }
        TrayPanelAction::SetProxyMode { mode } => {
            if let Err(err) = apply_proxy_mode_change(&app, &mode).await {
                let _ = tray::update_tray_menu_current(&app);
                return Err(err);
            }
            Ok(TrayPanelActionResult {
                ok: true,
                message: None,
            })
        }
        TrayPanelAction::SelectProfile { profile_id } => {
            if let Err(err) = singbox::select_profile_from_backend(&app, &profile_id).await {
                if !crate::errors::is_privilege_required_error(&err) {
                    shortcuts::send_notification(&app, "Singland", &err);
                }
                let _ = tray::update_tray_menu_current(&app);
                return Err(err);
            }
            Ok(TrayPanelActionResult {
                ok: true,
                message: None,
            })
        }
        TrayPanelAction::SelectNode { group, node } => {
            if let Err(err) = nodes::select_proxy_internal(&app, &group, &node, true).await {
                shortcuts::send_notification(&app, "Singland", &err);
                let _ = tray::update_tray_menu_current(&app);
                return Err(err);
            }
            Ok(TrayPanelActionResult {
                ok: true,
                message: None,
            })
        }
        TrayPanelAction::TestGroupDelay { group } => {
            let Some(manager) = app.try_state::<SingboxManager>() else {
                return Err("Core manager unavailable".to_string());
            };
            nodes::test_group_delay_internal(&app, &manager, &group, None, None, None).await?;
            Ok(TrayPanelActionResult {
                ok: true,
                message: None,
            })
        }
        TrayPanelAction::TestNodeDelay { node } => {
            let Some(manager) = app.try_state::<SingboxManager>() else {
                return Err("Core manager unavailable".to_string());
            };
            let _ = nodes::test_proxy_delay_internal(&app, &manager, &node, None, None).await;
            Ok(TrayPanelActionResult {
                ok: true,
                message: None,
            })
        }
        TrayPanelAction::RefreshNodes => {
            tray::trigger_tray_nodes_refresh(&app);
            Ok(TrayPanelActionResult {
                ok: true,
                message: None,
            })
        }
        TrayPanelAction::CopyTerminalProxy { shell } => {
            let shell_override = match shell {
                Some(raw) if !raw.trim().is_empty() => {
                    let parsed = dev_tools::TerminalShell::from_str_opt(&raw)
                        .ok_or_else(|| format!("Unsupported terminal shell '{raw}'"))?;
                    if let Some(settings) = app.try_state::<SettingsManager>() {
                        let _ = dev_tools::persist_preferred_shell(&settings, parsed);
                    }
                    Some(parsed)
                }
                _ => None,
            };
            let strings = app
                .try_state::<I18nState>()
                .map(|s| s.current().strings())
                .unwrap_or_else(|| Locale::En.strings());
            match dev_tools::copy_terminal_proxy_to_clipboard(&app, shell_override) {
                Ok(dto) => {
                    if let Some(parsed) = shell_override {
                        dev_tools::notify_terminal_shell_changed(&app, parsed);
                    }
                    let msg = format!("{}: {}", dto.shell_label, dto.command);
                    shortcuts::send_notification(&app, strings.notify_copied_title, &msg);
                    Ok(TrayPanelActionResult {
                        ok: true,
                        message: Some(dto.command),
                    })
                }
                Err(err) => {
                    shortcuts::send_notification(&app, "Singland", &err);
                    Err(err)
                }
            }
        }
        TrayPanelAction::CheckUpdates => {
            hide_panel(&app);
            updater::trigger_tray_update_check(app.clone());
            Ok(TrayPanelActionResult {
                ok: true,
                message: None,
            })
        }
        TrayPanelAction::OpenMain { route } => {
            hide_panel(&app);
            tray::show_main_window(&app);
            if let Some(path) = route.filter(|r| r.starts_with('/')) {
                let _ = app.emit("app://navigate", path);
            }
            Ok(TrayPanelActionResult {
                ok: true,
                message: None,
            })
        }
        TrayPanelAction::Quit => {
            hide_panel(&app);
            if let Some(sb) = app.try_state::<SingboxManager>() {
                sb.shutdown().await;
            }
            app.exit(0);
            Ok(TrayPanelActionResult {
                ok: true,
                message: None,
            })
        }
    }
}

#[tauri::command]
pub fn get_tray_menu_style(settings: State<'_, SettingsManager>) -> TrayMenuStyleDto {
    let style = load_tray_menu_style(&settings);
    TrayMenuStyleDto {
        style: style.as_str().to_string(),
        supported: supports_custom_panel(),
    }
}

#[tauri::command]
pub fn set_tray_menu_style(
    style: String,
    app: AppHandle,
    settings: State<'_, SettingsManager>,
) -> Result<TrayMenuStyleDto, String> {
    let effective = if supports_custom_panel() {
        TrayMenuStyle::parse(&style)
    } else {
        TrayMenuStyle::Native
    };
    settings.set(TRAY_MENU_STYLE_KEY, Value::String(effective.as_str().to_string()))?;

    if effective == TrayMenuStyle::Native {
        if !load_tray_hover_card(&settings) {
            destroy_panel(&app);
        } else {
            hide_panel(&app);
        }
    }
    tray::update_tray_menu_current(&app).map_err(|e| e.to_string())?;

    Ok(TrayMenuStyleDto {
        style: effective.as_str().to_string(),
        supported: supports_custom_panel(),
    })
}

#[tauri::command]
pub fn get_tray_hover_card(settings: State<'_, SettingsManager>) -> TrayHoverCardDto {
    TrayHoverCardDto {
        enabled: load_tray_hover_card(&settings),
        supported: supports_custom_panel(),
    }
}

#[tauri::command]
pub fn set_tray_hover_card(
    enabled: bool,
    app: AppHandle,
    settings: State<'_, SettingsManager>,
) -> Result<TrayHoverCardDto, String> {
    let effective = supports_custom_panel() && enabled;
    settings.set(TRAY_HOVER_CARD_KEY, Value::Bool(effective))?;

    if !effective {
        on_tray_hover_leave(&app);
        if load_tray_menu_style(&settings) == TrayMenuStyle::Native {
            destroy_panel(&app);
        }
    }
    tray::update_tray_menu_current(&app).map_err(|e| e.to_string())?;

    Ok(TrayHoverCardDto {
        enabled: effective,
        supported: supports_custom_panel(),
    })
}

