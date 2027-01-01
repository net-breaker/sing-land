use crate::dev_tools::{format_terminal_proxy_command, TerminalShell};
use crate::singbox::SavedProfileInfo;
use singland_ctl::protocol::{
    ERR_AMBIGUOUS, ERR_INTERNAL, ERR_NOT_FOUND, ERR_PRIVILEGE_REQUIRED,
};

#[cfg(unix)]
use crate::config::AppConfig;
#[cfg(unix)]
use crate::dev_tools::load_preferred_shell;
#[cfg(unix)]
use crate::nodes;
#[cfg(unix)]
use crate::proxy_settings::{
    apply_proxy_mode_change, apply_system_proxy_change, apply_tun_enabled_change,
    load_proxy_settings,
};
#[cfg(unix)]
use crate::settings::SettingsManager;
#[cfg(unix)]
use crate::singbox::{self, SingboxManager};
#[cfg(unix)]
use crate::tray::{self, build_tray_proxy_groups_with_limits, TrayState};
#[cfg(unix)]
use singland_ctl::protocol::{
    CorePayload, CtlData, CtlRequest, CtlResponse, EnvPayload, GroupActiveRef, ModePayload,
    NodeListPayload, NodeSelectPayload, NodeTestPayload, ProfileListPayload, ProfileRef,
    ProfileSelectPayload, ProfileSummary, ProxyGroupSummary, ProxyNodeSummary, StatusPayload,
    TogglePayload, TunStatusSummary, UiPayload, ERR_BAD_REQUEST,
};
#[cfg(unix)]
use std::collections::{BTreeMap, HashMap};
#[cfg(unix)]
use tauri::{AppHandle, Emitter, Manager};

pub(crate) fn next_toggled_mode(current: &str) -> &'static str {
    if current.eq_ignore_ascii_case("global") {
        "rule"
    } else {
        "global"
    }
}

pub(crate) fn next_cycled_mode(current: &str) -> &'static str {
    match current.trim().to_ascii_lowercase().as_str() {
        "rule" => "global",
        "global" => "direct",
        _ => "rule",
    }
}

pub(crate) fn classify_backend_error(err: &str) -> (&'static str, String) {
    if let Some(reasons) = err.strip_prefix(crate::errors::PRIVILEGE_REQUIRED_PREFIX) {
        let detail = reasons.trim();
        let message = if detail.is_empty() {
            "Privileged service elevation is required for this operation".to_string()
        } else {
            format!("Privileged service elevation is required ({detail})")
        };
        return (ERR_PRIVILEGE_REQUIRED, message);
    }
    if err == "NO_PROFILE_SELECTED" {
        return (ERR_NOT_FOUND, "No profile is currently selected".to_string());
    }
    (ERR_INTERNAL, err.to_string())
}

/// Resolves a user-supplied profile target (ID or name) using deterministic precedence:
/// 1. Exact ID match
/// 2. Exact name match (case-sensitive)
/// 3. Case-insensitive name match
///
/// Returns `(error_code, message)` when missing or ambiguous.
pub(crate) fn resolve_profile_target<'a>(
    profiles: &'a [SavedProfileInfo],
    raw_target: &str,
) -> Result<&'a SavedProfileInfo, (&'static str, String)> {
    let target = raw_target.trim();
    if target.is_empty() {
        return Err((ERR_NOT_FOUND, "Profile target cannot be empty".to_string()));
    }

    if let Some(exact_id) = profiles.iter().find(|p| p.id == target) {
        return Ok(exact_id);
    }

    let exact_name_matches: Vec<&SavedProfileInfo> =
        profiles.iter().filter(|p| p.name == target).collect();
    if exact_name_matches.len() == 1 {
        return Ok(exact_name_matches[0]);
    }
    if exact_name_matches.len() > 1 {
        let ids: Vec<&str> = exact_name_matches.iter().map(|p| p.id.as_str()).collect();
        return Err((
            ERR_AMBIGUOUS,
            format!(
                "Multiple profiles match name '{target}'; specify an ID instead: {}",
                ids.join(", ")
            ),
        ));
    }

    let ci_matches: Vec<&SavedProfileInfo> = profiles
        .iter()
        .filter(|p| p.name.eq_ignore_ascii_case(target))
        .collect();
    if ci_matches.len() == 1 {
        return Ok(ci_matches[0]);
    }
    if ci_matches.len() > 1 {
        let choices: Vec<String> = ci_matches
            .iter()
            .map(|p| format!("{} ({})", p.name, p.id))
            .collect();
        return Err((
            ERR_AMBIGUOUS,
            format!(
                "Multiple profiles match '{target}' (case-insensitive); specify an ID instead: {}",
                choices.join(", ")
            ),
        ));
    }

    Err((ERR_NOT_FOUND, format!("Profile '{target}' not found")))
}

