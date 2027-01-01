#[allow(unused_imports)]
use super::*;

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn generates_and_verifies_secrets_in_constant_time() {
        let s1 = generate_secure_secret().unwrap();
        let s2 = generate_secure_secret().unwrap();
        assert_eq!(s1.len(), TOKEN_HEX_LEN);
        assert_ne!(s1, s2);
        assert!(verify_secret_constant_time(&s1, &s1));
        assert!(!verify_secret_constant_time(&s1, &s2));
        assert!(!verify_secret_constant_time(&s1, "short"));
        assert!(!verify_secret_constant_time("", ""));
    }

    #[test]
    fn detects_privileged_inbounds() {
        let tun_cfg = r#"{"inbounds":[{"type":"tun","interface_name":"singtun0"}]}"#;
        let res = inspect_config_privileges(tun_cfg);
        assert!(res.required);
        assert_eq!(res.reasons, vec!["tun_inbound"]);

        let mixed_cfg = r#"{"inbounds":[{"type":"mixed","listen_port":7890}]}"#;
        let res2 = inspect_config_privileges(mixed_cfg);
        assert!(!res2.required);
        assert!(res2.reasons.is_empty());

        let tproxy_cfg = r#"{"inbounds":[{"type":"redirect"},{"type":"tproxy"}]}"#;
        let res3 = inspect_config_privileges(tproxy_cfg);
        assert!(res3.required);
        assert_eq!(res3.reasons, vec!["redirect_inbound", "tproxy_inbound"]);
    }

    #[test]
    fn detects_privileged_endpoints() {
        let userspace_cfg = r#"{
            "endpoints": [
                {"type": "wireguard", "tag": "wg-u", "system": false},
                {"type": "tailscale", "tag": "ts-u", "system_interface": false}
            ]
        }"#;
        let res = inspect_config_privileges(userspace_cfg);
        assert!(!res.required);
        assert!(res.reasons.is_empty());

        let system_cfg = r#"{
            "endpoints": [
                {"type": "wireguard", "tag": "wg-s", "system": true},
                {"type": "tailscale", "tag": "ts-s", "system_interface": true}
            ]
        }"#;
        let res2 = inspect_config_privileges(system_cfg);
        assert!(res2.required);
        assert_eq!(
            res2.reasons,
            vec!["wireguard_system_endpoint", "tailscale_system_interface"]
        );
    }

    #[test]
    fn validates_windows_sids() {
        assert!(is_valid_windows_sid("S-1-5-21-3623811015-3361044348-30300820-1013"));
        assert!(is_valid_windows_sid("S-1-5-18"));
        assert!(!is_valid_windows_sid("S-1-5-21)(A;;GA;;;WD"));
        assert!(!is_valid_windows_sid(""));
        assert!(!is_valid_windows_sid("invalid"));
    }

    #[test]
    fn prepares_runtime_config_json_safely() {
        let tmp_dir = std::env::temp_dir().join(format!(
            "singland-proto-test-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&tmp_dir).unwrap();

        let (path, info) =
            prepare_runtime_config_json(r#"{"outbounds":[]}"#, &tmp_dir).unwrap();
        assert!(path.exists());
        let written = fs::read_to_string(&path).unwrap();
        assert!(
            !written.contains('\n'),
            "runtime-config.json should be serialized compactly for faster startup"
        );
        let info = info.expect("clash api injected");
        assert!(info.base_url.starts_with("http://127.0.0.1:"));
        assert_eq!(info.secret.as_deref().map(str::len), Some(TOKEN_HEX_LEN));

        assert!(prepare_runtime_config_json("not json", &tmp_dir).is_err());
        assert!(prepare_runtime_config_json("[1,2,3]", &tmp_dir).is_err());

        let _ = fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn validates_syncs_and_fingerprints_geoip_dir() {
        assert!(is_safe_geoip_filename("geoip-cn.srs"));
        assert!(is_safe_geoip_filename("geoip-us.srs"));
        assert!(!is_safe_geoip_filename("../geoip-cn.srs"));
        assert!(!is_safe_geoip_filename("geoip-cn.db"));
        assert!(!is_safe_geoip_filename("geosite-cn.srs"));
        assert!(!is_safe_geoip_filename("geoip-.srs"));

        let base = std::env::temp_dir().join(format!(
            "singland-geoip-test-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let src = base.join("src");
        let dst = base.join("dst");
        fs::create_dir_all(&src).unwrap();
        fs::write(src.join("geoip-cn.srs"), b"cn-v1").unwrap();
        fs::write(src.join("geoip-us.srs"), b"us-v1").unwrap();
        fs::write(src.join("ignored.txt"), b"nope").unwrap();

        let count = sync_geoip_dir(&src, &dst).unwrap();
        assert_eq!(count, 2);
        assert!(dst.join("geoip-cn.srs").is_file());
        assert!(dst.join("geoip-us.srs").is_file());
        assert!(!dst.join("ignored.txt").exists());
        assert_eq!(geoip_dir_fingerprint(&src), geoip_dir_fingerprint(&dst));

        // Remove geoip-us from src and update geoip-cn; stale dst file must be cleaned up.
        fs::remove_file(src.join("geoip-us.srs")).unwrap();
        fs::write(src.join("geoip-cn.srs"), b"cn-v2").unwrap();
        let prev_fp = geoip_dir_fingerprint(&dst);
        let count2 = sync_geoip_dir(&src, &dst).unwrap();
        assert_eq!(count2, 1);
        assert!(!dst.join("geoip-us.srs").exists());
        assert_ne!(prev_fp, geoip_dir_fingerprint(&dst));
        assert_eq!(geoip_dir_fingerprint(&src), geoip_dir_fingerprint(&dst));

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn injects_builtin_geoip_rule_sets_into_runtime_config() {
        let runtime_dir = std::env::temp_dir().join(format!(
            "singland-geoip-cfg-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let geoip_dir = runtime_dir.join(GEOIP_DIR_NAME);
        fs::create_dir_all(&geoip_dir).unwrap();
        fs::write(geoip_dir.join("geoip-cn.srs"), b"dummy-cn").unwrap();
        fs::write(geoip_dir.join("geoip-jp.srs"), b"dummy-jp").unwrap();

        let raw = r#"{
            "outbounds": [],
            "route": {
                "rule_set": [
                    {
                        "type": "remote",
                        "tag": "geoip-cn",
                        "format": "binary",
                        "url": "https://raw.githubusercontent.com/SagerNet/sing-geoip/rule-set/geoip-cn.srs"
                    },
                    {
                        "type": "remote",
                        "tag": "custom-jp",
                        "format": "binary",
                        "url": "https://example.com/rules/geoip-jp.srs?v=1",
                        "initial_path": "custom/jp.srs"
                    },
                    {
                        "type": "local",
                        "tag": "local-cn",
                        "format": "binary",
                        "path": "geoip-cn.srs"
                    },
                    {
                        "type": "remote",
                        "tag": "geoip-missing",
                        "format": "binary",
                        "url": "https://example.com/geoip-missing.srs"
                    }
                ]
            }
        }"#;

        let (cfg_path, _) = prepare_runtime_config_json(raw, &runtime_dir).unwrap();
        let parsed: Value = serde_json::from_str(&fs::read_to_string(&cfg_path).unwrap()).unwrap();
        let rule_sets = parsed["route"]["rule_set"].as_array().unwrap();

        assert_eq!(rule_sets[0]["initial_path"].as_str(), Some("geoip/geoip-cn.srs"));
        // Explicit initial_path must be preserved untouched.
        assert_eq!(rule_sets[1]["initial_path"].as_str(), Some("custom/jp.srs"));
        // Bare local filename resolves into bundled geoip/ directory.
        assert_eq!(rule_sets[2]["path"].as_str(), Some("geoip/geoip-cn.srs"));
        // Missing bundled file leaves remote rule-set unmodified.
        assert!(rule_sets[3].get("initial_path").is_none());

        let _ = fs::remove_dir_all(&runtime_dir);
    }

    #[test]
    fn validates_syncs_and_injects_builtin_geosite_rule_sets() {
        assert!(is_safe_geosite_filename("geosite-cn.srs"));
        assert!(is_safe_geosite_filename("geosite-geolocation-!cn.srs"));
        assert!(is_safe_geosite_filename("geosite-apple@cn.srs"));
        assert!(!is_safe_geosite_filename("../geosite-cn.srs"));
        assert!(!is_safe_geosite_filename("geoip-cn.srs"));
        assert!(!is_safe_geosite_filename("geosite-.srs"));

        let base = std::env::temp_dir().join(format!(
            "singland-geosite-test-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let src = base.join("src");
        let runtime_dir = base.join("runtime");
        let geosite_dir = runtime_dir.join(GEOSITE_DIR_NAME);
        fs::create_dir_all(&src).unwrap();
        fs::write(src.join("geosite-cn.srs"), b"site-cn").unwrap();
        fs::write(src.join("geosite-geolocation-!cn.srs"), b"site-not-cn").unwrap();
        fs::write(src.join("geosite-apple@cn.srs"), b"site-apple-cn").unwrap();
        fs::write(src.join("ignored.txt"), b"nope").unwrap();

        let count = sync_geosite_dir(&src, &geosite_dir).unwrap();
        assert_eq!(count, 3);
        assert_eq!(geosite_dir_fingerprint(&src), geosite_dir_fingerprint(&geosite_dir));

        let raw = r#"{
            "outbounds": [],
            "route": {
                "rule_set": [
                    {
                        "type": "remote",
                        "tag": "geosite-cn",
                        "format": "binary",
                        "url": "https://raw.githubusercontent.com/SagerNet/sing-geosite/rule-set/geosite-cn.srs"
                    },
                    {
                        "type": "remote",
                        "tag": "non-cn",
                        "format": "binary",
                        "url": "https://raw.githubusercontent.com/SagerNet/sing-geosite/rule-set/geosite-geolocation-%21cn.srs"
                    },
                    {
                        "type": "local",
                        "tag": "apple-cn",
                        "format": "binary",
                        "path": "geosite-apple@cn.srs"
                    },
                    {
                        "type": "remote",
                        "tag": "geosite-unknown",
                        "format": "binary",
                        "url": "https://example.com/geosite-unknown.srs"
                    }
                ]
            }
        }"#;

        let (cfg_path, _) = prepare_runtime_config_json(raw, &runtime_dir).unwrap();
        let parsed: Value = serde_json::from_str(&fs::read_to_string(&cfg_path).unwrap()).unwrap();
        let rule_sets = parsed["route"]["rule_set"].as_array().unwrap();

        assert_eq!(
            rule_sets[0]["initial_path"].as_str(),
            Some("geosite/geosite-cn.srs")
        );
        assert_eq!(
            rule_sets[1]["initial_path"].as_str(),
            Some("geosite/geosite-geolocation-!cn.srs")
        );
        assert_eq!(
            rule_sets[2]["path"].as_str(),
            Some("geosite/geosite-apple@cn.srs")
        );
        assert!(rule_sets[3].get("initial_path").is_none());

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn validates_inspects_and_clears_cache_files_safely() {
        assert!(is_safe_cache_relative_path("cache.db"));
        assert!(is_safe_cache_relative_path("sub/my_cache-1.db"));
        assert!(!is_safe_cache_relative_path(""));
        assert!(!is_safe_cache_relative_path("../cache.db"));
        assert!(!is_safe_cache_relative_path("/etc/cache.db"));
        assert!(!is_safe_cache_relative_path(r"C:\cache.db"));
        assert!(!is_safe_cache_relative_path("sub\\cache.db"));
        assert!(!is_safe_cache_relative_path("runtime-config.json"));
        assert!(!is_safe_cache_relative_path(".db"));

        let runtime_dir = std::env::temp_dir().join(format!(
            "singland-cache-sec-test-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&runtime_dir).unwrap();

        let empty = inspect_cache_file(&runtime_dir, None).unwrap();
        assert!(!empty.exists);
        assert_eq!(empty.size_bytes, 0);

        fs::write(runtime_dir.join("cache.db"), b"1234567890").unwrap();
        fs::write(runtime_dir.join("cache.db-wal"), b"abcd").unwrap();

        let info = inspect_cache_file(&runtime_dir, None).unwrap();
        assert!(info.exists);
        assert_eq!(info.size_bytes, 14);
        assert!(info.modified_ms.is_some());

        let stats = clear_cache_file(&runtime_dir, None).unwrap();
        assert_eq!(stats.removed_files, 2);
        assert_eq!(stats.removed_bytes, 14);
        assert!(!runtime_dir.join("cache.db").exists());
        assert!(!runtime_dir.join("cache.db-wal").exists());

        // Second clear is idempotent
        let stats2 = clear_cache_file(&runtime_dir, None).unwrap();
        assert_eq!(stats2.removed_files, 0);
        assert_eq!(stats2.removed_bytes, 0);

        // Unsafe path rejected
        assert!(clear_cache_file(&runtime_dir, Some("../evil.db")).is_err());

        let _ = fs::remove_dir_all(&runtime_dir);
    }
}
