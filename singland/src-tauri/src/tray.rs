use crate::i18n::{I18nState, Locale};
use crate::singbox::SingboxManager;
use tauri::image::Image;
use tauri::menu::{Menu, MenuBuilder, MenuItemBuilder};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};

fn build_tray_menu(app: &AppHandle, locale: Locale) -> Result<Menu<Wry>, Box<dyn std::error::Error>> {
    let strings = locale.strings();
    let open_item = MenuItemBuilder::with_id("open", strings.tray_open).build(app)?;
    let quit_item = MenuItemBuilder::with_id("quit", strings.tray_quit).build(app)?;

    let menu = MenuBuilder::new(app)
        .item(&open_item)
        .item(&quit_item)
        .build()?;

    Ok(menu)
}

pub fn update_tray_menu(app: &AppHandle, locale: Locale) -> Result<(), Box<dyn std::error::Error>> {
    if let Some(tray) = app.tray_by_id("main-tray") {
        let menu = build_tray_menu(app, locale)?;
        tray.set_menu(Some(menu))?;
    }
    Ok(())
}

pub fn setup_tray(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    let locale = app
        .try_state::<I18nState>()
        .map(|s| s.current())
        .unwrap_or(Locale::En);
    let menu = build_tray_menu(app, locale)?;

    let icon = Image::from_bytes(include_bytes!("../../icons/logo-32.png"))?;

    TrayIconBuilder::with_id("main-tray")
        .icon(icon)
        .tooltip("Singland")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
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
