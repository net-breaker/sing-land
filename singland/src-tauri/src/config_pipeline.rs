//! Unified sing-box configuration transformation pipeline.
//!
//! Parses the migrated JSON once into a `serde_json::Value`, applies all stages in place
//! in canonical order, and serializes once at the end:
//!   1. Legacy sing-box config migration
//!   2. Proxy settings (inbounds / mode / TUN)
//!   3. DNS & FakeIP overrides
//!   4. Managed endpoints (WireGuard / Tailscale)
//!   5. Custom hosts DNS & route resolve injection
//!   6. Custom routing rules
//!   7. Internal delay & endpoint probe inbound injection (runtime only)

use crate::custom_hosts::{apply_custom_hosts_to_value, CustomHostEntry};
use crate::dns_settings::{apply_dns_settings_to_value, DnsSettings};
use crate::endpoints::{apply_endpoints_to_value, ManagedEndpoint};
use crate::nodes::{self, DelayProbeConfig};
use crate::proxy_settings::{apply_proxy_settings_to_value, ProxySettings};
use crate::rules::{apply_custom_rules_to_value, CustomRule};
use crate::singbox_migrator::migrate_legacy_singbox_config;
use serde_json::Value;

/// Result of preparing a full runtime sing-box configuration.
pub struct RuntimeConfigOutput {
    pub config_json: String,
    pub delay_probe: Option<DelayProbeConfig>,
    pub migrated: bool,
    pub migration_warnings: Vec<String>,
}

/// Result of preparing baseline (without DNS overrides) and effective (with DNS overrides)
/// configurations for DNS overview inspection.
pub struct DnsPreviewConfigs {
    pub baseline_json: String,
    pub effective_json: String,
}

/// Transforms a raw profile JSON string into a ready-to-run sing-box configuration
/// using a single JSON parse + in-place `Value` mutations + single serialization.
pub fn build_runtime_config(
    raw_config_json: &str,
    proxy_settings: &ProxySettings,
    dns_settings: &DnsSettings,
    managed_endpoints: &[ManagedEndpoint],
    custom_hosts: &[CustomHostEntry],
    custom_rules: &[CustomRule],
) -> Result<RuntimeConfigOutput, String> {
    let migrated = migrate_legacy_singbox_config(raw_config_json)?;
    let mut root: Value = serde_json::from_str(&migrated.config_json)
        .map_err(|e| format!("Invalid sing-box JSON config: {e}"))?;

    apply_proxy_settings_to_value(&mut root, proxy_settings)?;
    apply_dns_settings_to_value(&mut root, dns_settings)?;
    apply_endpoints_to_value(&mut root, managed_endpoints)?;
    apply_custom_hosts_to_value(&mut root, custom_hosts)?;
    apply_custom_rules_to_value(&mut root, custom_rules)?;
    let delay_probe = nodes::inject_delay_probe_into_value(&mut root)?;

    let config_json = serde_json::to_string_pretty(&root).map_err(|e| e.to_string())?;
    Ok(RuntimeConfigOutput {
        config_json,
        delay_probe,
        migrated: migrated.migrated,
        migration_warnings: migrated.warnings,
    })
}

/// Builds baseline (pre-DNS-override) and effective (post-DNS-override) configurations
/// for DNS overview inspection, using the same stage order as `build_runtime_config`.
pub fn build_dns_preview_configs(
    raw_config_json: &str,
    proxy_settings: &ProxySettings,
    dns_settings: &DnsSettings,
    managed_endpoints: &[ManagedEndpoint],
    custom_hosts: &[CustomHostEntry],
) -> Result<DnsPreviewConfigs, String> {
    let migrated = migrate_legacy_singbox_config(raw_config_json)?;
    let mut base_root: Value = serde_json::from_str(&migrated.config_json)
        .map_err(|e| format!("Invalid sing-box JSON config: {e}"))?;

    let _ = apply_proxy_settings_to_value(&mut base_root, proxy_settings);

    let mut effective_root = base_root.clone();
    let _ = apply_endpoints_to_value(&mut base_root, managed_endpoints);

    let _ = apply_dns_settings_to_value(&mut effective_root, dns_settings);
    let _ = apply_endpoints_to_value(&mut effective_root, managed_endpoints);
    let _ = apply_custom_hosts_to_value(&mut effective_root, custom_hosts);

    let baseline_json = serde_json::to_string_pretty(&base_root).map_err(|e| e.to_string())?;
    let effective_json =
        serde_json::to_string_pretty(&effective_root).map_err(|e| e.to_string())?;

    Ok(DnsPreviewConfigs {
        baseline_json,
        effective_json,
    })
}
