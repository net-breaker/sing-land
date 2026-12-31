#[allow(unused_imports)]
use super::*;

pub(super) fn runtime_hints_store() -> &'static Mutex<HashMap<String, EndpointRuntimeHint>> {
    RUNTIME_HINTS.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn get_runtime_hints_snapshot() -> Vec<EndpointRuntimeHint> {
    let Ok(guard) = runtime_hints_store().lock() else {
        return Vec::new();
    };
    let mut list: Vec<EndpointRuntimeHint> = guard.values().cloned().collect();
    list.sort_by(|a, b| a.tag.cmp(&b.tag));
    list
}

pub fn reset_runtime_hints(app: &AppHandle) {
    let changed = if let Ok(mut guard) = runtime_hints_store().lock() {
        let was_non_empty = !guard.is_empty();
        guard.clear();
        was_non_empty
    } else {
        false
    };
    if changed {
        let _ = app.emit("endpoints://runtime-event", Vec::<EndpointRuntimeHint>::new());
    }
}

pub(super) fn parse_runtime_hint_from_log(level: &str, message: &str) -> Option<(String, String, Option<String>)> {
    static EP_TAG_RE: OnceLock<Regex> = OnceLock::new();
    static URL_RE: OnceLock<Regex> = OnceLock::new();

    let ep_re = EP_TAG_RE.get_or_init(|| {
        Regex::new(r"(?i)endpoint/(?:tailscale|wireguard)\[([^\]]+)\]").expect("valid ep tag regex")
    });
    let url_re = URL_RE.get_or_init(|| {
        Regex::new(r#"https?://[^\s"'<>]+"#).expect("valid url regex")
    });

    let tag = ep_re
        .captures(message)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str().trim().to_string());

    let lower = message.to_ascii_lowercase();

    // Detect Tailscale interactive authentication URL in sing-box / tsnet logs.
    let auth_url = if lower.contains("authenticate")
        || lower.contains("authurl")
        || lower.contains("login.tailscale.com")
        || lower.contains("to login")
        || lower.contains("visit:")
    {
        url_re.find(message).map(|m| {
            m.as_str()
                .trim_end_matches([',', '.', ';', ')', ']'])
                .to_string()
        })
    } else {
        None
    };

    if let Some(url) = auth_url {
        let resolved_tag = tag.unwrap_or_else(|| "*".to_string());
        return Some((resolved_tag, "needs_auth".to_string(), Some(url)));
    }

    let resolved_tag = tag?;

    if level.eq_ignore_ascii_case("error") || level.eq_ignore_ascii_case("fatal") {
        return Some((resolved_tag, "error".to_string(), None));
    }

    if lower.contains("started")
        || lower.contains("connected")
        || lower.contains("authenticated")
        || lower.contains("running")
        || lower.contains("tailscale up")
    {
        return Some((resolved_tag, "connected".to_string(), None));
    }

    None
}

pub fn observe_singbox_log(app: &AppHandle, level: &str, message: &str) {
    let Some((tag, state, auth_url)) = parse_runtime_hint_from_log(level, message) else {
        return;
    };

    let now = chrono::Utc::now().timestamp_millis();
    let snapshot = {
        let Ok(mut guard) = runtime_hints_store().lock() else {
            return;
        };
        let entry = guard
            .entry(tag.clone())
            .or_insert_with(|| EndpointRuntimeHint {
                tag: tag.clone(),
                state: state.clone(),
                auth_url: None,
                last_message: String::new(),
                updated_at: now,
            });
        let prev_state = entry.state.clone();
        let prev_url = entry.auth_url.clone();

        entry.state = state.clone();
        if let Some(url) = auth_url {
            entry.auth_url = Some(url);
        } else if state == "connected" {
            entry.auth_url = None;
        }
        entry.last_message = message.trim().to_string();
        entry.updated_at = now;

        if prev_state == entry.state && prev_url == entry.auth_url {
            return;
        }

        let mut list: Vec<EndpointRuntimeHint> = guard.values().cloned().collect();
        list.sort_by(|a, b| a.tag.cmp(&b.tag));
        list
    };

    let _ = app.emit("endpoints://runtime-event", snapshot);
}

// ---------------------------------------------------------------------------
// Validation & normalization
// ---------------------------------------------------------------------------