/// Formats shell proxy export statements, adding `fish` support on top of `dev_tools::TerminalShell`.
pub(crate) fn format_env_command_for_shell(
    raw_shell: Option<&str>,
    preferred: TerminalShell,
    port: u16,
) -> Result<(String, String), String> {
    if let Some(raw) = raw_shell.map(str::trim).filter(|s| !s.is_empty()) {
        if raw.eq_ignore_ascii_case("fish") {
            let cmd = format!(
                "set -gx HTTP_PROXY http://127.0.0.1:{port}; set -gx HTTPS_PROXY http://127.0.0.1:{port}; set -gx ALL_PROXY socks5://127.0.0.1:{port}; set -gx http_proxy http://127.0.0.1:{port}; set -gx https_proxy http://127.0.0.1:{port}; set -gx all_proxy socks5://127.0.0.1:{port}"
            );
            return Ok(("fish".to_string(), cmd));
        }
        let parsed = TerminalShell::from_str_opt(raw).ok_or_else(|| {
            format!("Unsupported shell '{raw}'; expected bash, zsh, sh, fish, pwsh, powershell, or cmd")
        })?;
        return Ok((
            parsed.as_str().to_string(),
            format_terminal_proxy_command(parsed, port),
        ));
    }

    Ok((
        preferred.as_str().to_string(),
        format_terminal_proxy_command(preferred, port),
    ))
}

#[cfg(unix)]
pub(super) async fn dispatch_request(app: &AppHandle, request: CtlRequest) -> CtlResponse {
    match request {
        CtlRequest::Status => handle_status(app).await,
        CtlRequest::ModeGet => handle_mode_get(app),
        CtlRequest::ModeSet { mode } => handle_mode_set(app, &mode).await,
        CtlRequest::ModeToggle => {
            let current = load_proxy_settings(&app.state::<SettingsManager>()).mode;
            handle_mode_set(app, next_toggled_mode(&current)).await
        }
        CtlRequest::ModeCycle => {
            let current = load_proxy_settings(&app.state::<SettingsManager>()).mode;
            handle_mode_set(app, next_cycled_mode(&current)).await
        }
        CtlRequest::TunGet => {
            let enabled = load_proxy_settings(&app.state::<SettingsManager>())
                .tun
                .enabled;
            CtlResponse::ok(CtlData::Toggle(TogglePayload {
                target: "tun".to_string(),
                enabled,
                previous_enabled: enabled,
                changed: false,
            }))
        }
        CtlRequest::TunSet { enabled } => handle_tun_set(app, enabled).await,
        CtlRequest::TunToggle => {
            let current = load_proxy_settings(&app.state::<SettingsManager>())
                .tun
                .enabled;
            handle_tun_set(app, !current).await
        }
        CtlRequest::SysproxyGet => {
            let enabled = load_proxy_settings(&app.state::<SettingsManager>()).system_proxy;
            CtlResponse::ok(CtlData::Toggle(TogglePayload {
                target: "sysproxy".to_string(),
                enabled,
                previous_enabled: enabled,
                changed: false,
            }))
        }
        CtlRequest::SysproxySet { enabled } => handle_sysproxy_set(app, enabled).await,
        CtlRequest::SysproxyToggle => {
            let current = load_proxy_settings(&app.state::<SettingsManager>()).system_proxy;
            handle_sysproxy_set(app, !current).await
        }
        CtlRequest::CoreStatus => handle_core_status(app).await,
        CtlRequest::CoreStart => handle_core_start(app).await,
        CtlRequest::CoreStop => handle_core_stop(app).await,
        CtlRequest::CoreRestart => handle_core_restart(app).await,
        CtlRequest::CoreToggle => handle_core_toggle(app).await,
        CtlRequest::ProfileList => handle_profile_list(app),
        CtlRequest::ProfileSelect { target } => handle_profile_select(app, &target).await,
        CtlRequest::NodeList { group } => handle_node_list(app, group.as_deref()).await,
        CtlRequest::NodeSelect { group, node } => handle_node_select(app, &group, &node).await,
        CtlRequest::NodeTest {
            target,
            is_group,
            url,
            timeout_ms,
        } => handle_node_test(app, &target, is_group, url, timeout_ms).await,
        CtlRequest::EnvCommand { shell } => handle_env_command(app, shell.as_deref()),
        CtlRequest::OpenUi { route } => handle_open_ui(app, route),
    }
}

