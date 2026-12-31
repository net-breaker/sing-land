//! Unified sing-box configuration transformation pipeline.
//!
//! Ensures runtime startup and DNS/profile previews apply transformations in the exact same
//! canonical order:
//!   1. Legacy sing-box config migration
//!   2. Proxy settings (inbounds / mode / TUN)
//!   3. DNS & FakeIP overrides
//!   4. Managed endpoints (WireGuard / Tailscale)
//!   5. Custom routing rules
//!   6. Internal delay probe inbound injection (runtime only)

use crate::dns_settings::{apply_dns_settings_to_config, DnsSettings};
use crate::endpoints::{apply_endpoints_to_config, ManagedEndpoint};
use crate::nodes::{self, DelayProbeConfig};
use crate::proxy_settings::{apply_proxy_settings_to_config, ProxySettings};
use crate::rules::{apply_custom_rules_to_config, CustomRule};
use crate::singbox_migrator::migrate_legacy_singbox_config;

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

/// Transforms a raw profile JSON string into a ready-to-run sing-box configuration.
pub fn build_runtime_config(
    raw_config_json: &str,
    proxy_settings: &ProxySettings,
    dns_settings: &DnsSettings,
    managed_endpoints: &[ManagedEndpoint],
    custom_rules: &[CustomRule],
) -> Result<RuntimeConfigOutput, String> {
    let migrated = migrate_legacy_singbox_config(raw_config_json)?;
    let config = apply_proxy_settings_to_config(&migrated.config_json, proxy_settings)?;
    let config = apply_dns_settings_to_config(&config, dns_settings)?;
    let config = apply_endpoints_to_config(&config, managed_endpoints)?;
    let config = apply_custom_rules_to_config(&config, custom_rules)?;
    let (config_json, delay_probe) = nodes::inject_delay_probe_into_config(&config)?;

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
) -> Result<DnsPreviewConfigs, String> {
    let migrated = migrate_legacy_singbox_config(raw_config_json)?;
    let with_proxy = apply_proxy_settings_to_config(&migrated.config_json, proxy_settings)
        .unwrap_or_else(|_| migrated.config_json.clone());

    let baseline_json = apply_endpoints_to_config(&with_proxy, managed_endpoints)
        .unwrap_or_else(|_| with_proxy.clone());

    let with_dns = apply_dns_settings_to_config(&with_proxy, dns_settings)
        .unwrap_or_else(|_| with_proxy.clone());
    let effective_json =
        apply_endpoints_to_config(&with_dns, managed_endpoints).unwrap_or(with_dns);

    Ok(DnsPreviewConfigs {
        baseline_json,
        effective_json,
    })
}
