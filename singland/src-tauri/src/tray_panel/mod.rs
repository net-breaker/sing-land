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

mod types;
pub use types::*;
mod state;
pub use state::*;
mod window;
pub use window::*;
mod hover;
pub use hover::*;
mod lifecycle;
pub use lifecycle::*;
mod commands;
pub use commands::*;
#[cfg(test)]
mod tests;
