use tauri::{AppHandle, Manager, WindowEvent};

pub fn setup_main_window(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    let Some(main_window) = app.get_webview_window("main") else {
        return Ok(());
    };

    #[cfg(target_os = "macos")]
    {
        use window_vibrancy::{apply_vibrancy, NSVisualEffectMaterial};
        let _ = apply_vibrancy(&main_window, NSVisualEffectMaterial::Sidebar, None, None);
    }

    let window_for_event = main_window.clone();
    main_window.on_window_event(move |event| {
        if let WindowEvent::CloseRequested { api, .. } = event {
            api.prevent_close();
            let _ = window_for_event.hide();
        }
    });

    Ok(())
}
