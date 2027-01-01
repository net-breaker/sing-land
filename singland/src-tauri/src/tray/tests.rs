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
    fn formats_tooltip_without_status_text_or_port() {
        let proxy = ProxySettings {
            mode: "global".to_string(),
            port: 10808,
            ..ProxySettings::default()
        };
        let running = format_tray_tooltip(Locale::En, "running", &proxy);
        assert_eq!(running, "Singland (Global)");
        assert!(!running.contains("Running"));
        assert!(!running.contains("10808"));

        let stopped = format_tray_tooltip(Locale::ZhCn, "stopped", &proxy);
        assert_eq!(stopped, "Singland");
        assert!(!stopped.contains("已停止"));
    }

    #[test]
    fn renders_distinct_tray_icons_for_stopped_running_and_busy_frames() {
        let stopped = tray_icon_for_state(TrayIconState::Stopped, 0);
        let running = tray_icon_for_state(TrayIconState::Running, 0);
        let busy_0 = tray_icon_for_state(TrayIconState::Busy, 0);
        let busy_2 = tray_icon_for_state(TrayIconState::Busy, 2);

        assert_eq!(stopped.width(), 32);
        assert_eq!(stopped.height(), 32);
        assert_eq!(running.width(), 32);
        assert_eq!(running.height(), 32);
        assert_ne!(stopped.rgba(), running.rgba());
        assert_ne!(running.rgba(), busy_0.rgba());
        assert_ne!(busy_0.rgba(), busy_2.rgba());
    }
}
