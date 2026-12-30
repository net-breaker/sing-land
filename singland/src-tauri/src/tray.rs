use crate::i18n::{I18nState, Locale};
use crate::proxy_settings::{apply_proxy_mode_change, load_proxy_settings, DEFAULT_PROXY_MODE};
use crate::settings::SettingsManager;
use crate::singbox::SingboxManager;
use tauri::image::Image;
use tauri::menu::{CheckMenuItemBuilder, Menu, MenuBuilder, MenuItemBuilder, SubmenuBuilder};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};

fn current_proxy_mode(app: &AppHandle) -> String {
    app.try_state::<SettingsManager>()
        .map(|s| load_proxy_settings(&s).mode)
        .unwrap_or_else(|| DEFAULT_PROXY_MODE.to_string())
}

fn build_tray_menu(
    app: &AppHandle,
    locale: Locale,
    mode: &str,
) -> Result<Menu<Wry>, Box<dyn std::error::Error>> {
    let strings = locale.strings();
    let mode_rule = CheckMenuItemBuilder::with_id("mode-rule", strings.tray_mode_rule)
        .checked(mode == "rule")
        .build(app)?;
    let mode_global = CheckMenuItemBuilder::with_id("mode-global", strings.tray_mode_global)
        .checked(mode == "global")
        .build(app)?;
    let mode_direct = CheckMenuItemBuilder::with_id("mode-direct", strings.tray_mode_direct)
        .checked(mode == "direct")
        .build(app)?;
    let mode_submenu = SubmenuBuilder::with_id(app, "mode-submenu", strings.tray_mode_menu)
        .item(&mode_rule)
        .item(&mode_global)
        .item(&mode_direct)
        .build()?;
    let open_item = MenuItemBuilder::with_id("open", strings.tray_open).build(app)?;
    let quit_item = MenuItemBuilder::with_id("quit", strings.tray_quit).build(app)?;

    let menu = MenuBuilder::new(app)
        .item(&mode_submenu)
        .separator()
        .item(&open_item)
        .item(&quit_item)
        .build()?;

    Ok(menu)
}

pub fn update_tray_menu(app: &AppHandle, locale: Locale) -> Result<(), Box<dyn std::error::Error>> {
    if let Some(tray) = app.tray_by_id("main-tray") {
        let mode = current_proxy_mode(app);
        let menu = build_tray_menu(app, locale, &mode)?;
        tray.set_menu(Some(menu))?;
    }
    Ok(())
}

pub fn update_tray_menu_current(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    let locale = app
        .try_state::<I18nState>()
        .map(|s| s.current())
        .unwrap_or(Locale::En);
    update_tray_menu(app, locale)
}

pub fn setup_tray(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    let locale = app
        .try_state::<I18nState>()
        .map(|s| s.current())
        .unwrap_or(Locale::En);
    let mode = current_proxy_mode(app);
    let menu = build_tray_menu(app, locale, &mode)?;

    let icon = Image::from_bytes(include_bytes!("../../icons/logo-32.png"))?;

    TrayIconBuilder::with_id("main-tray")
        .icon(icon)
        .tooltip("Singland")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "mode-rule" | "mode-global" | "mode-direct" => {
                let target_mode = match event.id().as_ref() {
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
                        // Restore checkmarks to actual persisted mode on failure.
                        let _ = update_tray_menu_current(&app_handle);
                    }
                });
            }
            "open" => show_main_window(app),
            "quit" => {
                if let Some(sb) = app.try_state::<SingboxManager>() {
                    tauri::async_runtime::block_on(sb.shutdown());
                }
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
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
