#[allow(unused_imports)]
use super::*;

pub fn setup_tray(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    let locale = app
        .try_state::<I18nState>()
        .map(|s| s.current())
        .unwrap_or(Locale::En);
    let proxy = current_proxy_settings(app);
    let style = tray_panel::current_tray_menu_style(app);
    let hover_card = tray_panel::current_tray_hover_card(app);

    let initial_status = app
        .try_state::<TrayState>()
        .map(|s| s.core_status())
        .unwrap_or_else(|| "stopped".to_string());
    let icon = tray_icon_for_state(TrayIconState::from_core_status(&initial_status), 0);

    let mut builder = TrayIconBuilder::with_id("main-tray")
        .icon(icon)
        .show_menu_on_left_click(false);

    if !hover_card {
        let initial_tooltip = format_tray_tooltip(locale, &initial_status, &proxy);
        builder = builder.tooltip(initial_tooltip);
    }

    if style == TrayMenuStyle::Native {
        let (menu, action_map) = build_tray_menu(app, locale, &proxy)?;
        if let Some(state) = app.try_state::<TrayState>() {
            state.set_action_map(action_map);
        }
        builder = builder.menu(&menu);
    }

    builder
        .on_menu_event(|app, event| {
            let id = event.id().as_ref();
            match id {
                "core-start" => {
                    let app_handle = app.clone();
                    tauri::async_runtime::spawn(async move {
                        if let Err(err) = singbox::start_selected_profile(&app_handle).await {
                            tracing::error!(
                                category = "Tray",
                                "Failed to start sing-box from tray: {}",
                                err
                            );
                            if !crate::errors::is_privilege_required_error(&err) {
                                shortcuts::send_notification(&app_handle, "Singland", &err);
                            }
                            let _ = update_tray_menu_current(&app_handle);
                        }
                    });
                }
                "core-stop" => {
                    let app_handle = app.clone();
                    tauri::async_runtime::spawn(async move {
                        if let Err(err) = singbox::stop_core_and_persist(&app_handle).await {
                            tracing::error!(
                                category = "Tray",
                                "Failed to stop sing-box from tray: {}",
                                err
                            );
                            shortcuts::send_notification(&app_handle, "Singland", &err);
                            let _ = update_tray_menu_current(&app_handle);
                        }
                    });
                }
                "core-restart" => {
                    let app_handle = app.clone();
                    tauri::async_runtime::spawn(async move {
                        if let Err(err) = singbox::restart_active_profile(&app_handle).await {
                            tracing::error!(
                                category = "Tray",
                                "Failed to restart sing-box from tray: {}",
                                err
                            );
                            if !crate::errors::is_privilege_required_error(&err) {
                                shortcuts::send_notification(&app_handle, "Singland", &err);
                            }
                            let _ = update_tray_menu_current(&app_handle);
                        }
                    });
                }
                "system-proxy" => {
                    let next_enabled = !current_proxy_settings(app).system_proxy;
                    let app_handle = app.clone();
                    tauri::async_runtime::spawn(async move {
                        if let Err(err) = apply_system_proxy_change(&app_handle, next_enabled).await {
                            tracing::error!(
                                category = "Tray",
                                "Failed to set system proxy to {} from tray: {}",
                                next_enabled,
                                err
                            );
                            shortcuts::send_notification(&app_handle, "Singland", &err);
                            let _ = update_tray_menu_current(&app_handle);
                        }
                    });
                }
                "tun-mode" => {
                    let next_enabled = !current_proxy_settings(app).tun.enabled;
                    let app_handle = app.clone();
                    tauri::async_runtime::spawn(async move {
                        if let Err(err) = apply_tun_enabled_change(&app_handle, next_enabled).await {
                            tracing::error!(
                                category = "Tray",
                                "Failed to set TUN mode to {} from tray: {}",
                                next_enabled,
                                err
                            );
                            if !crate::errors::is_privilege_required_error(&err) {
                                shortcuts::send_notification(&app_handle, "Singland", &err);
                            }
                            let _ = update_tray_menu_current(&app_handle);
                        }
                    });
                }
                "mode-rule" | "mode-global" | "mode-direct" => {
                    let target_mode = match id {
                        "mode-global" => "global",
                        "mode-direct" => "direct",
                        _ => "rule",
                    };
                    let app_handle = app.clone();
                    tauri::async_runtime::spawn(async move {
                        if let Err(err) = apply_proxy_mode_change(&app_handle, target_mode).await {
                            tracing::error!(
                                category = "Tray",
                                "Failed to switch proxy mode to '{}' from tray: {}",
                                target_mode,
                                err
                            );
                            let _ = update_tray_menu_current(&app_handle);
                        }
                    });
                }
                "copy-terminal-proxy" => {
                    let strings = app
                        .try_state::<I18nState>()
                        .map(|s| s.current().strings())
                        .unwrap_or_else(|| Locale::En.strings());
                    match dev_tools::copy_terminal_proxy_to_clipboard(app, None) {
                        Ok(dto) => {
                            shortcuts::send_notification(
                                app,
                                strings.notify_copied_title,
                                &format!("{}: {}", dto.shell_label, dto.command),
                            );
                        }
                        Err(err) => {
                            tracing::error!(
                                category = "Tray",
                                "Failed to copy terminal proxy command from tray: {}",
                                err
                            );
                            shortcuts::send_notification(app, "Singland", &err);
                        }
                    }
                }
                "open-nodes" => {
                    show_main_window(app);
                    let _ = app.emit("app://navigate", "/nodes");
                }
                "check-updates" => {
                    updater::trigger_tray_update_check(app.clone());
                }
                "open" => show_main_window(app),
                "quit" => {
                    if let Some(sb) = app.try_state::<SingboxManager>() {
                        tauri::async_runtime::block_on(sb.shutdown());
                    }
                    app.exit(0);
                }
                dynamic_id => {
                    let action = app
                        .try_state::<TrayState>()
                        .and_then(|s| s.lookup_action(dynamic_id));
                    if let Some(action) = action {
                        let app_handle = app.clone();
                        tauri::async_runtime::spawn(async move {
                            match action {
                                TrayDynamicAction::SelectProfile(profile_id) => {
                                    if let Err(err) =
                                        singbox::select_profile_from_backend(&app_handle, &profile_id)
                                            .await
                                    {
                                        tracing::error!(
                                            category = "Tray",
                                            "Failed to switch profile '{}' from tray: {}",
                                            profile_id,
                                            err
                                        );
                                        if !crate::errors::is_privilege_required_error(&err) {
                                            shortcuts::send_notification(&app_handle, "Singland", &err);
                                        }
                                        let _ = update_tray_menu_current(&app_handle);
                                    }
                                }
                                TrayDynamicAction::SelectNode { group, node } => {
                                    if let Err(err) =
                                        nodes::select_proxy_internal(&app_handle, &group, &node, true)
                                            .await
                                    {
                                        tracing::error!(
                                            category = "Tray",
                                            "Failed to select node '{}' in group '{}' from tray: {}",
                                            node,
                                            group,
                                            err
                                        );
                                        shortcuts::send_notification(&app_handle, "Singland", &err);
                                        let _ = update_tray_menu_current(&app_handle);
                                    }
                                }
                            }
                        });
                    }
                }
            }
        })
        .on_tray_icon_event(|tray, event| {
            let app = tray.app_handle();
            match event {
                TrayIconEvent::Enter { rect, position, .. } => {
                    tray_panel::on_tray_hover_enter(app, rect, position);
                }
                TrayIconEvent::Move { rect, position, .. } => {
                    tray_panel::on_tray_hover_move(app, rect, position);
                }
                TrayIconEvent::Leave { .. } => {
                    tray_panel::on_tray_hover_leave(app);
                }
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                } => {
                    tray_panel::hide_panel(app);
                    show_main_window(app);
                }
                TrayIconEvent::Click {
                    button: MouseButton::Right,
                    button_state: MouseButtonState::Down,
                    ..
                } => {
                    tray_panel::on_tray_hover_leave(app);
                    if tray_panel::current_tray_menu_style(app) == TrayMenuStyle::Panel {
                        tray_panel::record_right_button_down(app);
                    }
                }
                TrayIconEvent::Click {
                    button: MouseButton::Right,
                    button_state: MouseButtonState::Up,
                    rect,
                    position,
                    ..
                } if tray_panel::current_tray_menu_style(app) == TrayMenuStyle::Panel => {
                    tray_panel::toggle_panel_at(app, rect, position);
                }
                _ => {}
            }
        })
        .build(app)?;

    Ok(())
}

pub fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

