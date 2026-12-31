use crate::nodes;
use crate::settings::SettingsManager;
use crate::singbox::{self, SingboxManager};
use crate::system_proxy::{sanitize_custom_bypass_list, validate_custom_bypass_for_current_os};
use crate::tray;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use tauri::{AppHandle, Emitter, Manager, State};

mod types;
pub use types::*;
mod apply;
pub use apply::*;
mod commands;
pub use commands::*;
#[cfg(test)]
mod tests;
