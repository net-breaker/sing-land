use crate::proxy_settings::is_leading_infra_rule;
use crate::settings::SettingsManager;
use crate::singbox::SingboxManager;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};
use std::net::IpAddr;
use tauri::{AppHandle, Emitter, State};

mod types;
pub use types::*;
mod apply;
pub use apply::*;
mod commands;
pub use commands::*;
#[cfg(test)]
mod tests;
