#[allow(unused_imports)]
use super::*;
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

const DEFAULT_ENDPOINT_PROBE_TIMEOUT_MS: u64 = 5_000;
const MIN_ENDPOINT_PROBE_TIMEOUT_MS: u64 = 1_000;
const MAX_ENDPOINT_PROBE_TIMEOUT_MS: u64 = 15_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum ProbeMode {
    Dns,
    Tcp,
    Http,
}

impl ProbeMode {
    pub(super) fn as_str(&self) -> &'static str {
        match self {
            ProbeMode::Dns => "dns",
            ProbeMode::Tcp => "tcp",
            ProbeMode::Http => "http",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ParsedProbeTarget {
    pub(super) host: String,
    pub(super) is_ip: bool,
    pub(super) port: u16,
    pub(super) mode: ProbeMode,
    pub(super) path_and_query: String,
    pub(super) host_header: String,
}

pub(super) fn normalize_probe_timeout(timeout_ms: Option<u64>) -> u64 {
    timeout_ms
        .unwrap_or(DEFAULT_ENDPOINT_PROBE_TIMEOUT_MS)
        .clamp(MIN_ENDPOINT_PROBE_TIMEOUT_MS, MAX_ENDPOINT_PROBE_TIMEOUT_MS)
}

pub(super) fn is_fakeip_addr(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let [a, b, _, _] = v4.octets();
            a == 198 && (b == 18 || b == 19)
        }
        IpAddr::V6(v6) => (v6.segments()[0] & 0xffc0) == 0xfc00,
    }
}

fn format_host_header(host: &str, port: u16, default_port: u16) -> String {
    let formatted_host = if host.contains(':') && !host.starts_with('[') {
        format!("[{host}]")
    } else {
        host.to_string()
    };
    if port == default_port {
        formatted_host
    } else {
        format!("{formatted_host}:{port}")
    }
}

fn validate_probe_hostname(host: &str) -> Result<String, String> {
    let cleaned = host.trim().trim_end_matches('.');
    if cleaned.is_empty() || cleaned.len() > 253 {
        return Err("Invalid host or domain name".to_string());
    }
    if cleaned
        .chars()
        .any(|c| c.is_whitespace() || matches!(c, '/' | '?' | '#' | '@' | '\\'))
    {
        return Err(format!("Invalid host '{cleaned}'"));
    }
    Ok(cleaned.to_string())
}

