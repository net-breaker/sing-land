#[allow(unused_imports)]
use super::*;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nodes::ProxyHistoryItem;

    fn make_node(name: &str, proxy_type: &str, now: Option<&str>, all: Vec<&str>, delay: Option<u64>) -> ProxyNodeDto {
        ProxyNodeDto {
            name: name.to_string(),
            proxy_type: proxy_type.to_string(),
            now: now.map(str::to_string),
            all: all.into_iter().map(str::to_string).collect(),
            history: delay
                .map(|d| vec![ProxyHistoryItem { time: String::new(), delay: d }])
                .unwrap_or_default(),
            udp: true,
        }
    }

    #[test]
    fn builds_selector_groups_respecting_mode_and_truncation_keeps_active_node() {
        let mut proxies = HashMap::new();
        let mut many_nodes: Vec<String> = (1..=40).map(|i| format!("Node-{i:02}")).collect();
        let many_refs: Vec<&str> = many_nodes.iter().map(String::as_str).collect();
        for name in &many_nodes {
            proxies.insert(
                name.clone(),
                make_node(name, "Shadowsocks", None, vec![], Some(42)),
            );
        }
        proxies.insert(
            "Proxy".to_string(),
            make_node("Proxy", "Selector", Some("Node-38"), many_refs.clone(), None),
        );
        proxies.insert(
            "Auto".to_string(),
            make_node("Auto", "URLTest", Some("Node-01"), vec!["Node-01"], None),
        );
        proxies.insert(
            "GLOBAL".to_string(),
            make_node("GLOBAL", "Selector", Some("Proxy"), vec!["Proxy", "Auto"], None),
        );
        many_nodes.clear();

        let empty_cache = HashMap::new();
        let rule_groups = build_tray_proxy_groups_with_limits(
            &proxies,
            &empty_cache,
            "rule",
            MAX_TRAY_GROUPS,
            MAX_TRAY_NODES_PER_GROUP,
        );
        assert_eq!(rule_groups.len(), 1);
        assert_eq!(rule_groups[0].name, "Proxy");
        assert!(rule_groups[0].truncated);
        assert_eq!(rule_groups[0].nodes.len(), MAX_TRAY_NODES_PER_GROUP);
        assert!(rule_groups[0].nodes.iter().any(|n| n.name == "Node-38"));

        let global_groups = build_tray_proxy_groups_with_limits(
            &proxies,
            &empty_cache,
            "global",
            MAX_TRAY_GROUPS,
            MAX_TRAY_NODES_PER_GROUP,
        );
        assert_eq!(global_groups.len(), 2);
        assert_eq!(global_groups[0].name, "GLOBAL");
        assert_eq!(global_groups[1].name, "Proxy");
    }

    #[test]
    fn formats_tooltip_with_status_mode_and_port() {
        let proxy = ProxySettings {
            mode: "global".to_string(),
            port: 10808,
            ..ProxySettings::default()
        };
        let running = format_tray_tooltip(Locale::En, "running", &proxy);
        assert!(running.contains("Running"));
        assert!(running.contains("Global"));
        assert!(running.contains(":10808"));

        let stopped = format_tray_tooltip(Locale::ZhCn, "stopped", &proxy);
        assert!(stopped.contains("已停止"));
    }
}
