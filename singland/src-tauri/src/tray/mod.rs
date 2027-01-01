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

mod state;
pub use state::*;
mod icon;
use icon::*;
mod menu;
use menu::*;
mod events;
pub use events::*;
mod setup;
pub use setup::*;
#[cfg(test)]
mod tests;
