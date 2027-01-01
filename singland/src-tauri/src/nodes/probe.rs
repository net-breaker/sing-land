#[allow(unused_imports)]
use super::*;

#[derive(Debug, Clone)]
pub(super) struct HttpProbeTarget {
    pub(super) host: String,
    pub(super) port: u16,
    pub(super) host_header: String,
    pub(super) path_and_query: String,
}

pub(super) fn parse_http_probe_target(raw_url: &str) -> Option<HttpProbeTarget> {
    let parsed = Url::parse(raw_url).ok()?;
    if parsed.scheme() != "http" {
        return None;
    }
    let host = parsed.host_str()?.trim();
    if host.is_empty() || host.len() > 255 {
        return None;
    }
    let port = parsed.port().unwrap_or(80);
    let host_header = if port == 80 {
        host.to_string()
    } else {
        format!("{host}:{port}")
    };
    let mut path_and_query = parsed.path().to_string();
    if path_and_query.is_empty() {
        path_and_query.push('/');
    }
    if let Some(query) = parsed.query() {
        path_and_query.push('?');
        path_and_query.push_str(query);
    }
    Some(HttpProbeTarget {
        host: host.to_string(),
        port,
        host_header,
        path_and_query,
    })
}

pub(super) fn parse_http_status_code(line: &str) -> Option<u16> {
    let rest = line.strip_prefix("HTTP/1.")?;
    let mut parts = rest.split_whitespace();
    let _minor = parts.next()?;
    let code_str = parts.next()?;
    code_str.parse::<u16>().ok()
}

pub(super) async fn probe_once_via_socks5_http(
    port: u16,
    username: &str,
    password: &str,
    target: &HttpProbeTarget,
    timeout_ms: u64,
) -> SingleDelayOutcome {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let timeout_dur = Duration::from_millis(timeout_ms);

    let fut = async {
        let mut stream = match TcpStream::connect(addr).await {
            Ok(s) => s,
            Err(e) if e.kind() == std::io::ErrorKind::ConnectionRefused => {
                return SingleDelayOutcome::ConnectionLost(e.to_string());
            }
            Err(_) => return SingleDelayOutcome::Measured(None),
        };
        let _ = stream.set_nodelay(true);

        // 1. SOCKS5 method negotiation (RFC 1928): Username/Password (0x02).
        if stream.write_all(&[0x05, 0x01, 0x02]).await.is_err() {
            return SingleDelayOutcome::Measured(None);
        }
        let mut method_resp = [0u8; 2];
        if stream.read_exact(&mut method_resp).await.is_err()
            || method_resp[0] != 0x05
            || method_resp[1] != 0x02
        {
            return SingleDelayOutcome::Measured(None);
        }

        // 2. Username/Password subnegotiation (RFC 1929).
        let u_bytes = username.as_bytes();
        let p_bytes = password.as_bytes();
        if u_bytes.len() > 255 || p_bytes.len() > 255 {
            return SingleDelayOutcome::Error("SOCKS5 credentials exceed 255 bytes".to_string());
        }
        let mut auth_req = Vec::with_capacity(3 + u_bytes.len() + p_bytes.len());
        auth_req.push(0x01);
        auth_req.push(u_bytes.len() as u8);
        auth_req.extend_from_slice(u_bytes);
        auth_req.push(p_bytes.len() as u8);
        auth_req.extend_from_slice(p_bytes);
        if stream.write_all(&auth_req).await.is_err() {
            return SingleDelayOutcome::Measured(None);
        }
        let mut auth_resp = [0u8; 2];
        if stream.read_exact(&mut auth_resp).await.is_err() || auth_resp[1] != 0x00 {
            return SingleDelayOutcome::Measured(None);
        }

        // 3. SOCKS5 CONNECT with remote domain resolution (ATYP = 0x03).
        let host_bytes = target.host.as_bytes();
        let mut connect_req = Vec::with_capacity(7 + host_bytes.len());
        connect_req.extend_from_slice(&[0x05, 0x01, 0x00, 0x03, host_bytes.len() as u8]);
        connect_req.extend_from_slice(host_bytes);
        connect_req.push((target.port >> 8) as u8);
        connect_req.push((target.port & 0xff) as u8);

        let start = Instant::now();
        if stream.write_all(&connect_req).await.is_err() {
            return SingleDelayOutcome::Measured(None);
        }

        let mut reply_hdr = [0u8; 4];
        if stream.read_exact(&mut reply_hdr).await.is_err()
            || reply_hdr[0] != 0x05
            || reply_hdr[1] != 0x00
        {
            return SingleDelayOutcome::Measured(None);
        }

        let addr_tail_len: usize = match reply_hdr[3] {
            0x01 => 4 + 2,
            0x04 => 16 + 2,
            0x03 => {
                let mut len_buf = [0u8; 1];
                if stream.read_exact(&mut len_buf).await.is_err() {
                    return SingleDelayOutcome::Measured(None);
                }
                len_buf[0] as usize + 2
            }
            _ => return SingleDelayOutcome::Measured(None),
        };
        let mut discard = vec![0u8; addr_tail_len];
        if stream.read_exact(&mut discard).await.is_err() {
            return SingleDelayOutcome::Measured(None);
        }

        // 4. Send minimal HTTP/1.1 HEAD probe and wait for status line.
        let http_req = format!(
            "HEAD {} HTTP/1.1\r\nHost: {}\r\nUser-Agent: singland-probe/1.0\r\nConnection: close\r\n\r\n",
            target.path_and_query, target.host_header
        );
        if stream.write_all(http_req.as_bytes()).await.is_err() || stream.flush().await.is_err() {
            return SingleDelayOutcome::Measured(None);
        }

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
                Err(_) => return SingleDelayOutcome::Measured(None),
            }
        }

        if filled == 0 {
            return SingleDelayOutcome::Measured(None);
        }
        let line_end = buf[..filled]
            .iter()
            .position(|&b| b == b'\n')
            .unwrap_or(filled);
        let status_line = std::str::from_utf8(&buf[..line_end]).unwrap_or("").trim();
        let Some(code) = parse_http_status_code(status_line) else {
            return SingleDelayOutcome::Measured(None);
        };
        if !(200..=399).contains(&code) {
            return SingleDelayOutcome::Measured(None);
        }

        let elapsed_ms = start.elapsed().as_millis().max(1) as u64;
        SingleDelayOutcome::Measured(Some(elapsed_ms))
    };

    match tokio::time::timeout(timeout_dur, fut).await {
        Ok(outcome) => outcome,
        Err(_) => SingleDelayOutcome::Measured(None),
    }
}