#[cfg(unix)]
fn selected_profile_ref(settings: &SettingsManager) -> Option<ProfileRef> {
    singbox::resolve_selected_profile(settings).map(|p| ProfileRef {
        id: p.id,
        name: p.name,
    })
}

#[cfg(unix)]
async fn handle_status(app: &AppHandle) -> CtlResponse {
    let config = app.state::<AppConfig>();
    let settings = app.state::<SettingsManager>();
    let singbox = app.state::<SingboxManager>();

    let proxy = load_proxy_settings(&settings);
    let core_status = singbox.status().await;
    let active_backend = singbox.active_backend().await;
    let profile = selected_profile_ref(&settings);

    let mut groups: Vec<GroupActiveRef> = app
        .try_state::<TrayState>()
        .map(|s| {
            s.all_selector_groups(&proxy.mode)
                .into_iter()
                .map(|g| GroupActiveRef {
                    name: g.name,
                    now: g.now,
                })
                .collect()
        })
        .unwrap_or_default();

    if core_status == "running" && groups.is_empty() {
        if let Ok(resp) = nodes::fetch_proxies_for_manager(&singbox).await {
            let empty_delays = HashMap::new();
            groups = build_tray_proxy_groups_with_limits(
                &resp.proxies,
                &empty_delays,
                &proxy.mode,
                usize::MAX,
                usize::MAX,
            )
            .into_iter()
            .map(|g| GroupActiveRef {
                name: g.name,
                now: g.now,
            })
            .collect();
        }
    }

    CtlResponse::ok(CtlData::Status(StatusPayload {
        app_running: true,
        app_version: config.version.clone(),
        pid: std::process::id(),
        core_status,
        active_backend,
        mode: proxy.mode,
        port: proxy.port,
        allow_lan: proxy.allow_lan,
        system_proxy: proxy.system_proxy,
        tun: TunStatusSummary {
            enabled: proxy.tun.enabled,
            stack: proxy.tun.stack,
            strict_route: proxy.tun.strict_route,
            mtu: proxy.tun.mtu,
        },
        profile,
        groups,
    }))
}

#[cfg(unix)]
fn handle_mode_get(app: &AppHandle) -> CtlResponse {
    let settings = app.state::<SettingsManager>();
    let mode = load_proxy_settings(&settings).mode;
    CtlResponse::ok(CtlData::Mode(ModePayload {
        mode: mode.clone(),
        previous_mode: mode,
        changed: false,
    }))
}

#[cfg(unix)]
async fn handle_mode_set(app: &AppHandle, target_mode: &str) -> CtlResponse {
    let previous_mode = load_proxy_settings(&app.state::<SettingsManager>()).mode;
    match apply_proxy_mode_change(app, target_mode).await {
        Ok(saved) => CtlResponse::ok(CtlData::Mode(ModePayload {
            changed: previous_mode != saved.mode,
            mode: saved.mode,
            previous_mode,
        })),
        Err(err) => {
            if err.starts_with("Invalid proxy mode") {
                CtlResponse::err(ERR_BAD_REQUEST, err)
            } else {
                let (code, message) = classify_backend_error(&err);
                CtlResponse::err(code, message)
            }
        }
    }
}

#[cfg(unix)]
async fn handle_tun_set(app: &AppHandle, enabled: bool) -> CtlResponse {
    let previous_enabled = load_proxy_settings(&app.state::<SettingsManager>())
        .tun
        .enabled;
    match apply_tun_enabled_change(app, enabled).await {
        Ok(saved) => CtlResponse::ok(CtlData::Toggle(TogglePayload {
            target: "tun".to_string(),
            enabled: saved.tun.enabled,
            previous_enabled,
            changed: previous_enabled != saved.tun.enabled,
        })),
        Err(err) => {
            let (code, message) = classify_backend_error(&err);
            CtlResponse::err(code, message)
        }
    }
}

