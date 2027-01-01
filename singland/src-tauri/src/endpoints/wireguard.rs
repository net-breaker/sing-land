#[allow(unused_imports)]
use super::*;

pub(super) fn split_endpoint_host_port(raw: &str) -> Result<(String, u16), String> {
    let trimmed = raw.trim();
    if let Some(rest) = trimmed.strip_prefix('[') {
        let Some((host, port_part)) = rest.split_once(']') else {
            return Err(format!("Invalid IPv6 endpoint '{trimmed}'"));
        };
        let port_str = port_part
            .strip_prefix(':')
            .ok_or_else(|| format!("Missing port in endpoint '{trimmed}'"))?;
        let port: u16 = port_str
            .trim()
            .parse()
            .map_err(|_| format!("Invalid port in endpoint '{trimmed}'"))?;
        if port == 0 || host.trim().is_empty() {
            return Err(format!("Invalid endpoint '{trimmed}'"));
        }
        return Ok((host.trim().to_string(), port));
    }

    let Some((host, port_str)) = trimmed.rsplit_once(':') else {
        return Err(format!(
            "WireGuard Endpoint '{trimmed}' must be in host:port format"
        ));
    };
    let port: u16 = port_str
        .trim()
        .parse()
        .map_err(|_| format!("Invalid port in endpoint '{trimmed}'"))?;
    if port == 0 || host.trim().is_empty() {
        return Err(format!("Invalid endpoint '{trimmed}'"));
    }
    Ok((host.trim().to_string(), port))
}

pub(super) fn is_catch_all_cidr(cidr: &str) -> bool {
    matches!(cidr, "0.0.0.0/0" | "::/0")
}

pub fn parse_wireguard_conf_text(content: &str) -> Result<ParsedWireGuardConfDto, String> {
    enum Section {
        None,
        Interface,
        Peer,
    }

    let mut section = Section::None;
    let mut mtu = DEFAULT_WIREGUARD_MTU;
    let mut addresses: Vec<String> = Vec::new();
    let mut private_key = String::new();
    let mut listen_port: u16 = 0;

    let mut peers: Vec<WireGuardPeerConfig> = Vec::new();
    let mut current_peer: Option<WireGuardPeerConfig> = None;

    let flush_peer = |slot: &mut Option<WireGuardPeerConfig>, out: &mut Vec<WireGuardPeerConfig>| {
        if let Some(peer) = slot.take() {
            if !peer.address.is_empty() || !peer.public_key.is_empty() {
                out.push(peer);
            }
        }
    };

    for raw_line in content.lines() {
        let without_comment = raw_line
            .split(['#', ';'])
            .next()
            .unwrap_or("")
            .trim();
        if without_comment.is_empty() {
            continue;
        }

        if without_comment.starts_with('[') && without_comment.ends_with(']') {
            let name = without_comment[1..without_comment.len() - 1]
                .trim()
                .to_ascii_lowercase();
            flush_peer(&mut current_peer, &mut peers);
            section = match name.as_str() {
                "interface" => Section::Interface,
                "peer" => {
                    current_peer = Some(WireGuardPeerConfig {
                        address: String::new(),
                        port: 51820,
                        public_key: String::new(),
                        pre_shared_key: String::new(),
                        allowed_ips: Vec::new(),
                        persistent_keepalive_interval: 0,
                        reserved: Vec::new(),
                    });
                    Section::Peer
                }
                _ => Section::None,
            };
            continue;
        }

        let Some((key_raw, val_raw)) = without_comment.split_once('=') else {
            continue;
        };
        let key = key_raw.trim().to_ascii_lowercase();
        let val = val_raw.trim();

        match section {
            Section::Interface => match key.as_str() {
                "privatekey" => private_key = val.to_string(),
                "address" => {
                    let parsed = normalize_cidr_list(&[val.to_string()])?;
                    for cidr in parsed {
                        if !addresses.contains(&cidr) {
                            addresses.push(cidr);
                        }
                    }
                }
                "listenport" => {
                    if let Ok(p) = val.parse::<u16>() {
                        listen_port = p;
                    }
                }
                "mtu" => {
                    if let Ok(m) = val.parse::<u32>() {
                        if (MIN_ENDPOINT_MTU..=MAX_ENDPOINT_MTU).contains(&m) {
                            mtu = m;
                        }
                    }
                }
                _ => {}
            },
            Section::Peer => {
                if let Some(peer) = current_peer.as_mut() {
                    match key.as_str() {
                        "publickey" => peer.public_key = val.to_string(),
                        "presharedkey" => peer.pre_shared_key = val.to_string(),
                        "endpoint" => {
                            let (host, port) = split_endpoint_host_port(val)?;
                            peer.address = host;
                            peer.port = port;
                        }
                        "allowedips" => {
                            let parsed = normalize_cidr_list(&[val.to_string()])?;
                            for cidr in parsed {
                                if !peer.allowed_ips.contains(&cidr) {
                                    peer.allowed_ips.push(cidr);
                                }
                            }
                        }
                        "persistentkeepalive" => {
                            if let Ok(secs) = val.parse::<u16>() {
                                peer.persistent_keepalive_interval = secs;
                            }
                        }
                        _ => {}
                    }
                }
            }
            Section::None => {}
        }
    }

    flush_peer(&mut current_peer, &mut peers);

    if private_key.is_empty() {
        return Err("WireGuard config is missing [Interface] PrivateKey".to_string());
    }
    if addresses.is_empty() {
        return Err("WireGuard config is missing [Interface] Address".to_string());
    }
    if peers.is_empty() {
        return Err("WireGuard config does not contain any [Peer] section".to_string());
    }

    let mut suggested_route_cidrs = Vec::new();
    for peer in &mut peers {
        if peer.allowed_ips.is_empty() {
            peer.allowed_ips = default_allowed_ips();
        }
        for cidr in &peer.allowed_ips {
            if !is_catch_all_cidr(cidr) && !suggested_route_cidrs.contains(cidr) {
                suggested_route_cidrs.push(cidr.clone());
            }
        }
    }

    Ok(ParsedWireGuardConfDto {
        mtu,
        address: addresses,
        private_key,
        listen_port,
        peers,
        suggested_route_cidrs,
    })
}

