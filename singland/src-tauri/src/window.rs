use tauri::{AppHandle, Manager, WindowEvent};

pub fn setup_main_window(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    let Some(main_window) = app.get_webview_window("main") else {
        return Ok(());
    };

    let _ = main_window.set_decorations(false);

    #[cfg(target_os = "macos")]
    {
        use tauri::window::{Effect, EffectsBuilder};
        let _ = main_window.set_effects(EffectsBuilder::new().effect(Effect::Sidebar).build());
    }

    let window_for_event = main_window.clone();
    main_window.on_window_event(move |event| {
        if let WindowEvent::CloseRequested { api, .. } = event {
            api.prevent_close();
            let _ = window_for_event.hide();
        }
    });

    if !crate::autostart::is_autostart_launch() {
        let _ = main_window.show();
        let _ = main_window.set_focus();
    }

    Ok(())
}