#[cfg(unix)]
async fn handle_sysproxy_set(app: &AppHandle, enabled: bool) -> CtlResponse {
    let previous_enabled = load_proxy_settings(&app.state::<SettingsManager>()).system_proxy;
    match apply_system_proxy_change(app, enabled).await {
        Ok(saved) => CtlResponse::ok(CtlData::Toggle(TogglePayload {
            target: "sysproxy".to_string(),
            enabled: saved.system_proxy,
            previous_enabled,
            changed: previous_enabled != saved.system_proxy,
        })),
        Err(err) => {
            let (code, message) = classify_backend_error(&err);
            CtlResponse::err(code, message)
        }
    }
}

#[cfg(unix)]
async fn build_core_payload(app: &AppHandle) -> CorePayload {
    let singbox = app.state::<SingboxManager>();
    let settings = app.state::<SettingsManager>();
    CorePayload {
        core_status: singbox.status().await,
        active_backend: singbox.active_backend().await,
        profile: selected_profile_ref(&settings),
    }
}

#[cfg(unix)]
async fn handle_core_status(app: &AppHandle) -> CtlResponse {
    CtlResponse::ok(CtlData::Core(build_core_payload(app).await))
}

#[cfg(unix)]
async fn handle_core_start(app: &AppHandle) -> CtlResponse {
    match singbox::start_selected_profile(app).await {
        Ok(()) => CtlResponse::ok(CtlData::Core(build_core_payload(app).await)),
        Err(err) => {
            let (code, message) = classify_backend_error(&err);
            CtlResponse::err(code, message)
        }
    }
}

#[cfg(unix)]
async fn handle_core_stop(app: &AppHandle) -> CtlResponse {
    match singbox::stop_core_and_persist(app).await {
        Ok(()) => CtlResponse::ok(CtlData::Core(build_core_payload(app).await)),
        Err(err) => {
            let (code, message) = classify_backend_error(&err);
            CtlResponse::err(code, message)
        }
    }
}

#[cfg(unix)]
async fn handle_core_restart(app: &AppHandle) -> CtlResponse {
    match singbox::restart_active_profile(app).await {
        Ok(()) => CtlResponse::ok(CtlData::Core(build_core_payload(app).await)),
        Err(err) => {
            let (code, message) = classify_backend_error(&err);
            CtlResponse::err(code, message)
        }
    }
}

#[cfg(unix)]
async fn handle_core_toggle(app: &AppHandle) -> CtlResponse {
    let status = app.state::<SingboxManager>().status().await;
    let is_active = matches!(
        status.as_str(),
        "running" | "starting" | "installing" | "restarting"
    );
    if is_active {
        handle_core_stop(app).await
    } else {
        handle_core_start(app).await
    }
}

#[cfg(unix)]
fn handle_profile_list(app: &AppHandle) -> CtlResponse {
    let settings = app.state::<SettingsManager>();
    let selected_id = settings.get_string("profile.selected");
    let profiles = singbox::list_saved_profiles(&settings)
        .into_iter()
        .map(|p| {
            let selected = selected_id.as_deref() == Some(p.id.as_str());
            ProfileSummary {
                id: p.id,
                name: p.name,
                selected,
            }
        })
        .collect();
    CtlResponse::ok(CtlData::ProfileList(ProfileListPayload {
        selected_id,
        profiles,
    }))
}

#[cfg(unix)]
async fn handle_profile_select(app: &AppHandle, target: &str) -> CtlResponse {
    let settings = app.state::<SettingsManager>();
    let saved = singbox::list_saved_profiles(&settings);
    let matched = match resolve_profile_target(&saved, target) {
        Ok(p) => p.clone(),
        Err((code, msg)) => return CtlResponse::err(code, msg),
    };

    let status_before = app.state::<SingboxManager>().status().await;
    let was_active = matches!(
        status_before.as_str(),
        "running" | "starting" | "installing" | "restarting"
    );

    match singbox::select_profile_from_backend(app, &matched.id).await {
        Ok(()) => CtlResponse::ok(CtlData::ProfileSelect(ProfileSelectPayload {
            profile: ProfileSummary {
                id: matched.id,
                name: matched.name,
                selected: true,
            },
            restarted_core: was_active,
        })),
        Err(err) => {
            let (code, message) = classify_backend_error(&err);
            CtlResponse::err(code, message)
        }
    }
}

