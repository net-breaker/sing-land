//! Argus-inspired Tray Flyout controller supporting both:
//! - **Hover Card (`FlyoutKind::Card`)**: compact `280px` non-activating live
//!   status/traffic preview shown after a 380ms hover dwell on the tray icon.
//! - **Quick Panel (`FlyoutKind::Panel`)**: full `360px` interactive panel
//!   opened on tray right-click.
//!
//! Both modes share the exact same reusable `WebviewWindow` (`tray-panel`) so
//! adding the hover card incurs zero extra WebView memory overhead.

use crate::config::AppConfig;
use crate::connections;
use crate::dev_tools;
use crate::i18n::{I18nState, Locale};
use crate::nodes;
use crate::proxy_settings::{
    apply_proxy_mode_change, apply_system_proxy_change, apply_tun_enabled_change,
    load_proxy_settings,
};
use crate::settings::SettingsManager;
use crate::shortcuts;
use crate::singbox::{self, SingboxManager};
use crate::tray::{self, TrayState};
use crate::tray_anchor::TrayAnchor;
use crate::updater;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::Mutex;
use std::time::{Duration, Instant};
#[cfg(not(target_os = "windows"))]
use tauri::PhysicalSize;
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, Rect, State, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder, WindowEvent,
};

pub const TRAY_PANEL_LABEL: &str = "tray-panel";
pub const TRAY_MENU_STYLE_KEY: &str = "tray.menuStyle";
pub const TRAY_HOVER_CARD_KEY: &str = "tray.hoverCard";
const TRAY_PANEL_STATE_EVENT: &str = "tray-panel://state-updated";
const TRAY_PANEL_SHOWN_EVENT: &str = "tray-panel://shown";
const TRAY_PANEL_DELAY_EVENT: &str = "tray-panel://delay-result";

const PANEL_WIDTH_LOGICAL: f64 = 360.0;
const PANEL_DEFAULT_HEIGHT_LOGICAL: f64 = 430.0;
const PANEL_MIN_HEIGHT_LOGICAL: f64 = 220.0;
const PANEL_MAX_HEIGHT_LOGICAL: f64 = 640.0;

const CARD_WIDTH_LOGICAL: f64 = 280.0;
const CARD_DEFAULT_HEIGHT_LOGICAL: f64 = 188.0;
const CARD_MIN_HEIGHT_LOGICAL: f64 = 104.0;
const CARD_MAX_HEIGHT_LOGICAL: f64 = 360.0;

const PANEL_GAP_LOGICAL: f64 = 12.0;

const HOVER_DWELL_DELAY: Duration = Duration::from_millis(380);
const LIVE_METRICS_INTERVAL: Duration = Duration::from_millis(1000);
#[cfg(target_os = "windows")]
const HOVER_CURSOR_POLL_INTERVAL: Duration = Duration::from_millis(120);
#[cfg(target_os = "windows")]
const HOVER_CURSOR_SLOP_PX: i32 = 4;

const PRESS_SLACK: Duration = Duration::from_millis(150);
const UNPRESSED_SLACK: Duration = Duration::from_millis(260);
const PRESS_SPAN: Duration = Duration::from_secs(2);
const WARM_THROTTLE: Duration = Duration::from_secs(2);
const IDLE_DESTROY_DELAY: Duration = Duration::from_secs(300);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FlyoutKind {
    Card,
    Panel,
}

impl FlyoutKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Card => "card",
            Self::Panel => "panel",
        }
    }

    pub fn parse_opt(raw: Option<&str>) -> Option<Self> {
        match raw.map(str::trim) {
            Some("card") => Some(Self::Card),
            Some("panel") => Some(Self::Panel),
            _ => None,
        }
    }

    fn width_logical(self) -> f64 {
        match self {
            Self::Card => CARD_WIDTH_LOGICAL,
            Self::Panel => PANEL_WIDTH_LOGICAL,
        }
    }

    fn height_bounds(self) -> (f64, f64) {
        match self {
            Self::Card => (CARD_MIN_HEIGHT_LOGICAL, CARD_MAX_HEIGHT_LOGICAL),
            Self::Panel => (PANEL_MIN_HEIGHT_LOGICAL, PANEL_MAX_HEIGHT_LOGICAL),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TrayMenuStyle {
    Panel,
    Native,
}

impl TrayMenuStyle {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Panel => "panel",
            Self::Native => "native",
        }
    }

    pub fn parse(raw: &str) -> Self {
        if raw.trim().eq_ignore_ascii_case("native") {
            Self::Native
        } else {
            Self::Panel
        }
    }
}

/// Custom tray flyout panels & hover cards are supported on Windows and macOS.
/// Linux (especially Wayland / AppIndicator) relies on DBus native menus and
/// cannot reliably query tray coordinates or position popup windows.
pub fn supports_custom_panel() -> bool {
    cfg!(any(target_os = "windows", target_os = "macos"))
}

pub fn load_tray_menu_style(settings: &SettingsManager) -> TrayMenuStyle {
    if !supports_custom_panel() {
        return TrayMenuStyle::Native;
    }
    settings
        .get_string(TRAY_MENU_STYLE_KEY)
        .map(|raw| TrayMenuStyle::parse(&raw))
        .unwrap_or(TrayMenuStyle::Panel)
}

pub fn current_tray_menu_style(app: &AppHandle) -> TrayMenuStyle {
    if !supports_custom_panel() {
        return TrayMenuStyle::Native;
    }
    app.try_state::<SettingsManager>()
        .map(|s| load_tray_menu_style(&s))
        .unwrap_or(TrayMenuStyle::Panel)
}

pub fn load_tray_hover_card(settings: &SettingsManager) -> bool {
    if !supports_custom_panel() {
        return false;
    }
    settings
        .get_value(TRAY_HOVER_CARD_KEY)
        .and_then(|v| v.as_bool())
        .unwrap_or(true)
}

pub fn current_tray_hover_card(app: &AppHandle) -> bool {
    if !supports_custom_panel() {
        return false;
    }
    app.try_state::<SettingsManager>()
        .map(|s| load_tray_hover_card(&s))
        .unwrap_or(true)
}