pub(super) fn parse_probe_target(
    raw_target: &str,
    requested_mode: Option<&str>,
) -> Result<ParsedProbeTarget, String> {
    let trimmed = raw_target.trim();
    if trimmed.is_empty() {
        return Err("Target cannot be empty".to_string());
    }
    if trimmed.chars().any(char::is_whitespace) {
        return Err("Target must not contain whitespace".to_string());
    }

    let req_mode = requested_mode
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase)
        .unwrap_or_else(|| "auto".to_string());

    if !matches!(req_mode.as_str(), "auto" | "dns" | "tcp" | "http") {
        return Err(format!(
            "Unsupported probe mode '{req_mode}'; expected auto, dns, tcp, or http"
        ));
    }

    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        let is_https = lower.starts_with("https://");
        let parsed = url::Url::parse(trimmed)
            .map_err(|e| format!("Invalid target URL '{trimmed}': {e}"))?;
        let raw_host = parsed
            .host_str()
            .ok_or_else(|| format!("Target URL is missing host: '{trimmed}'"))?;
        let host = raw_host.trim_matches(['[', ']']).to_string();
        let is_ip = host.parse::<IpAddr>().is_ok();
        let default_port = if is_https { 443 } else { 80 };
        let port = parsed.port().unwrap_or(default_port);

        if req_mode == "dns" {
            if is_ip {
                return Err("DNS mode requires a domain name, not an IP address".to_string());
            }
            return Ok(ParsedProbeTarget {
                host: host.clone(),
                is_ip: false,
                port: 0,
                mode: ProbeMode::Dns,
                path_and_query: "/".to_string(),
                host_header: host,
            });
        }

        // For HTTPS internal services (often self-signed), probe TCP reachability on TLS port.
        let mode = if req_mode == "tcp" || is_https {
            ProbeMode::Tcp
        } else {
            ProbeMode::Http
        };
        let mut path_and_query = parsed.path().to_string();
        if path_and_query.is_empty() {
            path_and_query.push('/');
        }
        if let Some(q) = parsed.query() {
            path_and_query.push('?');
            path_and_query.push_str(q);
        }

        return Ok(ParsedProbeTarget {
            host_header: format_host_header(&host, port, default_port),
            host,
            is_ip,
            port,
            mode,
            path_and_query,
        });
    }

    // Bare IPv4 or IPv6 without port
    let unbracketed = trimmed.trim_matches(['[', ']']);
    if let Ok(ip) = unbracketed.parse::<IpAddr>() {
        let host = ip.to_string();
        return match req_mode.as_str() {
            "dns" => Err("DNS mode requires a domain name, not an IP address".to_string()),
            "http" => Ok(ParsedProbeTarget {
                host_header: format_host_header(&host, 80, 80),
                host,
                is_ip: true,
                port: 80,
                mode: ProbeMode::Http,
                path_and_query: "/".to_string(),
            }),
            _ => Err(format!(
                "Please include a port when testing an IP address (e.g. {}:80 or {}:22)",
                if ip.is_ipv6() {
                    format!("[{host}]")
                } else {
                    host
                },
                if ip.is_ipv6() {
                    format!("[{}]", ip)
                } else {
                    ip.to_string()
                }
            )),
        };
    }

    // Bracketed IPv6 with port `[fd7a::1]:8080` or `host:port`
    if trimmed.starts_with('[') || trimmed.matches(':').count() == 1 {
        let (raw_host, port) = split_endpoint_host_port(trimmed)?;
        let is_ip = raw_host.parse::<IpAddr>().is_ok();
        let host = if is_ip {
            raw_host
        } else {
            validate_probe_hostname(&raw_host)?
        };

        if req_mode == "dns" {
            if is_ip {
                return Err("DNS mode requires a domain name, not an IP address".to_string());
            }
            return Ok(ParsedProbeTarget {
                host: host.clone(),
                is_ip: false,
                port: 0,
                mode: ProbeMode::Dns,
                path_and_query: "/".to_string(),
                host_header: host,
            });
        }

        let mode = if req_mode == "http" {
            ProbeMode::Http
        } else {
            ProbeMode::Tcp
        };
        return Ok(ParsedProbeTarget {
            host_header: format_host_header(&host, port, 80),
            host,
            is_ip,
            port,
            mode,
            path_and_query: "/".to_string(),
        });
    }

    // Bare domain name (e.g. `my-box.tail1234.ts.net` or `gitlab.internal`)
    let host = validate_probe_hostname(trimmed)?;
    match req_mode.as_str() {
        "auto" | "dns" => Ok(ParsedProbeTarget {
            host: host.clone(),
            is_ip: false,
            port: 0,
            mode: ProbeMode::Dns,
            path_and_query: "/".to_string(),
            host_header: host,
        }),
        "http" => Ok(ParsedProbeTarget {
            host_header: host.clone(),
            host,
            is_ip: false,
            port: 80,
            mode: ProbeMode::Http,
            path_and_query: "/".to_string(),
        }),
        "tcp" => Err(format!(
            "TCP mode requires a port (e.g. {host}:22 or {host}:443)"
        )),
        _ => unreachable!("validated above"),
    }
}

// ---------------------------------------------------------------------------
// Minimal RFC 1035 TCP DNS codec (for querying sing-box hijack-dns)
// ---------------------------------------------------------------------------

