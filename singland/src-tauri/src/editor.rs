use crate::i18n::{I18nState, Locale};
use notify::{RecommendedWatcher, RecursiveMode};
use notify_debouncer_mini::{new_debouncer, DebounceEventResult, Debouncer};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;
use tauri::menu::{Menu, MenuBuilder, MenuItemBuilder, SubmenuBuilder};
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent, Wry};

#[derive(Default)]
pub struct EditorManager {
    path_to_label: Mutex<HashMap<String, String>>,
    label_to_path: Mutex<HashMap<String, String>>,
    watchers: Mutex<HashMap<String, Debouncer<RecommendedWatcher>>>,
}

fn editor_label_for_path(file_path: &str) -> String {
    // Deterministic FNV-1a 64-bit hash to generate a valid Tauri window label
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in file_path.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("editor-{hash:016x}")
}

fn editor_window_url() -> Result<WebviewUrl, String> {
    if cfg!(debug_assertions) {
        let dev_url = std::env::var("SINGLAND_EDITOR_URL")
            .unwrap_or_else(|_| "http://localhost:8020".to_string());
        let parsed = url::Url::parse(&dev_url).map_err(|e| e.to_string())?;
        Ok(WebviewUrl::External(parsed))
    } else {
        Ok(WebviewUrl::App("editor/index.html".into()))
    }
}

fn format_editor_title(file_path: &str, locale: Locale) -> String {
    let prefix = locale.strings().editor_title_prefix;
    Path::new(file_path)
        .file_name()
        .and_then(|s| s.to_str())
        .map(|name| format!("{prefix} - {name}"))
        .unwrap_or_else(|| prefix.to_string())
}

fn build_editor_menu(app: &AppHandle, locale: Locale) -> Result<Menu<Wry>, String> {
    let strings = locale.strings();
    let save_item = MenuItemBuilder::with_id("save", strings.editor_menu_save)
        .accelerator("CmdOrCtrl+S")
        .build(app)
        .map_err(|e| e.to_string())?;
    let reload_item = MenuItemBuilder::with_id("reload", strings.editor_menu_reload)
        .build(app)
        .map_err(|e| e.to_string())?;
    let file_submenu = SubmenuBuilder::new(app, strings.editor_menu_file)
        .item(&save_item)
        .item(&reload_item)
        .build()
        .map_err(|e| e.to_string())?;

    let devtools_item = MenuItemBuilder::with_id("toggle-devtools", strings.editor_menu_devtools)
        .build(app)
        .map_err(|e| e.to_string())?;
    let view_submenu = SubmenuBuilder::new(app, strings.editor_menu_view)
        .item(&devtools_item)
        .build()
        .map_err(|e| e.to_string())?;

    MenuBuilder::new(app)
        .item(&file_submenu)
        .item(&view_submenu)
        .build()
        .map_err(|e| e.to_string())
}

pub fn update_open_editors_locale(app: &AppHandle, locale: Locale) {
    let Some(manager) = app.try_state::<EditorManager>() else {
        return;
    };
    let entries: Vec<(String, String)> = match manager.label_to_path.lock() {
        Ok(map) => map.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
        Err(_) => return,
    };

    for (label, file_path) in entries {
        if let Some(win) = app.get_webview_window(&label) {
            let _ = win.set_title(&format_editor_title(&file_path, locale));
            if let Ok(menu) = build_editor_menu(app, locale) {
                let _ = win.set_menu(menu);
            }
        }
    }
}