fn any_flyout_enabled(app: &AppHandle) -> bool {
    current_tray_menu_style(app) == TrayMenuStyle::Panel || current_tray_hover_card(app)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrayMenuStyleDto {
    pub style: String,
    pub supported: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrayHoverCardDto {
    pub enabled: bool,
    pub supported: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrayPanelProfileItem {
    pub id: String,
    pub name: String,
    pub selected: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrayPanelNodeItem {
    pub name: String,
    pub delay_ms: Option<u64>,
    pub delay_tested: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrayPanelDelayEvent {
    pub name: String,
    pub delay_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrayPanelGroupItem {
    pub name: String,
    pub now: String,
    pub nodes: Vec<TrayPanelNodeItem>,
}

#[derive(Debug, Clone, Copy, Default, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TrayLiveMetricsDto {
    pub download_speed: u64,
    pub upload_speed: u64,
    pub download_total: u64,
    pub upload_total: u64,
    pub active_connections: usize,
    pub memory_bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrayPanelStateDto {
    pub view_mode: String,
    pub menu_style: String,
    pub locale: String,
    pub theme: String,
    pub version: String,
    pub core_status: String,
    pub proxy_mode: String,
    pub proxy_port: u16,
    pub system_proxy: bool,
    pub tun_enabled: bool,
    pub shell: String,
    pub shell_label: String,
    pub profiles: Vec<TrayPanelProfileItem>,
    pub groups: Vec<TrayPanelGroupItem>,
    pub live_metrics: Option<TrayLiveMetricsDto>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum TrayPanelAction {
    CoreStart,
    CoreStop,
    CoreRestart,
    SetSystemProxy { enabled: bool },
    SetTunEnabled { enabled: bool },
    SetProxyMode { mode: String },
    SelectProfile { profile_id: String },
    SelectNode { group: String, node: String },
    TestGroupDelay { group: String },
    TestNodeDelay { node: String },
    RefreshNodes,
    CopyTerminalProxy {
        #[serde(default)]
        shell: Option<String>,
    },
    CheckUpdates,
    OpenMain { route: Option<String> },
    Quit,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrayPanelActionResult {
    pub ok: bool,
    pub message: Option<String>,
}

struct TrafficSample {
    download_total: u64,
    upload_total: u64,
    at: Instant,
}

struct TrayPanelInner {
    visible: bool,
    active_kind: Option<FlyoutKind>,
    pending_kind: Option<FlyoutKind>,
    desired_view_mode: FlyoutKind,
    passive: bool,
    ready: bool,
    last_anchor: Option<TrayAnchor>,
    last_panel_height_logical: f64,
    last_card_height_logical: f64,
    last_panel_dismissed_at: Option<Instant>,
    last_right_down_at: Option<Instant>,
    last_warm_at: Option<Instant>,
    hover_active: bool,
    hover_anchor: Option<TrayAnchor>,
    hover_generation: u64,
    metrics_generation: u64,
    live_metrics: Option<TrayLiveMetricsDto>,
    idle_generation: u64,
    fade_generation: u64,
}

impl Default for TrayPanelInner {
    fn default() -> Self {
        Self {
            visible: false,
            active_kind: None,
            pending_kind: None,
            desired_view_mode: FlyoutKind::Panel,
            passive: false,
            ready: false,
            last_anchor: None,
            last_panel_height_logical: PANEL_DEFAULT_HEIGHT_LOGICAL,
            last_card_height_logical: CARD_DEFAULT_HEIGHT_LOGICAL,
            last_panel_dismissed_at: None,
            last_right_down_at: None,
            last_warm_at: None,
            hover_active: false,
            hover_anchor: None,
            hover_generation: 0,
            metrics_generation: 0,
            live_metrics: None,
            idle_generation: 0,
            fade_generation: 0,
        }
    }
}

impl TrayPanelInner {
    fn height_for(&self, kind: FlyoutKind) -> f64 {
        match kind {
            FlyoutKind::Card => self.last_card_height_logical,
            FlyoutKind::Panel => self.last_panel_height_logical,
        }
    }

    fn set_height_for(&mut self, kind: FlyoutKind, height: f64) -> bool {
        let slot = match kind {
            FlyoutKind::Card => &mut self.last_card_height_logical,
            FlyoutKind::Panel => &mut self.last_panel_height_logical,
        };
        let changed = (*slot - height).abs() >= 1.5;
        *slot = height;
        changed
    }
}

#[derive(Default)]
pub struct TrayPanelManager {
    inner: Mutex<TrayPanelInner>,
}

/// Computes bytes-per-second from two cumulative byte counters, guarding
/// against counter resets and sub-50ms sample jitter.
fn compute_speed_bps(prev_bytes: u64, next_bytes: u64, elapsed: Duration) -> u64 {
    let secs = elapsed.as_secs_f64();
    if secs < 0.05 || next_bytes <= prev_bytes {
        return 0;
    }
    ((next_bytes - prev_bytes) as f64 / secs).round() as u64
}

/// Decides whether the **Quick Panel** was open when the right-click gesture
/// started, matching Argus's `open_at_press` debounce. Note that a visible
/// **Hover Card** never counts as an open panel — right-clicking while the
/// hover card is showing smoothly upgrades to the Quick Panel instead.
fn was_panel_open_at_press(
    panel_visible: bool,
    panel_dismissed: Option<Instant>,
    press: Option<Instant>,
    now: Instant,
) -> bool {
    if panel_visible {
        return true;
    }
    let Some(dismissed) = panel_dismissed else {
        return false;
    };
    match press.filter(|p| now.saturating_duration_since(*p) < PRESS_SPAN) {
        Some(press) => dismissed + PRESS_SLACK >= press,
        None => now.saturating_duration_since(dismissed) < UNPRESSED_SLACK,
    }
}

fn current_theme_preference(app: &AppHandle) -> String {
    app.try_state::<SettingsManager>()
        .and_then(|s| s.get_string("theme"))
        .map(|t| {
            let trimmed = t.trim().to_ascii_lowercase();
            if trimmed == "light" || trimmed == "dark" {
                trimmed
            } else {
                "system".to_string()
            }
        })
        .unwrap_or_else(|| "system".to_string())
}

fn resolved_is_dark(app: &AppHandle) -> bool {
    match current_theme_preference(app).as_str() {
        "dark" => true,
        "light" => false,
        _ => {
            #[cfg(target_os = "windows")]
            {
                crate::tray_panel_win::system_uses_dark_theme()
            }
            #[cfg(not(target_os = "windows"))]
            {
                false
            }
        }
    }
}

fn panel_window_url() -> Result<WebviewUrl, String> {
    if cfg!(debug_assertions) {
        let dev_url = std::env::var("SINGLAND_TRAY_PANEL_URL")
            .unwrap_or_else(|_| "http://localhost:8030".to_string());
        let parsed = url::Url::parse(&dev_url).map_err(|e| e.to_string())?;
        Ok(WebviewUrl::External(parsed))
    } else {
        Ok(WebviewUrl::App("tray-panel/index.html".into()))
    }
}

pub fn build_panel_state(app: &AppHandle) -> TrayPanelStateDto {
    let locale = app
        .try_state::<I18nState>()
        .map(|s| s.current())
        .unwrap_or(Locale::En);
    let theme = current_theme_preference(app);
    let version = app
        .try_state::<AppConfig>()
        .map(|c| c.version.clone())
        .unwrap_or_default();
    let proxy = app
        .try_state::<SettingsManager>()
        .map(|s| load_proxy_settings(&s))
        .unwrap_or_default();
    let menu_style = current_tray_menu_style(app);

    let (view_mode, live_metrics) = app
        .try_state::<TrayPanelManager>()
        .and_then(|m| {
            m.inner
                .lock()
                .ok()
                .map(|g| (g.desired_view_mode, g.live_metrics))
        })
        .unwrap_or((FlyoutKind::Panel, None));

    let (core_status, groups) = match app.try_state::<TrayState>() {
        Some(state) => {
            let status = state.core_status_snapshot();
            let full_groups = state
                .all_selector_groups(&proxy.mode)
                .into_iter()
                .map(|g| TrayPanelGroupItem {
                    name: g.name,
                    now: g.now,
                    nodes: g
                        .nodes
                        .into_iter()
                        .map(|n| TrayPanelNodeItem {
                            name: n.name,
                            delay_ms: n.delay_ms,
                            delay_tested: n.delay_tested,
                        })
                        .collect(),
                })
                .collect();
            (status, full_groups)
        }
        None => ("stopped".to_string(), Vec::new()),
    };

    let effective_metrics = if core_status == "running" {
        live_metrics
    } else {
        None
    };

    let (saved_profiles, selected_id) = match app.try_state::<SettingsManager>() {
        Some(settings) => (
            singbox::list_saved_profiles(&settings),
            settings.get_string("profile.selected"),
        ),
        None => (Vec::new(), None),
    };

    let profiles = saved_profiles
        .into_iter()
        .map(|p| {
            let selected = selected_id.as_deref() == Some(p.id.as_str());
            TrayPanelProfileItem {
                id: p.id,
                name: p.name,
                selected,
            }
        })
        .collect();

    let preferred_shell = app
        .try_state::<SettingsManager>()
        .map(|s| dev_tools::load_preferred_shell(&s))
        .unwrap_or_else(dev_tools::TerminalShell::default_for_os);
    let shell = preferred_shell.as_str().to_string();
    let shell_label = preferred_shell.display_label().to_string();

    TrayPanelStateDto {
        view_mode: view_mode.as_str().to_string(),
        menu_style: menu_style.as_str().to_string(),
        locale: locale.as_code().to_string(),
        theme,
        version,
        core_status,
        proxy_mode: proxy.mode,
        proxy_port: proxy.port,
        system_proxy: proxy.system_proxy,
        tun_enabled: proxy.tun.enabled,
        shell,
        shell_label,
        profiles,
        groups,
        live_metrics: effective_metrics,
    }
}

/// Pushes a single progressive node delay measurement to the tray flyout.
pub fn notify_panel_delay_result(app: &AppHandle, name: &str, delay_ms: Option<u64>) {
    let Some(win) = app.get_webview_window(TRAY_PANEL_LABEL) else {
        return;
    };
    let _ = win.emit(
        TRAY_PANEL_DELAY_EVENT,
        TrayPanelDelayEvent {
            name: name.to_string(),
            delay_ms,
        },
    );
}

/// Pushes the latest state snapshot to the tray flyout if the window exists.
pub fn notify_panel_state_changed(app: &AppHandle) {
    let Some(win) = app.get_webview_window(TRAY_PANEL_LABEL) else {
        return;
    };
    let snapshot = build_panel_state(app);
    #[cfg(target_os = "windows")]
    crate::tray_panel_win::apply_dark_mode(&win, resolved_is_dark(app));
    let _ = win.emit(TRAY_PANEL_STATE_EVENT, snapshot);
}

fn ensure_panel_window(app: &AppHandle) -> Result<WebviewWindow, String> {
    if let Some(existing) = app.get_webview_window(TRAY_PANEL_LABEL) {
        return Ok(existing);
    }

    let (initial_width, initial_height) = app
        .try_state::<TrayPanelManager>()
        .and_then(|m| {
            m.inner.lock().ok().map(|g| {
                let kind = g.desired_view_mode;
                (kind.width_logical(), g.height_for(kind))
            })
        })
        .unwrap_or((PANEL_WIDTH_LOGICAL, PANEL_DEFAULT_HEIGHT_LOGICAL));

    let url = panel_window_url()?;
    let dark = resolved_is_dark(app);
    let bg = if dark {
        tauri::window::Color(25, 26, 32, 255)
    } else {
        tauri::window::Color(242, 242, 245, 255)
    };

    let window = WebviewWindowBuilder::new(app, TRAY_PANEL_LABEL, url)
        .title("Singland Tray")
        .inner_size(initial_width, initial_height)
        .decorations(false)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .visible(false)
        .shadow(true)
        .background_color(bg)
        .build()
        .map_err(|e| e.to_string())?;

    #[cfg(target_os = "windows")]
    {
        crate::tray_panel_win::install_flyout_window(app, &window, dark);
        crate::tray_panel_win::set_window_alpha(&window, Some(0));
    }

    let app_for_event = app.clone();
    window.on_window_event(move |event| match event {
        WindowEvent::Focused(false) => {
            let should_hide = app_for_event
                .try_state::<TrayPanelManager>()
                .and_then(|m| {
                    m.inner.lock().ok().map(|g| {
                        g.visible && g.active_kind == Some(FlyoutKind::Panel) && !g.passive
                    })
                })
                .unwrap_or(false);
            if should_hide {
                hide_panel(&app_for_event);
            }
        }
        WindowEvent::CloseRequested { api, .. } => {
            api.prevent_close();
            hide_panel(&app_for_event);
        }
        WindowEvent::Destroyed => {
            #[cfg(target_os = "windows")]
            crate::tray_panel_win::clear_dismiss_hook();
            if let Some(mgr) = app_for_event.try_state::<TrayPanelManager>() {
                if let Ok(mut guard) = mgr.inner.lock() {
                    guard.visible = false;
                    guard.active_kind = None;
                    guard.pending_kind = None;
                    guard.passive = false;
                    guard.ready = false;
                    guard.hover_active = false;
                    guard.hover_generation = guard.hover_generation.wrapping_add(1);
                    guard.metrics_generation = guard.metrics_generation.wrapping_add(1);
                    guard.live_metrics = None;
                }
            }
        }
        _ => {}
    });

    Ok(window)
}

/// Lazily pre-warms the hidden tray flyout window when the pointer hovers the
/// tray icon, throttled so rapid mouse motion never spams creation checks.
pub fn warm_panel(app: &AppHandle) {
    if !any_flyout_enabled(app) {
        return;
    }
    if app.get_webview_window(TRAY_PANEL_LABEL).is_some() {
        return;
    }
    let should_warm = app
        .try_state::<TrayPanelManager>()
        .and_then(|m| {
            m.inner.lock().ok().map(|mut g| {
                if g.last_warm_at.is_some_and(|t| t.elapsed() < WARM_THROTTLE) {
                    return false;
                }
                g.last_warm_at = Some(Instant::now());
                true
            })
        })
        .unwrap_or(false);

    if should_warm {
        let app_clone = app.clone();
        let _ = app.run_on_main_thread(move || {
            if let Err(err) = ensure_panel_window(&app_clone) {
                tracing::warn!(category = "TrayPanel", "Failed to warm tray panel: {}", err);
            } else {
                schedule_idle_destroy(&app_clone);
            }
        });
    }
}

/// Records the timestamp of a right mouse button press on the tray icon.
pub fn record_right_button_down(app: &AppHandle) {
    if let Some(mgr) = app.try_state::<TrayPanelManager>() {
        if let Ok(mut guard) = mgr.inner.lock() {
            guard.last_right_down_at = Some(Instant::now());
        }
    }
}

fn rect_to_physical_bounds(rect: &Rect, fallback_pos: PhysicalPosition<f64>) -> [i32; 4] {
    let (x, y) = match rect.position {
        tauri::Position::Physical(p) => (p.x, p.y),
        tauri::Position::Logical(p) => (p.x.round() as i32, p.y.round() as i32),
    };
    let (w, h) = match rect.size {
        tauri::Size::Physical(s) => (s.width as i32, s.height as i32),
        tauri::Size::Logical(s) => (s.width.round() as i32, s.height.round() as i32),
    };
    if w > 0 && h > 0 {
        [x, y, x + w, y + h]
    } else {
        let px = fallback_pos.x.round() as i32;
        let py = fallback_pos.y.round() as i32;
        [px, py, px + 1, py + 1]
    }
}

fn resolve_anchor(
    app: &AppHandle,
    rect: &Rect,
    click_pos: PhysicalPosition<f64>,
) -> TrayAnchor {
    let icon = rect_to_physical_bounds(rect, click_pos);

    #[cfg(target_os = "windows")]
    {
        let _ = app;
        return crate::tray_panel_win::anchor_from_icon_rect(icon);
    }

    #[cfg(not(target_os = "windows"))]
    {
        let cx = (icon[0] + icon[2]) / 2;
        let cy = (icon[1] + icon[3]) / 2;

        let monitors = app.available_monitors().ok().unwrap_or_default();
        let chosen = monitors
            .iter()
            .find(|m| {
                let pos = m.position();
                let size = m.size();
                cx >= pos.x
                    && cx < pos.x + size.width as i32
                    && cy >= pos.y
                    && cy < pos.y + size.height as i32
            })
            .cloned()
            .or_else(|| app.primary_monitor().ok().flatten());

        if let Some(m) = chosen {
            let pos = m.position();
            let size = m.size();
            let scale = m.scale_factor().max(1.0);
            let mon = [
                pos.x,
                pos.y,
                pos.x + size.width as i32,
                pos.y + size.height as i32,
            ];
            let wa = m.work_area();
            let work = [
                wa.position.x,
                wa.position.y,
                wa.position.x + wa.size.width as i32,
                wa.position.y + wa.size.height as i32,
            ];
            TrayAnchor {
                icon,
                work,
                monitor: mon,
                scale,
                overflow: None,
            }
        } else {
            TrayAnchor {
                icon,
                work: [0, 28, 1440, 900],
                monitor: [0, 0, 1440, 900],
                scale: 1.0,
                overflow: None,
            }
        }
    }
}

/// Starts a hover dwell timer when the pointer enters the tray icon.
pub fn on_tray_hover_enter(app: &AppHandle, rect: Rect, position: PhysicalPosition<f64>) {
    warm_panel(app);
    if !current_tray_hover_card(app) {
        return;
    }

    let anchor = resolve_anchor(app, &rect, position);

    let hover_gen = match app.try_state::<TrayPanelManager>() {
        Some(mgr) => match mgr.inner.lock() {
            Ok(mut guard) => {
                // Never replace an active or pending Quick Panel.
                if (guard.visible && guard.active_kind == Some(FlyoutKind::Panel))
                    || guard.pending_kind == Some(FlyoutKind::Panel)
                {
                    return;
                }
                guard.hover_anchor = Some(anchor);
                if guard.visible && guard.active_kind == Some(FlyoutKind::Card) {
                    guard.last_anchor = Some(anchor);
                    return;
                }
                if guard.hover_active {
                    // Already waiting for dwell timer — keep original schedule.
                    return;
                }
                guard.hover_active = true;
                guard.hover_generation = guard.hover_generation.wrapping_add(1);
                guard.hover_generation
            }
            Err(_) => return,
        },
        None => return,
    };

    let app_clone = app.clone();
    tauri::async_runtime::spawn(async move {
        // Sample a fast baseline snapshot during the dwell delay so the card
        // can show instant download/upload speed on its very first frame.
        let baseline = sample_connections_raw(&app_clone).await;

        tokio::time::sleep(HOVER_DWELL_DELAY).await;

        let anchor_opt = app_clone.try_state::<TrayPanelManager>().and_then(|m| {
            m.inner.lock().ok().and_then(|g| {
                let panel_active = (g.visible && g.active_kind == Some(FlyoutKind::Panel))
                    || g.pending_kind == Some(FlyoutKind::Panel);
                if g.hover_active && g.hover_generation == hover_gen && !panel_active {
                    g.hover_anchor
                } else {
                    None
                }
            })
        });
        let Some(anchor) = anchor_opt else {
            return;
        };

        #[cfg(target_os = "windows")]
        {
            if !is_cursor_inside_icon(&anchor) {
                cancel_hover_state(&app_clone, hover_gen);
                return;
            }
        }

        // Compute immediate live metrics from baseline + current sample.
        let latest = sample_connections_raw(&app_clone).await;
        let initial_metrics = match (&baseline, &latest) {
            (Some((prev_sample, _)), Some((curr_sample, snap))) => Some(TrayLiveMetricsDto {
                download_speed: compute_speed_bps(
                    prev_sample.download_total,
                    curr_sample.download_total,
                    curr_sample.at.saturating_duration_since(prev_sample.at),
                ),
                upload_speed: compute_speed_bps(
                    prev_sample.upload_total,
                    curr_sample.upload_total,
                    curr_sample.at.saturating_duration_since(prev_sample.at),
                ),
                download_total: snap.download_total,
                upload_total: snap.upload_total,
                active_connections: snap.connections.len(),
                memory_bytes: snap.memory,
            }),
            (_, Some((_, snap))) => Some(TrayLiveMetricsDto {
                download_speed: 0,
                upload_speed: 0,
                download_total: snap.download_total,
                upload_total: snap.upload_total,
                active_connections: snap.connections.len(),
                memory_bytes: snap.memory,
            }),
            _ => None,
        };

        // Re-check after async fetch in case cursor left or panel opened.
        let still_valid = app_clone
            .try_state::<TrayPanelManager>()
            .and_then(|m| {
                m.inner.lock().ok().map(|g| {
                    let panel_active = (g.visible && g.active_kind == Some(FlyoutKind::Panel))
                        || g.pending_kind == Some(FlyoutKind::Panel);
                    g.hover_active && g.hover_generation == hover_gen && !panel_active
                })
            })
            .unwrap_or(false);
        if !still_valid {
            return;
        }

        open_hover_card(&app_clone, anchor, initial_metrics, latest.map(|(s, _)| s));
    });
}

/// Keeps the hover anchor fresh on pointer move; also triggers hover entry if
/// the pointer moved into the icon after a panel dismissed.
pub fn on_tray_hover_move(app: &AppHandle, rect: Rect, position: PhysicalPosition<f64>) {
    if !current_tray_hover_card(app) {
        return;
    }
    let needs_enter = app
        .try_state::<TrayPanelManager>()
        .and_then(|m| {
            m.inner.lock().ok().map(|g| {
                !g.hover_active
                    && !(g.visible && g.active_kind == Some(FlyoutKind::Card))
                    && !(g.visible && g.active_kind == Some(FlyoutKind::Panel))
                    && g.pending_kind != Some(FlyoutKind::Panel)
            })
        })
        .unwrap_or(false);

    if needs_enter {
        on_tray_hover_enter(app, rect, position);
    } else if let Some(mgr) = app.try_state::<TrayPanelManager>() {
        let anchor = resolve_anchor(app, &rect, position);
        if let Ok(mut guard) = mgr.inner.lock() {
            guard.hover_anchor = Some(anchor);
        }
    }
}

/// Cancels any pending hover timer and hides the hover card when the pointer
/// leaves the tray icon (never dismisses an open Quick Panel).
pub fn on_tray_hover_leave(app: &AppHandle) {
    let should_hide_card = match app.try_state::<TrayPanelManager>() {
        Some(mgr) => match mgr.inner.lock() {
            Ok(mut guard) => {
                guard.hover_active = false;
                guard.hover_generation = guard.hover_generation.wrapping_add(1);
                let is_card = (guard.visible && guard.active_kind == Some(FlyoutKind::Card))
                    || guard.pending_kind == Some(FlyoutKind::Card);
                if is_card {
                    guard.metrics_generation = guard.metrics_generation.wrapping_add(1);
                }
                is_card
            }
            Err(_) => false,
        },
        None => false,
    };

    if should_hide_card {
        hide_panel_internal(app, false);
    }
}

#[cfg(target_os = "windows")]
fn is_cursor_inside_icon(anchor: &TrayAnchor) -> bool {
    let Some((cx, cy)) = crate::tray_panel_win::cursor_position() else {
        return false;
    };
    let [left, top, right, bottom] = anchor.icon;
    cx >= left - HOVER_CURSOR_SLOP_PX
        && cx <= right + HOVER_CURSOR_SLOP_PX
        && cy >= top - HOVER_CURSOR_SLOP_PX
        && cy <= bottom + HOVER_CURSOR_SLOP_PX
}

#[cfg(target_os = "windows")]
fn cancel_hover_state(app: &AppHandle, expected_gen: u64) {
    if let Some(mgr) = app.try_state::<TrayPanelManager>() {
        if let Ok(mut guard) = mgr.inner.lock() {
            if guard.hover_generation == expected_gen {
                guard.hover_active = false;
            }
        }
    }
}

async fn sample_connections_raw(
    app: &AppHandle,
) -> Option<(TrafficSample, connections::ConnectionsSnapshotDto)> {
    let is_running = app
        .try_state::<TrayState>()
        .map(|s| s.core_status_snapshot() == "running")
        .unwrap_or(false);
    if !is_running {
        return None;
    }
    let manager = app.try_state::<SingboxManager>()?;
    let snap = connections::fetch_connections_snapshot(&manager).await.ok()?;
    let sample = TrafficSample {
        download_total: snap.download_total,
        upload_total: snap.upload_total,
        at: Instant::now(),
    };
    Some((sample, snap))
}

fn open_hover_card(
    app: &AppHandle,
    anchor: TrayAnchor,
    initial_metrics: Option<TrayLiveMetricsDto>,
    initial_sample: Option<TrafficSample>,
) {
    let metrics_gen = match app.try_state::<TrayPanelManager>() {
        Some(mgr) => match mgr.inner.lock() {
            Ok(mut guard) => {
                if (guard.visible && guard.active_kind == Some(FlyoutKind::Panel))
                    || guard.pending_kind == Some(FlyoutKind::Panel)
                {
                    return;
                }
                guard.last_anchor = Some(anchor);
                guard.desired_view_mode = FlyoutKind::Card;
                guard.pending_kind = Some(FlyoutKind::Card);
                guard.live_metrics = initial_metrics;
                guard.idle_generation = guard.idle_generation.wrapping_add(1);
                guard.metrics_generation = guard.metrics_generation.wrapping_add(1);
                guard.metrics_generation
            }
            Err(_) => return,
        },
        None => return,
    };

    tray::trigger_tray_nodes_refresh(app);

    let app_clone = app.clone();
    let _ = app.run_on_main_thread(move || match ensure_panel_window(&app_clone) {
        Ok(win) => {
            let snapshot = build_panel_state(&app_clone);
            let _ = win.emit(TRAY_PANEL_STATE_EVENT, snapshot);
            let _ = win.emit(TRAY_PANEL_SHOWN_EVENT, FlyoutKind::Card.as_str());
        }
        Err(err) => {
            tracing::warn!(category = "TrayPanel", "Failed to open hover card: {}", err);
            if let Some(mgr) = app_clone.try_state::<TrayPanelManager>() {
                if let Ok(mut guard) = mgr.inner.lock() {
                    if guard.pending_kind == Some(FlyoutKind::Card) {
                        guard.pending_kind = None;
                    }
                }
            }
        }
    });

    spawn_card_live_metrics_loop(app.clone(), metrics_gen, initial_sample);

    #[cfg(target_os = "windows")]
    spawn_windows_hover_cursor_guard(app.clone(), metrics_gen, anchor);
}

fn spawn_card_live_metrics_loop(
    app: AppHandle,
    generation: u64,
    mut prev: Option<TrafficSample>,
) {
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(LIVE_METRICS_INTERVAL).await;

            let still_card = app
                .try_state::<TrayPanelManager>()
                .and_then(|m| {
                    m.inner.lock().ok().map(|g| {
                        g.metrics_generation == generation
                            && (g.active_kind == Some(FlyoutKind::Card)
                                || g.pending_kind == Some(FlyoutKind::Card))
                    })
                })
                .unwrap_or(false);
            if !still_card {
                return;
            }

            if let Some((curr_sample, snap)) = sample_connections_raw(&app).await {
                let (dl_speed, ul_speed) = match &prev {
                    Some(p) => {
                        let dt = curr_sample.at.saturating_duration_since(p.at);
                        (
                            compute_speed_bps(p.download_total, curr_sample.download_total, dt),
                            compute_speed_bps(p.upload_total, curr_sample.upload_total, dt),
                        )
                    }
                    None => (0, 0),
                };
                prev = Some(curr_sample);

                let next_metrics = TrayLiveMetricsDto {
                    download_speed: dl_speed,
                    upload_speed: ul_speed,
                    download_total: snap.download_total,
                    upload_total: snap.upload_total,
                    active_connections: snap.connections.len(),
                    memory_bytes: snap.memory,
                };

                let updated = app
                    .try_state::<TrayPanelManager>()
                    .and_then(|m| {
                        m.inner.lock().ok().map(|mut g| {
                            if g.metrics_generation == generation {
                                g.live_metrics = Some(next_metrics);
                                true
                            } else {
                                false
                            }
                        })
                    })
                    .unwrap_or(false);
                if updated {
                    notify_panel_state_changed(&app);
                }
            } else {
                prev = None;
            }
        }
    });
}

#[cfg(target_os = "windows")]
fn spawn_windows_hover_cursor_guard(app: AppHandle, generation: u64, anchor: TrayAnchor) {
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(HOVER_CURSOR_POLL_INTERVAL).await;
            let active_anchor = app.try_state::<TrayPanelManager>().and_then(|m| {
                m.inner.lock().ok().and_then(|g| {
                    if g.metrics_generation == generation
                        && (g.active_kind == Some(FlyoutKind::Card)
                            || g.pending_kind == Some(FlyoutKind::Card))
                    {
                        Some(g.hover_anchor.unwrap_or(anchor))
                    } else {
                        None
                    }
                })
            });
            let Some(current_anchor) = active_anchor else {
                return;
            };
            if !is_cursor_inside_icon(&current_anchor) {
                on_tray_hover_leave(&app);
                return;
            }
        }
    });
}

/// Handles a right-click release on the tray icon when `TrayMenuStyle::Panel` is active.
pub fn toggle_panel_at(app: &AppHandle, rect: Rect, position: PhysicalPosition<f64>) {
    let now = Instant::now();
    let should_close = app
        .try_state::<TrayPanelManager>()
        .and_then(|m| {
            m.inner.lock().ok().map(|g| {
                let panel_visible = g.visible && g.active_kind == Some(FlyoutKind::Panel);
                was_panel_open_at_press(
                    panel_visible,
                    g.last_panel_dismissed_at,
                    g.last_right_down_at,
                    now,
                )
            })
        })
        .unwrap_or(false);

    if should_close {
        hide_panel(app);
        return;
    }

    let anchor = resolve_anchor(app, &rect, position);
    let was_already_panel_ready = match app.try_state::<TrayPanelManager>() {
        Some(mgr) => match mgr.inner.lock() {
            Ok(mut guard) => {
                // Cancel any hover timer / live card metrics loop immediately.
                guard.hover_active = false;
                guard.hover_generation = guard.hover_generation.wrapping_add(1);
                guard.metrics_generation = guard.metrics_generation.wrapping_add(1);
                guard.last_anchor = Some(anchor);
                guard.idle_generation = guard.idle_generation.wrapping_add(1);

                let switching_from_card = guard.desired_view_mode == FlyoutKind::Card
                    || guard.active_kind == Some(FlyoutKind::Card);
                guard.desired_view_mode = FlyoutKind::Panel;

                let has_window = app.get_webview_window(TRAY_PANEL_LABEL).is_some();
                let ready_now = guard.ready && has_window && !switching_from_card;
                if switching_from_card {
                    // Wait for the frontend to lay out the 360px panel before revealing.
                    guard.visible = false;
                    guard.active_kind = None;
                }
                guard.pending_kind = if ready_now {
                    None
                } else {
                    Some(FlyoutKind::Panel)
                };
                ready_now
            }
            Err(_) => false,
        },
        None => false,
    };

    tray::trigger_tray_nodes_refresh(app);

    let app_clone = app.clone();
    let _ = app.run_on_main_thread(move || match ensure_panel_window(&app_clone) {
        Ok(win) => {
            #[cfg(target_os = "windows")]
            if !was_already_panel_ready {
                crate::tray_panel_win::set_window_alpha(&win, Some(0));
            }
            let snapshot = build_panel_state(&app_clone);
            let _ = win.emit(TRAY_PANEL_STATE_EVENT, snapshot);
            let _ = win.emit(TRAY_PANEL_SHOWN_EVENT, FlyoutKind::Panel.as_str());
            if was_already_panel_ready {
                reveal_flyout(&app_clone, &win, FlyoutKind::Panel, anchor);
            }
        }
        Err(err) => {
            tracing::error!(
                category = "TrayPanel",
                "Failed to open tray panel window: {}",
                err
            );
            if let Some(mgr) = app_clone.try_state::<TrayPanelManager>() {
                if let Ok(mut guard) = mgr.inner.lock() {
                    guard.pending_kind = None;
                }
            }
        }
    });
}

fn compute_flyout_geometry(
    kind: FlyoutKind,
    anchor: TrayAnchor,
    desired_height_logical: f64,
) -> (i32, i32, i32, i32) {
    let scale = anchor.scale.max(1.0);
    let gap_phys = (PANEL_GAP_LOGICAL * scale).round() as i32;
    let (min_h, max_h) = kind.height_bounds();
    let max_h_logical = (anchor.max_height(gap_phys) as f64 / scale)
        .min(max_h)
        .max(min_h);
    let clamped_h_logical = desired_height_logical.clamp(min_h, max_h_logical);

    let phys_w = (kind.width_logical() * scale).round() as i32;
    let phys_h = (clamped_h_logical * scale).round() as i32;
    let (x, y) = anchor.place(phys_w, phys_h, gap_phys);
    (x, y, phys_w, phys_h)
}

fn reveal_flyout(
    app: &AppHandle,
    window: &WebviewWindow,
    kind: FlyoutKind,
    anchor: TrayAnchor,
) {
    let is_card = kind == FlyoutKind::Card;
    let passive = is_card || anchor.overflow.is_some();

    let (height_logical, fade_gen) = match app.try_state::<TrayPanelManager>() {
        Some(mgr) => match mgr.inner.lock() {
            Ok(mut guard) => {
                guard.visible = true;
                guard.active_kind = Some(kind);
                guard.pending_kind = None;
                guard.passive = passive;
                guard.fade_generation = guard.fade_generation.wrapping_add(1);
                (guard.height_for(kind), guard.fade_generation)
            }
            Err(_) => (PANEL_DEFAULT_HEIGHT_LOGICAL, 0),
        },
        None => (PANEL_DEFAULT_HEIGHT_LOGICAL, 0),
    };

    let (x, y, phys_w, phys_h) = compute_flyout_geometry(kind, anchor, height_logical);

    #[cfg(target_os = "windows")]
    {
        let dark = resolved_is_dark(app);
        crate::tray_panel_win::apply_dark_mode(window, dark);
        crate::tray_panel_win::set_passive(passive);
        crate::tray_panel_win::set_no_activate(window, is_card);

        let animate = crate::tray_panel_win::animations_enabled();
        if animate {
            crate::tray_panel_win::set_window_alpha(window, Some(0));
            crate::tray_panel_win::place_and_show_noactivate(window, x, y, phys_w, phys_h);
            spawn_windows_fade_in(app.clone(), fade_gen);
        } else {
            crate::tray_panel_win::set_window_alpha(window, None);
            crate::tray_panel_win::place_and_show_noactivate(window, x, y, phys_w, phys_h);
        }

        if is_card {
            crate::tray_panel_win::clear_dismiss_hook();
        } else if let Some(ov) = anchor.overflow {
            crate::tray_panel_win::watch_foreground_dismiss(window, ov.window);
        } else {
            crate::tray_panel_win::clear_dismiss_hook();
            crate::tray_panel_win::activate_window(window);
            let _ = window.set_focus();
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = fade_gen;
        let _ = window.set_size(PhysicalSize::new(phys_w.max(1) as u32, phys_h.max(1) as u32));
        let _ = window.set_position(PhysicalPosition::new(x, y));
        let _ = window.show();
        if !is_card {
            let _ = window.set_focus();
        }
    }
}

#[cfg(target_os = "windows")]
fn spawn_windows_fade_in(app: AppHandle, generation: u64) {
    tauri::async_runtime::spawn(async move {
        const STEPS: u32 = 8;
        const STEP_MS: u64 = 14;
        for step in 1..=STEPS {
            tokio::time::sleep(Duration::from_millis(STEP_MS)).await;
            let still_active = app
                .try_state::<TrayPanelManager>()
                .and_then(|m| {
                    m.inner
                        .lock()
                        .ok()
                        .map(|g| g.visible && g.fade_generation == generation)
                })
                .unwrap_or(false);
            if !still_active {
                return;
            }
            let t = f32::from(step as u16) / f32::from(STEPS as u16);
            let eased = 1.0 - (1.0 - t).powi(3);
            let alpha = if step == STEPS {
                None
            } else {
                Some((eased * 255.0).round() as u8)
            };
            let app_step = app.clone();
            let _ = app.run_on_main_thread(move || {
                if let Some(win) = app_step.get_webview_window(TRAY_PANEL_LABEL) {
                    crate::tray_panel_win::set_window_alpha(&win, alpha);
                }
            });
        }
    });
}

fn reposition_visible_flyout(app: &AppHandle, kind: FlyoutKind, height_logical: f64) {
    let anchor = app.try_state::<TrayPanelManager>().and_then(|m| {
        m.inner.lock().ok().and_then(|g| {
            if g.visible && g.active_kind == Some(kind) {
                g.last_anchor
            } else {
                None
            }
        })
    });
    let Some(anchor) = anchor else {
        return;
    };
    let (x, y, phys_w, phys_h) = compute_flyout_geometry(kind, anchor, height_logical);
    let app_clone = app.clone();
    let _ = app.run_on_main_thread(move || {
        let Some(win) = app_clone.get_webview_window(TRAY_PANEL_LABEL) else {
            return;
        };
        #[cfg(target_os = "windows")]
        crate::tray_panel_win::place_and_show_noactivate(&win, x, y, phys_w, phys_h);
        #[cfg(not(target_os = "windows"))]
        {
            let _ = win.set_size(PhysicalSize::new(phys_w.max(1) as u32, phys_h.max(1) as u32));
            let _ = win.set_position(PhysicalPosition::new(x, y));
        }
    });
}

pub fn hide_panel(app: &AppHandle) {
    hide_panel_internal(app, true);
}

fn hide_panel_internal(app: &AppHandle, cancel_hover: bool) {
    let was_open = if let Some(mgr) = app.try_state::<TrayPanelManager>() {
        if let Ok(mut guard) = mgr.inner.lock() {
            let open = guard.visible || guard.pending_kind.is_some();
            let was_panel = guard.active_kind == Some(FlyoutKind::Panel)
                || guard.pending_kind == Some(FlyoutKind::Panel);
            guard.visible = false;
            guard.active_kind = None;
            guard.pending_kind = None;
            guard.passive = false;
            guard.fade_generation = guard.fade_generation.wrapping_add(1);
            guard.metrics_generation = guard.metrics_generation.wrapping_add(1);
            if cancel_hover {
                guard.hover_active = false;
                guard.hover_generation = guard.hover_generation.wrapping_add(1);
            }
            if open && was_panel {
                guard.last_panel_dismissed_at = Some(Instant::now());
            }
            open
        } else {
            false
        }
    } else {
        false
    };

    #[cfg(target_os = "windows")]
    {
        crate::tray_panel_win::clear_dismiss_hook();
        crate::tray_panel_win::set_passive(false);
    }

    let app_clone = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(win) = app_clone.get_webview_window(TRAY_PANEL_LABEL) {
            #[cfg(target_os = "windows")]
            {
                crate::tray_panel_win::set_window_alpha(&win, Some(0));
                crate::tray_panel_win::hide_window_noactivate(&win);
            }
            #[cfg(not(target_os = "windows"))]
            {
                let _ = win.hide();
            }
        }
    });

    if was_open {
        schedule_idle_destroy(app);
    }
}

/// Destroys the tray flyout window immediately (e.g. when both custom modes
/// are disabled or after the hidden idle timeout).
pub fn destroy_panel(app: &AppHandle) {
    hide_panel(app);
    let app_clone = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(win) = app_clone.get_webview_window(TRAY_PANEL_LABEL) {
            let _ = win.destroy();
        }
    });
}

