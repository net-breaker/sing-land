#[allow(unused_imports)]
use super::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_encoded_clash_api_urls() {
        let url = build_api_url(
            "http://127.0.0.1:9090",
            &["proxies", "节点选择"],
            &[],
        )
        .unwrap();
        assert_eq!(
            url.as_str(),
            "http://127.0.0.1:9090/proxies/%E8%8A%82%E7%82%B9%E9%80%89%E6%8B%A9"
        );

        let delay_url = build_api_url(
            "http://127.0.0.1:9090/",
            &["proxies", "日本/东京 01", "delay"],
            &[
                ("url", DEFAULT_DELAY_TEST_URL.to_string()),
                ("timeout", "5000".to_string()),
            ],
        )
        .unwrap();
        assert_eq!(
            delay_url.path(),
            "/proxies/%E6%97%A5%E6%9C%AC%2F%E4%B8%9C%E4%BA%AC%2001/delay"
        );
        assert!(delay_url.query().unwrap().contains("timeout=5000"));
    }

    #[test]
    fn deserializes_clash_proxies_payload() {
        let raw = r#"{
            "proxies": {
                "Proxy": {
                    "type": "Selector",
                    "name": "Proxy",
                    "udp": true,
                    "now": "Node A",
                    "all": ["Node A", "Node B"],
                    "history": [{"time": "2026-01-01T00:00:00Z", "delay": 120}]
                },
                "Node A": {
                    "type": "Shadowsocks",
                    "name": "Node A",
                    "udp": true,
                    "history": [{"time": "2026-01-01T00:00:00Z", "delay": 120}]
                }
            }
        }"#;
        let parsed: ClashProxiesPayload = serde_json::from_str(raw).unwrap();
        let proxy = parsed.proxies.get("Proxy").unwrap();
        assert_eq!(proxy.proxy_type, "Selector");
        assert_eq!(proxy.now.as_deref(), Some("Node A"));
        assert_eq!(proxy.all, vec!["Node A", "Node B"]);
        assert_eq!(proxy.history.len(), 1);
        assert_eq!(proxy.history[0].delay, 120);
    }

    #[test]
    fn normalizes_delay_timeout_within_singbox_int16_bounds() {
        assert_eq!(normalize_delay_timeout(None), DEFAULT_DELAY_TIMEOUT_MS);
        assert_eq!(normalize_delay_timeout(Some(100)), MIN_DELAY_TIMEOUT_MS);
        assert_eq!(normalize_delay_timeout(Some(8_000)), 8_000);
        assert_eq!(normalize_delay_timeout(Some(60_000)), MAX_DELAY_TIMEOUT_MS);
        assert!(MAX_DELAY_TIMEOUT_MS <= i16::MAX as u64);
    }

    #[test]
    fn collects_unique_testable_leaf_nodes_with_cycle_guard() {
        let mut proxies = HashMap::new();
        proxies.insert(
            "Proxy".to_string(),
            ProxyNodeDto {
                name: "Proxy".to_string(),
                proxy_type: "Selector".to_string(),
                now: Some("Auto".to_string()),
                all: vec![
                    "Auto".to_string(),
                    "Node A".to_string(),
                    "Reject".to_string(),
                    "Direct".to_string(),
                ],
                history: vec![],
                udp: true,
            },
        );
        proxies.insert(
            "Auto".to_string(),
            ProxyNodeDto {
                name: "Auto".to_string(),
                proxy_type: "URLTest".to_string(),
                now: Some("Node B".to_string()),
                all: vec![
                    "Node A".to_string(),
                    "Node B".to_string(),
                    "Proxy".to_string(), // cycle back to parent
                ],
                history: vec![],
                udp: true,
            },
        );
        proxies.insert(
            "Node A".to_string(),
            ProxyNodeDto {
                name: "Node A".to_string(),
                proxy_type: "Hysteria2".to_string(),
                now: None,
                all: vec![],
                history: vec![],
                udp: true,
            },
        );
        proxies.insert(
            "Node B".to_string(),
            ProxyNodeDto {
                name: "Node B".to_string(),
                proxy_type: "VLESS".to_string(),
                now: None,
                all: vec![],
                history: vec![],
                udp: true,
            },
        );
        proxies.insert(
            "Reject".to_string(),
            ProxyNodeDto {
                name: "Reject".to_string(),
                proxy_type: "Reject".to_string(),
                now: None,
                all: vec![],
                history: vec![],
                udp: false,
            },
        );
        proxies.insert(
            "Direct".to_string(),
            ProxyNodeDto {
                name: "Direct".to_string(),
                proxy_type: "Direct".to_string(),
                now: None,
                all: vec![],
                history: vec![],
                udp: true,
            },
        );

        let leaves = collect_group_leaf_nodes(&proxies, "Proxy").unwrap();
        assert_eq!(leaves, vec!["Node A", "Node B", "Direct"]);
        assert_eq!(resolve_leaf_name(&proxies, "Proxy"), "Node B");
        assert!(collect_group_leaf_nodes(&proxies, "Missing").is_none());
    }

    #[test]
    fn parses_http_probe_targets_and_status_lines() {
        let target = parse_http_probe_target(DEFAULT_PROBE_HTTP_URL).unwrap();
        assert_eq!(target.host, "www.gstatic.com");
        assert_eq!(target.port, 80);
        assert_eq!(target.host_header, "www.gstatic.com");
        assert_eq!(target.path_and_query, "/generate_204");

        let custom = parse_http_probe_target("http://example.com:8080/check?a=1").unwrap();
        assert_eq!(custom.host_header, "example.com:8080");
        assert_eq!(custom.path_and_query, "/check?a=1");

        assert!(parse_http_probe_target("https://www.gstatic.com/generate_204").is_none());
        assert_eq!(parse_http_status_code("HTTP/1.1 204 No Content"), Some(204));
        assert_eq!(parse_http_status_code("HTTP/1.0 200 OK"), Some(200));
        assert_eq!(parse_http_status_code("INVALID"), None);
    }

    #[test]
    fn injects_delay_probe_inbound_and_auth_rules_ahead_of_clash_mode() {
        let raw = r#"{
            "inbounds": [
                { "type": "mixed", "tag": "mixed-in", "listen": "127.0.0.1", "listen_port": 7890 }
            ],
            "outbounds": [
                { "type": "selector", "tag": "Proxy", "outbounds": ["HY2", "VLESS", "direct"] },
                { "type": "hysteria2", "tag": "HY2", "server": "1.1.1.1", "server_port": 443, "password": "pw" },
                { "type": "vless", "tag": "VLESS", "server": "2.2.2.2", "server_port": 443, "uuid": "00000000-0000-0000-0000-000000000000" },
                { "type": "direct", "tag": "direct" },
                { "type": "block", "tag": "block" }
            ],
            "route": {
                "rules": [
                    { "clash_mode": "direct", "outbound": "direct" }
                ],
                "final": "Proxy"
            }
        }"#;

        let mut parsed: Value = serde_json::from_str(raw).unwrap();
        let probe = inject_delay_probe_into_value(&mut parsed)
            .unwrap()
            .expect("probe config injected");
        assert!(probe.port > 0);
        assert_eq!(probe.password.len(), 64);
        assert!(probe.user_by_tag.contains_key("HY2"));
        assert!(probe.user_by_tag.contains_key("VLESS"));
        assert!(probe.user_by_tag.contains_key("direct"));
        assert!(!probe.user_by_tag.contains_key("Proxy"));
        assert!(!probe.user_by_tag.contains_key("block"));
        assert!(probe.multiplexed_tags.contains("HY2"));
        assert!(!probe.multiplexed_tags.contains("VLESS"));

        let rules = parsed["route"]["rules"].as_array().unwrap();
        // Probe rules (1 hijack-dns + 3 outbound rules) must come ahead of clash_mode=direct so probing works in Direct mode.
        assert_eq!(rules.len(), 5);
        assert_eq!(rules[0]["inbound"][0], INTERNAL_PROBE_INBOUND_TAG);
        assert_eq!(rules[0]["auth_user"][0], INTERNAL_PROBE_DNS_USER);
        assert_eq!(rules[0]["action"], "hijack-dns");
        assert_eq!(rules[1]["inbound"][0], INTERNAL_PROBE_INBOUND_TAG);
        assert_eq!(rules[4]["clash_mode"], "direct");
        assert_eq!(probe.dns_user, INTERNAL_PROBE_DNS_USER);
    }

    #[test]
    fn injected_delay_probe_config_passes_bundled_singbox_check_if_available() {
        let bin_name = if cfg!(target_os = "windows") {
            "sing-box.exe"
        } else {
            "sing-box"
        };
        let candidates = [
            std::path::PathBuf::from(format!("../resources/sing-box/{bin_name}")),
            std::path::PathBuf::from(format!("resources/sing-box/{bin_name}")),
        ];
        let Some(singbox_bin) = candidates.into_iter().find(|p| p.is_file()) else {
            return;
        };

        let raw = r#"{
            "inbounds": [
                { "type": "mixed", "tag": "mixed-in", "listen": "127.0.0.1", "listen_port": 7890 }
            ],
            "outbounds": [
                { "type": "selector", "tag": "Proxy", "outbounds": ["HY2", "direct"] },
                { "type": "hysteria2", "tag": "HY2", "server": "1.1.1.1", "server_port": 443, "password": "pw", "tls": { "enabled": true, "server_name": "example.com" } },
                { "type": "direct", "tag": "direct" }
            ],
            "route": {
                "rules": [
                    { "clash_mode": "direct", "outbound": "direct" }
                ],
                "final": "Proxy"
            }
        }"#;
        let mut root: Value = serde_json::from_str(raw).unwrap();
        inject_delay_probe_into_value(&mut root).unwrap();
        let updated = serde_json::to_string_pretty(&root).unwrap();
        let tmp = std::env::temp_dir().join(format!(
            "singland-probe-check-{}.json",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::write(&tmp, updated).unwrap();
        let out = std::process::Command::new(&singbox_bin)
            .args(["check", "-c", &tmp.to_string_lossy(), "--disable-color"])
            .output()
            .unwrap();
        let _ = std::fs::remove_file(&tmp);
        assert!(
            out.status.success(),
            "sing-box check failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    #[tokio::test]
    async fn probes_http_head_through_mock_socks5_server() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();

        let server = tokio::spawn(async move {
            let (mut sock, _) = listener.accept().await.unwrap();
            // 1. Method negotiation
            let mut m = [0u8; 3];
            sock.read_exact(&mut m).await.unwrap();
            assert_eq!(m, [0x05, 0x01, 0x02]);
            sock.write_all(&[0x05, 0x02]).await.unwrap();

            // 2. Username/password auth
            let mut ver_ulen = [0u8; 2];
            sock.read_exact(&mut ver_ulen).await.unwrap();
            assert_eq!(ver_ulen[0], 0x01);
            let mut u = vec![0u8; ver_ulen[1] as usize];
            sock.read_exact(&mut u).await.unwrap();
            assert_eq!(u, b"p0");
            let mut plen = [0u8; 1];
            sock.read_exact(&mut plen).await.unwrap();
            let mut p = vec![0u8; plen[0] as usize];
            sock.read_exact(&mut p).await.unwrap();
            assert_eq!(p, b"secret");
            sock.write_all(&[0x01, 0x00]).await.unwrap();

            // 3. CONNECT with domain ATYP=0x03
            let mut hdr = [0u8; 5];
            sock.read_exact(&mut hdr).await.unwrap();
            assert_eq!(&hdr[..4], &[0x05, 0x01, 0x00, 0x03]);
            let mut domain = vec![0u8; hdr[4] as usize];
            sock.read_exact(&mut domain).await.unwrap();
            assert_eq!(domain, b"www.gstatic.com");
            let mut port_bytes = [0u8; 2];
            sock.read_exact(&mut port_bytes).await.unwrap();
            assert_eq!(u16::from_be_bytes(port_bytes), 80);
            sock.write_all(&[0x05, 0x00, 0x00, 0x01, 127, 0, 0, 1, 0, 0])
                .await
                .unwrap();

            // 4. HTTP HEAD request
            let mut req_buf = [0u8; 256];
            let n = sock.read(&mut req_buf).await.unwrap();
            let req_text = std::str::from_utf8(&req_buf[..n]).unwrap();
            assert!(req_text.starts_with("HEAD /generate_204 HTTP/1.1\r\n"));
            assert!(req_text.contains("Host: www.gstatic.com\r\n"));
            sock.write_all(b"HTTP/1.1 204 No Content\r\nContent-Length: 0\r\n\r\n")
                .await
                .unwrap();
        });

        let target = parse_http_probe_target(DEFAULT_PROBE_HTTP_URL).unwrap();
        let outcome = probe_once_via_socks5_http(port, "p0", "secret", &target, 3_000).await;
        server.await.unwrap();
        match outcome {
            SingleDelayOutcome::Measured(Some(ms)) => assert!((1..3_000).contains(&ms)),
            _ => panic!("expected successful SOCKS5 HTTP probe measurement"),
        }
    }
}