pub(super) fn encode_dns_query(domain: &str, qtype: u16, tx_id: u16) -> Result<Vec<u8>, String> {
    let trimmed = domain.trim().trim_end_matches('.');
    if trimmed.is_empty() || trimmed.len() > 253 {
        return Err(format!("Invalid DNS query domain '{domain}'"));
    }

    let mut msg = Vec::with_capacity(64);
    msg.extend_from_slice(&tx_id.to_be_bytes());
    msg.extend_from_slice(&[0x01, 0x00]); // Standard query, RD=1
    msg.extend_from_slice(&1u16.to_be_bytes()); // QDCOUNT = 1
    msg.extend_from_slice(&0u16.to_be_bytes()); // ANCOUNT = 0
    msg.extend_from_slice(&0u16.to_be_bytes()); // NSCOUNT = 0
    msg.extend_from_slice(&0u16.to_be_bytes()); // ARCOUNT = 0

    for label in trimmed.split('.') {
        let bytes = label.as_bytes();
        if bytes.is_empty() || bytes.len() > 63 {
            return Err(format!("Invalid DNS label in domain '{domain}'"));
        }
        msg.push(bytes.len() as u8);
        msg.extend_from_slice(bytes);
    }
    msg.push(0x00);
    msg.extend_from_slice(&qtype.to_be_bytes());
    msg.extend_from_slice(&1u16.to_be_bytes()); // QCLASS = IN

    Ok(msg)
}

fn skip_dns_name(buf: &[u8], mut offset: usize) -> Result<usize, String> {
    let mut jumps = 0usize;
    loop {
        if offset >= buf.len() {
            return Err("Truncated DNS name".to_string());
        }
        let len = buf[offset];
        if len == 0 {
            return Ok(offset + 1);
        }
        if (len & 0xC0) == 0xC0 {
            if offset + 1 >= buf.len() {
                return Err("Truncated DNS compression pointer".to_string());
            }
            return Ok(offset + 2);
        }
        if (len & 0xC0) != 0 {
            return Err("Unsupported DNS label type".to_string());
        }
        offset += 1 + len as usize;
        jumps += 1;
        if jumps > 128 {
            return Err("DNS name exceeded maximum labels".to_string());
        }
    }
}

pub(super) fn decode_dns_response(
    buf: &[u8],
    expected_tx_id: u16,
) -> Result<(u8, Vec<IpAddr>), String> {
    if buf.len() < 12 {
        return Err("DNS response too short".to_string());
    }
    let tx_id = u16::from_be_bytes([buf[0], buf[1]]);
    if tx_id != expected_tx_id {
        return Err("DNS transaction ID mismatch".to_string());
    }

    let rcode = buf[3] & 0x0F;
    let qdcount = u16::from_be_bytes([buf[4], buf[5]]) as usize;
    let ancount = u16::from_be_bytes([buf[6], buf[7]]) as usize;

    let mut offset = 12usize;
    for _ in 0..qdcount {
        offset = skip_dns_name(buf, offset)?;
        if offset + 4 > buf.len() {
            return Err("Truncated DNS question".to_string());
        }
        offset += 4;
    }

    let mut ips = Vec::new();
    for _ in 0..ancount {
        offset = skip_dns_name(buf, offset)?;
        if offset + 10 > buf.len() {
            return Err("Truncated DNS answer header".to_string());
        }
        let rtype = u16::from_be_bytes([buf[offset], buf[offset + 1]]);
        let rclass = u16::from_be_bytes([buf[offset + 2], buf[offset + 3]]);
        let rdlength = u16::from_be_bytes([buf[offset + 8], buf[offset + 9]]) as usize;
        offset += 10;
        if offset + rdlength > buf.len() {
            return Err("Truncated DNS answer rdata".to_string());
        }
        if rclass == 1 {
            if rtype == 1 && rdlength == 4 {
                let ip = IpAddr::V4(Ipv4Addr::new(
                    buf[offset],
                    buf[offset + 1],
                    buf[offset + 2],
                    buf[offset + 3],
                ));
                if !ips.contains(&ip) {
                    ips.push(ip);
                }
            } else if rtype == 28 && rdlength == 16 {
                let mut octets = [0u8; 16];
                octets.copy_from_slice(&buf[offset..offset + 16]);
                let ip = IpAddr::V6(Ipv6Addr::from(octets));
                if !ips.contains(&ip) {
                    ips.push(ip);
                }
            }
        }
        offset += rdlength;
    }

    Ok((rcode, ips))
}

fn dns_rcode_message(rcode: u8) -> &'static str {
    match rcode {
        1 => "DNS format error (FORMERR)",
        2 => "DNS server failure (SERVFAIL)",
        3 => "Domain does not exist (NXDOMAIN)",
        4 => "DNS not implemented (NOTIMP)",
        5 => "DNS query refused (REFUSED)",
        _ => "DNS query failed",
    }
}

