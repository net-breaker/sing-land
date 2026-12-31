#[allow(unused_imports)]
use super::*;

pub(super) fn normalize_cidr(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_whitespace) {
        return Err(format!("Invalid CIDR entry '{raw}'"));
    }
    if let Some((ip_part, prefix_part)) = trimmed.split_once('/') {
        let ip: IpAddr = ip_part
            .parse()
            .map_err(|_| format!("Invalid IP address in CIDR '{trimmed}'"))?;
        let prefix: u8 = prefix_part
            .parse()
            .map_err(|_| format!("Invalid prefix length in CIDR '{trimmed}'"))?;
        let max_prefix = if ip.is_ipv4() { 32 } else { 128 };
        if prefix > max_prefix {
            return Err(format!(
                "CIDR prefix /{prefix} exceeds maximum /{max_prefix} in '{trimmed}'"
            ));
        }
        Ok(format!("{ip}/{prefix}"))
    } else {
        let ip: IpAddr = trimmed
            .parse()
            .map_err(|_| format!("Invalid IP or CIDR '{trimmed}'"))?;
        let prefix = if ip.is_ipv4() { 32 } else { 128 };
        Ok(format!("{ip}/{prefix}"))
    }
}

pub(super) fn normalize_cidr_list(items: &[String]) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for raw in items {
        for part in raw.split([',', '，', '\n', '\r']) {
            let trimmed = part.trim();
            if trimmed.is_empty() {
                continue;
            }
            let normalized = normalize_cidr(trimmed)?;
            if seen.insert(normalized.clone()) {
                out.push(normalized);
            }
        }
    }
    Ok(out)
}

pub(super) fn normalize_string_list(items: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for raw in items {
        for part in raw.split([',', '，', '\n', '\r']) {
            let trimmed = part.trim();
            if trimmed.is_empty() {
                continue;
            }
            if seen.insert(trimmed.to_string()) {
                out.push(trimmed.to_string());
            }
        }
    }
    out
}

pub(super) fn validate_control_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return Ok(DEFAULT_TAILSCALE_CONTROL_URL.to_string());
    }
    let parsed = url::Url::parse(trimmed)
        .map_err(|e| format!("Invalid Tailscale control URL '{trimmed}': {e}"))?;
    if !matches!(parsed.scheme(), "http" | "https") || parsed.host_str().is_none() {
        return Err(format!(
            "Tailscale control URL must use http:// or https:// with a valid host: '{trimmed}'"
        ));
    }
    Ok(trimmed.to_string())
}

pub(super) fn validate_mtu(mtu: u32, allow_zero: bool, label: &str) -> Result<u32, String> {
    if allow_zero && mtu == 0 {
        return Ok(0);
    }
    if !(MIN_ENDPOINT_MTU..=MAX_ENDPOINT_MTU).contains(&mtu) {
        return Err(format!(
            "{label} MTU must be between {MIN_ENDPOINT_MTU} and {MAX_ENDPOINT_MTU}"
        ));
    }
    Ok(mtu)
}

pub(super) fn sanitize_state_dir_segment(raw: &str) -> String {
    let mut out: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_') {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect();
    if out.is_empty() || out.chars().all(|c| c == '_') {
        out = "default".to_string();
    }
    if out.len() > 64 {
        out.truncate(64);
    }
    out
}

