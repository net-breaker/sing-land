use crate::config::AppConfig;
use crate::dns_settings::{apply_dns_settings_to_config, load_dns_settings};
use crate::endpoints::{
    apply_endpoints_to_config, load_managed_endpoints, observe_singbox_log, reset_runtime_hints,
};
use crate::nodes;
use crate::privileged_service::{read_next_daemon_event, PrivilegedServiceClient};
use crate::proxy_settings::{apply_proxy_settings_to_config, load_proxy_settings, ProxySettings};
use crate::rules::{apply_custom_rules_to_config, load_custom_rules};
use crate::settings::SettingsManager;
use crate::singbox_migrator::migrate_legacy_singbox_config;
use crate::system_proxy::SystemProxyGuard;
use serde::Serialize;
use serde_json::Value;
use singland_service_protocol::protocol::{
    parse_singbox_log_line as proto_parse_singbox_log_line, ClashApiInfo, DaemonEvent,
    SingboxLogEntry,
};
#[cfg(test)]
use singland_service_protocol::security::parse_external_controller as proto_parse_external_controller;
use singland_service_protocol::security::{
    clear_cache_file, geoip_dir_fingerprint, geosite_dir_fingerprint, inspect_config_privileges,
    prepare_runtime_config_json, sync_geoip_dir, sync_geosite_dir,
};
use std::fs;
use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio::sync::{oneshot, Mutex, Notify};

mod manager;
pub use manager::*;
mod resources;
pub use resources::*;
mod process;
pub use process::*;
mod logs_and_profiles;
pub use logs_and_profiles::*;
mod commands;
pub use commands::*;
#[cfg(test)]
mod tests;
