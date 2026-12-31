use crate::dev_tools;
use crate::i18n::{I18nState, Locale};
use crate::nodes::{self, ProxyNodeDto};
use crate::proxy_settings::{
    apply_proxy_mode_change, apply_system_proxy_change, apply_tun_enabled_change,
    load_proxy_settings, ProxySettings,
};
use crate::settings::SettingsManager;
use crate::shortcuts;
use crate::singbox::{self, SavedProfileInfo, SingboxManager};
use crate::tray_panel::{self, TrayMenuStyle};
use crate::updater;
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::time::Duration;
use tauri::image::Image;
use tauri::menu::{CheckMenuItemBuilder, Menu, MenuBuilder, MenuItemBuilder, SubmenuBuilder};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, Wry};

const MAX_TRAY_GROUPS: usize = 10;
const MAX_TRAY_NODES_PER_GROUP: usize = 30;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayProxyNodeItem {
    pub name: String,
    pub delay_ms: Option<u64>,
    pub delay_tested: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayProxyGroup {
    pub name: String,
    pub now: String,
    pub nodes: Vec<TrayProxyNodeItem>,
    pub truncated: bool,
}

#[derive(Debug, Clone)]
enum TrayDynamicAction {
    SelectProfile(String),
    SelectNode { group: String, node: String },
}

struct TraySnapshot {
    core_status: String,
    raw_proxies: HashMap<String, ProxyNodeDto>,
    delay_cache: HashMap<String, Option<u64>>,
    action_map: HashMap<String, TrayDynamicAction>,
    fetch_generation: u64,
}

impl Default for TraySnapshot {
    fn default() -> Self {
        Self {
            core_status: "stopped".to_string(),
            raw_proxies: HashMap::new(),
            delay_cache: HashMap::new(),
            action_map: HashMap::new(),
            fetch_generation: 0,
        }
    }
}

#[derive(Default)]
pub struct TrayState {
    inner: Mutex<TraySnapshot>,
}

impl TrayState {
    fn core_status(&self) -> String {
        self.inner
            .lock()
            .map(|g| g.core_status.clone())
            .unwrap_or_else(|_| "stopped".to_string())
    }

    pub fn core_status_snapshot(&self) -> String {
        self.core_status()
    }

    fn selector_groups(&self, mode: &str) -> Vec<TrayProxyGroup> {
        let Ok(guard) = self.inner.lock() else {
            return Vec::new();
        };
        if guard.core_status != "running" || guard.raw_proxies.is_empty() {
            return Vec::new();
        }
        build_tray_proxy_groups_with_limits(
            &guard.raw_proxies,
            &guard.delay_cache,
            mode,
            MAX_TRAY_GROUPS,
            MAX_TRAY_NODES_PER_GROUP,
        )
    }

    pub fn all_selector_groups(&self, mode: &str) -> Vec<TrayProxyGroup> {
        let Ok(guard) = self.inner.lock() else {
            return Vec::new();
        };
        if guard.core_status != "running" || guard.raw_proxies.is_empty() {
            return Vec::new();
        }
        build_tray_proxy_groups_with_limits(
            &guard.raw_proxies,
            &guard.delay_cache,
            mode,
            usize::MAX,
            usize::MAX,
        )
    }

    fn set_action_map(&self, next: HashMap<String, TrayDynamicAction>) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.action_map = next;
        }
    }

    fn lookup_action(&self, id: &str) -> Option<TrayDynamicAction> {
        self.inner
            .lock()
            .ok()
            .and_then(|g| g.action_map.get(id).cloned())
    }
}

fn latest_delay_ms(entry: Option<&ProxyNodeDto>) -> Option<u64> {
    entry
        .and_then(|item| item.history.last())
        .map(|h| h.delay)
        .filter(|&d| d > 0)
}

pub fn build_tray_proxy_groups(
    proxies: &HashMap<String, ProxyNodeDto>,
    mode: &str,
) -> Vec<TrayProxyGroup> {
    let empty_cache = HashMap::new();
    build_tray_proxy_groups_with_limits(
        proxies,
        &empty_cache,
        mode,
        MAX_TRAY_GROUPS,
        MAX_TRAY_NODES_PER_GROUP,
    )
}