pub(super) async fn probe_via_socks5_with_warmup(
    probe: &DelayProbeConfig,
    tag: &str,
    username: &str,
    target: &HttpProbeTarget,
    timeout_ms: u64,
) -> SingleDelayOutcome {
    let first = probe_once_via_socks5_http(
        probe.port,
        username,
        &probe.password,
        target,
        timeout_ms,
    )
    .await;

    match first {
        SingleDelayOutcome::Measured(Some(cold_ms))
            if cold_ms > WARM_FOLLOWUP_THRESHOLD_MS && probe.multiplexed_tags.contains(tag) =>
        {
            let followup_timeout = timeout_ms.min(WARM_FOLLOWUP_TIMEOUT_MS);
            if let SingleDelayOutcome::Measured(Some(warm_ms)) = probe_once_via_socks5_http(
                probe.port,
                username,
                &probe.password,
                target,
                followup_timeout,
            )
            .await
            {
                return SingleDelayOutcome::Measured(Some(warm_ms));
            }
            SingleDelayOutcome::Measured(Some(cold_ms))
        }
        other => other,
    }
}

pub(super) async fn probe_node_auto(
    client: &reqwest::Client,
    ep: &ClashApiEndpoint,
    probe: Option<&DelayProbeConfig>,
    name: &str,
    custom_url: Option<&str>,
    test_timeout: u64,
) -> SingleDelayOutcome {
    if let Some(probe_cfg) = probe {
        if let Some(username) = probe_cfg.user_by_tag.get(name) {
            let http_target = match custom_url {
                None => parse_http_probe_target(DEFAULT_PROBE_HTTP_URL),
                Some(raw) => parse_http_probe_target(raw),
            };
            if let Some(target) = http_target {
                return probe_via_socks5_with_warmup(
                    probe_cfg,
                    name,
                    username,
                    &target,
                    test_timeout,
                )
                .await;
            }
        }
    }

    let clash_url = custom_url.unwrap_or(DEFAULT_DELAY_TEST_URL);
    probe_single_proxy_delay(client, ep, name, clash_url, test_timeout).await
}

pub(super) fn is_group_node(node: &ProxyNodeDto) -> bool {
    !node.all.is_empty()
}

/// Recursively collects all unique testable leaf proxy names belonging to `group_name`,
/// preserving encounter order and guarding against group reference cycles.
pub(super) fn collect_group_leaf_nodes(
    proxies: &HashMap<String, ProxyNodeDto>,
    group_name: &str,
) -> Option<Vec<String>> {
    let root = proxies.get(group_name)?;
    let mut visited_groups = HashSet::new();
    let mut seen_leaves = HashSet::new();
    let mut leaves = Vec::new();

    fn walk(
        proxies: &HashMap<String, ProxyNodeDto>,
        current_name: &str,
        visited_groups: &mut HashSet<String>,
        seen_leaves: &mut HashSet<String>,
        leaves: &mut Vec<String>,
    ) {
        let Some(entry) = proxies.get(current_name) else {
            return;
        };
        if is_group_node(entry) {
            if !visited_groups.insert(current_name.to_string()) {
                return;
            }
            for child in &entry.all {
                walk(proxies, child, visited_groups, seen_leaves, leaves);
            }
        } else if !is_non_testable_proxy_type(&entry.proxy_type)
            && seen_leaves.insert(current_name.to_string())
        {
            leaves.push(current_name.to_string());
        }
    }

    if is_group_node(root) {
        walk(
            proxies,
            group_name,
            &mut visited_groups,
            &mut seen_leaves,
            &mut leaves,
        );
    } else if !is_non_testable_proxy_type(&root.proxy_type) {
        leaves.push(group_name.to_string());
    }
    Some(leaves)
}

pub(crate) fn resolve_leaf_name<'a>(
    proxies: &'a HashMap<String, ProxyNodeDto>,
    start: &'a str,
) -> &'a str {
    let mut visited = HashSet::new();
    let mut current = start;
    while visited.insert(current) {
        let Some(entry) = proxies.get(current) else {
            break;
        };
        if !is_group_node(entry) {
            return current;
        }
        let Some(now) = entry.now.as_deref().filter(|s| !s.is_empty()) else {
            break;
        };
        current = now;
    }
    current
}

