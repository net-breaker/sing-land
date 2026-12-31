use crate::config::AppConfig;
use crate::nodes::{
    apply_auth, build_api_url, build_http_client, extract_error_message, resolve_endpoint,
    INTERNAL_PROBE_INBOUND_TAG,
};
use crate::proxy_settings::is_leading_infra_rule;
use crate::settings::SettingsManager;
use crate::singbox::SingboxManager;
use regex::Regex;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};
use singland_service_protocol::security::{is_safe_geoip_filename, is_safe_geosite_filename};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::net::IpAddr;
use std::path::Path;
use std::sync::OnceLock;
use std::time::Duration;
use tauri::{AppHandle, Emitter, State};

mod types;
pub use types::*;
mod apply;
pub use apply::*;
mod overview;
pub use overview::*;
mod commands;
pub use commands::*;
#[cfg(test)]
mod tests;