fn resolve_cached_delay(
    proxies: &HashMap<String, ProxyNodeDto>,
    delay_cache: &HashMap<String, Option<u64>>,
    child_name: &str,
) -> (Option<u64>, bool) {
    if let Some(&cached) = delay_cache.get(child_name) {
        return (cached.filter(|&d| d > 0), true);
    }
    let leaf = nodes::resolve_leaf_name(proxies, child_name);
    if leaf != child_name {
        if let Some(&cached) = delay_cache.get(leaf) {
            return (cached.filter(|&d| d > 0), true);
        }
    }
    let from_history = latest_delay_ms(proxies.get(child_name))
        .or_else(|| (leaf != child_name).then(|| latest_delay_ms(proxies.get(leaf))).flatten());
    (from_history, from_history.is_some())
}

pub fn build_tray_proxy_groups_with_limits(
    proxies: &HashMap<String, ProxyNodeDto>,
    delay_cache: &HashMap<String, Option<u64>>,
    mode: &str,
    max_groups: usize,
    max_nodes_per_group: usize,
) -> Vec<TrayProxyGroup> {
    let is_group = |entry: &ProxyNodeDto| !entry.all.is_empty();
    let is_hidden_synthetic_global =
        |name: &str, entry: &ProxyNodeDto| name == "GLOBAL" && entry.proxy_type.eq_ignore_ascii_case("fallback");

    let mut other_names: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    let global_entry = proxies.get("GLOBAL");
    let has_real_global =
        global_entry.is_some_and(|e| is_group(e) && !is_hidden_synthetic_global("GLOBAL", e));

    if let Some(ge) = global_entry {
        for candidate in &ge.all {
            if candidate == "GLOBAL" {
                continue;
            }
            if let Some(entry) = proxies.get(candidate) {
                if is_group(entry) && seen.insert(candidate.clone()) {
                    other_names.push(candidate.clone());
                }
            }
        }
    }

    let mut remaining: Vec<String> = proxies
        .iter()
        .filter(|(name, entry)| *name != "GLOBAL" && is_group(entry) && !seen.contains(*name))
        .map(|(name, _)| name.clone())
        .collect();
    remaining.sort();
    other_names.extend(remaining);

    let mut ordered_names: Vec<String> = Vec::new();
    if has_real_global && (mode.eq_ignore_ascii_case("global") || other_names.is_empty()) {
        ordered_names.push("GLOBAL".to_string());
    }
    ordered_names.extend(other_names);

    let mut result = Vec::new();
    for group_name in ordered_names {
        let Some(group_entry) = proxies.get(&group_name) else {
            continue;
        };
        if !group_entry.proxy_type.eq_ignore_ascii_case("selector") {
            continue;
        }
        let now = group_entry.now.clone().unwrap_or_default();
        let all_nodes: Vec<TrayProxyNodeItem> = group_entry
            .all
            .iter()
            .map(|child_name| {
                let (delay_ms, delay_tested) = resolve_cached_delay(proxies, delay_cache, child_name);
                TrayProxyNodeItem {
                    name: child_name.clone(),
                    delay_ms,
                    delay_tested,
                }
            })
            .collect();

        let truncated = all_nodes.len() > max_nodes_per_group;
        let visible_nodes = if truncated {
            let mut slice: Vec<TrayProxyNodeItem> = all_nodes
                .iter()
                .take(max_nodes_per_group)
                .cloned()
                .collect();
            if !now.is_empty() && !slice.iter().any(|n| n.name == now) {
                if let Some(active_item) = all_nodes.iter().find(|n| n.name == now).cloned() {
                    if let Some(last) = slice.last_mut() {
                        *last = active_item;
                    }
                }
            }
            slice
        } else {
            all_nodes
        };

        result.push(TrayProxyGroup {
            name: group_name,
            now,
            nodes: visible_nodes,
            truncated,
        });
        if result.len() >= max_groups {
            break;
        }
    }

    result
}

fn format_node_label(node: &TrayProxyNodeItem) -> String {
    match node.delay_ms {
        Some(ms) => format!("{} ({} ms)", node.name, ms),
        None => node.name.clone(),
    }
}

fn format_group_label(group: &TrayProxyGroup) -> String {
    if group.now.is_empty() {
        group.name.clone()
    } else {
        format!("{} ({})", group.name, group.now)
    }
}