pub fn format_wireguard_conf_text(
    tag: &str,
    wg: &WireGuardEndpointConfig,
) -> Result<String, String> {
    let private_key = wg.private_key.trim();
    if private_key.is_empty() {
        return Err("WireGuard private key cannot be empty".to_string());
    }
    let addresses = normalize_cidr_list(&wg.address)?;
    if addresses.is_empty() {
        return Err("WireGuard endpoint requires at least one local address CIDR".to_string());
    }
    if wg.peers.is_empty() {
        return Err("WireGuard endpoint requires at least one peer".to_string());
    }

    let mut lines: Vec<String> = Vec::new();
    let trimmed_tag = tag.trim();
    if !trimmed_tag.is_empty() {
        lines.push(format!("# Exported from Singland ({trimmed_tag})"));
    }
    lines.push("[Interface]".to_string());
    lines.push(format!("PrivateKey = {private_key}"));
    lines.push(format!("Address = {}", addresses.join(", ")));
    if wg.listen_port > 0 {
        lines.push(format!("ListenPort = {}", wg.listen_port));
    }
    if wg.mtu > 0 {
        let mtu = validate_mtu(wg.mtu, false, "WireGuard")?;
        lines.push(format!("MTU = {mtu}"));
    }

    for (idx, peer) in wg.peers.iter().enumerate() {
        let peer_addr = peer.address.trim();
        let peer_pub = peer.public_key.trim();
        if peer_addr.is_empty() || peer.port == 0 || peer_pub.is_empty() {
            return Err(format!(
                "WireGuard peer #{} is missing address, port, or public key",
                idx + 1
            ));
        }

        lines.push(String::new());
        lines.push("[Peer]".to_string());
        lines.push(format!("PublicKey = {peer_pub}"));
        if !peer.pre_shared_key.trim().is_empty() {
            lines.push(format!("PresharedKey = {}", peer.pre_shared_key.trim()));
        }
        let endpoint_host = if peer_addr.contains(':') && !peer_addr.starts_with('[') {
            format!("[{peer_addr}]")
        } else {
            peer_addr.to_string()
        };
        lines.push(format!("Endpoint = {endpoint_host}:{}", peer.port));

        let allowed_ips = if peer.allowed_ips.is_empty() {
            default_allowed_ips()
        } else {
            normalize_cidr_list(&peer.allowed_ips)?
        };
        if !allowed_ips.is_empty() {
            lines.push(format!("AllowedIPs = {}", allowed_ips.join(", ")));
        }
        if peer.persistent_keepalive_interval > 0 {
            lines.push(format!(
                "PersistentKeepalive = {}",
                peer.persistent_keepalive_interval
            ));
        }
        if peer.reserved.len() == 3 {
            lines.push(format!(
                "# Reserved = {}, {}, {}",
                peer.reserved[0], peer.reserved[1], peer.reserved[2]
            ));
        }
    }

    lines.push(String::new());
    Ok(lines.join("\n"))
}

