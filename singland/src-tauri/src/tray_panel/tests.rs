#[allow(unused_imports)]
use super::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggle_debounce_only_applies_to_panel_and_not_hover_card() {
        let base = Instant::now();
        // Quick Panel currently visible -> right-click closes it.
        assert!(was_panel_open_at_press(true, None, None, base));

        // Quick Panel dismissed right as right-button went down -> treat as close.
        let press = base + Duration::from_millis(20);
        let dismissed = base + Duration::from_millis(10);
        let up = base + Duration::from_millis(80);
        assert!(was_panel_open_at_press(false, Some(dismissed), Some(press), up));

        // Dismissed well before press (or only hover card was open, so panel_visible=false) -> open panel.
        let old_dismiss = base;
        let later_press = base + Duration::from_millis(400);
        let later_up = base + Duration::from_millis(450);
        assert!(!was_panel_open_at_press(
            false,
            Some(old_dismiss),
            Some(later_press),
            later_up
        ));
    }

    #[test]
    fn parses_tray_menu_style_and_flyout_kind_safely() {
        assert_eq!(TrayMenuStyle::parse("native"), TrayMenuStyle::Native);
        assert_eq!(TrayMenuStyle::parse("NATIVE"), TrayMenuStyle::Native);
        assert_eq!(TrayMenuStyle::parse("panel"), TrayMenuStyle::Panel);
        assert_eq!(TrayMenuStyle::parse("unknown"), TrayMenuStyle::Panel);

        assert_eq!(FlyoutKind::parse_opt(Some("card")), Some(FlyoutKind::Card));
        assert_eq!(FlyoutKind::parse_opt(Some("panel")), Some(FlyoutKind::Panel));
        assert_eq!(FlyoutKind::parse_opt(Some("other")), None);
        assert_eq!(FlyoutKind::parse_opt(None), None);
    }

    #[test]
    fn computes_traffic_speed_safely_across_normal_reset_and_short_intervals() {
        assert_eq!(
            compute_speed_bps(1000, 3000, Duration::from_secs(1)),
            2000
        );
        assert_eq!(
            compute_speed_bps(0, 500, Duration::from_millis(500)),
            1000
        );
        // Counter reset (next < prev) -> 0
        assert_eq!(
            compute_speed_bps(5000, 100, Duration::from_secs(1)),
            0
        );
        // Sub-50ms jitter -> 0
        assert_eq!(
            compute_speed_bps(0, 10_000, Duration::from_millis(10)),
            0
        );
    }

    #[test]
    fn deserializes_frontend_camel_case_tray_panel_actions() {
        let select_profile: TrayPanelAction =
            serde_json::from_str(r#"{"type":"selectProfile","profileId":"prof-1"}"#).unwrap();
        assert!(matches!(
            select_profile,
            TrayPanelAction::SelectProfile { profile_id } if profile_id == "prof-1"
        ));

        let select_node: TrayPanelAction =
            serde_json::from_str(r#"{"type":"selectNode","group":"Proxy","node":"HK-01"}"#)
                .unwrap();
        assert!(matches!(
            select_node,
            TrayPanelAction::SelectNode { group, node } if group == "Proxy" && node == "HK-01"
        ));

        let open_main: TrayPanelAction =
            serde_json::from_str(r#"{"type":"openMain","route":"/nodes"}"#).unwrap();
        assert!(matches!(
            open_main,
            TrayPanelAction::OpenMain { route: Some(r) } if r == "/nodes"
        ));

        let test_group: TrayPanelAction =
            serde_json::from_str(r#"{"type":"testGroupDelay","group":"Proxy"}"#).unwrap();
        assert!(matches!(
            test_group,
            TrayPanelAction::TestGroupDelay { group } if group == "Proxy"
        ));

        let test_node: TrayPanelAction =
            serde_json::from_str(r#"{"type":"testNodeDelay","node":"HK-01"}"#).unwrap();
        assert!(matches!(
            test_node,
            TrayPanelAction::TestNodeDelay { node } if node == "HK-01"
        ));

        let copy_default: TrayPanelAction =
            serde_json::from_str(r#"{"type":"copyTerminalProxy"}"#).unwrap();
        assert!(matches!(
            copy_default,
            TrayPanelAction::CopyTerminalProxy { shell: None }
        ));

        let copy_bash: TrayPanelAction =
            serde_json::from_str(r#"{"type":"copyTerminalProxy","shell":"bash"}"#).unwrap();
        assert!(matches!(
            copy_bash,
            TrayPanelAction::CopyTerminalProxy { shell: Some(s) } if s == "bash"
        ));
    }
}