fn format_tray_tooltip(
    locale: Locale,
    core_status: &str,
    proxy: &ProxySettings,
) -> String {
    let strings = locale.strings();
    let status_label = match core_status {
        "running" => strings.tray_status_running,
        "starting" | "installing" => strings.tray_status_starting,
        "restarting" => strings.tray_status_restarting,
        "stopping" => strings.tray_status_stopping,
        _ => strings.tray_status_stopped,
    };

    if core_status == "running" {
        let mode_label = match proxy.mode.as_str() {
            "global" => strings.tray_mode_global,
            "direct" => strings.tray_mode_direct,
            _ => strings.tray_mode_rule,
        };
        format!("Singland — {status_label} ({mode_label} · :{})", proxy.port)
    } else {
        format!("Singland — {status_label}")
    }
}

fn current_proxy_settings(app: &AppHandle) -> ProxySettings {
    app.try_state::<SettingsManager>()
        .map(|s| load_proxy_settings(&s))
        .unwrap_or_default()
}

fn current_profiles(app: &AppHandle) -> (Vec<SavedProfileInfo>, Option<String>) {
    let Some(settings) = app.try_state::<SettingsManager>() else {
        return (Vec::new(), None);
    };
    let profiles = singbox::list_saved_profiles(&settings);
    let selected_id = settings.get_string("profile.selected");
    (profiles, selected_id)
}

fn current_shell_label(app: &AppHandle) -> String {
    app.try_state::<SettingsManager>()
        .map(|s| dev_tools::load_preferred_shell(&s).display_label().to_string())
        .unwrap_or_else(|| dev_tools::TerminalShell::default_for_os().display_label().to_string())
}

