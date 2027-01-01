#[allow(unused_imports)]
use super::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_supported_dns_upstream_urls() {
        let doh = parse_dns_upstream_url("https://1.1.1.1/dns-query").unwrap();
        assert_eq!(doh.server_type, "https");
        assert_eq!(doh.server, "1.1.1.1");
        assert_eq!(doh.server_port, None);
        assert_eq!(doh.path.as_deref(), Some("/dns-query"));
        assert!(doh.is_ip);

        let doh_domain = parse_dns_upstream_url("https://dns.google:8443/custom-query").unwrap();
        assert_eq!(doh_domain.server_type, "https");
        assert_eq!(doh_domain.server, "dns.google");
        assert_eq!(doh_domain.server_port, Some(8443));
        assert_eq!(doh_domain.path.as_deref(), Some("/custom-query"));
        assert!(!doh_domain.is_ip);

        let dot = parse_dns_upstream_url("tls://8.8.8.8:853").unwrap();
        assert_eq!(dot.server_type, "tls");
        assert_eq!(dot.server, "8.8.8.8");
        assert_eq!(dot.server_port, None); // 853 is default for tls
        assert!(dot.is_ip);

        let doq = parse_dns_upstream_url("quic://dns.adguard-dns.com:8853").unwrap();
        assert_eq!(doq.server_type, "quic");
        assert_eq!(doq.server, "dns.adguard-dns.com");
        assert_eq!(doq.server_port, Some(8853));
        assert!(!doq.is_ip);

        let h3 = parse_dns_upstream_url("h3://dns.alidns.com/dns-query").unwrap();
        assert_eq!(h3.server_type, "h3");
        assert_eq!(h3.server, "dns.alidns.com");
        assert_eq!(h3.path.as_deref(), Some("/dns-query"));

        assert!(parse_dns_upstream_url("").is_err());
        assert!(parse_dns_upstream_url("1.1.1.1").is_err());
        assert!(parse_dns_upstream_url("ftp://1.1.1.1").is_err());
        assert!(parse_dns_upstream_url("tls://8.8.8.8/dns-query").is_err());
        assert!(parse_dns_upstream_url("https://user:pass@1.1.1.1/dns-query").is_err());
    }

    #[test]
    fn overrides_remote_and_direct_upstreams_preserving_tags_detour_and_bootstrap() {
        let base = r#"{
            "dns": {
                "servers": [
                    { "type": "udp", "tag": "dns-bootstrap", "server": "223.5.5.5" },
                    { "type": "https", "tag": "dns-direct", "server": "dns.alidns.com", "path": "/dns-query", "domain_resolver": "dns-bootstrap" },
                    { "type": "https", "tag": "dns-remote", "server": "1.1.1.1", "path": "/dns-query", "detour": "Proxy" }
                ],
                "rules": [
                    { "rule_set": ["geosite-cn"], "server": "dns-direct" }
                ],
                "final": "dns-remote",
                "strategy": "prefer_ipv4"
            },
            "outbounds": [
                { "type": "selector", "tag": "Proxy", "outbounds": ["direct"] },
                { "type": "direct", "tag": "direct" }
            ],
            "route": {
                "default_domain_resolver": "dns-bootstrap",
                "final": "Proxy"
            }
        }"#;

        let settings = DnsSettings {
            custom_upstream_enabled: true,
            remote_server: "tls://dns.google:853".to_string(),
            direct_server: "https://doh.pub/dns-query".to_string(),
            ..DnsSettings::default()
        };

        let mut parsed: Value = serde_json::from_str(base).unwrap();
        apply_dns_settings_to_value(&mut parsed, &settings).unwrap();
        let servers = parsed["dns"]["servers"].as_array().unwrap();

        // Bootstrap untouched
        assert_eq!(servers[0]["tag"], "dns-bootstrap");
        assert_eq!(servers[0]["server"], "223.5.5.5");

        // Direct replaced in-place with doh.pub and bootstrap domain_resolver
        assert_eq!(servers[1]["tag"], "dns-direct");
        assert_eq!(servers[1]["type"], "https");
        assert_eq!(servers[1]["server"], "doh.pub");
        assert_eq!(servers[1]["path"], "/dns-query");
        assert_eq!(servers[1]["domain_resolver"], "dns-bootstrap");
        assert!(servers[1].get("detour").is_none());

        // Remote replaced in-place preserving tag & detour
        assert_eq!(servers[2]["tag"], "dns-remote");
        assert_eq!(servers[2]["type"], "tls");
        assert_eq!(servers[2]["server"], "dns.google");
        assert_eq!(servers[2]["detour"], "Proxy");
        assert_eq!(servers[2]["domain_resolver"], "dns-bootstrap");
        assert!(servers[2].get("path").is_none());
    }

    #[test]
    fn injects_local_bootstrap_when_overriding_only_server_with_domain_doh() {
        let base = r#"{
            "dns": {
                "servers": [
                    { "type": "udp", "tag": "main-dns", "server": "8.8.8.8" }
                ],
                "final": "main-dns"
            },
            "outbounds": [{ "type": "direct", "tag": "direct" }]
        }"#;

        let settings = DnsSettings {
            custom_upstream_enabled: true,
            remote_server: "https://dns.quad9.net/dns-query".to_string(),
            ..DnsSettings::default()
        };

        let mut parsed: Value = serde_json::from_str(base).unwrap();
        apply_dns_settings_to_value(&mut parsed, &settings).unwrap();
        let servers = parsed["dns"]["servers"].as_array().unwrap();
        assert_eq!(servers.len(), 2);
        assert_eq!(servers[0]["tag"], "main-dns");
        assert_eq!(servers[0]["type"], "https");
        assert_eq!(servers[0]["server"], "dns.quad9.net");
        assert_eq!(servers[0]["domain_resolver"], "singland-dns-bootstrap");
        assert_eq!(servers[1]["tag"], "singland-dns-bootstrap");
        assert_eq!(servers[1]["type"], "local");
    }

    #[test]
    fn forces_ipv4_only_and_disables_cache_and_fakeip_ipv6() {
        let base = r#"{
            "dns": {
                "strategy": "prefer_ipv6",
                "servers": [
                    { "type": "https", "tag": "remote", "server": "1.1.1.1" },
                    { "type": "fakeip", "tag": "fakeip", "inet4_range": "198.18.0.0/15", "inet6_range": "fc00::/18" }
                ],
                "rules": [
                    { "domain_suffix": ["example.com"], "server": "remote", "strategy": "prefer_ipv6" },
                    { "query_type": ["A", "AAAA"], "server": "fakeip" }
                ],
                "final": "remote"
            },
            "route": {
                "default_domain_resolver": { "server": "remote", "strategy": "prefer_ipv4" }
            }
        }"#;

        let settings = DnsSettings {
            disable_ipv6: true,
            disable_cache: true,
            ..DnsSettings::default()
        };

        let mut parsed: Value = serde_json::from_str(base).unwrap();
        apply_dns_settings_to_value(&mut parsed, &settings).unwrap();
        assert_eq!(parsed["dns"]["strategy"], "ipv4_only");
        assert_eq!(parsed["dns"]["disable_cache"], true);
        assert_eq!(parsed["route"]["default_domain_resolver"]["strategy"], "ipv4_only");

        let servers = parsed["dns"]["servers"].as_array().unwrap();
        assert!(servers[1].get("inet6_range").is_none());
        assert_eq!(servers[1]["inet4_range"], "198.18.0.0/15");

        let rules = parsed["dns"]["rules"].as_array().unwrap();
        assert_eq!(rules[0]["strategy"], "ipv4_only");
        assert_eq!(rules[1]["query_type"], json!(["A"]));
    }

    #[test]
    fn toggles_fakeip_enabled_and_disabled_cleanly() {
        let without_fakeip = r#"{
            "dns": {
                "servers": [
                    { "type": "https", "tag": "dns-direct", "server": "223.5.5.5" },
                    { "type": "https", "tag": "dns-remote", "server": "1.1.1.1", "detour": "Proxy" }
                ],
                "rules": [
                    { "domain_suffix": ["cn"], "server": "dns-direct" }
                ],
                "final": "dns-remote"
            },
            "outbounds": [
                { "type": "selector", "tag": "Proxy", "outbounds": ["direct"] },
                { "type": "direct", "tag": "direct" }
            ],
            "route": { "rules": [] }
        }"#;

        // 1. Force enable FakeIP
        let mut parsed_en: Value = serde_json::from_str(without_fakeip).unwrap();
        apply_dns_settings_to_value(
            &mut parsed_en,
            &DnsSettings {
                fakeip_mode: "enabled".to_string(),
                ..DnsSettings::default()
            },
        )
        .unwrap();
        assert_eq!(parsed_en["dns"]["independent_cache"], true);
        assert!(parsed_en["dns"]["servers"]
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s["type"] == "fakeip" && s["tag"] == "singland-fakeip"));
        let dns_rules = parsed_en["dns"]["rules"].as_array().unwrap();
        assert_eq!(dns_rules[0]["server"], "dns-direct");
        assert_eq!(dns_rules[1]["server"], "singland-fakeip");
        assert_eq!(dns_rules[1]["query_type"], json!(["A", "AAAA"]));
        assert_eq!(parsed_en["route"]["rules"][0]["action"], "sniff");
        assert_eq!(parsed_en["experimental"]["cache_file"]["enabled"], true);
        assert_eq!(parsed_en["experimental"]["cache_file"]["store_fakeip"], true);

        // 2. Force disable FakeIP on that config
        let mut parsed_dis = parsed_en.clone();
        apply_dns_settings_to_value(
            &mut parsed_dis,
            &DnsSettings {
                fakeip_mode: "disabled".to_string(),
                ..DnsSettings::default()
            },
        )
        .unwrap();
        assert!(parsed_dis["dns"]["servers"]
            .as_array()
            .unwrap()
            .iter()
            .all(|s| s["type"] != "fakeip"));
        assert_eq!(parsed_dis["dns"]["rules"].as_array().unwrap().len(), 1);
        assert_eq!(parsed_dis["experimental"]["cache_file"]["store_fakeip"], false);
    }

    #[test]
    fn builds_overview_with_overridden_badges_and_cache_totals() {
        let baseline = r#"{
            "dns": {
                "servers": [
                    { "type": "https", "tag": "dns-remote", "server": "1.1.1.1", "detour": "Proxy" }
                ],
                "final": "dns-remote"
            },
            "experimental": { "cache_file": { "enabled": true, "store_fakeip": true } }
        }"#;
        let mut effective_val: Value = serde_json::from_str(baseline).unwrap();
        apply_dns_settings_to_value(
            &mut effective_val,
            &DnsSettings {
                disable_ipv6: true,
                fakeip_mode: "enabled".to_string(),
                custom_upstream_enabled: true,
                remote_server: "tls://8.8.8.8:853".to_string(),
                ..DnsSettings::default()
            },
        )
        .unwrap();
        let effective = serde_json::to_string_pretty(&effective_val).unwrap();

        let overview = build_overview_from_configs(
            Some(baseline),
            Some(&effective),
            "running".to_string(),
            "direct".to_string(),
            CacheFileMetadata {
                exists: true,
                size_bytes: 1024,
                modified_ms: Some(1000),
            },
            CacheFileMetadata {
                exists: true,
                size_bytes: 2048,
                modified_ms: Some(2000),
            },
        );

        assert_eq!(overview.effective_strategy, "ipv4_only");
        assert!(overview.fakeip.enabled);
        assert!(overview.fakeip.can_flush);
        assert_eq!(overview.fakeip.inet4_range, "198.18.0.0/15");
        assert!(overview.fakeip.inet6_range.is_empty());
        assert_eq!(overview.cache_file.size_bytes, 3072);
        assert_eq!(overview.cache_file.modified_ms, Some(2000));
        assert!(overview
            .servers
            .iter()
            .any(|s| s.tag == "dns-remote" && s.overridden && s.address == "tls://8.8.8.8"));
    }

    #[test]
    fn persists_and_loads_dns_settings() {
        let tmp_dir = std::env::temp_dir().join(format!(
            "singland-dns-settings-test-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let mgr = SettingsManager::new(&tmp_dir).unwrap();
        assert_eq!(load_dns_settings(&mgr), DnsSettings::default());

        let custom = DnsSettings {
            disable_ipv6: true,
            disable_cache: true,
            fakeip_mode: "disabled".to_string(),
            custom_upstream_enabled: true,
            remote_server: "https://1.1.1.1/dns-query".to_string(),
            direct_server: "https://dns.alidns.com/dns-query".to_string(),
        };
        persist_dns_settings(&mgr, &custom).unwrap();
        assert_eq!(load_dns_settings(&mgr), custom);

        let reloaded = SettingsManager::new(&tmp_dir).unwrap();
        assert_eq!(load_dns_settings(&reloaded), custom);

        let _ = fs::remove_dir_all(&tmp_dir);
    }
}