#[tauri::command]
pub async fn open_editor(
    file_path: String,
    app: AppHandle,
    manager: State<'_, EditorManager>,
    i18n: State<'_, I18nState>,
) -> Result<(), String> {
    let existing_label = manager
        .path_to_label
        .lock()
        .map_err(|e| e.to_string())?
        .get(&file_path)
        .cloned();

    if let Some(label) = existing_label {
        if let Some(win) = app.get_webview_window(&label) {
            let _ = win.unminimize();
            let _ = win.show();
            let _ = win.set_focus();
            return Ok(());
        }
    }

    let locale = i18n.current();
    let label = editor_label_for_path(&file_path);
    let title = format_editor_title(&file_path, locale);
    let menu = build_editor_menu(&app, locale)?;

    {
        let mut p2l = manager.path_to_label.lock().map_err(|e| e.to_string())?;
        let mut l2p = manager.label_to_path.lock().map_err(|e| e.to_string())?;
        p2l.insert(file_path.clone(), label.clone());
        l2p.insert(label.clone(), file_path.clone());
    }

    let url = editor_window_url()?;
    #[allow(unused_mut)]
    let mut builder = WebviewWindowBuilder::new(&app, &label, url)
        .title(&title)
        .inner_size(1000.0, 650.0)
        .min_inner_size(850.0, 600.0)
        .background_color(tauri::window::Color(30, 30, 30, 255))
        .menu(menu);

    #[cfg(target_os = "macos")]
    {
        builder = builder
            .title_bar_style(tauri::TitleBarStyle::Overlay)
            .hidden_title(true);
    }

    let window = match builder.build() {
        Ok(win) => win,
        Err(e) => {
            if let Ok(mut p2l) = manager.path_to_label.lock() {
                p2l.remove(&file_path);
            }
            if let Ok(mut l2p) = manager.label_to_path.lock() {
                l2p.remove(&label);
            }
            return Err(e.to_string());
        }
    };

    let app_for_menu = app.clone();
    let label_for_menu = label.clone();
    window.on_menu_event(move |_win, event| {
        if let Some(wv) = app_for_menu.get_webview_window(&label_for_menu) {
            match event.id().as_ref() {
                "save" => {
                    let _ = wv.emit("editor://menu", "save");
                }
                "reload" => {
                    let _ = wv.emit("editor://menu", "reload");
                }
                "toggle-devtools" => {
                    if wv.is_devtools_open() {
                        wv.close_devtools();
                    } else {
                        wv.open_devtools();
                    }
                }
                _ => {}
            }
        }
    });

    let app_for_close = app.clone();
    let label_for_close = label.clone();
    let path_for_close = file_path;
    window.on_window_event(move |event| {
        if let WindowEvent::Destroyed = event {
            if let Some(state) = app_for_close.try_state::<EditorManager>() {
                if let Ok(mut p2l) = state.path_to_label.lock() {
                    p2l.remove(&path_for_close);
                }
                if let Ok(mut l2p) = state.label_to_path.lock() {
                    l2p.remove(&label_for_close);
                }
                if let Ok(mut watchers) = state.watchers.lock() {
                    watchers.remove(&label_for_close);
                }
            }
        }
    });

    Ok(())
}

#[tauri::command]
pub fn get_editor_file_path(
    window: WebviewWindow,
    manager: State<'_, EditorManager>,
) -> Result<String, String> {
    let label = window.label();
    manager
        .label_to_path
        .lock()
        .map_err(|e| e.to_string())?
        .get(label)
        .cloned()
        .ok_or_else(|| format!("No file path registered for window: {label}"))
}

#[tauri::command]
pub fn watch_editor_file(
    file_path: String,
    window: WebviewWindow,
    manager: State<'_, EditorManager>,
) -> Result<(), String> {
    let target_path = Path::new(&file_path);
    let watch_dir = target_path
        .parent()
        .ok_or_else(|| "Invalid file path".to_string())?
        .to_path_buf();
    let target_name = target_path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();

    let label = window.label().to_string();
    let win_clone = window.clone();

    let mut debouncer = new_debouncer(Duration::from_millis(300), move |res: DebounceEventResult| {
        if let Ok(events) = res {
            for event in events {
                let changed_name = event
                    .path
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default();
                if changed_name == target_name {
                    let _ = win_clone.emit(
                        "editor://file-changed",
                        event.path.to_string_lossy().to_string(),
                    );
                }
            }
        }
    })
    .map_err(|e| e.to_string())?;

    debouncer
        .watcher()
        .watch(&watch_dir, RecursiveMode::NonRecursive)
        .map_err(|e| e.to_string())?;

    manager
        .watchers
        .lock()
        .map_err(|e| e.to_string())?
        .insert(label, debouncer);

    Ok(())
}

#[tauri::command]
pub fn unwatch_editor_file(
    window: WebviewWindow,
    manager: State<'_, EditorManager>,
) -> Result<(), String> {
    manager
        .watchers
        .lock()
        .map_err(|e| e.to_string())?
        .remove(window.label());
    Ok(())
}