fn build_tray_menu(
    app: &AppHandle,
    locale: Locale,
    proxy: &ProxySettings,
) -> Result<(Menu<Wry>, HashMap<String, TrayDynamicAction>), Box<dyn std::error::Error>> {
    let strings = locale.strings();
    let mut action_map: HashMap<String, TrayDynamicAction> = HashMap::new();

    let (core_status, selector_groups) = match app.try_state::<TrayState>() {
        Some(state) => (state.core_status(), state.selector_groups(&proxy.mode)),
        None => ("stopped".to_string(), Vec::new()),
    };
    let (profiles, selected_profile_id) = current_profiles(app);
    let selected_profile = selected_profile_id
        .as_deref()
        .and_then(|id| profiles.iter().find(|p| p.id == id));

    let is_running = core_status == "running";
    let is_busy = matches!(
        core_status.as_str(),
        "starting" | "installing" | "restarting" | "stopping"
    );

    let status_text = match core_status.as_str() {
        "running" => match selected_profile {
            Some(p) => format!("● {} · {}", strings.tray_status_running, p.name),
            None => format!("● {}", strings.tray_status_running),
        },
        "starting" | "installing" => format!("◐ {}", strings.tray_status_starting),
        "restarting" => format!("◐ {}", strings.tray_status_restarting),
        "stopping" => format!("◐ {}", strings.tray_status_stopping),
        _ => format!("○ {}", strings.tray_status_stopped),
    };
    let status_item = MenuItemBuilder::with_id("core-status", status_text)
        .enabled(false)
        .build(app)?;

    let core_toggle_item = if is_running {
        MenuItemBuilder::with_id("core-stop", strings.tray_core_stop)
            .enabled(!is_busy)
            .build(app)?
    } else {
        MenuItemBuilder::with_id("core-start", strings.tray_core_start)
            .enabled(!is_busy && selected_profile.is_some())
            .build(app)?
    };
    let core_restart_item = MenuItemBuilder::with_id("core-restart", strings.tray_core_restart)
        .enabled(is_running && !is_busy)
        .build(app)?;

    let system_proxy_item =
        CheckMenuItemBuilder::with_id("system-proxy", strings.tray_system_proxy)
            .checked(proxy.system_proxy)
            .build(app)?;
    let tun_mode_item = CheckMenuItemBuilder::with_id("tun-mode", strings.tray_tun_mode)
        .checked(proxy.tun.enabled)
        .build(app)?;

    let mode_rule = CheckMenuItemBuilder::with_id("mode-rule", strings.tray_mode_rule)
        .checked(proxy.mode == "rule")
        .build(app)?;
    let mode_global = CheckMenuItemBuilder::with_id("mode-global", strings.tray_mode_global)
        .checked(proxy.mode == "global")
        .build(app)?;
    let mode_direct = CheckMenuItemBuilder::with_id("mode-direct", strings.tray_mode_direct)
        .checked(proxy.mode == "direct")
        .build(app)?;
    let mode_submenu = SubmenuBuilder::with_id(app, "mode-submenu", strings.tray_mode_menu)
        .item(&mode_rule)
        .item(&mode_global)
        .item(&mode_direct)
        .build()?;

    // Profiles submenu
    let mut profiles_builder =
        SubmenuBuilder::with_id(app, "profiles-submenu", strings.tray_profiles_menu);
    if profiles.is_empty() {
        let empty_item = MenuItemBuilder::with_id("profiles-empty", strings.tray_no_profiles)
            .enabled(false)
            .build(app)?;
        profiles_builder = profiles_builder.item(&empty_item);
    } else {
        for (idx, profile) in profiles.iter().enumerate() {
            let item_id = format!("profile:{idx}");
            let is_selected = selected_profile_id.as_deref() == Some(profile.id.as_str());
            let item = CheckMenuItemBuilder::with_id(&item_id, &profile.name)
                .checked(is_selected)
                .build(app)?;
            action_map.insert(item_id, TrayDynamicAction::SelectProfile(profile.id.clone()));
            profiles_builder = profiles_builder.item(&item);
        }
    }
    let profiles_submenu = profiles_builder.build()?;

    // Nodes submenu
    let mut nodes_builder =
        SubmenuBuilder::with_id(app, "nodes-submenu", strings.tray_nodes_menu);
    if !is_running {
        let stopped_item =
            MenuItemBuilder::with_id("nodes-core-stopped", strings.tray_nodes_core_stopped)
                .enabled(false)
                .build(app)?;
        nodes_builder = nodes_builder.item(&stopped_item);
    } else if selector_groups.is_empty() {
        let empty_item = MenuItemBuilder::with_id("nodes-empty", strings.tray_nodes_empty)
            .enabled(false)
            .build(app)?;
        nodes_builder = nodes_builder.item(&empty_item);
    } else {
        for (g_idx, group) in selector_groups.iter().enumerate() {
            let group_id = format!("node-group:{g_idx}");
            let mut group_builder =
                SubmenuBuilder::with_id(app, &group_id, format_group_label(group));
            for (n_idx, node) in group.nodes.iter().enumerate() {
                let node_id = format!("node:{g_idx}:{n_idx}");
                let item = CheckMenuItemBuilder::with_id(&node_id, format_node_label(node))
                    .checked(group.now == node.name)
                    .build(app)?;
                action_map.insert(
                    node_id,
                    TrayDynamicAction::SelectNode {
                        group: group.name.clone(),
                        node: node.name.clone(),
                    },
                );
                group_builder = group_builder.item(&item);
            }
            if group.truncated {
                let open_nodes_item =
                    MenuItemBuilder::with_id("open-nodes", strings.tray_open_nodes).build(app)?;
                group_builder = group_builder.separator().item(&open_nodes_item);
            }
            let group_submenu = group_builder.build()?;
            nodes_builder = nodes_builder.item(&group_submenu);
        }
    }
    let nodes_submenu = nodes_builder.build()?;

    let shell_label = current_shell_label(app);
    let copy_terminal_label = format!("{} ({})", strings.tray_copy_terminal_proxy, shell_label);
    let copy_terminal_item =
        MenuItemBuilder::with_id("copy-terminal-proxy", copy_terminal_label).build(app)?;

    let check_updates_item =
        MenuItemBuilder::with_id("check-updates", strings.tray_check_updates).build(app)?;
    let open_item = MenuItemBuilder::with_id("open", strings.tray_open).build(app)?;
    let quit_item = MenuItemBuilder::with_id("quit", strings.tray_quit).build(app)?;

    let menu = MenuBuilder::new(app)
        .item(&status_item)
        .item(&core_toggle_item)
        .item(&core_restart_item)
        .separator()
        .item(&system_proxy_item)
        .item(&tun_mode_item)
        .item(&mode_submenu)
        .separator()
        .item(&profiles_submenu)
        .item(&nodes_submenu)
        .separator()
        .item(&copy_terminal_item)
        .separator()
        .item(&check_updates_item)
        .item(&open_item)
        .item(&quit_item)
        .build()?;

    Ok((menu, action_map))
}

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

