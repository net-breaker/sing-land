use serde::Serialize;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use tauri::{App, AppHandle, Emitter, Manager, State};
use tauri_plugin_deep_link::DeepLinkExt;
use url::Url;

pub const DEEP_LINK_IMPORT_EVENT: &str = "deep-link://import-subscription";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeepLinkImportPayload {
    pub url: String,
    pub name: Option<String>,
    pub raw_uri: String,
    pub preferred_format: Option<String>,
}

#[derive(Default)]
pub struct PendingDeepLinkState {
    queue: Mutex<VecDeque<DeepLinkImportPayload>>,
    frontend_ready: AtomicBool,
}

impl PendingDeepLinkState {
    pub fn push(&self, payload: DeepLinkImportPayload) {
        if let Ok(mut queue) = self.queue.lock() {
            queue.push_back(payload);
        }
    }

    pub fn mark_ready_and_drain(&self) -> Vec<DeepLinkImportPayload> {
        self.frontend_ready.store(true, Ordering::SeqCst);
        if let Ok(mut queue) = self.queue.lock() {
            queue.drain(..).collect()
        } else {
            Vec::new()
        }
    }

    pub fn is_frontend_ready(&self) -> bool {
        self.frontend_ready.load(Ordering::SeqCst)
    }
}

pub fn focus_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

pub fn setup_deep_link(app: &App) {
    if let Ok(Some(urls)) = app.deep_link().get_current() {
        let raw_urls: Vec<String> = urls.into_iter().map(|u| u.to_string()).collect();
        handle_urls(app.handle(), raw_urls);
    }

    let handle = app.handle().clone();
    app.deep_link().on_open_url(move |event| {
        let raw_urls: Vec<String> = event.urls().into_iter().map(|u| u.to_string()).collect();
        handle_urls(&handle, raw_urls);
    });
}

pub fn handle_urls(app: &AppHandle, raw_urls: Vec<String>) {
    let mut handled_any = false;
    for raw in raw_urls {
        let Some(payload) = parse_deep_link_uri(&raw) else {
            tracing::warn!(uri = %raw, "Ignored unsupported or invalid deep-link URI");
            continue;
        };
        handled_any = true;
        tracing::info!(url = %payload.url, name = ?payload.name, "Received deep-link subscription import");

        if let Some(state) = app.try_state::<PendingDeepLinkState>() {
            if state.is_frontend_ready() {
                if let Err(err) = app.emit(DEEP_LINK_IMPORT_EVENT, &payload) {
                    tracing::error!(error = %err, "Failed to emit deep-link event, queueing instead");
                    state.push(payload);
                }
            } else {
                state.push(payload);
            }
        }
    }

    if handled_any {
        focus_main_window(app);
    }
}

#[tauri::command]
pub fn take_pending_deep_links(
    state: State<'_, PendingDeepLinkState>,
) -> Vec<DeepLinkImportPayload> {
    state.mark_ready_and_drain()
}

pub fn parse_deep_link_uri(raw_uri: &str) -> Option<DeepLinkImportPayload> {
    let trimmed = raw_uri.trim();
    let parsed = Url::parse(trimmed).ok()?;

    let scheme = parsed.scheme();
    if scheme != "singland" && scheme != "clash" {
        return None;
    }

    let preferred_format = if scheme == "clash" {
        Some("clash".to_string())
    } else {
        Some("auto".to_string())
    };

    let action = parsed
        .host_str()
        .map(|h| h.to_ascii_lowercase())
        .or_else(|| {
            parsed
                .path_segments()
                .and_then(|mut segs| segs.find(|s| !s.is_empty()))
                .map(|s| s.to_ascii_lowercase())
        })?;

    if action != "import-remote-profile" && action != "install-config" {
        return None;
    }

    let mut target_url: Option<String> = None;
    let mut name: Option<String> = None;

    for (key, value) in parsed.query_pairs() {
        let key_lower = key.to_ascii_lowercase();
        let val = value.trim();
        if val.is_empty() {
            continue;
        }
        match key_lower.as_str() {
            "url" => target_url = Some(val.to_string()),
            "name" => name = Some(val.to_string()),
            _ => {}
        }
    }

    let target_url = target_url?;
    let validated = Url::parse(&target_url).ok()?;
    let scheme = validated.scheme();
    if (scheme != "http" && scheme != "https") || validated.host_str().is_none() {
        return None;
    }

    if name.is_none() {
        if let Some(frag) = parsed.fragment() {
            let decoded = percent_decode_utf8(frag);
            let frag_trimmed = decoded.trim();
            if !frag_trimmed.is_empty() {
                name = Some(frag_trimmed.to_string());
            }
        }
    }

    Some(DeepLinkImportPayload {
        url: validated.to_string(),
        name,
        raw_uri: trimmed.to_string(),
        preferred_format,
    })
}

pub(crate) fn percent_decode_utf8(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_import_remote_profile_with_name() {
        let uri = "singland://import-remote-profile?url=https%3A%2F%2Fexample.com%2Fsub.json%3Ftoken%3Dabc&name=My%20Sub";
        let payload = parse_deep_link_uri(uri).expect("should parse");
        assert_eq!(payload.url, "https://example.com/sub.json?token=abc");
        assert_eq!(payload.name.as_deref(), Some("My Sub"));
    }

    #[test]
    fn parses_install_config_with_fragment_name() {
        let uri = "singland://install-config?url=https%3A%2F%2Fexample.com%2Fconfig.json#Airport%20Pro";
        let payload = parse_deep_link_uri(uri).expect("should parse");
        assert_eq!(payload.url, "https://example.com/config.json");
        assert_eq!(payload.name.as_deref(), Some("Airport Pro"));
        assert_eq!(payload.preferred_format.as_deref(), Some("auto"));
    }

    #[test]
    fn parses_clash_install_config_uri() {
        let uri = "clash://install-config?url=https%3A%2F%2Fexample.com%2Fsub.yaml&name=Clash%20Sub";
        let payload = parse_deep_link_uri(uri).expect("should parse clash uri");
        assert_eq!(payload.url, "https://example.com/sub.yaml");
        assert_eq!(payload.name.as_deref(), Some("Clash Sub"));
        assert_eq!(payload.preferred_format.as_deref(), Some("clash"));
    }

    #[test]
    fn rejects_non_singland_scheme() {
        let uri = "sing-box://import-remote-profile?url=https%3A%2F%2Fexample.com%2Fsub.json";
        assert!(parse_deep_link_uri(uri).is_none());
    }

    #[test]
    fn rejects_unsafe_target_schemes() {
        assert!(parse_deep_link_uri(
            "singland://import-remote-profile?url=file%3A%2F%2F%2Fetc%2Fpasswd"
        )
        .is_none());
        assert!(parse_deep_link_uri(
            "singland://import-remote-profile?url=javascript%3Aalert(1)"
        )
        .is_none());
        assert!(parse_deep_link_uri("singland://import-remote-profile?name=NoUrl").is_none());
    }

    #[test]
    fn rejects_unknown_action() {
        let uri = "singland://unknown-action?url=https%3A%2F%2Fexample.com%2Fsub.json";
        assert!(parse_deep_link_uri(uri).is_none());
    }
}
