#[allow(unused_imports)]
use super::*;

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_tailscale() -> ManagedEndpoint {
        ManagedEndpoint {
            id: "ep-ts-1".to_string(),
            enabled: true,
            tag: "ts-home".to_string(),
            endpoint_type: "tailscale".to_string(),
            remark: "Home Tailnet".to_string(),
            detour: String::new(),
            auto_route: true,
            route_cidrs: vec!["100.64.0.0/10".to_string(), "fd7a:115c:a1e0::/48".to_string()],
            tailscale: Some(TailscaleEndpointConfig {
                auth_key: "tskey-auth-test".to_string(),
                hostname: "singland-box".to_string(),
                magic_dns_enabled: true,
                magic_dns_domains: vec![".ts.net".to_string()],
                ..TailscaleEndpointConfig::default()
            }),
            wireguard: None,
        }
    }

    fn sample_wireguard() -> ManagedEndpoint {
        ManagedEndpoint {
            id: "ep-wg-1".to_string(),
            enabled: true,
            tag: "wg-office".to_string(),
            endpoint_type: "wireguard".to_string(),
            remark: "Office WG".to_string(),
            detour: "direct".to_string(),
            auto_route: true,
            route_cidrs: vec!["10.10.0.0/16".to_string()],
            tailscale: None,
            wireguard: Some(WireGuardEndpointConfig {
                mtu: 1408,
                address: vec!["10.10.0.2/32".to_string()],
                private_key: "8BNs7G/OD3z00bzZUZZCROEX1w9YyXPXV+KfwG8dN0Q=".to_string(),
                peers: vec![WireGuardPeerConfig {
                    address: "wg.example.com".to_string(),
                    port: 51820,
                    public_key: "KjArfzTYEBumYunj021X3xmHOkkmKb1D+RTnLT/YJ0Q=".to_string(),
                    pre_shared_key: String::new(),
                    allowed_ips: vec!["0.0.0.0/0".to_string()],
                    persistent_keepalive_interval: 25,
                    reserved: vec![1, 2, 3],
                }],
                ..WireGuardEndpointConfig::default()
            }),
        }
    }

    #[test]
    fn injects_tailscale_and_wireguard_endpoints_with_dns_and_routes() {
        let base = r#"{
            "outbounds": [{"type": "direct", "tag": "direct"}],
            "route": {
                "rules": [
                    {"action": "sniff"},
                    {"protocol": "dns", "action": "hijack-dns"},
                    {"clash_mode": "global", "outbound": "direct"}
                ],
                "final": "direct"
            }
        }"#;

        let mut parsed: Value = serde_json::from_str(base).unwrap();
        apply_endpoints_to_value(&mut parsed, &[sample_tailscale(), sample_wireguard()])
            .expect("apply endpoints");

        let eps = parsed["endpoints"].as_array().unwrap();
        assert_eq!(eps.len(), 2);
        assert_eq!(eps[0]["type"], "tailscale");
        assert_eq!(eps[0]["tag"], "ts-home");
        assert_eq!(eps[0]["state_directory"], "endpoints/tailscale/ep-ts-1");
        assert_eq!(eps[0]["domain_resolver"], "singland-ep-resolver");

        assert_eq!(eps[1]["type"], "wireguard");
        assert_eq!(eps[1]["tag"], "wg-office");
        assert_eq!(eps[1]["detour"], "direct");
        assert_eq!(eps[1]["domain_resolver"], "singland-ep-resolver");

        // Fallback local resolver + Tailscale MagicDNS server injected.
        let dns_servers = parsed["dns"]["servers"].as_array().unwrap();
        assert!(dns_servers
            .iter()
            .any(|s| s["tag"] == "singland-ep-resolver" && s["type"] == "local"));
        assert!(dns_servers
            .iter()
            .any(|s| s["type"] == "tailscale" && s["endpoint"] == "ts-home"));

        // MagicDNS rule prepended.
        let dns_rules = parsed["dns"]["rules"].as_array().unwrap();
        assert_eq!(dns_rules[0]["domain_suffix"][0], ".ts.net");

        // Auto-route rules placed right after sniff & hijack-dns, before clash_mode: global.
        let route_rules = parsed["route"]["rules"].as_array().unwrap();
        assert_eq!(route_rules[0]["action"], "sniff");
        assert_eq!(route_rules[1]["action"], "hijack-dns");
        assert_eq!(route_rules[2]["outbound"], "ts-home");
        assert_eq!(route_rules[3]["outbound"], "wg-office");
        assert_eq!(route_rules[4]["clash_mode"], "global");
    }

    #[test]
    fn parses_standard_wireguard_conf() {
        let conf = r#"
# Example wg-quick config
[Interface]
PrivateKey = 8BNs7G/OD3z00bzZUZZCROEX1w9YyXPXV+KfwG8dN0Q=
Address = 10.7.0.2/24, fd42:42:42::2/64
ListenPort = 51821
MTU = 1380

[Peer]
PublicKey = KjArfzTYEBumYunj021X3xmHOkkmKb1D+RTnLT/YJ0Q=
PresharedKey = AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=
Endpoint = [2001:db8::1]:51820
AllowedIPs = 10.7.0.0/24, 192.168.50.0/24
PersistentKeepalive = 25
"#;

        let parsed = parse_wireguard_conf_text(conf).expect("parse wg conf");
        assert_eq!(parsed.mtu, 1380);
        assert_eq!(parsed.listen_port, 51821);
        assert_eq!(parsed.address, vec!["10.7.0.2/24", "fd42:42:42::2/64"]);
        assert_eq!(parsed.peers.len(), 1);
        assert_eq!(parsed.peers[0].address, "2001:db8::1");
        assert_eq!(parsed.peers[0].port, 51820);
        assert_eq!(parsed.peers[0].persistent_keepalive_interval, 25);
        assert_eq!(
            parsed.suggested_route_cidrs,
            vec!["10.7.0.0/24", "192.168.50.0/24"]
        );
    }

    #[test]
    fn detects_tailscale_auth_url_from_log() {
        let msg = "endpoint/tailscale[ts-home]: to authenticate, visit: https://login.tailscale.com/a/1234567890abcdef";
        let hint = parse_runtime_hint_from_log("info", msg).expect("detect auth url");
        assert_eq!(hint.0, "ts-home");
        assert_eq!(hint.1, "needs_auth");
        assert_eq!(
            hint.2.as_deref(),
            Some("https://login.tailscale.com/a/1234567890abcdef")
        );
    }

    #[test]
    fn generated_endpoints_config_passes_bundled_singbox_check_if_available() {
        let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        let bin_name = if cfg!(target_os = "windows") {
            "sing-box.exe"
        } else {
            "sing-box"
        };
        let singbox_bin = manifest_dir
            .join("..")
            .join("..")
            .join("controller")
            .join("resources")
            .join("sing-box")
            .join(bin_name);
        if !singbox_bin.is_file() {
            return;
        }

        let base = r#"{
            "inbounds": [{"type": "mixed", "tag": "mixed-in", "listen": "127.0.0.1", "listen_port": 7890}],
            "outbounds": [{"type": "direct", "tag": "direct"}],
            "route": {
                "rules": [
                    {"action": "sniff"},
                    {"protocol": "dns", "action": "hijack-dns"}
                ],
                "final": "direct"
            }
        }"#;

        let mut generated_val: Value = serde_json::from_str(base).unwrap();
        apply_endpoints_to_value(
            &mut generated_val,
            &[sample_tailscale(), sample_wireguard()],
        )
        .expect("apply managed endpoints");
        let generated = serde_json::to_string_pretty(&generated_val).unwrap();

        let tmp_path = std::env::temp_dir().join(format!(
            "singland-endpoints-check-{}.json",
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        fs::write(&tmp_path, &generated).expect("write temp config");

        let output = std::process::Command::new(&singbox_bin)
            .args(["check", "-c", tmp_path.to_string_lossy().as_ref()])
            .output()
            .expect("run sing-box check");

        let _ = fs::remove_file(&tmp_path);
        assert!(
            output.status.success(),
            "sing-box check failed:\nstdout: {}\nstderr: {}\nconfig:\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr),
            generated
        );
    }
}