fn spawn_tray_nodes_fetch(app: AppHandle, generation: u64) {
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

pub fn setup_tray(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    let locale = app
        .try_state::<I18nState>()
        .map(|s| s.current())
        .unwrap_or(Locale::En);
    let proxy = current_proxy_settings(app);
    let style = tray_panel::current_tray_menu_style(app);
    let hover_card = tray_panel::current_tray_hover_card(app);

    let icon = Image::from_bytes(include_bytes!("../../icons/logo-32.png"))?;

    let mut builder = TrayIconBuilder::with_id("main-tray")
        .icon(icon)
        .show_menu_on_left_click(false);

    if !hover_card {
        let initial_tooltip = format_tray_tooltip(locale, "stopped", &proxy);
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
                            if !err.starts_with("PRIVILEGE_REQUIRED:") {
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
                            if !err.starts_with("PRIVILEGE_REQUIRED:") {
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
                            if !err.starts_with("PRIVILEGE_REQUIRED:") {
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
                                        if !err.starts_with("PRIVILEGE_REQUIRED:") {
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
                } => {
                    if tray_panel::current_tray_menu_style(app) == TrayMenuStyle::Panel {
                        tray_panel::toggle_panel_at(app, rect, position);
                    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nodes::ProxyHistoryItem;

    fn make_node(name: &str, proxy_type: &str, now: Option<&str>, all: Vec<&str>, delay: Option<u64>) -> ProxyNodeDto {
        ProxyNodeDto {
            name: name.to_string(),
            proxy_type: proxy_type.to_string(),
            now: now.map(str::to_string),
            all: all.into_iter().map(str::to_string).collect(),
            history: delay
                .map(|d| vec![ProxyHistoryItem { time: String::new(), delay: d }])
                .unwrap_or_default(),
            udp: true,
        }
    }

    #[test]
    fn builds_selector_groups_respecting_mode_and_truncation_keeps_active_node() {
        let mut proxies = HashMap::new();
        let mut many_nodes: Vec<String> = (1..=40).map(|i| format!("Node-{i:02}")).collect();
        let many_refs: Vec<&str> = many_nodes.iter().map(String::as_str).collect();
        for name in &many_nodes {
            proxies.insert(
                name.clone(),
                make_node(name, "Shadowsocks", None, vec![], Some(42)),
            );
        }
        proxies.insert(
            "Proxy".to_string(),
            make_node("Proxy", "Selector", Some("Node-38"), many_refs.clone(), None),
        );
        proxies.insert(
            "Auto".to_string(),
            make_node("Auto", "URLTest", Some("Node-01"), vec!["Node-01"], None),
        );
        proxies.insert(
            "GLOBAL".to_string(),
            make_node("GLOBAL", "Selector", Some("Proxy"), vec!["Proxy", "Auto"], None),
        );
        many_nodes.clear();

        let rule_groups = build_tray_proxy_groups(&proxies, "rule");
        assert_eq!(rule_groups.len(), 1);
        assert_eq!(rule_groups[0].name, "Proxy");
        assert!(rule_groups[0].truncated);
        assert_eq!(rule_groups[0].nodes.len(), MAX_TRAY_NODES_PER_GROUP);
        assert!(rule_groups[0].nodes.iter().any(|n| n.name == "Node-38"));

        let global_groups = build_tray_proxy_groups(&proxies, "global");
        assert_eq!(global_groups.len(), 2);
        assert_eq!(global_groups[0].name, "GLOBAL");
        assert_eq!(global_groups[1].name, "Proxy");
    }

    #[test]
    fn formats_tooltip_with_status_mode_and_port() {
        let proxy = ProxySettings {
            mode: "global".to_string(),
            port: 10808,
            ..ProxySettings::default()
        };
        let running = format_tray_tooltip(Locale::En, "running", &proxy);
        assert!(running.contains("Running"));
        assert!(running.contains("Global"));
        assert!(running.contains(":10808"));

        let stopped = format_tray_tooltip(Locale::ZhCn, "stopped", &proxy);
        assert!(stopped.contains("已停止"));
    }
}