// ---------------------------------------------------------------------------
// SOCKS5 client helpers (RFC 1928 / RFC 1929)
// ---------------------------------------------------------------------------

fn socks5_reply_error(rep: u8) -> &'static str {
    match rep {
        0x01 => "SOCKS5 general server failure",
        0x02 => "Connection not allowed by ruleset",
        0x03 => "Network unreachable",
        0x04 => "Host unreachable",
        0x05 => "Connection refused by target host",
        0x06 => "TTL expired",
        0x07 => "Command not supported",
        0x08 => "Address type not supported",
        _ => "Target connection failed",
    }
}

async fn socks5_handshake_and_connect(
    proxy_port: u16,
    username: &str,
    password: &str,
    dest_host: &str,
    dest_port: u16,
) -> Result<(TcpStream, u64), String> {
    let proxy_addr = SocketAddr::from(([127, 0, 0, 1], proxy_port));
    let mut stream = TcpStream::connect(proxy_addr)
        .await
        .map_err(|e| format!("Failed to reach internal probe inbound: {e}"))?;
    let _ = stream.set_nodelay(true);

    // 1. Method negotiation: username/password (0x02)
    stream
        .write_all(&[0x05, 0x01, 0x02])
        .await
        .map_err(|e| format!("SOCKS5 greeting failed: {e}"))?;
    let mut method_resp = [0u8; 2];
    stream
        .read_exact(&mut method_resp)
        .await
        .map_err(|e| format!("SOCKS5 greeting reply failed: {e}"))?;
    if method_resp[0] != 0x05 || method_resp[1] != 0x02 {
        return Err("SOCKS5 probe authentication method rejected".to_string());
    }

    // 2. RFC 1929 subnegotiation
    let u_bytes = username.as_bytes();
    let p_bytes = password.as_bytes();
    if u_bytes.len() > 255 || p_bytes.len() > 255 {
        return Err("SOCKS5 credentials exceed 255 bytes".to_string());
    }
    let mut auth_req = Vec::with_capacity(3 + u_bytes.len() + p_bytes.len());
    auth_req.push(0x01);
    auth_req.push(u_bytes.len() as u8);
    auth_req.extend_from_slice(u_bytes);
    auth_req.push(p_bytes.len() as u8);
    auth_req.extend_from_slice(p_bytes);
    stream
        .write_all(&auth_req)
        .await
        .map_err(|e| format!("SOCKS5 auth failed: {e}"))?;
    let mut auth_resp = [0u8; 2];
    stream
        .read_exact(&mut auth_resp)
        .await
        .map_err(|e| format!("SOCKS5 auth reply failed: {e}"))?;
    if auth_resp[1] != 0x00 {
        return Err("SOCKS5 probe credentials rejected".to_string());
    }

    // 3. CONNECT request (IPv4, IPv6, or Domain)
    let mut connect_req = Vec::with_capacity(32);
    connect_req.extend_from_slice(&[0x05, 0x01, 0x00]);
    if let Ok(ip) = dest_host.parse::<IpAddr>() {
        match ip {
            IpAddr::V4(v4) => {
                connect_req.push(0x01);
                connect_req.extend_from_slice(&v4.octets());
            }
            IpAddr::V6(v6) => {
                connect_req.push(0x04);
                connect_req.extend_from_slice(&v6.octets());
            }
        }
    } else {
        let host_bytes = dest_host.as_bytes();
        if host_bytes.len() > 255 {
            return Err("Target hostname exceeds 255 bytes".to_string());
        }
        connect_req.push(0x03);
        connect_req.push(host_bytes.len() as u8);
        connect_req.extend_from_slice(host_bytes);
    }
    connect_req.push((dest_port >> 8) as u8);
    connect_req.push((dest_port & 0xff) as u8);

    let start = Instant::now();
    stream
        .write_all(&connect_req)
        .await
        .map_err(|e| format!("SOCKS5 CONNECT write failed: {e}"))?;

    let mut reply_hdr = [0u8; 4];
    stream
        .read_exact(&mut reply_hdr)
        .await
        .map_err(|e| format!("SOCKS5 CONNECT reply failed: {e}"))?;
    if reply_hdr[0] != 0x05 {
        return Err("Invalid SOCKS5 reply version".to_string());
    }
    if reply_hdr[1] != 0x00 {
        return Err(socks5_reply_error(reply_hdr[1]).to_string());
    }

    let tail_len: usize = match reply_hdr[3] {
        0x01 => 4 + 2,
        0x04 => 16 + 2,
        0x03 => {
            let mut len_buf = [0u8; 1];
            stream
                .read_exact(&mut len_buf)
                .await
                .map_err(|e| format!("SOCKS5 reply address read failed: {e}"))?;
            len_buf[0] as usize + 2
        }
        _ => return Err("Unsupported SOCKS5 reply address type".to_string()),
    };
    let mut discard = vec![0u8; tail_len];
    stream
        .read_exact(&mut discard)
        .await
        .map_err(|e| format!("SOCKS5 reply tail read failed: {e}"))?;

    let elapsed_ms = start.elapsed().as_millis().max(1) as u64;
    Ok((stream, elapsed_ms))
}