#[cfg(unix)]
async fn handle_node_list(app: &AppHandle, group_filter: Option<&str>) -> CtlResponse {
    let singbox = app.state::<SingboxManager>();
    let settings = app.state::<SettingsManager>();
    let mode = load_proxy_settings(&settings).mode;

    let resp = match nodes::fetch_proxies_for_manager(&singbox).await {
        Ok(r) => r,
        Err(err) => return CtlResponse::err(ERR_INTERNAL, err),
    };

    let empty_delays = HashMap::new();
    let all_groups = build_tray_proxy_groups_with_limits(
        &resp.proxies,
        &empty_delays,
        &mode,
        usize::MAX,
        usize::MAX,
    );

    let mut groups: Vec<ProxyGroupSummary> = all_groups
        .into_iter()
        .map(|g| ProxyGroupSummary {
            name: g.name,
            now: g.now,
            nodes: g
                .nodes
                .into_iter()
                .map(|n| ProxyNodeSummary {
                    name: n.name,
                    delay_ms: n.delay_ms,
                })
                .collect(),
        })
        .collect();

    if let Some(filter) = group_filter.map(str::trim).filter(|s| !s.is_empty()) {
        groups.retain(|g| g.name == filter || g.name.eq_ignore_ascii_case(filter));
        if groups.is_empty() {
            return CtlResponse::err(ERR_NOT_FOUND, format!("Proxy group '{filter}' not found"));
        }
    }

    CtlResponse::ok(CtlData::NodeList(NodeListPayload { groups }))
}

#[cfg(unix)]
async fn handle_node_select(app: &AppHandle, group: &str, node: &str) -> CtlResponse {
    match nodes::select_proxy_internal(app, group, node, true).await {
        Ok(()) => CtlResponse::ok(CtlData::NodeSelect(NodeSelectPayload {
            group: group.to_string(),
            node: node.to_string(),
        })),
        Err(err) => CtlResponse::err(ERR_INTERNAL, err),
    }
}

#[cfg(unix)]
async fn handle_node_test(
    app: &AppHandle,
    target: &str,
    force_group: bool,
    url: Option<String>,
    timeout_ms: Option<u64>,
) -> CtlResponse {
    let singbox = app.state::<SingboxManager>();

    let treat_as_group = if force_group {
        true
    } else if let Ok(resp) = nodes::fetch_proxies_for_manager(&singbox).await {
        resp.proxies
            .get(target)
            .is_some_and(|entry| !entry.all.is_empty())
    } else {
        false
    };

    if treat_as_group {
        match nodes::test_group_delay_internal(app, &singbox, target, url, timeout_ms, None).await {
            Ok(delays_map) => {
                let delays: BTreeMap<String, u64> = delays_map.into_iter().collect();
                CtlResponse::ok(CtlData::NodeTest(NodeTestPayload {
                    target: target.to_string(),
                    is_group: true,
                    delay_ms: None,
                    delays: Some(delays),
                }))
            }
            Err(err) => {
                let code = if err.contains("not found") {
                    ERR_NOT_FOUND
                } else {
                    ERR_INTERNAL
                };
                CtlResponse::err(code, err)
            }
        }
    } else {
        match nodes::test_proxy_delay_internal(app, &singbox, target, url, timeout_ms).await {
            Ok(delay_ms) => CtlResponse::ok(CtlData::NodeTest(NodeTestPayload {
                target: target.to_string(),
                is_group: false,
                delay_ms,
                delays: None,
            })),
            Err(err) => CtlResponse::err(ERR_INTERNAL, err),
        }
    }
}

#[cfg(unix)]
fn handle_env_command(app: &AppHandle, shell: Option<&str>) -> CtlResponse {
    let settings = app.state::<SettingsManager>();
    let proxy = load_proxy_settings(&settings);
    let preferred = load_preferred_shell(&settings);

    match format_env_command_for_shell(shell, preferred, proxy.port) {
        Ok((resolved_shell, command)) => CtlResponse::ok(CtlData::Env(EnvPayload {
            shell: resolved_shell,
            port: proxy.port,
            command,
        })),
        Err(err) => CtlResponse::err(ERR_BAD_REQUEST, err),
    }
}

#[cfg(unix)]
fn handle_open_ui(app: &AppHandle, route: Option<String>) -> CtlResponse {
    tray::show_main_window(app);
    let validated_route = route.filter(|r| r.starts_with('/'));
    if let Some(ref path) = validated_route {
        let _ = app.emit("app://navigate", path.clone());
    }
    CtlResponse::ok(CtlData::Ui(UiPayload {
        route: validated_route,
    }))
}
