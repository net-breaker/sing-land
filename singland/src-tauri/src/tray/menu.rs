#[allow(unused_imports)]
use super::*;

pub(super) fn format_node_label(node: &TrayProxyNodeItem) -> String {
    match node.delay_ms {
        Some(ms) => format!("{} ({} ms)", node.name, ms),
        None => node.name.clone(),
    }
}

pub(super) fn format_group_label(group: &TrayProxyGroup) -> String {
    if group.now.is_empty() {
        group.name.clone()
    } else {
        format!("{} ({})", group.name, group.now)
    }
}

pub(super) fn format_tray_tooltip(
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

pub(super) fn current_proxy_settings(app: &AppHandle) -> ProxySettings {
    app.try_state::<SettingsManager>()
        .map(|s| load_proxy_settings(&s))
        .unwrap_or_default()
}

pub(super) fn current_profiles(app: &AppHandle) -> (Vec<SavedProfileInfo>, Option<String>) {
    let Some(settings) = app.try_state::<SettingsManager>() else {
        return (Vec::new(), None);
    };
    let profiles = singbox::list_saved_profiles(&settings);
    let selected_id = settings.get_string("profile.selected");
    (profiles, selected_id)
}

pub(super) fn current_shell_label(app: &AppHandle) -> String {
    app.try_state::<SettingsManager>()
        .map(|s| dev_tools::load_preferred_shell(&s).display_label().to_string())
        .unwrap_or_else(|| dev_tools::TerminalShell::default_for_os().display_label().to_string())
}

pub(super) type BuiltTrayMenu = (Menu<Wry>, HashMap<String, TrayDynamicAction>);

pub(super) fn build_tray_menu(
    app: &AppHandle,
    locale: Locale,
    proxy: &ProxySettings,
) -> Result<BuiltTrayMenu, Box<dyn std::error::Error>> {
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

