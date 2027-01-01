use crate::config::AppConfig;
use crate::custom_hosts::load_custom_hosts;
use crate::endpoints::load_managed_endpoints;
use crate::nodes::{apply_auth, build_api_url, build_http_client, extract_error_message, resolve_endpoint};
use crate::privileged_service::PrivilegedServiceClient;
use crate::proxy_settings::load_proxy_settings;
use crate::settings::SettingsManager;
use crate::singbox::{ClearCacheResult, SingboxManager};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use singland_service_protocol::security::{
    inspect_cache_file, is_safe_cache_relative_path, CacheFileMetadata, DEFAULT_CACHE_FILE_NAME,
};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;
use std::time::Duration;
use tauri::{AppHandle, Emitter, State};
use url::Url;

mod types;
pub use types::*;
mod upstream;
pub use upstream::*;
mod apply;
pub use apply::*;
mod overview;
pub use overview::*;
mod commands;
pub use commands::*;
#[cfg(test)]
mod tests;
