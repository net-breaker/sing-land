#[allow(unused_imports)]
use super::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_proxy_settings_bounds() {
        assert!(ProxySettings::default().validate().is_ok());

        let bad_mode = ProxySettings {
            mode: "invalid".to_string(),
            ..Default::default()
        };
        assert!(bad_mode.validate().is_err());

        let bad_port = ProxySettings {
            port: 0,
            ..Default::default()
        };
        assert!(bad_port.validate().is_err());

        let mut bad_stack = ProxySettings::default();
        bad_stack.tun.stack = "invalid".to_string();
        assert!(bad_stack.validate().is_err());

        let mut bad_mtu_low = ProxySettings::default();
        bad_mtu_low.tun.mtu = 500;
        assert!(bad_mtu_low.validate().is_err());

        let mut bad_mtu_high = ProxySettings::default();
        bad_mtu_high.tun.mtu = 70000;
        assert!(bad_mtu_high.validate().is_err());
    }

    #[test]
    fn injects_mixed_and_removes_tun_when_tun_disabled() {
        let raw = r#"{
            "inbounds": [
                {
                    "type": "tun",
                    "tag": "tun-in",
                    "address": ["172.19.0.1/30"],
                    "auto_route": true
                }
            ],
            "outbounds": [{ "type": "direct", "tag": "direct" }]
        }"#;

        let settings = ProxySettings {
            mode: "rule".to_string(),
            port: 10809,
            allow_lan: true,
            system_proxy: true,
            system_proxy_bypass: Vec::new(),
            tun: TunSettings {
                enabled: false,
                ..TunSettings::default()
            },
        };

        let mut parsed: Value = serde_json::from_str(raw).unwrap();
        apply_proxy_settings_to_value(&mut parsed, &settings).unwrap();
        let inbounds = parsed["inbounds"].as_array().unwrap();
        assert_eq!(inbounds.len(), 1);
        assert_eq!(inbounds[0]["type"], "mixed");
        assert_eq!(inbounds[0]["listen"], "0.0.0.0");
        assert_eq!(inbounds[0]["listen_port"], 10809);
        assert_eq!(inbounds[0]["set_system_proxy"], false);
        assert_eq!(parsed["experimental"]["clash_api"]["default_mode"], "rule");
    }

    #[test]
    fn updates_existing_mixed_and_tun_preserving_tags_and_custom_fields() {
        let raw = r#"{
            "inbounds": [
                {
                    "type": "mixed",
                    "tag": "custom-mixed",
                    "listen": "0.0.0.0",
                    "listen_port": 7890,
                    "set_system_proxy": true,
                    "users": [{ "username": "u", "password": "p" }]
                },
                {
                    "type": "http",
                    "tag": "conflict-http",
                    "listen": "0.0.0.0",
                    "listen_port": 8888,
                    "set_system_proxy": true
                },
                {
                    "type": "http",
                    "tag": "other-http",
                    "listen": "0.0.0.0",
                    "listen_port": 8889,
                    "set_system_proxy": true
                },
                {
                    "type": "tun",
                    "tag": "my-tun",
                    "interface_name": "utun99",
                    "address": ["172.18.0.1/30"],
                    "stack": "system",
                    "strict_route": false,
                    "mtu": 1500
                }
            ],
            "outbounds": [{ "type": "direct", "tag": "direct" }]
        }"#;

        let settings = ProxySettings {
            mode: "global".to_string(),
            port: 8888,
            allow_lan: false,
            system_proxy: false,
            system_proxy_bypass: Vec::new(),
            tun: TunSettings {
                enabled: true,
                stack: "gvisor".to_string(),
                strict_route: true,
                mtu: 9000,
            },
        };

        let mut parsed: Value = serde_json::from_str(raw).unwrap();
        apply_proxy_settings_to_value(&mut parsed, &settings).unwrap();
        let inbounds = parsed["inbounds"].as_array().unwrap();
        // conflict-http (port 8888) was dropped, 3 inbounds remain
        assert_eq!(inbounds.len(), 3);

        assert_eq!(inbounds[0]["tag"], "custom-mixed");
        assert_eq!(inbounds[0]["listen"], "127.0.0.1");
        assert_eq!(inbounds[0]["listen_port"], 8888);
        assert_eq!(inbounds[0]["set_system_proxy"], false);
        assert!(inbounds[0]["users"].is_array());

        assert_eq!(inbounds[1]["tag"], "other-http");
        assert_eq!(inbounds[1]["listen"], "127.0.0.1");
        assert_eq!(inbounds[1]["set_system_proxy"], false);

        assert_eq!(inbounds[2]["tag"], "my-tun");
        assert_eq!(inbounds[2]["interface_name"], "utun99");
        assert_eq!(inbounds[2]["address"], json!(["172.18.0.1/30"]));
        assert_eq!(inbounds[2]["stack"], "gvisor");
        assert_eq!(inbounds[2]["strict_route"], true);
        assert_eq!(inbounds[2]["mtu"], 9000);
        assert_eq!(inbounds[2]["auto_route"], true);

        assert_eq!(parsed["route"]["auto_detect_interface"], true);
        assert_eq!(parsed["experimental"]["clash_api"]["default_mode"], "global");
    }

    #[test]
    fn injects_tun_inbound_when_missing_and_preserves_explicit_default_interface() {
        let raw = r#"{
            "outbounds": [{ "type": "direct", "tag": "direct" }],
            "route": { "default_interface": "en0" }
        }"#;

        let settings = ProxySettings {
            mode: "rule".to_string(),
            port: 7890,
            allow_lan: false,
            system_proxy: false,
            system_proxy_bypass: Vec::new(),
            tun: TunSettings {
                enabled: true,
                stack: "mixed".to_string(),
                strict_route: true,
                mtu: 9000,
            },
        };

        let mut parsed: Value = serde_json::from_str(raw).unwrap();
        apply_proxy_settings_to_value(&mut parsed, &settings).unwrap();
        let inbounds = parsed["inbounds"].as_array().unwrap();
        assert_eq!(inbounds.len(), 2);
        assert_eq!(inbounds[0]["type"], "mixed");
        assert_eq!(inbounds[1]["type"], "tun");
        assert_eq!(inbounds[1]["tag"], "tun-in");
        assert_eq!(inbounds[1]["stack"], "mixed");
        assert_eq!(inbounds[1]["mtu"], 9000);
        assert_eq!(inbounds[1]["strict_route"], true);
        assert_eq!(inbounds[1]["auto_route"], true);
        // Should not overwrite route.auto_detect_interface when default_interface is explicitly set
        assert!(parsed["route"].get("auto_detect_interface").is_none());
    }

    #[test]
    fn injects_clash_mode_rules_and_global_selector_after_infra_rules() {
        let raw = r#"{
            "outbounds": [
                { "type": "selector", "tag": "Proxy", "outbounds": ["Auto", "HK-01"] },
                { "type": "urltest", "tag": "Auto", "outbounds": ["HK-01"] },
                { "type": "socks", "tag": "HK-01", "server": "127.0.0.1", "server_port": 1080 },
                { "type": "direct", "tag": "direct-out" }
            ],
            "route": {
                "rules": [
                    { "action": "sniff" },
                    { "protocol": "dns", "action": "hijack-dns" },
                    { "ip_is_private": true, "outbound": "direct-out" },
                    { "domain_suffix": ["cn"], "outbound": "direct-out" }
                ],
                "final": "Proxy"
            }
        }"#;

        let settings = ProxySettings {
            mode: "direct".to_string(),
            ..ProxySettings::default()
        };
        let mut parsed: Value = serde_json::from_str(raw).unwrap();
        apply_proxy_settings_to_value(&mut parsed, &settings).unwrap();

        assert_eq!(parsed["experimental"]["clash_api"]["default_mode"], "direct");

        let outbounds = parsed["outbounds"].as_array().unwrap();
        let global_ob = outbounds
            .iter()
            .find(|ob| ob["tag"] == "GLOBAL")
            .expect("GLOBAL selector injected");
        assert_eq!(global_ob["type"], "selector");
        assert_eq!(global_ob["default"], "Proxy");
        assert_eq!(
            global_ob["outbounds"],
            json!(["Proxy", "Auto", "HK-01", "direct-out"])
        );

        let rules = parsed["route"]["rules"].as_array().unwrap();
        // Leading infra rules remain at indices 0, 1, 2
        assert_eq!(rules[0]["action"], "sniff");
        assert_eq!(rules[1]["action"], "hijack-dns");
        assert_eq!(rules[2]["ip_is_private"], true);
        // Injected clash_mode rules follow immediately at indices 3, 4
        assert_eq!(rules[3]["clash_mode"], "direct");
        assert_eq!(rules[3]["outbound"], "direct-out");
        assert_eq!(rules[4]["clash_mode"], "global");
        assert_eq!(rules[4]["outbound"], "GLOBAL");
        // User routing rule follows at index 5
        assert_eq!(rules[5]["domain_suffix"], json!(["cn"]));
        // Non-matching logical rule appended at the end to register "rule" in mode-list
        let last = rules.last().unwrap();
        assert_eq!(last["type"], "logical");
        assert_eq!(last["mode"], "and");
    }

    #[test]
    fn preserves_existing_clash_mode_rules_and_casing() {
        let raw = r#"{
            "outbounds": [
                { "type": "selector", "tag": "Proxy", "outbounds": ["direct"] },
                { "type": "direct", "tag": "direct" }
            ],
            "route": {
                "rules": [
                    { "clash_mode": "Direct", "outbound": "direct" },
                    { "clash_mode": "Global", "outbound": "Proxy" }
                ],
                "final": "Proxy"
            }
        }"#;

        let settings = ProxySettings {
            mode: "global".to_string(),
            ..ProxySettings::default()
        };
        let mut parsed: Value = serde_json::from_str(raw).unwrap();
        apply_proxy_settings_to_value(&mut parsed, &settings).unwrap();

        // Reuses existing "Global" casing and does not inject duplicate rules or GLOBAL selector
        assert_eq!(parsed["experimental"]["clash_api"]["default_mode"], "Global");
        let outbounds = parsed["outbounds"].as_array().unwrap();
        assert!(outbounds.iter().all(|ob| ob["tag"] != "GLOBAL"));

        let rules = parsed["route"]["rules"].as_array().unwrap();
        assert_eq!(rules.len(), 3); // Direct, Global, and the "rule" mode registration rule
        assert_eq!(rules[0]["clash_mode"], "Direct");
        assert_eq!(rules[1]["clash_mode"], "Global");
        assert_eq!(rules[2]["type"], "logical");
        assert_eq!(rules[2]["rules"][1]["clash_mode"], "Direct");
    }

    #[test]
    fn persists_and_loads_proxy_settings_via_settings_manager() {
        let tmp_dir = std::env::temp_dir().join(format!(
            "singland-proxy-settings-test-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let mgr = SettingsManager::new(&tmp_dir).unwrap();
        assert_eq!(load_proxy_settings(&mgr), ProxySettings::default());

        let custom = ProxySettings {
            mode: "global".to_string(),
            port: 10808,
            allow_lan: true,
            system_proxy: true,
            system_proxy_bypass: vec!["*.corp.internal".to_string(), "100.64.*".to_string()],
            tun: TunSettings {
                enabled: true,
                stack: "system".to_string(),
                strict_route: false,
                mtu: 1500,
            },
        };
        persist_proxy_settings(&mgr, &custom).unwrap();
        assert_eq!(load_proxy_settings(&mgr), custom);

        // Reload from disk to verify persistence across restarts.
        let reloaded = SettingsManager::new(&tmp_dir).unwrap();
        assert_eq!(load_proxy_settings(&reloaded), custom);

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn enables_find_process_by_default_and_respects_explicit_false() {
        let settings = ProxySettings::default();

        let without_flag = r#"{
            "outbounds": [{ "type": "direct", "tag": "direct" }],
            "route": { "rules": [] }
        }"#;
        let mut parsed: Value = serde_json::from_str(without_flag).unwrap();
        apply_proxy_settings_to_value(&mut parsed, &settings).unwrap();
        assert_eq!(parsed["route"]["find_process"], Value::Bool(true));

        let explicit_false = r#"{
            "outbounds": [{ "type": "direct", "tag": "direct" }],
            "route": { "find_process": false, "rules": [] }
        }"#;
        let mut parsed_false: Value = serde_json::from_str(explicit_false).unwrap();
        apply_proxy_settings_to_value(&mut parsed_false, &settings).unwrap();
        assert_eq!(parsed_false["route"]["find_process"], Value::Bool(false));
    }

    #[test]
    fn generated_configs_pass_bundled_singbox_check_if_available() {
        let singbox_bin = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../resources/sing-box")
            .join(if cfg!(windows) { "sing-box.exe" } else { "sing-box" });
        if !singbox_bin.is_file() {
            return;
        }

        let tmp_dir = std::env::temp_dir().join(format!(
            "singland-singbox-check-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&tmp_dir).unwrap();

        let base_profile = r#"{
            "inbounds": [
                { "type": "tun", "tag": "tun-in", "address": ["172.19.0.1/30"], "auto_route": true }
            ],
            "outbounds": [
                { "type": "selector", "tag": "Proxy", "outbounds": ["direct"] },
                { "type": "direct", "tag": "direct" }
            ],
            "route": {
                "rules": [
                    { "action": "sniff" },
                    { "protocol": "dns", "action": "hijack-dns" }
                ],
                "final": "Proxy"
            }
        }"#;

        let scenarios = [
            ProxySettings::default(),
            ProxySettings {
                mode: "global".to_string(),
                port: 10809,
                allow_lan: true,
                system_proxy: true,
                system_proxy_bypass: Vec::new(),
                tun: TunSettings {
                    enabled: true,
                    stack: "mixed".to_string(),
                    strict_route: true,
                    mtu: 9000,
                },
            },
            ProxySettings {
                mode: "direct".to_string(),
                port: 7891,
                allow_lan: false,
                system_proxy: false,
                system_proxy_bypass: Vec::new(),
                tun: TunSettings {
                    enabled: true,
                    stack: "gvisor".to_string(),
                    strict_route: false,
                    mtu: 1500,
                },
            },
        ];

        for (idx, scenario) in scenarios.iter().enumerate() {
            let mut root: Value = serde_json::from_str(base_profile).unwrap();
            apply_proxy_settings_to_value(&mut root, scenario).unwrap();
            let applied = serde_json::to_string_pretty(&root).unwrap();
            let cfg_path = tmp_dir.join(format!("scenario-{idx}.json"));
            std::fs::write(&cfg_path, applied).unwrap();

            let output = std::process::Command::new(&singbox_bin)
                .args(["check", "-c", cfg_path.to_str().unwrap()])
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "sing-box check failed for scenario {idx}: {}",
                String::from_utf8_lossy(&output.stderr)
            );
        }

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }
}
