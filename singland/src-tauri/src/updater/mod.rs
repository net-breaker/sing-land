//! GitHub Releases updater with manual checks, background auto-checks,
//! optional background downloads, proxy-aware networking, and clean
//! `sing-box` shutdown before installing updates.

use crate::proxy_settings::load_proxy_settings;
use crate::settings::SettingsManager;
use crate::singbox::SingboxManager;
use crate::tray;
use semver::Version;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_updater::{Update, UpdaterExt};
use tokio::sync::Mutex;
use url::Url;

mod types;
pub use types::*;
mod github;
pub use github::*;
mod workflow;
pub use workflow::*;
mod commands;
pub use commands::*;
#[cfg(test)]
mod tests;
