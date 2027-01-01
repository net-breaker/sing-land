#[allow(unused_imports)]
use super::*;

pub const TRAY_PANEL_LABEL: &str = "tray-panel";
pub const TRAY_MENU_STYLE_KEY: &str = "tray.menuStyle";
pub const TRAY_HOVER_CARD_KEY: &str = "tray.hoverCard";
pub(super) const TRAY_PANEL_STATE_EVENT: &str = "tray-panel://state-updated";
pub(super) const TRAY_PANEL_SHOWN_EVENT: &str = "tray-panel://shown";
pub(super) const TRAY_PANEL_DELAY_EVENT: &str = "tray-panel://delay-result";

pub(super) const PANEL_WIDTH_LOGICAL: f64 = 360.0;
pub(super) const PANEL_DEFAULT_HEIGHT_LOGICAL: f64 = 430.0;
pub(super) const PANEL_MIN_HEIGHT_LOGICAL: f64 = 220.0;
pub(super) const PANEL_MAX_HEIGHT_LOGICAL: f64 = 640.0;

pub(super) const CARD_WIDTH_LOGICAL: f64 = 280.0;
pub(super) const CARD_DEFAULT_HEIGHT_LOGICAL: f64 = 188.0;
pub(super) const CARD_MIN_HEIGHT_LOGICAL: f64 = 104.0;
pub(super) const CARD_MAX_HEIGHT_LOGICAL: f64 = 360.0;

pub(super) const PANEL_GAP_LOGICAL: f64 = 12.0;

pub(super) const HOVER_DWELL_DELAY: Duration = Duration::from_millis(380);
pub(super) const LIVE_METRICS_INTERVAL: Duration = Duration::from_millis(1000);
#[cfg(target_os = "windows")]
pub(super) const HOVER_CURSOR_POLL_INTERVAL: Duration = Duration::from_millis(120);
#[cfg(target_os = "windows")]
pub(super) const HOVER_CURSOR_SLOP_PX: i32 = 4;

pub(super) const PRESS_SLACK: Duration = Duration::from_millis(150);
pub(super) const UNPRESSED_SLACK: Duration = Duration::from_millis(260);
pub(super) const PRESS_SPAN: Duration = Duration::from_secs(2);
pub(super) const WARM_THROTTLE: Duration = Duration::from_secs(2);
pub(super) const IDLE_DESTROY_DELAY: Duration = Duration::from_secs(300);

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

    pub(super) fn width_logical(self) -> f64 {
        match self {
            Self::Card => CARD_WIDTH_LOGICAL,
            Self::Panel => PANEL_WIDTH_LOGICAL,
        }
    }

    pub(super) fn height_bounds(self) -> (f64, f64) {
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

pub(super) fn any_flyout_enabled(app: &AppHandle) -> bool {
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

pub(super) struct TrafficSample {
    pub(super) download_total: u64,
    pub(super) upload_total: u64,
    pub(super) at: Instant,
}

pub(super) struct TrayPanelInner {
    pub(super) visible: bool,
    pub(super) active_kind: Option<FlyoutKind>,
    pub(super) pending_kind: Option<FlyoutKind>,
    pub(super) desired_view_mode: FlyoutKind,
    pub(super) passive: bool,
    pub(super) ready: bool,
    pub(super) last_anchor: Option<TrayAnchor>,
    pub(super) last_panel_height_logical: f64,
    pub(super) last_card_height_logical: f64,
    pub(super) last_panel_dismissed_at: Option<Instant>,
    pub(super) last_right_down_at: Option<Instant>,
    pub(super) last_warm_at: Option<Instant>,
    pub(super) hover_active: bool,
    pub(super) hover_anchor: Option<TrayAnchor>,
    pub(super) hover_generation: u64,
    pub(super) metrics_generation: u64,
    pub(super) live_metrics: Option<TrayLiveMetricsDto>,
    pub(super) idle_generation: u64,
    pub(super) fade_generation: u64,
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
    pub(super) fn height_for(&self, kind: FlyoutKind) -> f64 {
        match kind {
            FlyoutKind::Card => self.last_card_height_logical,
            FlyoutKind::Panel => self.last_panel_height_logical,
        }
    }

    pub(super) fn set_height_for(&mut self, kind: FlyoutKind, height: f64) -> bool {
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
    pub(super) inner: Mutex<TrayPanelInner>,
}