async fn query_single_dns_record(
    proxy_port: u16,
    dns_user: &str,
    password: &str,
    domain: &str,
    qtype: u16,
    tx_id: u16,
) -> Result<(u8, Vec<IpAddr>), String> {
    let query_payload = encode_dns_query(domain, qtype, tx_id)?;
    let (mut stream, _) =
        socks5_handshake_and_connect(proxy_port, dns_user, password, "1.1.1.1", 53).await?;

    let len_prefix = (query_payload.len() as u16).to_be_bytes();
    let mut framed = Vec::with_capacity(2 + query_payload.len());
    framed.extend_from_slice(&len_prefix);
    framed.extend_from_slice(&query_payload);
    stream
        .write_all(&framed)
        .await
        .map_err(|e| format!("DNS query write failed: {e}"))?;
    stream
        .flush()
        .await
        .map_err(|e| format!("DNS query flush failed: {e}"))?;

    let mut resp_len_buf = [0u8; 2];
    stream
        .read_exact(&mut resp_len_buf)
        .await
        .map_err(|e| format!("DNS response length read failed: {e}"))?;
    let resp_len = u16::from_be_bytes(resp_len_buf) as usize;
    if resp_len < 12 {
        return Err(format!("Unexpected DNS response length: {resp_len}"));
    }

    let mut resp_buf = vec![0u8; resp_len];
    stream
        .read_exact(&mut resp_buf)
        .await
        .map_err(|e| format!("DNS response body read failed: {e}"))?;

    decode_dns_response(&resp_buf, tx_id)
}

async fn resolve_domain_via_singbox_dns(
    proxy_port: u16,
    dns_user: &str,
    password: &str,
    domain: &str,
    timeout_dur: Duration,
) -> Result<(Vec<IpAddr>, u64), String> {
    let start = Instant::now();
    let fut = async {
        let (res_a, res_aaaa) = tokio::join!(
            query_single_dns_record(proxy_port, dns_user, password, domain, 1, 0x51A1),
            query_single_dns_record(proxy_port, dns_user, password, domain, 28, 0x51A2),
        );

        let mut ips = Vec::new();
        let mut last_rcode: Option<u8> = None;
        let mut last_err: Option<String> = None;

        for res in [res_a, res_aaaa] {
            match res {
                Ok((0, found)) => {
                    for ip in found {
                        if !ips.contains(&ip) {
                            ips.push(ip);
                        }
                    }
                }
                Ok((rcode, _)) => {
                    last_rcode = Some(rcode);
                }
                Err(e) => {
                    last_err = Some(e);
                }
            }
        }

        if !ips.is_empty() {
            return Ok(ips);
        }
        if let Some(rcode) = last_rcode {
            return Err(dns_rcode_message(rcode).to_string());
        }
        if let Some(err) = last_err {
            return Err(err);
        }
        Err("DNS returned no A or AAAA records".to_string())
    };

    match tokio::time::timeout(timeout_dur, fut).await {
        Ok(Ok(ips)) => Ok((ips, start.elapsed().as_millis().max(1) as u64)),
        Ok(Err(e)) => Err(e),
        Err(_) => Err("DNS resolution timed out".to_string()),
    }
}

