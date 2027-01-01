#[allow(unused_imports)]
use super::*;

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn parses_standard_singbox_logs() {
        let line1 = "+0800 2023-03-11 23:08:57 INFO sing-box started (0.99s)";
        let parsed1 = parse_singbox_log_line(line1);
        assert_eq!(parsed1.level, "INFO");
        assert_eq!(parsed1.time, "2023-03-11 23:08:57");
        assert_eq!(parsed1.message, "sing-box started (0.99s)");

        let line2 = "+0800 2023-03-11 23:08:57 INFO [417259650] inbound/tun[tun-sing-box]: inbound packet connection";
        let parsed2 = parse_singbox_log_line(line2);
        assert_eq!(parsed2.level, "INFO");
        assert_eq!(parsed2.time, "2023-03-11 23:08:57");
        assert_eq!(
            parsed2.message,
            "inbound/tun[tun-sing-box]: inbound packet connection"
        );

        let line3 = "FATAL[0000] decode config: json: unknown field \"encrypted\"";
        let parsed3 = parse_singbox_log_line(line3);
        assert_eq!(parsed3.level, "FATAL");
        assert_eq!(
            parsed3.message,
            "decode config: json: unknown field \"encrypted\""
        );
    }

    #[test]
    fn parses_external_controller_addresses() {
        assert_eq!(
            parse_external_controller("127.0.0.1:9090").unwrap(),
            "http://127.0.0.1:9090"
        );
        assert_eq!(
            parse_external_controller(":9090").unwrap(),
            "http://127.0.0.1:9090"
        );
        assert_eq!(
            parse_external_controller("0.0.0.0:9090").unwrap(),
            "http://127.0.0.1:9090"
        );
        assert_eq!(
            parse_external_controller("[::]:9090").unwrap(),
            "http://127.0.0.1:9090"
        );
        assert_eq!(
            parse_external_controller("[::1]:9090").unwrap(),
            "http://[::1]:9090"
        );
        assert_eq!(
            parse_external_controller("localhost:9090").unwrap(),
            "http://localhost:9090"
        );
        assert_eq!(
            parse_external_controller("https://127.0.0.1:9443/").unwrap(),
            "https://127.0.0.1:9443"
        );
    }

    #[test]
    fn prepares_runtime_config_with_and_without_clash_api() {
        let tmp_dir = std::env::temp_dir().join(format!(
            "singland-test-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&tmp_dir).unwrap();

        let with_api_json = r#"{
            "experimental": {
                "clash_api": { "external_controller": "0.0.0.0:9099", "secret": "s3cr3t" },
                "cache_file": { "enabled": true }
            },
            "outbounds": []
        }"#;

        let (cfg_path, ep) = prepare_runtime_config_json(with_api_json, &tmp_dir).unwrap();
        assert!(cfg_path.exists());
        let ep = ep.expect("endpoint present");
        assert_eq!(ep.base_url, "http://127.0.0.1:9099");
        assert_eq!(ep.secret.as_deref(), Some("s3cr3t"));
        assert!(ep.cache_file_enabled);

        let (runtime_path, ep2) =
            prepare_runtime_config_json(r#"{"outbounds": []}"#, &tmp_dir).unwrap();
        assert!(runtime_path.exists());
        let ep2 = ep2.expect("injected endpoint present");
        assert!(ep2.base_url.starts_with("http://127.0.0.1:"));
        assert!(ep2.secret.as_deref().is_some_and(|s| s.len() == 64));
        assert!(!ep2.cache_file_enabled);

        let injected: Value =
            serde_json::from_str(&fs::read_to_string(&runtime_path).unwrap()).unwrap();
        assert!(injected["experimental"]["clash_api"]["external_controller"]
            .as_str()
            .unwrap()
            .starts_with("127.0.0.1:"));

        let _ = fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn detects_singbox_ready_log_messages() {
        assert!(is_singbox_ready_log("sing-box started (0.42s)"));
        assert!(is_singbox_ready_log(
            "clash-api: restful api listening at 127.0.0.1:9090"
        ));
        assert!(!is_singbox_ready_log("inbound/mixed[mixed-in]: tcp server started"));
        assert!(!is_singbox_ready_log("decode config: invalid json"));
    }
}