fn schedule_idle_destroy(app: &AppHandle) {
    let generation = match app.try_state::<TrayPanelManager>() {
        Some(mgr) => match mgr.inner.lock() {
            Ok(mut guard) => {
                guard.idle_generation = guard.idle_generation.wrapping_add(1);
                guard.idle_generation
            }
            Err(_) => return,
        },
        None => return,
    };

    let app_clone = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(IDLE_DESTROY_DELAY).await;
        let should_destroy = app_clone
            .try_state::<TrayPanelManager>()
            .and_then(|m| {
                m.inner.lock().ok().map(|g| {
                    !g.visible
                        && g.pending_kind.is_none()
                        && !g.hover_active
                        && g.idle_generation == generation
                })
            })
            .unwrap_or(false);
        if should_destroy {
            destroy_panel(&app_clone);
        }
    });
}

#[tauri::command]
pub fn get_tray_panel_state(app: AppHandle) -> TrayPanelStateDto {
    build_panel_state(&app)
}

#[tauri::command]
pub fn tray_panel_resize(height: f64, mode: Option<String>, app: AppHandle) {
    if !height.is_finite() || height <= 0.0 {
        return;
    }

    let (reveal_target, anchor_opt, visible_kind, changed, clamped_height) =
        match app.try_state::<TrayPanelManager>() {
            Some(mgr) => match mgr.inner.lock() {
                Ok(mut guard) => {
                    let reported_kind =
                        FlyoutKind::parse_opt(mode.as_deref()).unwrap_or(guard.desired_view_mode);
                    let (min_h, max_h) = reported_kind.height_bounds();
                    let clamped = height.clamp(min_h, max_h);
                    let changed = guard.set_height_for(reported_kind, clamped);
                    guard.ready = true;

                    let reveal_target = if guard.pending_kind == Some(reported_kind) {
                        Some(reported_kind)
                    } else {
                        None
                    };
                    let visible_kind = if guard.visible && guard.active_kind == Some(reported_kind)
                    {
                        Some(reported_kind)
                    } else {
                        None
                    };
                    (reveal_target, guard.last_anchor, visible_kind, changed, clamped)
                }
                Err(_) => (None, None, None, false, height),
            },
            None => (None, None, None, false, height),
        };

    if let Some(kind) = reveal_target {
        if let Some(anchor) = anchor_opt {
            let app_clone = app.clone();
            let _ = app.run_on_main_thread(move || {
                if let Some(win) = app_clone.get_webview_window(TRAY_PANEL_LABEL) {
                    reveal_flyout(&app_clone, &win, kind, anchor);
                }
            });
        }
    } else if let Some(kind) = visible_kind {
        if changed {
            reposition_visible_flyout(&app, kind, clamped_height);
        }
    }
}

