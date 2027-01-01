#[allow(unused_imports)]
use super::*;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::endpoints::{apply_endpoints_to_value, ManagedEndpoint, TailscaleEndpointConfig};

    fn sample_hosts() -> Vec<CustomHostEntry> {
        vec![
            CustomHostEntry {
                id: "h1".to_string(),
                enabled: true,
                domain: "GitLab.Corp.Local.".to_string(),
                ips: vec!["100.64.0.12".to_string()],
                remark: "Office GitLab".to_string(),
            },
            CustomHostEntry {
                id: "h2".to_string(),
                enabled: true,
                domain: "db.internal".to_string(),
                ips: vec!["10.10.0.5".to_string(), "fd42::5".to_string()],
                remark: String::new(),
            },
            CustomHostEntry {
                id: "h3".to_string(),
                enabled: false,
                domain: "disabled.internal".to_string(),
                ips: vec!["10.10.0.99".to_string()],
                remark: String::new(),
            },
        ]
    }

    #[test]
    fn normalizes_and_validates_custom_host_entries() {
        assert_eq!(
            normalize_host_domain("  API.Dev.Local. ").unwrap(),
            "api.dev.local"
        );
        assert!(normalize_host_domain("*.dev.local").is_err());
        assert!(normalize_host_domain("http://dev.local").is_err());
        assert!(normalize_host_domain("100.64.0.12").is_err());
        assert!(normalize_host_domain("bad host").is_err());

        let ips = normalize_host_ips(&["100.64.0.12, fd7a::12, 100.64.0.12".to_string()]).unwrap();
        assert_eq!(ips, vec!["100.64.0.12", "fd7a::12"]);
        assert!(normalize_host_ips(&["not-an-ip".to_string()]).is_err());
    }

    #[test]
    fn parses_standard_etc_hosts_text_and_merges_duplicate_domains() {
        let text = r#"
# Company Tailnet
100.64.0.12   gitlab.corp.local git.corp.local  # GitLab Server
fd7a:115c:a1e0::12  gitlab.corp.local
10.10.0.5     db.internal
"#;
        let parsed = parse_hosts_text_entries(text).expect("parse hosts text");
        assert_eq!(parsed.len(), 3);
        assert_eq!(parsed[0].domain, "gitlab.corp.local");
        assert_eq!(parsed[0].ips, vec!["100.64.0.12", "fd7a:115c:a1e0::12"]);
        assert_eq!(parsed[0].remark, "GitLab Server");
        assert_eq!(parsed[1].domain, "git.corp.local");
        assert_eq!(parsed[1].ips, vec!["100.64.0.12"]);
        assert_eq!(parsed[2].domain, "db.internal");
        assert_eq!(parsed[2].ips, vec!["10.10.0.5"]);
    }

    #[test]
    fn injects_custom_hosts_ahead_of_magicdns_fakeip_and_endpoint_routes() {
        let base = r#"{
            "dns": {
                "servers": [
                    { "type": "https", "tag": "remote", "server": "1.1.1.1" },
                    { "type": "fakeip", "tag": "fakeip", "inet4_range": "198.18.0.0/15" }
                ],
                "rules": [
                    { "query_type": ["A", "AAAA"], "server": "fakeip" }
                ],
                "final": "remote"
            },
            "outbounds": [{ "type": "direct", "tag": "direct" }],
            "route": {
                "rules": [
                    { "action": "sniff" },
                    { "protocol": "dns", "action": "hijack-dns" },
                    { "clash_mode": "global", "outbound": "direct" }
                ],
                "final": "direct"
            }
        }"#;

        let ts = ManagedEndpoint {
            id: "ep-ts-1".to_string(),
            enabled: true,
            tag: "ts-home".to_string(),
            endpoint_type: "tailscale".to_string(),
            remark: String::new(),
            detour: String::new(),
            auto_route: true,
            route_cidrs: vec!["100.64.0.0/10".to_string()],
            tailscale: Some(TailscaleEndpointConfig::default()),
            wireguard: None,
        };

        let mut root: Value = serde_json::from_str(base).unwrap();
        apply_endpoints_to_value(&mut root, &[ts]).unwrap();
        apply_custom_hosts_to_value(&mut root, &sample_hosts()).unwrap();

        let servers = root["dns"]["servers"].as_array().unwrap();
        let hosts_srv = servers
            .iter()
            .find(|s| s["tag"] == CUSTOM_HOSTS_DNS_TAG)
            .expect("hosts server injected");
        assert_eq!(hosts_srv["type"], "hosts");
        assert_eq!(hosts_srv["predefined"]["gitlab.corp.local"], "100.64.0.12");
        assert_eq!(
            hosts_srv["predefined"]["db.internal"],
            json!(["10.10.0.5", "fd42::5"])
        );
        assert!(hosts_srv["predefined"].get("disabled.internal").is_none());

        // Custom hosts DNS rule must be index 0 (ahead of MagicDNS and FakeIP).
        let dns_rules = root["dns"]["rules"].as_array().unwrap();
        assert_eq!(dns_rules[0]["server"], CUSTOM_HOSTS_DNS_TAG);
        assert_eq!(dns_rules[1]["domain_suffix"][0], ".ts.net");
        assert_eq!(dns_rules[2]["server"], "fakeip");

        // Route resolve rule must sit right after sniff & hijack-dns, and ahead of endpoint auto_route.
        let route_rules = root["route"]["rules"].as_array().unwrap();
        assert_eq!(route_rules[0]["action"], "sniff");
        assert_eq!(route_rules[1]["action"], "hijack-dns");
        assert_eq!(route_rules[2]["action"], "resolve");
        assert_eq!(route_rules[2]["server"], CUSTOM_HOSTS_DNS_TAG);
        assert_eq!(route_rules[3]["outbound"], "ts-home");
        assert_eq!(route_rules[4]["clash_mode"], "global");
    }

    #[test]
    fn ensures_fallback_dns_server_for_minimal_profile_without_dns_section() {
        let minimal = r#"{
            "outbounds": [{ "type": "direct", "tag": "direct" }],
            "route": { "final": "direct" }
        }"#;
        let mut root: Value = serde_json::from_str(minimal).unwrap();
        apply_custom_hosts_to_value(&mut root, &sample_hosts()).unwrap();

        let servers = root["dns"]["servers"].as_array().unwrap();
        assert!(servers
            .iter()
            .any(|s| s["type"] == "local" && s["tag"] == "singland-hosts-fallback"));
        assert_eq!(root["dns"]["final"], "singland-hosts-fallback");
    }
}