fn parse_http_status_code(line: &str) -> Option<u16> {
    let rest = line.strip_prefix("HTTP/1.")?;
    let mut parts = rest.split_whitespace();
    let _minor = parts.next()?;
    let code_str = parts.next()?;
    code_str.parse::<u16>().ok()
}

async fn probe_http_head_over_stream(
    mut stream: TcpStream,
    host_header: &str,
    path_and_query: &str,
) -> Result<u16, String> {
    let req = format!(
        "HEAD {path_and_query} HTTP/1.1\r\nHost: {host_header}\r\nUser-Agent: singland-probe/1.0\r\nConnection: close\r\n\r\n"
    );
    stream
        .write_all(req.as_bytes())
        .await
        .map_err(|e| format!("HTTP request write failed: {e}"))?;
    stream
        .flush()
        .await
        .map_err(|e| format!("HTTP request flush failed: {e}"))?;

    let mut buf = [0u8; 512];
    let mut filled = 0usize;
    loop {
        if filled >= buf.len() {
            break;
        }
        match stream.read(&mut buf[filled..]).await {
            Ok(0) => break,
            Ok(n) => {
                filled += n;
                if buf[..filled].contains(&b'\n') {
                    break;
                }
            }
            Err(e) => return Err(format!("HTTP response read failed: {e}")),
        }
    }

    if filled == 0 {
        return Err("Empty HTTP response from target".to_string());
    }
    let line_end = buf[..filled]
        .iter()
        .position(|&b| b == b'\n')
        .unwrap_or(filled);
    let status_line = std::str::from_utf8(&buf[..line_end]).unwrap_or("").trim();
    parse_http_status_code(status_line)
        .ok_or_else(|| format!("Unexpected HTTP status line: '{status_line}'"))
}

