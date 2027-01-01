#[allow(unused_imports)]
use super::*;

pub const ENDPOINTS_KEY: &str = "endpoints";
pub const DEFAULT_TAILSCALE_CONTROL_URL: &str = "https://controlplane.tailscale.com";
pub const DEFAULT_WIREGUARD_MTU: u32 = 1408;
pub const MIN_ENDPOINT_MTU: u32 = 1280;
pub const MAX_ENDPOINT_MTU: u32 = 65535;
pub const VALID_ENDPOINT_TYPES: &[&str] = &["tailscale", "wireguard"];

pub(super) fn default_true() -> bool {
    true
}

pub(super) fn default_tailscale_control_url() -> String {
    DEFAULT_TAILSCALE_CONTROL_URL.to_string()
}

pub(super) fn default_magic_dns_domains() -> Vec<String> {
    vec![".ts.net".to_string()]
}

pub(super) fn default_wireguard_mtu() -> u32 {
    DEFAULT_WIREGUARD_MTU
}

pub(super) fn default_allowed_ips() -> Vec<String> {
    vec!["0.0.0.0/0".to_string(), "::/0".to_string()]
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TailscaleEndpointConfig {
    #[serde(default)]
    pub auth_key: String,
    #[serde(default = "default_tailscale_control_url")]
    pub control_url: String,
    #[serde(default)]
    pub hostname: String,
    #[serde(default)]
    pub ephemeral: bool,
    #[serde(default = "default_true")]
    pub accept_routes: bool,
    #[serde(default)]
    pub exit_node: String,
    #[serde(default)]
    pub exit_node_allow_lan_access: bool,
    #[serde(default)]
    pub advertise_routes: Vec<String>,
    #[serde(default)]
    pub advertise_exit_node: bool,
    #[serde(default)]
    pub system_interface: bool,
    #[serde(default)]
    pub system_interface_name: String,
    #[serde(default)]
    pub system_interface_mtu: u32,
    #[serde(default = "default_true")]
    pub magic_dns_enabled: bool,
    #[serde(default = "default_magic_dns_domains")]
    pub magic_dns_domains: Vec<String>,
    #[serde(default)]
    pub accept_default_resolvers: bool,
    #[serde(default)]
    pub udp_timeout: String,
}

impl Default for TailscaleEndpointConfig {
    fn default() -> Self {
        Self {
            auth_key: String::new(),
            control_url: default_tailscale_control_url(),
            hostname: String::new(),
            ephemeral: false,
            accept_routes: true,
            exit_node: String::new(),
            exit_node_allow_lan_access: false,
            advertise_routes: Vec::new(),
            advertise_exit_node: false,
            system_interface: false,
            system_interface_name: String::new(),
            system_interface_mtu: 0,
            magic_dns_enabled: true,
            magic_dns_domains: default_magic_dns_domains(),
            accept_default_resolvers: false,
            udp_timeout: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WireGuardPeerConfig {
    pub address: String,
    pub port: u16,
    pub public_key: String,
    #[serde(default)]
    pub pre_shared_key: String,
    #[serde(default = "default_allowed_ips")]
    pub allowed_ips: Vec<String>,
    #[serde(default)]
    pub persistent_keepalive_interval: u16,
    #[serde(default)]
    pub reserved: Vec<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WireGuardEndpointConfig {
    #[serde(default)]
    pub system: bool,
    #[serde(default)]
    pub name: String,
    #[serde(default = "default_wireguard_mtu")]
    pub mtu: u32,
    #[serde(default)]
    pub address: Vec<String>,
    #[serde(default)]
    pub private_key: String,
    #[serde(default)]
    pub listen_port: u16,
    #[serde(default)]
    pub peers: Vec<WireGuardPeerConfig>,
    #[serde(default)]
    pub udp_timeout: String,
}

impl Default for WireGuardEndpointConfig {
    fn default() -> Self {
        Self {
            system: false,
            name: String::new(),
            mtu: DEFAULT_WIREGUARD_MTU,
            address: Vec::new(),
            private_key: String::new(),
            listen_port: 0,
            peers: Vec::new(),
            udp_timeout: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ManagedEndpoint {
    pub id: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    pub tag: String,
    pub endpoint_type: String,
    #[serde(default)]
    pub remark: String,
    #[serde(default)]
    pub detour: String,
    #[serde(default = "default_true")]
    pub auto_route: bool,
    #[serde(default)]
    pub route_cidrs: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tailscale: Option<TailscaleEndpointConfig>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wireguard: Option<WireGuardEndpointConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileEndpointDto {
    pub tag: String,
    pub endpoint_type: String,
    pub system_interface: bool,
    pub detour: String,
    pub addresses: Vec<String>,
    pub peers_count: usize,
    pub primary_peer: String,
    pub control_url: String,
    pub hostname: String,
    pub accept_routes: bool,
    pub exit_node: String,
    pub overridden_by_managed: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EndpointRuntimeHint {
    pub tag: String,
    pub state: String,
    pub auth_url: Option<String>,
    pub last_message: String,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EndpointsOverviewDto {
    pub profile_endpoints: Vec<ProfileEndpointDto>,
    pub outbounds: Vec<OutboundSummaryDto>,
    pub runtime_hints: Vec<EndpointRuntimeHint>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WireGuardKeypairDto {
    pub private_key: String,
    pub public_key: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParsedWireGuardConfDto {
    pub mtu: u32,
    pub address: Vec<String>,
    pub private_key: String,
    pub listen_port: u16,
    pub peers: Vec<WireGuardPeerConfig>,
    pub suggested_route_cidrs: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EndpointProbeResultDto {
    pub endpoint_tag: String,
    pub target: String,
    /// Resolved execution mode: `"dns"`, `"tcp"`, or `"http"`.
    pub mode: String,
    pub reachable: bool,
    pub latency_ms: Option<u64>,
    pub dns_latency_ms: Option<u64>,
    pub resolved_ips: Vec<String>,
    pub resolved_is_fakeip: bool,
    pub http_status: Option<u16>,
    pub error: Option<String>,
    pub tested_at: i64,
}

// ---------------------------------------------------------------------------
// Runtime log hint tracking (Tailscale login URLs & endpoint status)
// ---------------------------------------------------------------------------

pub(super) static RUNTIME_HINTS: OnceLock<Mutex<HashMap<String, EndpointRuntimeHint>>> = OnceLock::new();

