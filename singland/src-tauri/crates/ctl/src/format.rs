use crate::protocol::{
    CtlData, CtlError, CtlRequest, CtlResponse, ERR_APP_NOT_RUNNING,
};
use serde_json::json;

/// Formats a successful or server-errored `CtlResponse` for stdout/stderr.
/// Returns `(stdout_text, stderr_text)`.
pub fn render_response(
    response: &CtlResponse,
    as_json: bool,
    quiet: bool,
) -> (Option<String>, Option<String>) {
    if as_json {
        let line = serde_json::to_string(&response.to_public_json())
            .unwrap_or_else(|_| "{\"ok\":false}".to_string());
        return (Some(line), None);
    }

    if !response.ok {
        let msg = response
            .error
            .as_ref()
            .map(|e| format!("error [{}]: {}", e.code, e.message))
            .unwrap_or_else(|| "error: request failed".to_string());
        return (None, Some(msg));
    }

    if quiet {
        return (None, None);
    }

    let Some(ref data) = response.data else {
        return (Some("ok".to_string()), None);
    };

    (Some(format_human_data(data)), None)
}

/// Formats a client-side transport/discovery error (such as `APP_NOT_RUNNING`).
/// For `status --json` when Singland is not running, emits an offline JSON snapshot with
/// `data.appRunning = false` so status-bar plugins can parse it without error.
pub fn render_client_error(
    request: &CtlRequest,
    error: &CtlError,
    as_json: bool,
) -> (Option<String>, Option<String>) {
    if as_json {
        let payload = if matches!(request, CtlRequest::Status) && error.code == ERR_APP_NOT_RUNNING {
            CtlResponse::offline_status_json(&error.message)
        } else {
            json!({
                "ok": false,
                "error": error,
            })
        };
        let line = serde_json::to_string(&payload)
            .unwrap_or_else(|_| "{\"ok\":false}".to_string());
        return (Some(line), None);
    }

    (None, Some(format!("error [{}]: {}", error.code, error.message)))
}

