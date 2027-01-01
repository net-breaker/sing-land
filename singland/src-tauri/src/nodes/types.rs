#[allow(unused_imports)]
use super::*;

pub const INTERNAL_PROBE_INBOUND_TAG: &str = "singland-probe-in";
pub const INTERNAL_PROBE_DNS_USER: &str = "singland_dns";

pub(super) const DEFAULT_PROBE_HTTP_URL: &str = "http://www.gstatic.com/generate_204";
pub(super) const DEFAULT_DELAY_TEST_URL: &str = "https://www.gstatic.com/generate_204";
/// Per-node delay timeout in milliseconds. Keep <= 30_000ms because sing-box's Clash API
/// `/proxies/{name}/delay` parses `timeout` as a signed 16-bit integer (max 32767).
pub(super) const DEFAULT_DELAY_TIMEOUT_MS: u64 = 10_000;
pub(super) const MIN_DELAY_TIMEOUT_MS: u64 = 1_000;
pub(super) const MAX_DELAY_TIMEOUT_MS: u64 = 30_000;
/// When a cold QUIC/multiplexed node dial succeeds above this threshold, run one quick warm
/// follow-up probe to measure steady-state RTT (falling back to the first measurement if needed).
pub(super) const WARM_FOLLOWUP_THRESHOLD_MS: u64 = 400;
pub(super) const WARM_FOLLOWUP_TIMEOUT_MS: u64 = 4_000;
/// Bounded concurrency for batch/group node probes so simultaneous QUIC/TLS handshakes do not
/// saturate the uplink or trigger remote server session limits.
pub(super) const BATCH_DELAY_CONCURRENCY: usize = 6;
pub(super) const NODE_DELAY_RESULT_EVENT: &str = "nodes://delay-result";

pub(super) static SHARED_CLASH_CLIENT: OnceLock<reqwest::Client> = OnceLock::new();

#[derive(Debug, Clone)]
pub struct DelayProbeConfig {
    pub port: u16,
    pub password: String,
    /// Dedicated SOCKS5 username routed to `action: "hijack-dns"` for internal DNS queries.
    pub dns_user: String,
    /// Maps outbound/endpoint tag -> ASCII SOCKS5 username (`"p0"`, `"p1"`, ...).
    pub user_by_tag: HashMap<String, String>,
    /// Tags using QUIC/multiplexed protocols where a cold session setup adds one-time latency.
    pub multiplexed_tags: HashSet<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NodeDelayResultEvent {
    pub test_id: Option<String>,
    pub name: String,
    pub delay: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProxyHistoryItem {
    #[serde(default)]
    pub time: String,
    #[serde(default)]
    pub delay: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProxyNodeDto {
    #[serde(default)]
    pub name: String,
    #[serde(rename = "type", default)]
    pub proxy_type: String,
    #[serde(default)]
    pub now: Option<String>,
    #[serde(default)]
    pub all: Vec<String>,
    #[serde(default)]
    pub history: Vec<ProxyHistoryItem>,
    #[serde(default)]
    pub udp: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProxiesResponseDto {
    pub proxies: HashMap<String, ProxyNodeDto>,
    pub cache_file_enabled: bool,
}

#[derive(Debug, Deserialize)]
pub(super) struct ClashProxiesPayload {
    #[serde(default)]
    pub(super) proxies: HashMap<String, ProxyNodeDto>,
}

#[derive(Debug, Deserialize)]
pub(super) struct ClashConfigsPayload {
    #[serde(default)]
    pub(super) mode: String,
}

pub(crate) async fn resolve_endpoint(manager: &SingboxManager) -> Result<ClashApiEndpoint, String> {
    manager
        .wait_until_clash_api_ready(Duration::from_secs(4))
        .await;
    manager
        .clash_api_endpoint()
        .await
        .ok_or_else(|| "Clash API is not available for the active sing-box instance".to_string())
}

