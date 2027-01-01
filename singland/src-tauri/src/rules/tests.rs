#[allow(unused_imports)]
use super::*;

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample_rule(id: &str, rule_type: &str, value: &str, action: &str, outbound: &str) -> CustomRule {
        CustomRule {
            id: id.to_string(),
            enabled: true,
            rule_type: rule_type.to_string(),
            value: value.to_string(),
            action: action.to_string(),
            outbound: outbound.to_string(),
            invert: false,
            remark: String::new(),
        }
    }

    #[test]
    fn deserializes_singbox_clash_rules_payload() {
        let raw = r#"{
            "rules": [
                {"type":"default","payload":"","proxy":"sniff"},
                {"type":"default","payload":"domain_suffix=[google.com github.com]","proxy":"route(Proxy)"},
                {"type":"logical","payload":"clash_mode=rule && clash_mode=direct","proxy":"route(direct)"}
            ]
        }"#;
        let payload: ClashRulesPayload = serde_json::from_str(raw).unwrap();
        assert_eq!(payload.rules.len(), 3);
        assert_eq!(payload.rules[0].proxy, "sniff");
        assert_eq!(payload.rules[1].payload, "domain_suffix=[google.com github.com]");
        assert_eq!(payload.rules[2].rule_type, "logical");

        let null_payload: ClashRulesPayload = serde_json::from_str(r#"{"rules": null}"#).unwrap();
        assert!(null_payload.rules.is_empty());
    }

    #[test]
    fn validates_custom_rules_types_ports_cidrs_and_regex() {
        assert!(sample_rule("r1", "domain_suffix", "google.com, github.com", "route", "Proxy")
            .normalized()
            .is_ok());
        assert!(sample_rule("r2", "port", "80, 443", "route", "direct")
            .normalized()
            .is_ok());
        assert!(sample_rule("r3", "port", "0", "route", "direct")
            .normalized()
            .is_err());
        assert!(sample_rule("r4", "port", "abc", "route", "direct")
            .normalized()
            .is_err());
        assert!(sample_rule("r5", "ip_cidr", "1.1.1.1, 10.0.0.0/8", "route", "direct")
            .normalized()
            .is_ok());
        assert!(sample_rule("r6", "ip_cidr", "10.0.0.1/33", "route", "direct")
            .normalized()
            .is_err());
        assert!(sample_rule("r7", "domain_regex", "^ads\\..*$", "reject", "")
            .normalized()
            .is_ok());
        assert!(sample_rule("r8", "domain_regex", "[unclosed", "reject", "")
            .normalized()
            .is_err());
        assert!(sample_rule("r9", "domain", "a.com", "route", "")
            .normalized()
            .is_err());
        assert!(sample_rule("r10", "unknown_type", "a.com", "route", "direct")
            .normalized()
            .is_err());
    }

    #[test]
    fn injects_custom_rules_after_infra_and_clash_mode_rules() {
        let base_config = json!({
            "outbounds": [
                { "type": "selector", "tag": "Proxy", "outbounds": ["direct"] },
                { "type": "direct", "tag": "DIRECT" }
            ],
            "route": {
                "rule_set": [
                    { "tag": "geosite-cn", "type": "remote", "format": "binary", "url": "https://example.com/cn.srs" }
                ],
                "rules": [
                    { "action": "sniff" },
                    { "protocol": "dns", "action": "hijack-dns" },
                    { "ip_is_private": true, "outbound": "DIRECT" },
                    { "clash_mode": "direct", "outbound": "DIRECT" },
                    { "clash_mode": "global", "outbound": "Proxy" },
                    { "rule_set": "geosite-cn", "outbound": "DIRECT" }
                ],
                "final": "Proxy"
            }
        })
        .to_string();

        let mut inverted_rule = sample_rule("r2", "ip_cidr", "1.1.1.1, 192.168.0.0/16", "route", "direct");
        inverted_rule.invert = true;

        let mut disabled_rule = sample_rule("r-disabled", "domain", "ignored.com", "reject", "");
        disabled_rule.enabled = false;

        let rules = vec![
            sample_rule("r1", "domain_suffix", "openai.com, claude.ai", "route", "Proxy"),
            inverted_rule,
            sample_rule("r3", "port", "443, 8443", "reject", ""),
            sample_rule("r4", "domain", "missing-outbound.example", "route", "NonExistent"),
            sample_rule("r5", "rule_set", "missing-rs", "route", "Proxy"),
            disabled_rule,
        ];

        let mut out: Value = serde_json::from_str(&base_config).unwrap();
        apply_custom_rules_to_value(&mut out, &rules).unwrap();
        let route_rules = out["route"]["rules"].as_array().unwrap();

        // 5 leading rules + 3 valid enabled custom rules + 1 trailing profile rule = 9
        assert_eq!(route_rules.len(), 9);
        assert_eq!(route_rules[0]["action"], "sniff");
        assert_eq!(route_rules[4]["clash_mode"], "global");

        // Custom rule 1
        assert_eq!(route_rules[5]["domain_suffix"], json!(["openai.com", "claude.ai"]));
        assert_eq!(route_rules[5]["outbound"], "Proxy");

        // Custom rule 2: bare IP normalized to /32 and "direct" resolved to "DIRECT"
        assert_eq!(route_rules[6]["ip_cidr"], json!(["1.1.1.1/32", "192.168.0.0/16"]));
        assert_eq!(route_rules[6]["outbound"], "DIRECT");
        assert_eq!(route_rules[6]["invert"], true);

        // Custom rule 3: ports parsed as numbers + native reject action
        assert_eq!(route_rules[7]["port"], json!([443, 8443]));
        assert_eq!(route_rules[7]["action"], "reject");

        // Existing profile rule preserved after custom rules
        assert_eq!(route_rules[8]["rule_set"], "geosite-cn");
    }

    #[test]
    fn parses_profile_overview_rule_sets_and_outbounds() {
        let raw = json!({
            "outbounds": [
                { "type": "selector", "tag": "Proxy", "outbounds": ["direct"] },
                { "type": "direct", "tag": "direct" },
                { "type": "dns", "tag": "dns-out" }
            ],
            "route": {
                "final": "Proxy",
                "rules": [
                    { "action": "sniff" },
                    { "domain": "example.com", "outbound": "direct" }
                ],
                "rule_set": [
                    {
                        "tag": "geoip-cn",
                        "type": "remote",
                        "format": "binary",
                        "url": "https://example.com/geoip-cn.srs",
                        "download_detour": "Proxy",
                        "update_interval": "1d"
                    },
                    {
                        "tag": "inline-custom",
                        "type": "inline",
                        "rules": [{ "domain": ["a.com", "b.com"] }]
                    }
                ]
            }
        })
        .to_string();

        let overview =
            parse_profile_overview_json(&raw, Path::new("/nonexistent"), Path::new("/nonexistent"))
                .unwrap();
        assert_eq!(overview.final_outbound, "Proxy");
        assert_eq!(overview.profile_rules_count, 2);
        assert_eq!(overview.outbounds.len(), 2); // dns-out excluded
        assert_eq!(overview.rule_sets.len(), 2);
        assert_eq!(overview.rule_sets[0].tag, "geoip-cn");
        assert_eq!(overview.rule_sets[0].download_detour, "Proxy");
        assert!(!overview.rule_sets[0].builtin_geoip);
        assert!(!overview.rule_sets[0].builtin_geosite);
        assert_eq!(overview.rule_sets[1].rules_count, 1);
    }

    #[test]
    fn custom_rules_config_passes_bundled_singbox_check_if_available() {
        let singbox_bin = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../resources/sing-box")
            .join(if cfg!(windows) { "sing-box.exe" } else { "sing-box" });
        if !singbox_bin.is_file() {
            return;
        }

        let geoip_cn = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../resources/geoip/geoip-cn.srs");
        let has_geoip = geoip_cn.is_file();

        let mut route_obj = json!({
            "rules": [
                { "action": "sniff" },
                { "protocol": "dns", "action": "hijack-dns" }
            ],
            "final": "Proxy"
        });
        if has_geoip {
            route_obj["rule_set"] = json!([
                {
                    "tag": "geoip-cn",
                    "type": "local",
                    "format": "binary",
                    "path": geoip_cn.to_string_lossy().to_string()
                }
            ]);
        }

        let base_profile = json!({
            "inbounds": [
                { "type": "mixed", "tag": "mixed-in", "listen": "127.0.0.1", "listen_port": 17890 }
            ],
            "outbounds": [
                { "type": "selector", "tag": "Proxy", "outbounds": ["direct"] },
                { "type": "direct", "tag": "direct" }
            ],
            "route": route_obj
        })
        .to_string();

        let mut inverted_cidr = sample_rule("r5", "ip_cidr", "1.1.1.1, 10.0.0.0/8", "route", "direct");
        inverted_cidr.invert = true;

        let mut rules = vec![
            sample_rule("r1", "domain", "example.com", "route", "direct"),
            sample_rule("r2", "domain_suffix", "google.com, github.com", "route", "Proxy"),
            sample_rule("r3", "domain_keyword", "openai", "route", "Proxy"),
            sample_rule("r4", "domain_regex", "^ads\\..*$", "reject", ""),
            inverted_cidr,
            sample_rule("r6", "source_ip_cidr", "192.168.1.0/24", "route", "direct"),
            sample_rule("r7", "port", "443, 8443", "route", "Proxy"),
            sample_rule("r8", "process_name", "curl", "route", "direct"),
            sample_rule("r9", "process_path", "C:\\Program Files\\App\\app.exe", "route", "direct"),
        ];
        if has_geoip {
            rules.push(sample_rule("r10", "rule_set", "geoip-cn", "route", "direct"));
        }

        let mut root: Value = serde_json::from_str(&base_profile).unwrap();
        crate::proxy_settings::apply_proxy_settings_to_value(
            &mut root,
            &crate::proxy_settings::ProxySettings::default(),
        )
        .unwrap();
        apply_custom_rules_to_value(&mut root, &rules).unwrap();
        let final_json = serde_json::to_string_pretty(&root).unwrap();

        let tmp_path = std::env::temp_dir().join(format!(
            "singland-custom-rules-check-{}.json",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::write(&tmp_path, &final_json).unwrap();

        let output = std::process::Command::new(&singbox_bin)
            .args(["check", "-c"])
            .arg(&tmp_path)
            .output()
            .unwrap();
        let _ = fs::remove_file(&tmp_path);

        assert!(
            output.status.success(),
            "sing-box check failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}
