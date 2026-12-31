#[allow(unused_imports)]
use super::*;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::proxy_settings::{apply_proxy_settings_to_config, ProxySettings};
    use singland_service_protocol::security::prepare_runtime_config_json;
    use std::path::Path;

    #[test]
    fn migrates_legacy_subscription_dns_inbounds_and_outbound_dns_rule() {
        let legacy = r#"{
            "dns": {
                "servers": [
                    {
                        "tag": "remote",
                        "address": "https://1.1.1.1/dns-query",
                        "detour": "Proxy"
                    },
                    {
                        "tag": "local",
                        "address": "https://223.5.5.5/dns-query",
                        "detour": "direct"
                    },
                    {
                        "tag": "block",
                        "address": "rcode://success"
                    }
                ],
                "rules": [
                    {
                        "outbound": ["any"],
                        "server": "local"
                    },
                    {
                        "clash_mode": "global",
                        "server": "remote"
                    },
                    {
                        "clash_mode": "direct",
                        "server": "local"
                    },
                    {
                        "domain": ["ads.example.com"],
                        "server": "block"
                    }
                ],
                "strategy": "prefer_ipv4"
            },
            "inbounds": [
                {
                    "type": "tun",
                    "address": ["172.19.0.1/30"],
                    "auto_route": true,
                    "strict_route": true,
                    "stack": "system",
                    "sniff": true,
                    "sniff_override_destination": true,
                    "domain_strategy": "prefer_ipv4"
                },
                {
                    "type": "mixed",
                    "tag": "mixed-in",
                    "listen": "127.0.0.1",
                    "listen_port": 7890,
                    "sniff": true,
                    "sniff_override_destination": true,
                    "domain_strategy": "prefer_ipv4"
                }
            ],
            "outbounds": [
                {
                    "type": "selector",
                    "tag": "Proxy",
                    "outbounds": ["direct"]
                },
                {
                    "type": "direct",
                    "tag": "direct"
                }
            ],
            "route": {
                "auto_detect_interface": true,
                "rules": [
                    {
                        "protocol": "dns",
                        "action": "hijack-dns"
                    },
                    {
                        "clash_mode": "direct",
                        "outbound": "direct"
                    }
                ]
            }
        }"#;

        let res = migrate_legacy_singbox_config(legacy).expect("migration should succeed");
        assert!(res.migrated);
        assert!(!res.warnings.is_empty());

        let parsed: Value = serde_json::from_str(&res.config_json).unwrap();

        // DNS servers migrated to 1.14 format; rcode server removed; empty direct detour stripped
        let servers = parsed["dns"]["servers"].as_array().unwrap();
        assert_eq!(servers.len(), 2);
        assert_eq!(servers[0]["type"], "https");
        assert_eq!(servers[0]["server"], "1.1.1.1");
        assert_eq!(servers[0]["path"], "/dns-query");
        assert_eq!(servers[0]["detour"], "Proxy");
        assert!(servers[0].get("address").is_none());

        assert_eq!(servers[1]["type"], "https");
        assert_eq!(servers[1]["server"], "223.5.5.5");
        assert_eq!(servers[1]["path"], "/dns-query");
        assert!(servers[1].get("detour").is_none());

        // Legacy `outbound: ["any"]` rule removed and promoted to `route.default_domain_resolver`
        assert_eq!(parsed["route"]["default_domain_resolver"], "local");
        let dns_rules = parsed["dns"]["rules"].as_array().unwrap();
        assert_eq!(dns_rules.len(), 3);
        assert!(dns_rules.iter().all(|r| r.get("outbound").is_none()));
        assert_eq!(dns_rules[2]["action"], "predefined");
        assert_eq!(dns_rules[2]["rcode"], "NOERROR");
        assert!(dns_rules[2].get("server").is_none());

        // Legacy inbound fields removed and sniff rule prepended
        let inbounds = parsed["inbounds"].as_array().unwrap();
        for ib in inbounds {
            assert!(ib.get("sniff").is_none());
            assert!(ib.get("sniff_override_destination").is_none());
            assert!(ib.get("domain_strategy").is_none());
        }
        assert_eq!(parsed["route"]["rules"][0]["action"], "sniff");

        // Idempotent on second pass
        let second =
            migrate_legacy_singbox_config(&res.config_json).expect("second pass should succeed");
        assert!(!second.migrated);
        assert_eq!(second.config_json, res.config_json);

        // Verify full runtime pipeline compatibility
        let after_proxy =
            apply_proxy_settings_to_config(&res.config_json, &ProxySettings::default()).unwrap();
        let tmp_dir = std::env::temp_dir().join(format!(
            "singland-migrator-test-{}",
            std::process::id()
        ));
        let _ = std::fs::create_dir_all(&tmp_dir);
        let (cfg_path, _) = prepare_runtime_config_json(&after_proxy, &tmp_dir).unwrap();

        let bin_name = if cfg!(target_os = "windows") {
            "sing-box.exe"
        } else {
            "sing-box"
        };
        let candidates = [
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("..")
                .join("resources")
                .join("sing-box")
                .join(bin_name),
            singland_service_protocol::paths::installed_singbox_binary_path(),
        ];
        if let Some(singbox_bin) = candidates.into_iter().find(|p| p.is_file()) {
            let out = std::process::Command::new(&singbox_bin)
                .args(["check", "-c", cfg_path.to_string_lossy().as_ref()])
                .output()
                .expect("run sing-box check");
            assert!(
                out.status.success(),
                "sing-box check failed: {}",
                String::from_utf8_lossy(&out.stderr)
            );
        }
        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn migrates_legacy_fakeip_address_resolver_dns_outbound_and_tun_inet4_address() {
        let legacy = r#"{
            "dns": {
                "servers": [
                    {
                        "tag": "fakeip",
                        "address": "fakeip"
                    },
                    {
                        "tag": "doh",
                        "address": "https+local://dns.alidns.com/dns-query",
                        "address_resolver": "boot",
                        "address_strategy": "ipv4_only",
                        "strategy": "ipv4_only",
                        "detour": "Proxy"
                    },
                    {
                        "tag": "boot",
                        "address": "223.5.5.5"
                    },
                    {
                        "tag": "sys",
                        "address": "local"
                    },
                    {
                        "tag": "dhcp-eth",
                        "address": "dhcp://eth0"
                    }
                ],
                "fakeip": {
                    "enabled": true,
                    "inet4_range": "198.18.0.0/15",
                    "inet6_range": "fc00::/18"
                },
                "rules": [
                    {
                        "domain_suffix": ["cn"],
                        "server": "doh"
                    }
                ]
            },
            "inbounds": [
                {
                    "type": "tun",
                    "inet4_address": "172.19.0.1/30",
                    "inet6_address": "fdfe:dcba:9876::1/126"
                }
            ],
            "outbounds": [
                {
                    "type": "direct",
                    "tag": "direct",
                    "domain_strategy": "prefer_ipv4"
                },
                {
                    "type": "dns",
                    "tag": "dns-out"
                }
            ],
            "route": {
                "rules": [
                    {
                        "protocol": "dns",
                        "outbound": "dns-out"
                    }
                ]
            }
        }"#;

        let res = migrate_legacy_singbox_config(legacy).unwrap();
        assert!(res.migrated);
        let parsed: Value = serde_json::from_str(&res.config_json).unwrap();

        assert!(parsed["dns"].get("fakeip").is_none());
        let servers = parsed["dns"]["servers"].as_array().unwrap();
        assert_eq!(servers[0]["type"], "fakeip");
        assert_eq!(servers[0]["inet4_range"], "198.18.0.0/15");
        assert_eq!(servers[0]["inet6_range"], "fc00::/18");

        // `dns.final` auto-set because servers[0] is fakeip
        assert_eq!(parsed["dns"]["final"], "boot");

        // `https+local://` stripped detour and converted address_resolver + address_strategy
        assert_eq!(servers[1]["type"], "https");
        assert_eq!(servers[1]["server"], "dns.alidns.com");
        assert_eq!(servers[1]["path"], "/dns-query");
        assert!(servers[1].get("detour").is_none());
        assert_eq!(servers[1]["domain_resolver"]["server"], "boot");
        assert_eq!(servers[1]["domain_resolver"]["strategy"], "ipv4_only");
        assert!(servers[1].get("strategy").is_none());

        // Rule targeting `doh` inherited server's legacy strategy
        assert_eq!(parsed["dns"]["rules"][0]["strategy"], "ipv4_only");

        assert_eq!(servers[2]["type"], "udp");
        assert_eq!(servers[2]["server"], "223.5.5.5");
        assert_eq!(servers[3]["type"], "local");
        assert_eq!(servers[4]["type"], "dhcp");
        assert_eq!(servers[4]["interface"], "eth0");

        // TUN inet4_address/inet6_address merged into address
        assert_eq!(
            parsed["inbounds"][0]["address"],
            json!(["172.19.0.1/30", "fdfe:dcba:9876::1/126"])
        );
        assert!(parsed["inbounds"][0].get("inet4_address").is_none());

        // Legacy dns outbound removed and rule converted to hijack-dns
        let outbounds = parsed["outbounds"].as_array().unwrap();
        assert_eq!(outbounds.len(), 1);
        assert!(outbounds[0].get("domain_strategy").is_none());
        assert_eq!(outbounds[0]["domain_resolver"]["server"], "boot");
        assert_eq!(outbounds[0]["domain_resolver"]["strategy"], "prefer_ipv4");
        assert_eq!(parsed["route"]["rules"][0]["action"], "hijack-dns");
        assert!(parsed["route"]["rules"][0].get("outbound").is_none());
        assert_eq!(parsed["route"]["default_domain_resolver"], "boot");
    }

    #[test]
    fn leaves_modern_singbox_1_14_config_untouched() {
        let modern = r#"{
  "dns": {
    "servers": [
      {
        "type": "local",
        "tag": "local"
      }
    ]
  },
  "outbounds": [
    {
      "type": "direct",
      "tag": "direct"
    }
  ],
  "route": {
    "default_domain_resolver": "local",
    "rules": [
      {
        "action": "sniff"
      },
      {
        "protocol": "dns",
        "action": "hijack-dns"
      }
    ]
  }
}"#;

        let res = migrate_legacy_singbox_config(modern).unwrap();
        assert!(!res.migrated);
        assert!(res.warnings.is_empty());
        assert_eq!(res.config_json, modern);
    }

    #[test]
    fn breaks_circular_bootstrap_for_domain_based_default_resolver() {
        let legacy = r#"{
            "dns": {
                "servers": [
                    {
                        "tag": "alidns",
                        "address": "https://dns.alidns.com/dns-query"
                    }
                ]
            },
            "outbounds": [
                { "type": "direct", "tag": "direct" }
            ]
        }"#;

        let res = migrate_legacy_singbox_config(legacy).unwrap();
        assert!(res.migrated);
        let parsed: Value = serde_json::from_str(&res.config_json).unwrap();
        assert_eq!(parsed["route"]["default_domain_resolver"], "alidns");
        let servers = parsed["dns"]["servers"].as_array().unwrap();
        assert_eq!(servers.len(), 2);
        assert_eq!(servers[0]["domain_resolver"], "singland-bootstrap-dns");
        assert_eq!(servers[1]["type"], "local");
        assert_eq!(servers[1]["tag"], "singland-bootstrap-dns");
    }
}