impl ManagedEndpoint {
    pub fn normalized(&self) -> Result<Self, String> {
        let id = self.id.trim().to_string();
        if id.is_empty() {
            return Err("Endpoint ID cannot be empty".to_string());
        }

        let tag = self.tag.trim().to_string();
        if tag.is_empty() {
            return Err("Endpoint tag cannot be empty".to_string());
        }
        if tag.chars().any(char::is_whitespace) {
            return Err(format!("Endpoint tag '{tag}' must not contain whitespace"));
        }

        let endpoint_type = self.endpoint_type.trim().to_ascii_lowercase();
        if !VALID_ENDPOINT_TYPES.contains(&endpoint_type.as_str()) {
            return Err(format!(
                "Unsupported endpoint type '{}'; expected one of: {}",
                self.endpoint_type,
                VALID_ENDPOINT_TYPES.join(", ")
            ));
        }

        let route_cidrs = normalize_cidr_list(&self.route_cidrs)?;

        let (tailscale, wireguard) = match endpoint_type.as_str() {
            "tailscale" => {
                let raw_ts = self.tailscale.clone().unwrap_or_default();
                let control_url = validate_control_url(&raw_ts.control_url)?;
                let advertise_routes = normalize_cidr_list(&raw_ts.advertise_routes)?;
                let system_interface_mtu = validate_mtu(
                    raw_ts.system_interface_mtu,
                    true,
                    "Tailscale system interface",
                )?;
                let magic_dns_domains = normalize_string_list(&raw_ts.magic_dns_domains);

                let ts = TailscaleEndpointConfig {
                    auth_key: raw_ts.auth_key.trim().to_string(),
                    control_url,
                    hostname: raw_ts.hostname.trim().to_string(),
                    ephemeral: raw_ts.ephemeral,
                    accept_routes: raw_ts.accept_routes,
                    exit_node: raw_ts.exit_node.trim().to_string(),
                    exit_node_allow_lan_access: raw_ts.exit_node_allow_lan_access,
                    advertise_routes,
                    advertise_exit_node: raw_ts.advertise_exit_node,
                    system_interface: raw_ts.system_interface,
                    system_interface_name: raw_ts.system_interface_name.trim().to_string(),
                    system_interface_mtu,
                    magic_dns_enabled: raw_ts.magic_dns_enabled,
                    magic_dns_domains,
                    accept_default_resolvers: raw_ts.accept_default_resolvers,
                    udp_timeout: raw_ts.udp_timeout.trim().to_string(),
                };
                (Some(ts), None)
            }
            "wireguard" => {
                let raw_wg = self.wireguard.clone().unwrap_or_default();
                let mtu = if raw_wg.mtu == 0 {
                    DEFAULT_WIREGUARD_MTU
                } else {
                    validate_mtu(raw_wg.mtu, false, "WireGuard")?
                };
                let address = normalize_cidr_list(&raw_wg.address)?;
                if address.is_empty() {
                    return Err("WireGuard endpoint requires at least one local address CIDR".to_string());
                }
                let private_key = raw_wg.private_key.trim().to_string();
                if private_key.is_empty() {
                    return Err("WireGuard private key cannot be empty".to_string());
                }
                if raw_wg.peers.is_empty() {
                    return Err("WireGuard endpoint requires at least one peer".to_string());
                }

                let mut peers = Vec::with_capacity(raw_wg.peers.len());
                for (idx, peer) in raw_wg.peers.iter().enumerate() {
                    let peer_addr = peer.address.trim().to_string();
                    if peer_addr.is_empty() {
                        return Err(format!("WireGuard peer #{} address cannot be empty", idx + 1));
                    }
                    if peer.port == 0 {
                        return Err(format!(
                            "WireGuard peer #{} port must be between 1 and 65535",
                            idx + 1
                        ));
                    }
                    let peer_pub = peer.public_key.trim().to_string();
                    if peer_pub.is_empty() {
                        return Err(format!(
                            "WireGuard peer #{} public key cannot be empty",
                            idx + 1
                        ));
                    }
                    let allowed_ips = normalize_cidr_list(&peer.allowed_ips)?;
                    if !peer.reserved.is_empty() && peer.reserved.len() != 3 {
                        return Err(format!(
                            "WireGuard peer #{} reserved field must contain exactly 3 bytes",
                            idx + 1
                        ));
                    }
                    peers.push(WireGuardPeerConfig {
                        address: peer_addr,
                        port: peer.port,
                        public_key: peer_pub,
                        pre_shared_key: peer.pre_shared_key.trim().to_string(),
                        allowed_ips,
                        persistent_keepalive_interval: peer.persistent_keepalive_interval,
                        reserved: peer.reserved.clone(),
                    });
                }

                let wg = WireGuardEndpointConfig {
                    system: raw_wg.system,
                    name: raw_wg.name.trim().to_string(),
                    mtu,
                    address,
                    private_key,
                    listen_port: raw_wg.listen_port,
                    peers,
                    udp_timeout: raw_wg.udp_timeout.trim().to_string(),
                };
                (None, Some(wg))
            }
            _ => unreachable!("validated above"),
        };

        Ok(Self {
            id,
            enabled: self.enabled,
            tag,
            endpoint_type,
            remark: self.remark.trim().to_string(),
            detour: self.detour.trim().to_string(),
            auto_route: self.auto_route,
            route_cidrs,
            tailscale,
            wireguard,
        })
    }
}

pub fn load_managed_endpoints(settings: &SettingsManager) -> Vec<ManagedEndpoint> {
    let Some(value) = settings.get_value(ENDPOINTS_KEY) else {
        return Vec::new();
    };
    let Ok(raw_list) = serde_json::from_value::<Vec<ManagedEndpoint>>(value) else {
        return Vec::new();
    };
    raw_list
        .into_iter()
        .filter_map(|ep| ep.normalized().ok())
        .collect()
}

pub fn persist_managed_endpoints(
    settings: &SettingsManager,
    endpoints: &[ManagedEndpoint],
) -> Result<Vec<ManagedEndpoint>, String> {
    let mut normalized = Vec::with_capacity(endpoints.len());
    let mut seen_ids = HashSet::new();
    let mut seen_tags = HashSet::new();

    for ep in endpoints {
        let item = ep.normalized()?;
        if !seen_ids.insert(item.id.clone()) {
            return Err(format!("Duplicate endpoint ID '{}'", item.id));
        }
        if !seen_tags.insert(item.tag.to_ascii_lowercase()) {
            return Err(format!("Duplicate endpoint tag '{}'", item.tag));
        }
        normalized.push(item);
    }

    let value = serde_json::to_value(&normalized).map_err(|e| e.to_string())?;
    settings.set(ENDPOINTS_KEY, value)?;
    Ok(normalized)
}

// ---------------------------------------------------------------------------
// Runtime config injection
// ---------------------------------------------------------------------------