// ---------------------------------------------------------------------------
// Profile inspection
// ---------------------------------------------------------------------------

pub(super) fn value_as_string_vec(val: Option<&Value>) -> Vec<String> {
    match val {
        Some(Value::String(s)) if !s.trim().is_empty() => vec![s.trim().to_string()],
        Some(Value::Array(arr)) => arr
            .iter()
            .filter_map(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect(),
        _ => Vec::new(),
    }
}

pub(super) fn inspect_profile_endpoints(
    profile_path: Option<&str>,
    managed: &[ManagedEndpoint],
) -> Result<(Vec<ProfileEndpointDto>, Vec<OutboundSummaryDto>), String> {
    let Some(path) = profile_path.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok((Vec::new(), Vec::new()));
    };
    if !Path::new(path).is_file() {
        return Ok((Vec::new(), Vec::new()));
    }

    let content = fs::read_to_string(path).map_err(|e| format!("Failed to read profile: {e}"))?;
    let root: Value =
        serde_json::from_str(&content).map_err(|e| format!("Invalid profile JSON: {e}"))?;

    let enabled_managed_tags: HashSet<String> = managed
        .iter()
        .filter(|ep| ep.enabled)
        .map(|ep| ep.tag.to_ascii_lowercase())
        .collect();

    let mut profile_endpoints = Vec::new();
    if let Some(endpoints) = root.get("endpoints").and_then(Value::as_array) {
        for item in endpoints {
            let Some(obj) = item.as_object() else {
                continue;
            };
            let ep_type = obj
                .get("type")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_ascii_lowercase();
            let tag = obj
                .get("tag")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string();
            if ep_type.is_empty() && tag.is_empty() {
                continue;
            }

            let system_interface = match ep_type.as_str() {
                "wireguard" => obj.get("system").and_then(Value::as_bool).unwrap_or(false),
                "tailscale" => obj
                    .get("system_interface")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
                _ => false,
            };

            let detour = obj
                .get("detour")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string();

            let addresses = value_as_string_vec(obj.get("address"));
            let peers = obj.get("peers").and_then(Value::as_array);
            let peers_count = peers.map_or(0, Vec::len);
            let primary_peer = peers
                .and_then(|arr| arr.first())
                .and_then(|p| {
                    let addr = p.get("address").and_then(Value::as_str).unwrap_or("").trim();
                    let port = p.get("port").and_then(Value::as_u64).unwrap_or(0);
                    if addr.is_empty() {
                        None
                    } else if port > 0 {
                        Some(format!("{addr}:{port}"))
                    } else {
                        Some(addr.to_string())
                    }
                })
                .unwrap_or_default();

            let control_url = obj
                .get("control_url")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string();
            let hostname = obj
                .get("hostname")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string();
            let accept_routes = obj
                .get("accept_routes")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let exit_node = obj
                .get("exit_node")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string();

            let overridden_by_managed =
                !tag.is_empty() && enabled_managed_tags.contains(&tag.to_ascii_lowercase());

            profile_endpoints.push(ProfileEndpointDto {
                tag,
                endpoint_type: ep_type,
                system_interface,
                detour,
                addresses,
                peers_count,
                primary_peer,
                control_url,
                hostname,
                accept_routes,
                exit_node,
                overridden_by_managed,
            });
        }
    }

    let mut outbounds = Vec::new();
    if let Some(list) = root.get("outbounds").and_then(Value::as_array) {
        for ob in list {
            let Some(tag) = ob
                .get("tag")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
            else {
                continue;
            };
            let outbound_type = ob
                .get("type")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string();
            outbounds.push(OutboundSummaryDto {
                tag: tag.to_string(),
                outbound_type,
            });
        }
    }

    Ok((profile_endpoints, outbounds))
}

