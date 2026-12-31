#[allow(unused_imports)]
use super::*;

pub fn update_tray_menu(app: &AppHandle, locale: Locale) -> Result<(), Box<dyn std::error::Error>> {
    let style = tray_panel::current_tray_menu_style(app);
    let hover_card = tray_panel::current_tray_hover_card(app);
    if let Some(tray) = app.tray_by_id("main-tray") {
        let proxy = current_proxy_settings(app);
        if hover_card {
            // Suppress the native OS tooltip while the custom hover card is enabled.
            let _ = tray.set_tooltip(None::<&str>);
        } else if let Some(state) = app.try_state::<TrayState>() {
            let tooltip = format_tray_tooltip(locale, &state.core_status(), &proxy);
            let _ = tray.set_tooltip(Some(tooltip));
        }
        match style {
            TrayMenuStyle::Panel => {
                if let Some(state) = app.try_state::<TrayState>() {
                    state.set_action_map(HashMap::new());
                }
                let _ = tray.set_menu(None::<Menu<Wry>>);
            }
            TrayMenuStyle::Native => {
                let (menu, action_map) = build_tray_menu(app, locale, &proxy)?;
                if let Some(state) = app.try_state::<TrayState>() {
                    state.set_action_map(action_map);
                }
                tray.set_menu(Some(menu))?;
            }
        }
    }
    tray_panel::notify_panel_state_changed(app);
    Ok(())
}

pub fn trigger_tray_nodes_refresh(app: &AppHandle) {
    let generation = app.try_state::<TrayState>().and_then(|s| {
        s.inner.lock().ok().and_then(|mut g| {
            if g.core_status == "running" {
                g.fetch_generation = g.fetch_generation.wrapping_add(1);
                Some(g.fetch_generation)
            } else {
                None
            }
        })
    });
    if let Some(gen_id) = generation {
        spawn_tray_nodes_fetch(app.clone(), gen_id);
    }
}

pub fn update_tray_menu_current(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    let locale = app
        .try_state::<I18nState>()
        .map(|s| s.current())
        .unwrap_or(Locale::En);
    update_tray_menu(app, locale)
}

pub fn on_core_status_changed(app: &AppHandle, status: &str) {
    let generation = if let Some(state) = app.try_state::<TrayState>() {
        if let Ok(mut guard) = state.inner.lock() {
            guard.core_status = status.to_string();
            guard.fetch_generation = guard.fetch_generation.wrapping_add(1);
            if status != "running" {
                guard.raw_proxies.clear();
                guard.delay_cache.clear();
            }
            Some(guard.fetch_generation)
        } else {
            None
        }
    } else {
        None
    };

    let _ = update_tray_menu_current(app);

    if status == "running" {
        if let Some(gen_id) = generation {
            spawn_tray_nodes_fetch(app.clone(), gen_id);
        }
    }
}

pub fn on_node_delay_measured(app: &AppHandle, name: &str, delay: Option<u64>) {
    let normalized = delay.filter(|&d| d > 0);
    let mut updated_names = vec![name.to_string()];

    if let Some(state) = app.try_state::<TrayState>() {
        if let Ok(mut guard) = state.inner.lock() {
            guard.delay_cache.insert(name.to_string(), normalized);
            // Also notify any nested group whose active leaf resolves to `name`.
            let derived: Vec<String> = guard
                .raw_proxies
                .iter()
                .filter(|(g_name, entry)| {
                    *g_name != name
                        && !entry.all.is_empty()
                        && nodes::resolve_leaf_name(&guard.raw_proxies, g_name) == name
                })
                .map(|(g_name, _)| g_name.clone())
                .collect();
            for group_name in derived {
                guard.delay_cache.insert(group_name.clone(), normalized);
                updated_names.push(group_name);
            }
        }
    }

    for target in updated_names {
        tray_panel::notify_panel_delay_result(app, &target, normalized);
    }
}

pub fn on_node_selected(app: &AppHandle, group: &str, node: &str) {
    let mut updated = false;
    if let Some(state) = app.try_state::<TrayState>() {
        if let Ok(mut guard) = state.inner.lock() {
            if let Some(entry) = guard.raw_proxies.get_mut(group) {
                entry.now = Some(node.to_string());
                updated = true;
            }
        }
    }

    if updated {
        let _ = update_tray_menu_current(app);
    } else if let Some(state) = app.try_state::<TrayState>() {
        let gen_id = state.inner.lock().ok().map(|mut g| {
            g.fetch_generation = g.fetch_generation.wrapping_add(1);
            g.fetch_generation
        });
        if let Some(id) = gen_id {
            spawn_tray_nodes_fetch(app.clone(), id);
        }
    }
}

pub(super) fn spawn_tray_nodes_fetch(app: AppHandle, generation: u64) {
    tauri::async_runtime::spawn(async move {
        const RETRY_DELAYS_MS: &[u64] = &[150, 350, 700, 1200];

        for (idx, delay_ms) in RETRY_DELAYS_MS.iter().enumerate() {
            if idx > 0 {
                tokio::time::sleep(Duration::from_millis(*delay_ms)).await;
            } else {
                tokio::time::sleep(Duration::from_millis(*delay_ms)).await;
            }

            let still_current = app
                .try_state::<TrayState>()
                .and_then(|s| s.inner.lock().ok().map(|g| g.fetch_generation == generation && g.core_status == "running"))
                .unwrap_or(false);
            if !still_current {
                return;
            }

            let Some(singbox) = app.try_state::<SingboxManager>() else {
                return;
            };
            match nodes::fetch_proxies_for_manager(&singbox).await {
                Ok(resp) => {
                    let applied = app
                        .try_state::<TrayState>()
                        .and_then(|s| {
                            s.inner.lock().ok().map(|mut g| {
                                if g.fetch_generation == generation && g.core_status == "running" {
                                    g.raw_proxies = resp.proxies;
                                    true
                                } else {
                                    false
                                }
                            })
                        })
                        .unwrap_or(false);
                    if applied {
                        let _ = update_tray_menu_current(&app);
                    }
                    return;
                }
                Err(_) => continue,
            }
        }
    });
}