fn format_human_data(data: &CtlData) -> String {
    match data {
        CtlData::Status(s) => {
            let mut lines = Vec::new();
            lines.push(format!("app:      running (v{}, pid {})", s.app_version, s.pid));
            lines.push(format!(
                "core:     {} (backend: {})",
                s.core_status, s.active_backend
            ));
            lines.push(format!(
                "mode:     {} (port: {}, allow_lan: {})",
                s.mode, s.port, s.allow_lan
            ));
            lines.push(format!(
                "sysproxy: {}",
                if s.system_proxy { "on" } else { "off" }
            ));
            lines.push(format!(
                "tun:      {} (stack: {}, mtu: {})",
                if s.tun.enabled { "on" } else { "off" },
                s.tun.stack,
                s.tun.mtu
            ));
            match &s.profile {
                Some(p) => lines.push(format!("profile:  {} ({})", p.name, p.id)),
                None => lines.push("profile:  (none)".to_string()),
            }
            if !s.groups.is_empty() {
                let summary: Vec<String> = s
                    .groups
                    .iter()
                    .map(|g| format!("{}={}", g.name, g.now))
                    .collect();
                lines.push(format!("groups:   {}", summary.join(", ")));
            }
            lines.join("\n")
        }
        CtlData::Mode(m) => m.mode.clone(),
        CtlData::Toggle(t) => {
            format!("{}: {}", t.target, if t.enabled { "on" } else { "off" })
        }
        CtlData::Core(c) => {
            if let Some(ref p) = c.profile {
                format!(
                    "core: {} (backend: {}, profile: {})",
                    c.core_status, c.active_backend, p.name
                )
            } else {
                format!("core: {} (backend: {})", c.core_status, c.active_backend)
            }
        }
        CtlData::ProfileList(list) => {
            if list.profiles.is_empty() {
                return "No saved profiles".to_string();
            }
            list.profiles
                .iter()
                .map(|p| {
                    let marker = if p.selected { "*" } else { " " };
                    format!("{marker} {}\t{}", p.name, p.id)
                })
                .collect::<Vec<_>>()
                .join("\n")
        }
        CtlData::ProfileSelect(sel) => {
            if sel.restarted_core {
                format!(
                    "Switched profile to '{}' ({}) and restarted core",
                    sel.profile.name, sel.profile.id
                )
            } else {
                format!(
                    "Switched profile to '{}' ({})",
                    sel.profile.name, sel.profile.id
                )
            }
        }
        CtlData::NodeList(list) => {
            if list.groups.is_empty() {
                return "No selector groups available".to_string();
            }
            let mut out = Vec::new();
            for group in &list.groups {
                out.push(format!("[{}] (active: {})", group.name, group.now));
                for node in &group.nodes {
                    let marker = if node.name == group.now { "*" } else { " " };
                    match node.delay_ms {
                        Some(ms) => out.push(format!("  {marker} {}\t{}ms", node.name, ms)),
                        None => out.push(format!("  {marker} {}", node.name)),
                    }
                }
            }
            out.join("\n")
        }
        CtlData::NodeSelect(sel) => format!("Selected '{}' in group '{}'", sel.node, sel.group),
        CtlData::NodeTest(res) => {
            if res.is_group {
                let Some(ref delays) = res.delays else {
                    return format!("Group '{}': no delay results", res.target);
                };
                if delays.is_empty() {
                    return format!("Group '{}': all nodes timed out", res.target);
                }
                let mut lines = vec![format!("Group '{}':", res.target)];
                for (name, ms) in delays {
                    lines.push(format!("  {}\t{}ms", name, ms));
                }
                lines.join("\n")
            } else {
                match res.delay_ms {
                    Some(ms) => format!("{}: {}ms", res.target, ms),
                    None => format!("{}: timeout", res.target),
                }
            }
        }
        // Raw command line only so `eval "$(singland-ctl env)"` works seamlessly.
        CtlData::Env(env) => env.command.clone(),
        CtlData::Ui(ui) => match &ui.route {
            Some(route) => format!("Opened Singland UI ({route})"),
            None => "Opened Singland UI".to_string(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::{EnvPayload, ModePayload};

    #[test]
    fn env_human_output_is_clean_eval_line() {
        let resp = CtlResponse::ok(CtlData::Env(EnvPayload {
            shell: "bash".to_string(),
            port: 7890,
            command: "export HTTP_PROXY=http://127.0.0.1:7890".to_string(),
        }));
        let (out, err) = render_response(&resp, false, false);
        assert_eq!(out.as_deref(), Some("export HTTP_PROXY=http://127.0.0.1:7890"));
        assert!(err.is_none());
    }

    #[test]
    fn offline_status_json_includes_app_running_false() {
        let err = CtlError {
            code: ERR_APP_NOT_RUNNING.to_string(),
            message: "Singland is not running".to_string(),
        };
        let (out, stderr) = render_client_error(&CtlRequest::Status, &err, true);
        assert!(stderr.is_none());
        let parsed: serde_json::Value = serde_json::from_str(&out.unwrap()).unwrap();
        assert_eq!(parsed["ok"], false);
        assert_eq!(parsed["error"]["code"], ERR_APP_NOT_RUNNING);
        assert_eq!(parsed["data"]["appRunning"], false);
        assert_eq!(parsed["data"]["coreStatus"], "stopped");
    }

    #[test]
    fn quiet_suppresses_human_stdout_but_keeps_json() {
        let resp = CtlResponse::ok(CtlData::Mode(ModePayload {
            mode: "rule".to_string(),
            previous_mode: "global".to_string(),
            changed: true,
        }));
        assert_eq!(render_response(&resp, false, true), (None, None));
        let (json_out, _) = render_response(&resp, true, true);
        assert!(json_out.is_some());
    }
}