#[tauri::command]
pub fn tray_panel_hide(app: AppHandle) {
    hide_panel(&app);
}

#[tauri::command]
pub async fn tray_panel_action(
    action: TrayPanelAction,
    app: AppHandle,
) -> Result<TrayPanelActionResult, String> {
    match action {
        TrayPanelAction::CoreStart => {
            if let Err(err) = singbox::start_selected_profile(&app).await {
                if !err.starts_with("PRIVILEGE_REQUIRED:") {
                    shortcuts::send_notification(&app, "Singland", &err);
                }
                let _ = tray::update_tray_menu_current(&app);
                return Err(err);
            }
            Ok(TrayPanelActionResult {
                ok: true,
                message: None,
            })
        }
        TrayPanelAction::CoreStop => {
            if let Err(err) = singbox::stop_core_and_persist(&app).await {
                shortcuts::send_notification(&app, "Singland", &err);
                let _ = tray::update_tray_menu_current(&app);
                return Err(err);
            }
            Ok(TrayPanelActionResult {
                ok: true,
                message: None,
            })
        }
        TrayPanelAction::CoreRestart => {
            if let Err(err) = singbox::restart_active_profile(&app).await {
                if !err.starts_with("PRIVILEGE_REQUIRED:") {
                    shortcuts::send_notification(&app, "Singland", &err);
                }
                let _ = tray::update_tray_menu_current(&app);
                return Err(err);
            }
            Ok(TrayPanelActionResult {
                ok: true,
                message: None,
            })
        }
        TrayPanelAction::SetSystemProxy { enabled } => {
            if let Err(err) = apply_system_proxy_change(&app, enabled).await {
                shortcuts::send_notification(&app, "Singland", &err);
                let _ = tray::update_tray_menu_current(&app);
                return Err(err);
            }
            Ok(TrayPanelActionResult {
                ok: true,
                message: None,
            })
        }
        TrayPanelAction::SetTunEnabled { enabled } => {
            if let Err(err) = apply_tun_enabled_change(&app, enabled).await {
                if !err.starts_with("PRIVILEGE_REQUIRED:") {
                    shortcuts::send_notification(&app, "Singland", &err);
                }
                let _ = tray::update_tray_menu_current(&app);
                return Err(err);
            }
            Ok(TrayPanelActionResult {
                ok: true,
                message: None,
            })
        }
        TrayPanelAction::SetProxyMode { mode } => {
            if let Err(err) = apply_proxy_mode_change(&app, &mode).await {
                let _ = tray::update_tray_menu_current(&app);
                return Err(err);
            }
            Ok(TrayPanelActionResult {
                ok: true,
                message: None,
            })
        }
        TrayPanelAction::SelectProfile { profile_id } => {
            if let Err(err) = singbox::select_profile_from_backend(&app, &profile_id).await {
                if !err.starts_with("PRIVILEGE_REQUIRED:") {
                    shortcuts::send_notification(&app, "Singland", &err);
                }
                let _ = tray::update_tray_menu_current(&app);
                return Err(err);
            }
            Ok(TrayPanelActionResult {
                ok: true,
                message: None,
            })
        }
        TrayPanelAction::SelectNode { group, node } => {
            if let Err(err) = nodes::select_proxy_internal(&app, &group, &node, true).await {
                shortcuts::send_notification(&app, "Singland", &err);
                let _ = tray::update_tray_menu_current(&app);
                return Err(err);
            }
            Ok(TrayPanelActionResult {
                ok: true,
                message: None,
            })
        }
        TrayPanelAction::TestGroupDelay { group } => {
            let Some(manager) = app.try_state::<SingboxManager>() else {
                return Err("Core manager unavailable".to_string());
            };
            nodes::test_group_delay_internal(&app, &manager, &group, None, None, None).await?;
            Ok(TrayPanelActionResult {
                ok: true,
                message: None,
            })
        }
        TrayPanelAction::TestNodeDelay { node } => {
            let Some(manager) = app.try_state::<SingboxManager>() else {
                return Err("Core manager unavailable".to_string());
            };
            let _ = nodes::test_proxy_delay_internal(&app, &manager, &node, None, None).await;
            Ok(TrayPanelActionResult {
                ok: true,
                message: None,
            })
        }
        TrayPanelAction::RefreshNodes => {
            tray::trigger_tray_nodes_refresh(&app);
            Ok(TrayPanelActionResult {
                ok: true,
                message: None,
            })
        }
        TrayPanelAction::CopyTerminalProxy { shell } => {
            let shell_override = match shell {
                Some(raw) if !raw.trim().is_empty() => {
                    let parsed = dev_tools::TerminalShell::from_str_opt(&raw)
                        .ok_or_else(|| format!("Unsupported terminal shell '{raw}'"))?;
                    if let Some(settings) = app.try_state::<SettingsManager>() {
                        let _ = dev_tools::persist_preferred_shell(&settings, parsed);
                    }
                    Some(parsed)
                }
                _ => None,
            };
            let strings = app
                .try_state::<I18nState>()
                .map(|s| s.current().strings())
                .unwrap_or_else(|| Locale::En.strings());
            match dev_tools::copy_terminal_proxy_to_clipboard(&app, shell_override) {
                Ok(dto) => {
                    if let Some(parsed) = shell_override {
                        dev_tools::notify_terminal_shell_changed(&app, parsed);
                    }
                    let msg = format!("{}: {}", dto.shell_label, dto.command);
                    shortcuts::send_notification(&app, strings.notify_copied_title, &msg);
                    Ok(TrayPanelActionResult {
                        ok: true,
                        message: Some(dto.command),
                    })
                }
                Err(err) => {
                    shortcuts::send_notification(&app, "Singland", &err);
                    Err(err)
                }
            }
        }
        TrayPanelAction::CheckUpdates => {
            hide_panel(&app);
            updater::trigger_tray_update_check(app.clone());
            Ok(TrayPanelActionResult {
                ok: true,
                message: None,
            })
        }
        TrayPanelAction::OpenMain { route } => {
            hide_panel(&app);
            tray::show_main_window(&app);
            if let Some(path) = route.filter(|r| r.starts_with('/')) {
                let _ = app.emit("app://navigate", path);
            }
            Ok(TrayPanelActionResult {
                ok: true,
                message: None,
            })
        }
        TrayPanelAction::Quit => {
            hide_panel(&app);
            if let Some(sb) = app.try_state::<SingboxManager>() {
                sb.shutdown().await;
            }
            app.exit(0);
            Ok(TrayPanelActionResult {
                ok: true,
                message: None,
            })
        }
    }
}

