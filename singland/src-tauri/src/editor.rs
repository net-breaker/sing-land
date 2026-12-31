use crate::config::AppConfig;
use crate::i18n::{I18nState, Locale};
use notify::{RecommendedWatcher, RecursiveMode};
use notify_debouncer_mini::{new_debouncer, DebounceEventResult, Debouncer};
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};
use tokio::process::Command;

static TEMP_FILE_SEQ: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct EditorFocusTarget {
    pub section: String,
    pub tag: String,
}

#[derive(Default)]
pub struct EditorManager {
    path_to_label: Mutex<HashMap<String, String>>,
    label_to_path: Mutex<HashMap<String, String>>,
    pending_focus: Mutex<HashMap<String, EditorFocusTarget>>,
    watchers: Mutex<HashMap<String, Debouncer<RecommendedWatcher>>>,
    cached_schema: Mutex<Option<(String, String)>>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SingboxSchemaDto {
    pub version: String,
    pub schema_json: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct EditorDiagnosticDto {
    pub severity: String,
    pub source: String,
    pub message: String,
    pub json_path: Option<String>,
    pub line: Option<u32>,
    pub column: Option<u32>,
    pub migration_url: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EditorValidationResultDto {
    pub valid: bool,
    pub singbox_version: String,
    pub diagnostics: Vec<EditorDiagnosticDto>,
    pub duration_ms: u64,
}

struct TempFileGuard(PathBuf);

impl TempFileGuard {
    fn create(prefix: &str, content: &str) -> Result<Self, String> {
        let seq = TEMP_FILE_SEQ.fetch_add(1, Ordering::Relaxed);
        let pid = std::process::id();
        let path = std::env::temp_dir().join(format!("{prefix}-{pid}-{seq}.json"));
        fs::write(&path, content).map_err(|e| format!("Failed to write temp config: {e}"))?;
        Ok(Self(path))
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempFileGuard {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn editor_label_for_path(file_path: &str) -> String {
    // Deterministic FNV-1a 64-bit hash to generate a valid Tauri window label
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in file_path.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("editor-{hash:016x}")
}

fn editor_window_url() -> Result<WebviewUrl, String> {
    if cfg!(debug_assertions) {
        let dev_url = std::env::var("SINGLAND_EDITOR_URL")
            .unwrap_or_else(|_| "http://localhost:8020".to_string());
        let parsed = url::Url::parse(&dev_url).map_err(|e| e.to_string())?;
        Ok(WebviewUrl::External(parsed))
    } else {
        Ok(WebviewUrl::App("editor/index.html".into()))
    }
}

fn format_editor_title(file_path: &str, locale: Locale) -> String {
    let prefix = locale.strings().editor_title_prefix;
    Path::new(file_path)
        .file_name()
        .and_then(|s| s.to_str())
        .map(|name| format!("{prefix} - {name}"))
        .unwrap_or_else(|| prefix.to_string())
}

pub fn update_open_editors_locale(app: &AppHandle, locale: Locale) {
    let Some(manager) = app.try_state::<EditorManager>() else {
        return;
    };
    let entries: Vec<(String, String)> = match manager.label_to_path.lock() {
        Ok(map) => map.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
        Err(_) => return,
    };

    for (label, file_path) in entries {
        if let Some(win) = app.get_webview_window(&label) {
            let _ = win.set_title(&format_editor_title(&file_path, locale));
        }
    }
}

#[tauri::command]
pub async fn open_editor(
    file_path: String,
    focus: Option<EditorFocusTarget>,
    app: AppHandle,
    manager: State<'_, EditorManager>,
    i18n: State<'_, I18nState>,
) -> Result<(), String> {
    let existing_label = manager
        .path_to_label
        .lock()
        .map_err(|e| e.to_string())?
        .get(&file_path)
        .cloned();

    if let Some(label) = existing_label {
        if let Some(win) = app.get_webview_window(&label) {
            let _ = win.unminimize();
            let _ = win.show();
            let _ = win.set_focus();
            if let Some(target) = focus {
                let _ = win.emit("editor://focus-target", target);
            }
            return Ok(());
        }
    }

    let locale = i18n.current();
    let label = editor_label_for_path(&file_path);
    let title = format_editor_title(&file_path, locale);

    {
        let mut p2l = manager.path_to_label.lock().map_err(|e| e.to_string())?;
        let mut l2p = manager.label_to_path.lock().map_err(|e| e.to_string())?;
        let mut pf = manager.pending_focus.lock().map_err(|e| e.to_string())?;
        p2l.insert(file_path.clone(), label.clone());
        l2p.insert(label.clone(), file_path.clone());
        if let Some(target) = focus {
            pf.insert(label.clone(), target);
        } else {
            pf.remove(&label);
        }
    }

    let url = editor_window_url()?;
    let window = match WebviewWindowBuilder::new(&app, &label, url)
        .title(&title)
        .inner_size(1120.0, 720.0)
        .min_inner_size(850.0, 600.0)
        .decorations(false)
        .background_color(tauri::window::Color(30, 30, 30, 255))
        .build()
    {
        Ok(win) => win,
        Err(e) => {
            if let Ok(mut p2l) = manager.path_to_label.lock() {
                p2l.remove(&file_path);
            }
            if let Ok(mut l2p) = manager.label_to_path.lock() {
                l2p.remove(&label);
            }
            if let Ok(mut pf) = manager.pending_focus.lock() {
                pf.remove(&label);
            }
            return Err(e.to_string());
        }
    };

    let app_for_close = app.clone();
    let label_for_close = label.clone();
    let path_for_close = file_path;
    window.on_window_event(move |event| {
        if let WindowEvent::Destroyed = event {
            if let Some(state) = app_for_close.try_state::<EditorManager>() {
                if let Ok(mut p2l) = state.path_to_label.lock() {
                    p2l.remove(&path_for_close);
                }
                if let Ok(mut l2p) = state.label_to_path.lock() {
                    l2p.remove(&label_for_close);
                }
                if let Ok(mut pf) = state.pending_focus.lock() {
                    pf.remove(&label_for_close);
                }
                if let Ok(mut watchers) = state.watchers.lock() {
                    watchers.remove(&label_for_close);
                }
            }
        }
    });

    Ok(())
}

#[tauri::command]
pub fn take_editor_focus_target(
    window: WebviewWindow,
    manager: State<'_, EditorManager>,
) -> Result<Option<EditorFocusTarget>, String> {
    let label = window.label();
    Ok(manager
        .pending_focus
        .lock()
        .map_err(|e| e.to_string())?
        .remove(label))
}

#[tauri::command]
pub fn get_editor_file_path(
    window: WebviewWindow,
    manager: State<'_, EditorManager>,
) -> Result<String, String> {
    let label = window.label();
    manager
        .label_to_path
        .lock()
        .map_err(|e| e.to_string())?
        .get(label)
        .cloned()
        .ok_or_else(|| format!("No file path registered for window: {label}"))
}

#[tauri::command]
pub fn watch_editor_file(
    file_path: String,
    window: WebviewWindow,
    manager: State<'_, EditorManager>,
) -> Result<(), String> {
    let target_path = Path::new(&file_path);
    let watch_dir = target_path
        .parent()
        .ok_or_else(|| "Invalid file path".to_string())?
        .to_path_buf();
    let target_name = target_path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();

    let label = window.label().to_string();
    let win_clone = window.clone();

    let mut debouncer = new_debouncer(Duration::from_millis(300), move |res: DebounceEventResult| {
        if let Ok(events) = res {
            for event in events {
                let changed_name = event
                    .path
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default();
                if changed_name == target_name {
                    let _ = win_clone.emit(
                        "editor://file-changed",
                        event.path.to_string_lossy().to_string(),
                    );
                }
            }
        }
    })
    .map_err(|e| e.to_string())?;

    debouncer
        .watcher()
        .watch(&watch_dir, RecursiveMode::NonRecursive)
        .map_err(|e| e.to_string())?;

    manager
        .watchers
        .lock()
        .map_err(|e| e.to_string())?
        .insert(label, debouncer);

    Ok(())
}

#[tauri::command]
pub fn unwatch_editor_file(
    window: WebviewWindow,
    manager: State<'_, EditorManager>,
) -> Result<(), String> {
    manager
        .watchers
        .lock()
        .map_err(|e| e.to_string())?
        .remove(window.label());
    Ok(())
}

#[tauri::command]
pub fn toggle_editor_devtools(window: WebviewWindow) {
    if window.is_devtools_open() {
        window.close_devtools();
    } else {
        window.open_devtools();
    }
}

fn resolve_singbox_binary(config: &AppConfig) -> Result<PathBuf, String> {
    let bin_name = if cfg!(target_os = "windows") {
        "sing-box.exe"
    } else {
        "sing-box"
    };
    let runtime_path = config.singbox_directory.join(bin_name);
    if runtime_path.is_file() {
        return Ok(runtime_path);
    }
    if config.resource_singbox_path.is_file() {
        return Ok(config.resource_singbox_path.clone());
    }
    Err("sing-box binary not found".to_string())
}

fn build_singbox_command(bin: &Path) -> Command {
    let mut cmd = Command::new(bin);
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    #[cfg(target_os = "windows")]
    {
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    cmd
}

fn strip_ansi(input: &str) -> String {
    static ANSI_RE: OnceLock<Regex> = OnceLock::new();
    let re = ANSI_RE.get_or_init(|| Regex::new(r"\x1b\[[0-9;]*[A-Za-z]").expect("ansi regex"));
    re.replace_all(input, "").into_owned()
}

fn extract_migration_url(text: &str) -> Option<String> {
    static URL_RE: OnceLock<Regex> = OnceLock::new();
    let re = URL_RE.get_or_init(|| {
        Regex::new(r#"https?://[^\s"'<>]+"#).expect("url regex")
    });
    re.find(text)
        .map(|m| m.as_str().trim_end_matches([',', '.', ';', ')', ']']).to_string())
}

fn parse_singbox_check_line(raw_line: &str) -> Option<EditorDiagnosticDto> {
    static LEVEL_BRACKET_RE: OnceLock<Regex> = OnceLock::new();
    static LEVEL_TS_RE: OnceLock<Regex> = OnceLock::new();
    static DECODE_PATH_RE: OnceLock<Regex> = OnceLock::new();
    static INIT_ROUTER_RULE_RE: OnceLock<Regex> = OnceLock::new();
    static INIT_DNS_RULE_RE: OnceLock<Regex> = OnceLock::new();
    static INIT_DNS_SERVER_RE: OnceLock<Regex> = OnceLock::new();
    static INIT_COMPONENT_RE: OnceLock<Regex> = OnceLock::new();

    let clean = strip_ansi(raw_line).trim().to_string();
    if clean.is_empty() {
        return None;
    }

    let level_bracket_re = LEVEL_BRACKET_RE.get_or_init(|| {
        Regex::new(r"^(FATAL|ERROR|WARN|WARNING|INFO|DEBUG|TRACE)\[\d+\]\s+(.*)$").expect("level bracket regex")
    });
    let level_ts_re = LEVEL_TS_RE.get_or_init(|| {
        Regex::new(r"^(?:[+-]\d{4}\s+)?\d{4}-\d{2}-\d{2}\s+\d{2}:\d{2}:\d{2}\s+(FATAL|ERROR|WARN|WARNING|INFO|DEBUG|TRACE)\s+(.*)$")
            .expect("level ts regex")
    });

    let (level, mut body) = if let Some(caps) = level_bracket_re.captures(&clean) {
        (
            caps[1].to_ascii_uppercase(),
            caps[2].trim().to_string(),
        )
    } else if let Some(caps) = level_ts_re.captures(&clean) {
        (
            caps[1].to_ascii_uppercase(),
            caps[2].trim().to_string(),
        )
    } else {
        ("ERROR".to_string(), clean)
    };

    if matches!(level.as_str(), "INFO" | "DEBUG" | "TRACE") {
        return None;
    }

    let severity = if level.starts_with("WARN") {
        "warning".to_string()
    } else {
        "error".to_string()
    };

    let migration_url = extract_migration_url(&body);
    let mut json_path: Option<String> = None;

    // Pattern 1: "decode config at <temp_file>: <path>: <message>" or "decode config at <temp_file>: <message>"
    let decode_re = DECODE_PATH_RE.get_or_init(|| {
        Regex::new(
            r"^decode config(?:\s+at\s+.*?\.json)?:\s+(?:([a-z_][a-z0-9_]*(?:\[\d+\]|\.[a-z_][a-z0-9_]*)*):\s+)?(.*)$",
        )
        .expect("decode path regex")
    });
    // Also handle non-.json temp filenames (just in case)
    if body.starts_with("decode config at ") {
        if let Some(rest) = body
            .strip_prefix("decode config at ")
            .and_then(|s| s.split_once(": "))
            .map(|(_, r)| r.trim().to_string())
        {
            body = format!("decode config: {rest}");
        }
    }

    if let Some(caps) = decode_re.captures(&body) {
        if let Some(path_match) = caps.get(1) {
            let p = path_match.as_str().trim();
            if !matches!(p, "json" | "syntax" | "yaml") {
                json_path = Some(p.to_string());
                body = caps[2].trim().to_string();
            } else {
                body = format!("{p}: {}", caps[2].trim());
            }
        } else {
            body = caps[2].trim().to_string();
        }
    }

    if json_path.is_none() {
        let router_rule_re = INIT_ROUTER_RULE_RE.get_or_init(|| {
            Regex::new(r"^initialize router:\s+(?:route\.)?rule\[(\d+)\]:\s*(.*)$")
                .expect("router rule regex")
        });
        let dns_rule_re = INIT_DNS_RULE_RE.get_or_init(|| {
            Regex::new(r"^initialize dns(?:\s+router)?:\s+rule\[(\d+)\]:\s*(.*)$")
                .expect("dns rule regex")
        });
        let dns_server_re = INIT_DNS_SERVER_RE.get_or_init(|| {
            Regex::new(r"^initialize dns(?:\s+server)?(?:\[|\s+server\[)(\d+)\]:\s*(.*)$")
                .expect("dns server regex")
        });
        let comp_re = INIT_COMPONENT_RE.get_or_init(|| {
            Regex::new(
                r"^(?:initialize|parse)\s+(inbound|outbound|endpoint|rule-set|rule_set|service)\[(\d+)\]:\s*(.*)$",
            )
            .expect("component regex")
        });

        if let Some(caps) = router_rule_re.captures(&body) {
            json_path = Some(format!("route.rules[{}]", &caps[1]));
            body = caps[2].trim().to_string();
        } else if let Some(caps) = dns_rule_re.captures(&body) {
            json_path = Some(format!("dns.rules[{}]", &caps[1]));
            body = caps[2].trim().to_string();
        } else if let Some(caps) = dns_server_re.captures(&body) {
            json_path = Some(format!("dns.servers[{}]", &caps[1]));
            body = caps[2].trim().to_string();
        } else if let Some(caps) = comp_re.captures(&body) {
            let section = match &caps[1] {
                "inbound" => "inbounds",
                "outbound" => "outbounds",
                "endpoint" => "endpoints",
                "service" => "services",
                "rule-set" | "rule_set" => "route.rule_set",
                other => other,
            };
            json_path = Some(format!("{section}[{}]", &caps[2]));
            body = caps[3].trim().to_string();
        }
    }

    Some(EditorDiagnosticDto {
        severity,
        source: "sing-box".to_string(),
        message: body,
        json_path,
        line: None,
        column: None,
        migration_url,
    })
}

pub fn parse_singbox_check_output(stderr: &str, stdout: &str) -> Vec<EditorDiagnosticDto> {
    let mut diagnostics = Vec::new();
    for line in stderr.lines().chain(stdout.lines()) {
        if let Some(diag) = parse_singbox_check_line(line) {
            diagnostics.push(diag);
        }
    }

    // If sing-box emitted a primary deprecation ERROR followed by the generic
    // "to continuing using this feature, set environment variable ENABLE_DEPRECATED_..."
    // FATAL footer, suppress the noisy footer so the real diagnostic stays front and center.
    if diagnostics.len() > 1 {
        let has_primary = diagnostics.iter().any(|d| {
            !d.message
                .to_ascii_lowercase()
                .contains("enable_deprecated_")
        });
        if has_primary {
            diagnostics.retain(|d| {
                !d.message
                    .to_ascii_lowercase()
                    .contains("enable_deprecated_")
            });
        }
    }

    diagnostics
}

#[tauri::command]
pub async fn get_singbox_schema(
    config: State<'_, AppConfig>,
    manager: State<'_, EditorManager>,
) -> Result<SingboxSchemaDto, String> {
    let version = config.singbox_version_in_package.clone();
    if let Ok(cache) = manager.cached_schema.lock() {
        if let Some((cached_ver, cached_json)) = cache.as_ref() {
            if cached_ver == &version {
                return Ok(SingboxSchemaDto {
                    version: cached_ver.clone(),
                    schema_json: cached_json.clone(),
                });
            }
        }
    }

    let bin = resolve_singbox_binary(&config)?;
    let mut cmd = build_singbox_command(&bin);
    cmd.args(["schema"]);

    let output = tokio::time::timeout(Duration::from_secs(15), cmd.output())
        .await
        .map_err(|_| "Timed out generating sing-box JSON schema".to_string())?
        .map_err(|e| format!("Failed to execute sing-box schema: {e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("sing-box schema failed: {}", stderr.trim()));
    }

    let schema_json = String::from_utf8(output.stdout)
        .map_err(|e| format!("sing-box schema output is not valid UTF-8: {e}"))?;

    // Verify valid JSON before caching
    let _: Value = serde_json::from_str(&schema_json)
        .map_err(|e| format!("sing-box schema returned invalid JSON: {e}"))?;

    if let Ok(mut cache) = manager.cached_schema.lock() {
        *cache = Some((version.clone(), schema_json.clone()));
    }

    Ok(SingboxSchemaDto {
        version,
        schema_json,
    })
}

#[tauri::command]
pub async fn validate_editor_config(
    content: String,
    config: State<'_, AppConfig>,
) -> Result<EditorValidationResultDto, String> {
    let started = Instant::now();
    let version = config.singbox_version_in_package.clone();

    if let Err(err) = serde_json::from_str::<Value>(&content) {
        return Ok(EditorValidationResultDto {
            valid: false,
            singbox_version: version,
            diagnostics: vec![EditorDiagnosticDto {
                severity: "error".to_string(),
                source: "syntax".to_string(),
                message: err.to_string(),
                json_path: None,
                line: Some(err.line() as u32),
                column: Some(err.column() as u32),
                migration_url: None,
            }],
            duration_ms: started.elapsed().as_millis() as u64,
        });
    }

    let bin = resolve_singbox_binary(&config)?;
    let tmp = TempFileGuard::create("singland-editor-check", &content)?;
    let work_dir = &config.singbox_directory;

    let mut cmd = build_singbox_command(&bin);
    cmd.args([
        "check",
        "--directory",
        work_dir.to_string_lossy().as_ref(),
        "--config",
        tmp.path().to_string_lossy().as_ref(),
        "--disable-color",
    ]);
    if work_dir.is_dir() {
        cmd.current_dir(work_dir);
    }

    let output = tokio::time::timeout(Duration::from_secs(10), cmd.output())
        .await
        .map_err(|_| "sing-box check timed out after 10s".to_string())?
        .map_err(|e| format!("Failed to execute sing-box check: {e}"))?;

    let stderr = String::from_utf8_lossy(&output.stderr);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut diagnostics = parse_singbox_check_output(&stderr, &stdout);

    if !output.status.success() && diagnostics.is_empty() {
        let fallback = if !stderr.trim().is_empty() {
            stderr.trim().to_string()
        } else if !stdout.trim().is_empty() {
            stdout.trim().to_string()
        } else {
            format!("sing-box check exited with status {}", output.status)
        };
        diagnostics.push(EditorDiagnosticDto {
            severity: "error".to_string(),
            source: "sing-box".to_string(),
            message: fallback,
            json_path: None,
            line: None,
            column: None,
            migration_url: None,
        });
    }

    let has_errors = !output.status.success() || diagnostics.iter().any(|d| d.severity == "error");

    Ok(EditorValidationResultDto {
        valid: !has_errors,
        singbox_version: version,
        diagnostics,
        duration_ms: started.elapsed().as_millis() as u64,
    })
}

#[tauri::command]
pub async fn format_editor_config(
    content: String,
    config: State<'_, AppConfig>,
) -> Result<String, String> {
    let parsed: Value = serde_json::from_str(&content)
        .map_err(|e| format!("Invalid JSON at line {}, column {}: {e}", e.line(), e.column()))?;

    let Ok(bin) = resolve_singbox_binary(&config) else {
        return serde_json::to_string_pretty(&parsed).map_err(|e| e.to_string());
    };

    let tmp = TempFileGuard::create("singland-editor-format", &content)?;
    let mut cmd = build_singbox_command(&bin);
    cmd.args([
        "format",
        "--config",
        tmp.path().to_string_lossy().as_ref(),
        "--disable-color",
    ]);

    match tokio::time::timeout(Duration::from_secs(10), cmd.output()).await {
        Ok(Ok(output)) if output.status.success() => {
            let formatted = String::from_utf8(output.stdout)
                .map_err(|e| format!("Formatted output is not valid UTF-8: {e}"))?;
            if !formatted.trim().is_empty() {
                return Ok(formatted);
            }
            serde_json::to_string_pretty(&parsed).map_err(|e| e.to_string())
        }
        _ => serde_json::to_string_pretty(&parsed).map_err(|e| e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_decode_unknown_field_diagnostic() {
        let stderr = r#"FATAL[0000] decode config at C:\Users\i\AppData\Local\Temp\singland-editor-check-1-1.json: outbounds[0].unknown_foo: json: unknown field "unknown_foo""#;
        let diags = parse_singbox_check_output(stderr, "");
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].severity, "error");
        assert_eq!(diags[0].json_path.as_deref(), Some("outbounds[0].unknown_foo"));
        assert_eq!(diags[0].message, r#"json: unknown field "unknown_foo""#);
        assert!(diags[0].migration_url.is_none());
    }

    #[test]
    fn parses_deprecation_with_migration_url_and_suppresses_env_footer() {
        let stderr = "\
ERROR[0000] decode config at /tmp/test.json: inbounds[0]: legacy inbound fields are deprecated in sing-box 1.11.0 and removed in sing-box 1.13.0, checkout migration: https://sing-box.sagernet.org/migration/#migrate-legacy-inbound-fields-to-rule-actions\n\
FATAL[0000] to continuing using this feature, set environment variable ENABLE_DEPRECATED_LEGACY_INBOUND_FIELDS=true";
        let diags = parse_singbox_check_output(stderr, "");
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].json_path.as_deref(), Some("inbounds[0]"));
        assert_eq!(
            diags[0].migration_url.as_deref(),
            Some("https://sing-box.sagernet.org/migration/#migrate-legacy-inbound-fields-to-rule-actions")
        );
    }

    #[test]
    fn parses_router_rule_and_endpoint_errors() {
        let stderr = "FATAL[0000] initialize router: rule[2]: outbound not found: missing-tag\nFATAL[0000] initialize endpoint[1]: missing domain resolver for domain server address";
        let diags = parse_singbox_check_output(stderr, "");
        assert_eq!(diags.len(), 2);
        assert_eq!(diags[0].json_path.as_deref(), Some("route.rules[2]"));
        assert_eq!(diags[0].message, "outbound not found: missing-tag");
        assert_eq!(diags[1].json_path.as_deref(), Some("endpoints[1]"));
        assert_eq!(
            diags[1].message,
            "missing domain resolver for domain server address"
        );
    }

    #[test]
    fn bundled_singbox_schema_check_and_format_work_if_available() {
        let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        let bin_name = if cfg!(target_os = "windows") {
            "sing-box.exe"
        } else {
            "sing-box"
        };
        let singbox_bin = manifest_dir
            .join("..")
            .join("..")
            .join("controller")
            .join("resources")
            .join("sing-box")
            .join(bin_name);
        if !singbox_bin.is_file() {
            return;
        }

        let schema_out = std::process::Command::new(&singbox_bin)
            .args(["schema"])
            .output()
            .expect("run sing-box schema");
        assert!(schema_out.status.success());
        let schema_val: Value =
            serde_json::from_slice(&schema_out.stdout).expect("schema valid json");
        assert!(schema_val.get("properties").is_some());
        assert!(schema_val.get("$defs").is_some());

        let tmp = TempFileGuard::create(
            "singland-editor-fmt-test",
            r#"{"outbounds":[{"type":"direct","tag":"direct"}]}"#,
        )
        .unwrap();
        let fmt_out = std::process::Command::new(&singbox_bin)
            .args(["format", "-c", tmp.path().to_string_lossy().as_ref()])
            .output()
            .expect("run sing-box format");
        assert!(fmt_out.status.success());
        assert!(String::from_utf8_lossy(&fmt_out.stdout).contains("\"outbounds\""));
    }
}