#[tauri::command]
pub async fn probe_endpoint_target(
    tag: String,
    target: String,
    mode: Option<String>,
    timeout_ms: Option<u64>,
    singbox: State<'_, SingboxManager>,
) -> Result<EndpointProbeResultDto, String> {
    let endpoint_tag = tag.trim().to_string();
    if endpoint_tag.is_empty() {
        return Err("Endpoint tag cannot be empty".to_string());
    }

    let parsed = parse_probe_target(&target, mode.as_deref())?;
    let timeout_ms = normalize_probe_timeout(timeout_ms);
    let timeout_dur = Duration::from_millis(timeout_ms);
    let now = chrono::Utc::now().timestamp_millis();

    let status = singbox.status().await;
    if status != "running" {
        return Ok(EndpointProbeResultDto {
            endpoint_tag,
            target: target.trim().to_string(),
            mode: parsed.mode.as_str().to_string(),
            reachable: false,
            latency_ms: None,
            dns_latency_ms: None,
            resolved_ips: Vec::new(),
            resolved_is_fakeip: false,
            http_status: None,
            error: Some("sing-box is not running".to_string()),
            tested_at: now,
        });
    }

    let Some(probe_cfg) = singbox.delay_probe_config().await else {
        return Ok(EndpointProbeResultDto {
            endpoint_tag,
            target: target.trim().to_string(),
            mode: parsed.mode.as_str().to_string(),
            reachable: false,
            latency_ms: None,
            dns_latency_ms: None,
            resolved_ips: Vec::new(),
            resolved_is_fakeip: false,
            http_status: None,
            error: Some("Internal probe inbound is unavailable for the active runtime".to_string()),
            tested_at: now,
        });
    };

    let Some(ep_user) = probe_cfg.user_by_tag.get(&endpoint_tag).cloned() else {
        return Ok(EndpointProbeResultDto {
            endpoint_tag: endpoint_tag.clone(),
            target: target.trim().to_string(),
            mode: parsed.mode.as_str().to_string(),
            reachable: false,
            latency_ms: None,
            dns_latency_ms: None,
            resolved_ips: Vec::new(),
            resolved_is_fakeip: false,
            http_status: None,
            error: Some(format!(
                "Endpoint '{endpoint_tag}' is not active in the running sing-box instance"
            )),
            tested_at: now,
        });
    };

    let mut resolved_ips: Vec<IpAddr> = Vec::new();
    let mut dns_latency_ms: Option<u64> = None;
    let mut dns_error: Option<String> = None;
    let mut resolved_is_fakeip = false;

    if !parsed.is_ip {
        match resolve_domain_via_singbox_dns(
            probe_cfg.port,
            &probe_cfg.dns_user,
            &probe_cfg.password,
            &parsed.host,
            timeout_dur,
        )
        .await
        {
            Ok((ips, dns_ms)) => {
                resolved_is_fakeip = ips.iter().copied().all(is_fakeip_addr);
                resolved_ips = ips;
                dns_latency_ms = Some(dns_ms);
            }
            Err(err) => {
                dns_error = Some(err);
            }
        }
    }

    if parsed.mode == ProbeMode::Dns {
        let reachable = !resolved_ips.is_empty();
        return Ok(EndpointProbeResultDto {
            endpoint_tag,
            target: target.trim().to_string(),
            mode: "dns".to_string(),
            reachable,
            latency_ms: dns_latency_ms,
            dns_latency_ms,
            resolved_ips: resolved_ips.iter().map(ToString::to_string).collect(),
            resolved_is_fakeip,
            http_status: None,
            error: if reachable { None } else { dns_error },
            tested_at: now,
        });
    }

    // Prefer dialing the real resolved IP (from Custom Hosts or MagicDNS) directly through the
    // endpoint; fall back to sending the original domain when FakeIP is active or DNS failed.
    let connect_host = if parsed.is_ip {
        parsed.host.clone()
    } else if let Some(real_ip) = resolved_ips.iter().copied().find(|ip| !is_fakeip_addr(*ip)) {
        real_ip.to_string()
    } else {
        parsed.host.clone()
    };

    let probe_start = Instant::now();
    let connect_res = tokio::time::timeout(timeout_dur, async {
        let (stream, connect_ms) = socks5_handshake_and_connect(
            probe_cfg.port,
            &ep_user,
            &probe_cfg.password,
            &connect_host,
            parsed.port,
        )
        .await?;

        if parsed.mode == ProbeMode::Http {
            let status =
                probe_http_head_over_stream(stream, &parsed.host_header, &parsed.path_and_query)
                    .await?;
            let total_ms = probe_start.elapsed().as_millis().max(1) as u64;
            Ok::<(u64, Option<u16>), String>((total_ms, Some(status)))
        } else {
            Ok((connect_ms, None))
        }
    })
    .await;

    match connect_res {
        Ok(Ok((latency_ms, http_status))) => Ok(EndpointProbeResultDto {
            endpoint_tag,
            target: target.trim().to_string(),
            mode: parsed.mode.as_str().to_string(),
            reachable: true,
            latency_ms: Some(latency_ms),
            dns_latency_ms,
            resolved_ips: resolved_ips.iter().map(ToString::to_string).collect(),
            resolved_is_fakeip,
            http_status,
            error: None,
            tested_at: now,
        }),
        Ok(Err(err)) => {
            let combined_err = if let Some(de) = dns_error {
                format!("{de}; {err}")
            } else {
                err
            };
            Ok(EndpointProbeResultDto {
                endpoint_tag,
                target: target.trim().to_string(),
                mode: parsed.mode.as_str().to_string(),
                reachable: false,
                latency_ms: None,
                dns_latency_ms,
                resolved_ips: resolved_ips.iter().map(ToString::to_string).collect(),
                resolved_is_fakeip,
                http_status: None,
                error: Some(combined_err),
                tested_at: now,
            })
        }
        Err(_) => Ok(EndpointProbeResultDto {
            endpoint_tag,
            target: target.trim().to_string(),
            mode: parsed.mode.as_str().to_string(),
            reachable: false,
            latency_ms: None,
            dns_latency_ms,
            resolved_ips: resolved_ips.iter().map(ToString::to_string).collect(),
            resolved_is_fakeip,
            http_status: None,
            error: Some(format!("Connection timed out after {timeout_ms} ms")),
            tested_at: now,
        }),
    }
}
