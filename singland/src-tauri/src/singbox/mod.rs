use crate::config::AppConfig;
use crate::custom_hosts::load_custom_hosts;
use crate::dns_settings::load_dns_settings;
use crate::endpoints::{load_managed_endpoints, observe_singbox_log, reset_runtime_hints};
use crate::nodes;
use crate::privileged_service::{read_next_daemon_event, PrivilegedServiceClient};
use crate::proxy_settings::{load_proxy_settings, ProxySettings};
use crate::rules::load_custom_rules;
use crate::settings::SettingsManager;
use crate::system_proxy::SystemProxyGuard;
use serde::Serialize;
use serde_json::Value;
use singland_service_protocol::protocol::{
    parse_singbox_log_line as proto_parse_singbox_log_line, ClashApiInfo, DaemonEvent,
    SingboxLogEntry,
};
#[cfg(test)]
use singland_service_protocol::security::{
    parse_external_controller as proto_parse_external_controller, prepare_runtime_config_json,
};
use singland_service_protocol::security::{
    clear_cache_file, geoip_dir_fingerprint, geosite_dir_fingerprint,
    prepare_runtime_config_value, sync_geoip_dir, sync_geosite_dir, PrivilegeRequirement,
};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::process::Stdio;
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::net::TcpStream;
use tokio::process::Command;
use tokio::sync::{oneshot, watch, Mutex, Notify};
use url::Url;

mod manager;
pub use manager::*;
mod resources;
use resources::*;
mod process;
use process::*;
mod logs_and_profiles;
pub use logs_and_profiles::*;
mod commands;
pub use commands::*;
#[cfg(test)]
mod tests;