#[tauri::command]
pub fn get_tray_menu_style(settings: State<'_, SettingsManager>) -> TrayMenuStyleDto {
    let style = load_tray_menu_style(&settings);
    TrayMenuStyleDto {
        style: style.as_str().to_string(),
        supported: supports_custom_panel(),
    }
}

#[tauri::command]
pub fn set_tray_menu_style(
    style: String,
    app: AppHandle,
    settings: State<'_, SettingsManager>,
) -> Result<TrayMenuStyleDto, String> {
    let effective = if supports_custom_panel() {
        TrayMenuStyle::parse(&style)
    } else {
        TrayMenuStyle::Native
    };
    settings.set(TRAY_MENU_STYLE_KEY, Value::String(effective.as_str().to_string()))?;

    if effective == TrayMenuStyle::Native {
        if !load_tray_hover_card(&settings) {
            destroy_panel(&app);
        } else {
            hide_panel(&app);
        }
    }
    tray::update_tray_menu_current(&app).map_err(|e| e.to_string())?;

    Ok(TrayMenuStyleDto {
        style: effective.as_str().to_string(),
        supported: supports_custom_panel(),
    })
}

#[tauri::command]
pub fn get_tray_hover_card(settings: State<'_, SettingsManager>) -> TrayHoverCardDto {
    TrayHoverCardDto {
        enabled: load_tray_hover_card(&settings),
        supported: supports_custom_panel(),
    }
}

