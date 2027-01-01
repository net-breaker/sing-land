mod app_metadata;
mod autostart;
pub use singland_core::clash_converter;
mod config;
mod config_pipeline;
mod connections;
mod ctl_server;
mod custom_hosts;
mod deep_link;
mod dev_tools;
mod dns_settings;
mod editor;
mod endpoints;
pub use singland_core::errors;
mod i18n;
mod lan_share;
mod local_apps;
mod logger;
mod nodes;
mod privileged_service;
mod profiles;
mod proxy_settings;
mod rules;
mod settings;
mod shortcuts;
mod singbox;
pub use singland_core::singbox_config_utils;
pub use singland_core::singbox_migrator;
mod subscriptions;
mod system_proxy;
mod tray;
mod tray_anchor;
mod tray_panel;
#[cfg(target_os = "windows")]
mod tray_panel_win;
mod updater;
mod window;

use config::AppConfig;
use ctl_server::CtlServerHandle;
use editor::EditorManager;
use i18n::I18nState;
use privileged_service::PrivilegedServiceClient;
use profiles::ProfileWatcherState;
use settings::SettingsManager;
use shortcuts::ShortcutManagerState;
use singbox::SingboxManager;
use tauri::Manager;
use tray::TrayState;
use updater::UpdaterManager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            let urls: Vec<String> = argv
                .into_iter()
                .skip(1)
                .filter(|arg| {
                    let lower = arg.to_ascii_lowercase();
                    lower.starts_with("singland://") || lower.starts_with("clash://")
                })
                .collect();
            if urls.is_empty() {
                deep_link::focus_main_window(app);
            } else {
                deep_link::handle_urls(app, urls);
            }
        }))
        .plugin(tauri_plugin_deep_link::init())
        .plugin(
            tauri_plugin_window_state::Builder::new()
                .with_filter(|label| label == "main")
                .with_state_flags(
                    tauri_plugin_window_state::StateFlags::all()
                        .difference(tauri_plugin_window_state::StateFlags::DECORATIONS)
                        .difference(tauri_plugin_window_state::StateFlags::VISIBLE),
                )
                .build(),
        )
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    shortcuts::handle_shortcut_event(app, shortcut, event.state());
                })
                .build(),
        )
        .plugin(tauri_plugin_os::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let app_config = AppConfig::load(app.handle())?;
            let log_guard = logger::init_logger(&app_config.logger_directory, &app_config.log_level);
            app.manage(log_guard);

            let settings_manager = SettingsManager::new(&app_config.setting_directory)?;
            let i18n_state = I18nState::new(&settings_manager);
            let service_client = PrivilegedServiceClient::new(&app_config);
            let singbox_manager = SingboxManager::new(app_config.clone(), service_client.clone());
            let updater_manager = UpdaterManager::new(app_config.version.clone());
            let editor_manager = EditorManager::default();
            let profile_watcher = profiles::start_profiles_watcher(
                app.handle().clone(),
                &app_config.profiles_directory,
            )?;

            app.manage(app_config);
            app.manage(settings_manager);
            app.manage(i18n_state);
            app.manage(service_client);
            app.manage(singbox_manager);
            app.manage(updater_manager);
            app.manage(editor_manager);
            app.manage(ProfileWatcherState(std::sync::Mutex::new(Some(
                profile_watcher,
            ))));
            app.manage(deep_link::PendingDeepLinkState::default());
            app.manage(TrayState::default());
            app.manage(tray_panel::TrayPanelManager::default());
            app.manage(ShortcutManagerState::default());
            app.manage(app_metadata::AppMetadataCache::default());

            let ctl_handle = match CtlServerHandle::start(app.handle().clone()) {
                Ok(handle) => handle,
                Err(err) => {
                    tracing::warn!(
                        category = "CtlServer",
                        "Failed to start local control IPC server: {}",
                        err
                    );
                    CtlServerHandle::disabled()
                }
            };
            app.manage(ctl_handle);

            window::setup_main_window(app.handle())?;
            tray::setup_tray(app.handle())?;
            shortcuts::setup_shortcuts(app.handle());
            deep_link::setup_deep_link(app);

            // Spawn background startup work after the window & tray are initialized so cold launch
            // shows the UI immediately and overlaps core startup with WebView boot.
            autostart::spawn_sync_on_startup(app.handle().clone());
            {
                let cfg = app.state::<AppConfig>().inner().clone();
                app.state::<PrivilegedServiceClient>()
                    .ensure_ready_in_background(cfg);
            }
            singbox::spawn_autostart_if_enabled(app.handle().clone());
            updater::spawn_background_checker(app.handle().clone());

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            config::get_app_config,
            autostart::get_autostart,
            autostart::set_autostart,
            settings::get_all_settings,
            settings::set_setting,
            settings::delete_setting,
            proxy_settings::get_proxy_settings,
            proxy_settings::save_proxy_settings,
            proxy_settings::set_proxy_mode,
            proxy_settings::set_system_proxy,
            dns_settings::get_dns_settings,
            dns_settings::save_dns_settings,
            dns_settings::get_dns_overview,
            dns_settings::flush_fakeip_cache,
            dns_settings::clear_cache_db,
            proxy_settings::set_tun_enabled,
            dev_tools::get_terminal_proxy_command,
            dev_tools::copy_terminal_proxy_command,
            dev_tools::get_terminal_shell_preference,
            dev_tools::set_terminal_shell_preference,
            ctl_server::get_cli_install_status,
            ctl_server::install_cli_tool,
            ctl_server::uninstall_cli_tool,
            lan_share::get_lan_share_info,
            lan_share::generate_qr_svg_path,
            shortcuts::get_shortcut_settings,
            shortcuts::save_shortcut_settings,
            shortcuts::set_shortcuts_paused,
            i18n::get_language,
            i18n::set_language,
            logger::log_message,
            logger::export_logs,
            singbox::start_singbox,
            singbox::stop_singbox,
            singbox::restart_singbox,
            singbox::get_singbox_status,
            nodes::get_proxies,
            nodes::select_proxy,
            nodes::test_proxy_delay,
            nodes::test_nodes_delay,
            nodes::test_group_delay,
            connections::get_connections,
            connections::close_connection,
            connections::close_all_connections,
            app_metadata::resolve_app_metadata,
            local_apps::list_local_apps,
            local_apps::inspect_local_app,
            local_apps::record_recent_app_paths,
            rules::get_rules,
            rules::get_profile_rules_overview,
            rules::get_custom_rules,
            rules::save_custom_rules,
            endpoints::get_managed_endpoints,
            endpoints::save_managed_endpoints,
            endpoints::get_endpoints_overview,
            endpoints::generate_wireguard_keypair,
            endpoints::parse_wireguard_conf,
            endpoints::format_wireguard_conf,
            endpoints::export_wireguard_conf,
            endpoints::probe_endpoint_target,
            endpoints::clear_tailscale_state,
            custom_hosts::get_custom_hosts,
            custom_hosts::save_custom_hosts,
            custom_hosts::parse_hosts_text,
            profiles::file_exists,
            profiles::is_file,
            profiles::read_text_file,
            profiles::read_wireguard_conf_file,
            profiles::write_text_file,
            profiles::delete_file,
            profiles::copy_profile_file,
            profiles::import_profile_file,
            subscriptions::fetch_remote_profile,
            deep_link::take_pending_deep_links,
            editor::open_editor,
            editor::get_editor_file_path,
            editor::watch_editor_file,
            editor::unwatch_editor_file,
            editor::toggle_editor_devtools,
            editor::get_singbox_schema,
            editor::validate_editor_config,
            editor::format_editor_config,
            editor::migrate_editor_config,
            updater::get_updater_state,
            updater::get_updater_settings,
            updater::save_updater_settings,
            updater::check_for_updates,
            updater::download_update,
            updater::install_update_and_restart,
            updater::skip_update_version,
            tray_panel::get_tray_panel_state,
            tray_panel::tray_panel_resize,
            tray_panel::tray_panel_hide,
            tray_panel::tray_panel_action,
            tray_panel::get_tray_menu_style,
            tray_panel::set_tray_menu_style,
            tray_panel::get_tray_hover_card,
            tray_panel::set_tray_hover_card,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application");

    app.run(|app_handle, event| {
        if let tauri::RunEvent::Exit = event {
            if let Some(ctl) = app_handle.try_state::<CtlServerHandle>() {
                ctl.shutdown();
            }
            if let Some(sb) = app_handle.try_state::<SingboxManager>() {
                tauri::async_runtime::block_on(sb.shutdown());
            }
        }
    });
}
