//! LAN sharing discovery (host LAN IPv4 addresses) and offline QR SVG path generation.

use crate::proxy_settings::load_proxy_settings;
use crate::settings::SettingsManager;
use crate::singbox::SingboxManager;
use qrcode::{Color, QrCode};
use serde::Serialize;
use std::collections::HashSet;
use std::net::{IpAddr, Ipv4Addr, UdpSocket};
use tauri::State;

const SINGLAND_DEFAULT_TUN_IPV4: Ipv4Addr = Ipv4Addr::new(172, 19, 0, 1);
const MAX_QR_CONTENT_BYTES: usize = 2048;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LanAddressDto {
    pub ip: String,
    pub interface_name: String,
    pub recommended: bool,
    pub is_virtual: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LanShareInfoDto {
    pub allow_lan: bool,
    pub port: u16,
    pub core_running: bool,
    pub addresses: Vec<LanAddressDto>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct QrSvgPathDto {
    pub view_size: usize,
    pub path_data: String,
}

fn detect_default_route_ipv4() -> Option<Ipv4Addr> {
    for target in ["1.1.1.1:80", "8.8.8.8:80"] {
        if let Ok(socket) = UdpSocket::bind("0.0.0.0:0") {
            if socket.connect(target).is_ok() {
                if let Ok(local) = socket.local_addr() {
                    if let IpAddr::V4(ipv4) = local.ip() {
                        if !ipv4.is_loopback()
                            && !ipv4.is_link_local()
                            && !ipv4.is_unspecified()
                            && ipv4 != SINGLAND_DEFAULT_TUN_IPV4
                        {
                            return Some(ipv4);
                        }
                    }
                }
            }
        }
    }
    None
}

fn is_virtual_interface_name(name: &str) -> bool {
    let lower = name.trim().to_ascii_lowercase();
    const VIRTUAL_KEYWORDS: &[&str] = &[
        "utun",
        "wintun",
        "sing-tun",
        "tun0",
        "tun1",
        "tap",
        "docker",
        "veth",
        "br-",
        "wsl",
        "vethernet",
        "hyper-v",
        "vbox",
        "virtualbox",
        "vmware",
        "vmnet",
        "tailscale",
        "wg0",
        "wireguard",
        "zerotier",
        "hamachi",
        "loopback",
        "npcap",
    ];
    VIRTUAL_KEYWORDS.iter().any(|kw| lower.contains(kw)) || lower == "tun"
}

fn rfc1918_priority(ip: Ipv4Addr) -> u8 {
    let [a, b, _, _] = ip.octets();
    if a == 192 && b == 168 {
        0
    } else if a == 10 {
        1
    } else if a == 172 && (16..=31).contains(&b) {
        2
    } else {
        3
    }
}

pub fn rank_and_filter_lan_addresses(
    raw: Vec<(String, Ipv4Addr)>,
    default_route_ip: Option<Ipv4Addr>,
) -> Vec<LanAddressDto> {
    let mut seen_ips = HashSet::new();
    let mut candidates: Vec<(LanAddressDto, Ipv4Addr)> = Vec::new();

    for (interface_name, ip) in raw {
        if ip.is_loopback()
            || ip.is_link_local()
            || ip.is_unspecified()
            || ip.is_multicast()
            || ip.is_broadcast()
            || ip == SINGLAND_DEFAULT_TUN_IPV4
        {
            continue;
        }
        let ip_str = ip.to_string();
        if !seen_ips.insert(ip_str.clone()) {
            continue;
        }
        let is_virtual = is_virtual_interface_name(&interface_name);
        candidates.push((
            LanAddressDto {
                ip: ip_str,
                interface_name,
                recommended: false,
                is_virtual,
            },
            ip,
        ));
    }

    candidates.sort_by(|(a_dto, a_ip), (b_dto, b_ip)| {
        let a_default = default_route_ip.is_some_and(|d| d == *a_ip);
        let b_default = default_route_ip.is_some_and(|d| d == *b_ip);

        (
            a_dto.is_virtual,
            !a_default,
            rfc1918_priority(*a_ip),
            &a_dto.interface_name,
            &a_dto.ip,
        )
            .cmp(&(
                b_dto.is_virtual,
                !b_default,
                rfc1918_priority(*b_ip),
                &b_dto.interface_name,
                &b_dto.ip,
            ))
    });

    let mut result: Vec<LanAddressDto> = candidates.into_iter().map(|(dto, _)| dto).collect();
    if let Some(first) = result.first_mut() {
        first.recommended = true;
    }
    result
}

pub fn discover_lan_addresses() -> Vec<LanAddressDto> {
    let default_route_ip = detect_default_route_ipv4();
    let mut raw: Vec<(String, Ipv4Addr)> = Vec::new();

    if let Ok(interfaces) = if_addrs::get_if_addrs() {
        for iface in interfaces {
            if let IpAddr::V4(ipv4) = iface.ip() {
                raw.push((iface.name, ipv4));
            }
        }
    }

    if raw.is_empty() {
        if let Some(ip) = default_route_ip {
            raw.push(("LAN".to_string(), ip));
        }
    }

    rank_and_filter_lan_addresses(raw, default_route_ip)
}

pub fn build_qr_svg_path(content: &str) -> Result<QrSvgPathDto, String> {
    let trimmed = content.trim();
    if trimmed.is_empty() {
        return Err("QR content cannot be empty".to_string());
    }
    if trimmed.len() > MAX_QR_CONTENT_BYTES {
        return Err("QR content is too long".to_string());
    }

    let code = QrCode::new(trimmed.as_bytes()).map_err(|e| format!("Failed to encode QR: {e}"))?;
    let width = code.width();
    let quiet = 2usize;
    let view_size = width + quiet * 2;

    let mut path_data = String::with_capacity(width * width * 2);
    for y in 0..width {
        let mut x = 0usize;
        while x < width {
            if code[(x, y)] == Color::Dark {
                let start_x = x;
                while x < width && code[(x, y)] == Color::Dark {
                    x += 1;
                }
                let run_len = x - start_x;
                use std::fmt::Write;
                let _ = write!(
                    path_data,
                    "M{} {}h{}v1h-{}z",
                    start_x + quiet,
                    y + quiet,
                    run_len,
                    run_len
                );
            } else {
                x += 1;
            }
        }
    }

    Ok(QrSvgPathDto {
        view_size,
        path_data,
    })
}

#[tauri::command]
pub async fn get_lan_share_info(
    settings: State<'_, SettingsManager>,
    singbox: State<'_, SingboxManager>,
) -> Result<LanShareInfoDto, String> {
    let proxy = load_proxy_settings(&settings);
    let core_running = singbox.status().await == "running";
    let addresses = tokio::task::spawn_blocking(discover_lan_addresses)
        .await
        .map_err(|e| format!("LAN discovery worker failed: {e}"))?;

    Ok(LanShareInfoDto {
        allow_lan: proxy.allow_lan,
        port: proxy.port,
        core_running,
        addresses,
    })
}

#[tauri::command]
pub fn generate_qr_svg_path(content: String) -> Result<QrSvgPathDto, String> {
    build_qr_svg_path(&content)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_and_ranks_physical_lan_ips_first() {
        let raw = vec![
            ("Loopback".to_string(), Ipv4Addr::new(127, 0, 0, 1)),
            ("APIPA".to_string(), Ipv4Addr::new(169, 254, 10, 5)),
            ("sing-tun".to_string(), Ipv4Addr::new(172, 19, 0, 1)),
            ("vEthernet (WSL)".to_string(), Ipv4Addr::new(172, 24, 16, 1)),
            ("Ethernet".to_string(), Ipv4Addr::new(10, 0, 0, 15)),
            ("Wi-Fi".to_string(), Ipv4Addr::new(192, 168, 1, 108)),
            ("Wi-Fi dup".to_string(), Ipv4Addr::new(192, 168, 1, 108)),
        ];

        let ranked = rank_and_filter_lan_addresses(raw, Some(Ipv4Addr::new(10, 0, 0, 15)));
        assert_eq!(ranked.len(), 3);
        assert_eq!(ranked[0].ip, "10.0.0.15");
        assert!(ranked[0].recommended);
        assert!(!ranked[0].is_virtual);
        assert_eq!(ranked[1].ip, "192.168.1.108");
        assert!(!ranked[1].recommended);
        assert!(!ranked[1].is_virtual);
        assert_eq!(ranked[2].ip, "172.24.16.1");
        assert!(ranked[2].is_virtual);
    }

    #[test]
    fn generates_valid_qr_svg_path() {
        let qr = build_qr_svg_path("http://192.168.1.108:7890").unwrap();
        assert!(qr.view_size >= 25);
        assert!(qr.path_data.starts_with('M'));
        assert!(qr.path_data.contains('z'));

        assert!(build_qr_svg_path("   ").is_err());
    }
}