#[tauri::command]
pub fn set_tray_hover_card(
    enabled: bool,
    app: AppHandle,
    settings: State<'_, SettingsManager>,
) -> Result<TrayHoverCardDto, String> {
    let effective = supports_custom_panel() && enabled;
    settings.set(TRAY_HOVER_CARD_KEY, Value::Bool(effective))?;

    if !effective {
        on_tray_hover_leave(&app);
        if load_tray_menu_style(&settings) == TrayMenuStyle::Native {
            destroy_panel(&app);
        }
    }
    tray::update_tray_menu_current(&app).map_err(|e| e.to_string())?;

    Ok(TrayHoverCardDto {
        enabled: effective,
        supported: supports_custom_panel(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggle_debounce_only_applies_to_panel_and_not_hover_card() {
        let base = Instant::now();
        // Quick Panel currently visible -> right-click closes it.
        assert!(was_panel_open_at_press(true, None, None, base));

        // Quick Panel dismissed right as right-button went down -> treat as close.
        let press = base + Duration::from_millis(20);
        let dismissed = base + Duration::from_millis(10);
        let up = base + Duration::from_millis(80);
        assert!(was_panel_open_at_press(false, Some(dismissed), Some(press), up));

        // Dismissed well before press (or only hover card was open, so panel_visible=false) -> open panel.
        let old_dismiss = base;
        let later_press = base + Duration::from_millis(400);
        let later_up = base + Duration::from_millis(450);
        assert!(!was_panel_open_at_press(
            false,
            Some(old_dismiss),
            Some(later_press),
            later_up
        ));
    }

    #[test]
    fn parses_tray_menu_style_and_flyout_kind_safely() {
        assert_eq!(TrayMenuStyle::parse("native"), TrayMenuStyle::Native);
        assert_eq!(TrayMenuStyle::parse("NATIVE"), TrayMenuStyle::Native);
        assert_eq!(TrayMenuStyle::parse("panel"), TrayMenuStyle::Panel);
        assert_eq!(TrayMenuStyle::parse("unknown"), TrayMenuStyle::Panel);

        assert_eq!(FlyoutKind::parse_opt(Some("card")), Some(FlyoutKind::Card));
        assert_eq!(FlyoutKind::parse_opt(Some("panel")), Some(FlyoutKind::Panel));
        assert_eq!(FlyoutKind::parse_opt(Some("other")), None);
        assert_eq!(FlyoutKind::parse_opt(None), None);
    }

    #[test]
    fn computes_traffic_speed_safely_across_normal_reset_and_short_intervals() {
        assert_eq!(
            compute_speed_bps(1000, 3000, Duration::from_secs(1)),
            2000
        );
        assert_eq!(
            compute_speed_bps(0, 500, Duration::from_millis(500)),
            1000
        );
        // Counter reset (next < prev) -> 0
        assert_eq!(
            compute_speed_bps(5000, 100, Duration::from_secs(1)),
            0
        );
        // Sub-50ms jitter -> 0
        assert_eq!(
            compute_speed_bps(0, 10_000, Duration::from_millis(10)),
            0
        );
    }

    #[test]
    fn deserializes_frontend_camel_case_tray_panel_actions() {
        let select_profile: TrayPanelAction =
            serde_json::from_str(r#"{"type":"selectProfile","profileId":"prof-1"}"#).unwrap();
        assert!(matches!(
            select_profile,
            TrayPanelAction::SelectProfile { profile_id } if profile_id == "prof-1"
        ));

        let select_node: TrayPanelAction =
            serde_json::from_str(r#"{"type":"selectNode","group":"Proxy","node":"HK-01"}"#)
                .unwrap();
        assert!(matches!(
            select_node,
            TrayPanelAction::SelectNode { group, node } if group == "Proxy" && node == "HK-01"
        ));

        let open_main: TrayPanelAction =
            serde_json::from_str(r#"{"type":"openMain","route":"/nodes"}"#).unwrap();
        assert!(matches!(
            open_main,
            TrayPanelAction::OpenMain { route: Some(r) } if r == "/nodes"
        ));

        let test_group: TrayPanelAction =
            serde_json::from_str(r#"{"type":"testGroupDelay","group":"Proxy"}"#).unwrap();
        assert!(matches!(
            test_group,
            TrayPanelAction::TestGroupDelay { group } if group == "Proxy"
        ));

        let test_node: TrayPanelAction =
            serde_json::from_str(r#"{"type":"testNodeDelay","node":"HK-01"}"#).unwrap();
        assert!(matches!(
            test_node,
            TrayPanelAction::TestNodeDelay { node } if node == "HK-01"
        ));

        let copy_default: TrayPanelAction =
            serde_json::from_str(r#"{"type":"copyTerminalProxy"}"#).unwrap();
        assert!(matches!(
            copy_default,
            TrayPanelAction::CopyTerminalProxy { shell: None }
        ));

        let copy_bash: TrayPanelAction =
            serde_json::from_str(r#"{"type":"copyTerminalProxy","shell":"bash"}"#).unwrap();
        assert!(matches!(
            copy_bash,
            TrayPanelAction::CopyTerminalProxy { shell: Some(s) } if s == "bash"
        ));
    }
}
