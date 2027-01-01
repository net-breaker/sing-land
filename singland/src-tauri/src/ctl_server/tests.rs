use super::dispatch::{
    classify_backend_error, format_env_command_for_shell, next_cycled_mode, next_toggled_mode,
    resolve_profile_target,
};
use crate::dev_tools::TerminalShell;
use crate::singbox::SavedProfileInfo;
use singland_ctl::protocol::{
    ERR_AMBIGUOUS, ERR_INTERNAL, ERR_NOT_FOUND, ERR_PRIVILEGE_REQUIRED,
};

fn sample_profiles() -> Vec<SavedProfileInfo> {
    vec![
        SavedProfileInfo {
            id: "1001".to_string(),
            name: "Work".to_string(),
            path: "/tmp/1001.json".to_string(),
        },
        SavedProfileInfo {
            id: "1002".to_string(),
            name: "Home".to_string(),
            path: "/tmp/1002.json".to_string(),
        },
        SavedProfileInfo {
            id: "1003".to_string(),
            name: "Mirror".to_string(),
            path: "/tmp/1003.json".to_string(),
        },
        SavedProfileInfo {
            id: "1004".to_string(),
            name: "mirror".to_string(),
            path: "/tmp/1004.json".to_string(),
        },
    ]
}

#[test]
fn resolves_profile_by_id_exact_name_and_case_insensitive_name() {
    let profiles = sample_profiles();

    assert_eq!(resolve_profile_target(&profiles, "1002").unwrap().id, "1002");
    assert_eq!(resolve_profile_target(&profiles, "Work").unwrap().id, "1001");
    assert_eq!(resolve_profile_target(&profiles, "home").unwrap().id, "1002");
    assert_eq!(
        resolve_profile_target(&profiles, "Mirror").unwrap().id,
        "1003"
    );

    let (ambig_code, _) = resolve_profile_target(&profiles, "MIRROR").unwrap_err();
    assert_eq!(ambig_code, ERR_AMBIGUOUS);

    let (missing_code, _) = resolve_profile_target(&profiles, "unknown").unwrap_err();
    assert_eq!(missing_code, ERR_NOT_FOUND);
}

#[test]
fn computes_mode_toggle_and_cycle_transitions() {
    assert_eq!(next_toggled_mode("rule"), "global");
    assert_eq!(next_toggled_mode("direct"), "global");
    assert_eq!(next_toggled_mode("global"), "rule");

    assert_eq!(next_cycled_mode("rule"), "global");
    assert_eq!(next_cycled_mode("global"), "direct");
    assert_eq!(next_cycled_mode("direct"), "rule");
}

#[test]
fn classifies_privilege_and_profile_errors() {
    let (code, msg) = classify_backend_error("PRIVILEGE_REQUIRED:tun_inbound");
    assert_eq!(code, ERR_PRIVILEGE_REQUIRED);
    assert!(msg.contains("tun_inbound"));

    let (code, _) = classify_backend_error("NO_PROFILE_SELECTED");
    assert_eq!(code, ERR_NOT_FOUND);

    let (code, msg) = classify_backend_error("boom");
    assert_eq!(code, ERR_INTERNAL);
    assert_eq!(msg, "boom");
}

#[test]
fn formats_env_commands_including_fish_and_rejects_unknown_shell() {
    let (shell, cmd) = format_env_command_for_shell(Some("fish"), TerminalShell::Bash, 7890)
        .expect("fish shell supported");
    assert_eq!(shell, "fish");
    assert!(cmd.contains("set -gx HTTP_PROXY http://127.0.0.1:7890"));
    assert!(cmd.contains("set -gx ALL_PROXY socks5://127.0.0.1:7890"));

    let (shell, cmd) =
        format_env_command_for_shell(None, TerminalShell::Bash, 7890).expect("default shell");
    assert_eq!(shell, "bash");
    assert!(cmd.starts_with("export "));

    assert!(format_env_command_for_shell(Some("tcsh"), TerminalShell::Bash, 7890).is_err());
}
