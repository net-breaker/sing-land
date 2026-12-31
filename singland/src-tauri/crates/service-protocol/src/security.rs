use crate::paths::{GEOIP_DIR_NAME, GEOSITE_DIR_NAME};
use crate::protocol::ClashApiInfo;
use crate::{MAX_CONFIG_BYTES, TOKEN_HEX_LEN};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::fs;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;
use subtle::ConstantTimeEq;

pub const DEFAULT_CACHE_FILE_NAME: &str = "cache.db";
const CACHE_SIDECAR_SUFFIXES: &[&str] = &["-wal", "-shm", "-journal", ".lock"];

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CacheFileMetadata {
    pub exists: bool,
    pub size_bytes: u64,
    pub modified_ms: Option<i64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CacheClearStats {
    pub removed_bytes: u64,
    pub removed_files: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PrivilegeRequirement {
    pub required: bool,
    pub reasons: Vec<String>,
}

/// Generates a cryptographically secure 256-bit hex secret (64 lowercase hex characters).
pub fn generate_secure_secret() -> Result<String, String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|e| format!("Failed to generate OS random bytes: {e}"))?;
    Ok(hex_encode(&bytes))
}

/// Constant-time comparison for IPC authentication tokens.
pub fn verify_secret_constant_time(expected: &str, candidate: &str) -> bool {
    if expected.is_empty() || expected.len() != TOKEN_HEX_LEN {
        return false;
    }
    bool::from(expected.as_bytes().ct_eq(candidate.as_bytes()))
}

pub fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

pub fn sha256_file(path: &Path) -> Result<String, String> {
    let data = fs::read(path).map_err(|e| format!("Failed to read {}: {e}", path.display()))?;
    let digest = Sha256::digest(&data);
    Ok(hex_encode(&digest))
}

/// Validates a bundled GeoIP rule-set filename (`geoip-<name>.srs`) to prevent path traversal.
pub fn is_safe_geoip_filename(name: &str) -> bool {
    if name.len() > 128 {
        return false;
    }
    let lower = name.to_ascii_lowercase();
    if !lower.starts_with("geoip-") || !lower.ends_with(".srs") {
        return false;
    }
    let stem = &name["geoip-".len()..name.len() - ".srs".len()];
    !stem.is_empty()
        && !stem.contains("..")
        && stem
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

/// Validates a bundled Geosite rule-set filename (`geosite-<name>.srs`) to prevent path traversal.
/// Allows `!` and `@` used by upstream SagerNet/sing-geosite names (e.g. `geosite-geolocation-!cn.srs`,
/// `geosite-apple@cn.srs`).
pub fn is_safe_geosite_filename(name: &str) -> bool {
    if name.len() > 128 {
        return false;
    }
    let lower = name.to_ascii_lowercase();
    if !lower.starts_with("geosite-") || !lower.ends_with(".srs") {
        return false;
    }
    let stem = &name["geosite-".len()..name.len() - ".srs".len()];
    !stem.is_empty()
        && !stem.contains("..")
        && stem
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'!' | b'@'))
}

fn ruleset_dir_fingerprint(dir: &Path, is_safe: fn(&str) -> bool) -> Option<String> {
    let entries = fs::read_dir(dir).ok()?;
    let mut files: Vec<(String, PathBuf)> = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        if !meta.file_type().is_file() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if is_safe(name) {
            files.push((name.to_string(), path));
        }
    }
    if files.is_empty() {
        return None;
    }
    files.sort_by(|a, b| a.0.cmp(&b.0));

    let mut hasher = Sha256::new();
    for (name, path) in files {
        let data = fs::read(&path).ok()?;
        hasher.update(name.as_bytes());
        hasher.update([0u8]);
        hasher.update(&(data.len() as u64).to_le_bytes());
        hasher.update(&data);
    }
    Some(hex_encode(&hasher.finalize()))
}

/// Computes a deterministic SHA-256 fingerprint over all regular `geoip-*.srs` files in `dir`.
/// Returns `None` if the directory does not exist or contains no valid `.srs` files.
pub fn geoip_dir_fingerprint(dir: &Path) -> Option<String> {
    ruleset_dir_fingerprint(dir, is_safe_geoip_filename)
}

/// Computes a deterministic SHA-256 fingerprint over all regular `geosite-*.srs` files in `dir`.
/// Returns `None` if the directory does not exist or contains no valid `.srs` files.
pub fn geosite_dir_fingerprint(dir: &Path) -> Option<String> {
    ruleset_dir_fingerprint(dir, is_safe_geosite_filename)
}

fn sync_ruleset_dir(
    src_dir: &Path,
    dst_dir: &Path,
    kind_label: &str,
    is_safe: fn(&str) -> bool,
) -> Result<usize, String> {
    let src_meta = fs::symlink_metadata(src_dir)
        .map_err(|e| format!("Cannot inspect {kind_label} source dir {}: {e}", src_dir.display()))?;
    if !src_meta.file_type().is_dir() {
        return Err(format!(
            "{kind_label} source path must be a regular directory (symlinks are not allowed): {}",
            src_dir.display()
        ));
    }

    fs::create_dir_all(dst_dir)
        .map_err(|e| format!("Failed to create {kind_label} directory {}: {e}", dst_dir.display()))?;

    let mut synced_names = BTreeSet::new();
    let entries = fs::read_dir(src_dir)
        .map_err(|e| format!("Failed to read {kind_label} source dir {}: {e}", src_dir.display()))?;

    for entry in entries.flatten() {
        let src_path = entry.path();
        let Ok(meta) = fs::symlink_metadata(&src_path) else {
            continue;
        };
        if !meta.file_type().is_file() {
            continue;
        }
        let Some(name) = src_path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if !is_safe(name) {
            continue;
        }

        let dst_path = dst_dir.join(name);
        let tmp_path = dst_dir.join(format!("{name}.tmp"));
        fs::copy(&src_path, &tmp_path).map_err(|e| {
            format!(
                "Failed to copy {kind_label} rule-set {} to {}: {e}",
                src_path.display(),
                tmp_path.display()
            )
        })?;

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&tmp_path, fs::Permissions::from_mode(0o644));
        }

        if dst_path.exists() {
            let _ = fs::remove_file(&dst_path);
        }
        fs::rename(&tmp_path, &dst_path).map_err(|e| {
            format!(
                "Failed to install {kind_label} rule-set {} into {}: {e}",
                tmp_path.display(),
                dst_path.display()
            )
        })?;
        synced_names.insert(name.to_string());
    }

    if let Ok(dst_entries) = fs::read_dir(dst_dir) {
        for entry in dst_entries.flatten() {
            let path = entry.path();
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                if name.ends_with(".srs") && !synced_names.contains(name) {
                    let _ = fs::remove_file(&path);
                }
            }
        }
    }

    Ok(synced_names.len())
}

/// Copies all regular `geoip-*.srs` files from `src_dir` into `dst_dir` atomically,
/// rejecting symlinks and removing stale `.srs` files no longer present in `src_dir`.
pub fn sync_geoip_dir(src_dir: &Path, dst_dir: &Path) -> Result<usize, String> {
    sync_ruleset_dir(src_dir, dst_dir, "geoip", is_safe_geoip_filename)
}

/// Copies all regular `geosite-*.srs` files from `src_dir` into `dst_dir` atomically,
/// rejecting symlinks and removing stale `.srs` files no longer present in `src_dir`.
pub fn sync_geosite_dir(src_dir: &Path, dst_dir: &Path) -> Result<usize, String> {
    sync_ruleset_dir(src_dir, dst_dir, "geosite", is_safe_geosite_filename)
}

fn decode_url_filename_segment(segment: &str) -> String {
    segment
        .replace("%21", "!")
        .replace("%40", "@")
}

fn extract_safe_filename_from_url(url: &str, is_safe: fn(&str) -> bool) -> Option<String> {
    let without_query = url.split(['?', '#']).next()?;
    let segment = without_query.rsplit('/').next()?;
    let decoded = decode_url_filename_segment(segment);
    is_safe(&decoded).then(|| decoded.to_ascii_lowercase())
}

fn resolve_builtin_ruleset_filename(
    dir: &Path,
    url: Option<&str>,
    tag: Option<&str>,
    is_safe: fn(&str) -> bool,
) -> Option<String> {
    if !dir.is_dir() {
        return None;
    }
    let mut candidates: Vec<String> = Vec::new();
    if let Some(u) = url {
        if let Some(name) = extract_safe_filename_from_url(u, is_safe) {
            candidates.push(name);
        }
    }
    if let Some(t) = tag.map(str::trim).filter(|s| !s.is_empty()) {
        let lower = t.to_ascii_lowercase();
        let candidate = if lower.ends_with(".srs") {
            lower
        } else {
            format!("{lower}.srs")
        };
        if is_safe(&candidate) && !candidates.contains(&candidate) {
            candidates.push(candidate);
        }
    }

    for name in candidates {
        let full = dir.join(&name);
        if let Ok(meta) = fs::symlink_metadata(&full) {
            if meta.file_type().is_file() {
                return Some(name);
            }
        }
    }
    None
}

/// Wires bundled GeoIP (`<runtime_dir>/geoip/`) and Geosite (`<runtime_dir>/geosite/`) `.srs`
/// rule-sets into the runtime sing-box config without modifying the original user profile on disk:
/// - For `remote` rule-sets matching a bundled `geoip-*.srs` or `geosite-*.srs` with no explicit
///   `initial_path`, injects `"initial_path": "<dir>/<file>.srs"` so startup succeeds immediately
///   even offline or when the proxy is not yet ready, while keeping background remote updates working.
/// - For `local` rule-sets referencing a bare bundled filename (e.g. `"geoip-cn.srs"` or
///   `"geosite-cn.srs"`) when that file does not exist directly under `runtime_dir`, resolves it
///   to `"<dir>/<file>.srs"`.
fn apply_builtin_rule_sets(root: &mut Value, runtime_dir: &Path) {
    let geoip_dir = runtime_dir.join(GEOIP_DIR_NAME);
    let geosite_dir = runtime_dir.join(GEOSITE_DIR_NAME);
    if !geoip_dir.is_dir() && !geosite_dir.is_dir() {
        return;
    }

    let Some(rule_sets) = root
        .get_mut("route")
        .and_then(Value::as_object_mut)
        .and_then(|route| route.get_mut("rule_set"))
        .and_then(Value::as_array_mut)
    else {
        return;
    };

    let dirs: &[(&str, &Path, fn(&str) -> bool)] = &[
        (GEOIP_DIR_NAME, &geoip_dir, is_safe_geoip_filename),
        (GEOSITE_DIR_NAME, &geosite_dir, is_safe_geosite_filename),
    ];

    for rs in rule_sets {
        let Some(obj) = rs.as_object_mut() else {
            continue;
        };
        let rs_type = obj.get("type").and_then(Value::as_str).unwrap_or("");
        match rs_type {
            "remote" => {
                let has_initial_path = obj
                    .get("initial_path")
                    .and_then(Value::as_str)
                    .is_some_and(|s| !s.trim().is_empty());
                if has_initial_path {
                    continue;
                }
                let url = obj.get("url").and_then(Value::as_str);
                let tag = obj.get("tag").and_then(Value::as_str);
                for (dir_name, dir_path, is_safe) in dirs {
                    if let Some(file_name) =
                        resolve_builtin_ruleset_filename(dir_path, url, tag, *is_safe)
                    {
                        obj.insert(
                            "initial_path".to_string(),
                            Value::String(format!("{dir_name}/{file_name}")),
                        );
                        break;
                    }
                }
            }
            "local" => {
                let Some(path_str) = obj.get("path").and_then(Value::as_str).map(str::to_string)
                else {
                    continue;
                };
                if !runtime_dir.join(&path_str).exists() {
                    for (dir_name, dir_path, is_safe) in dirs {
                        if is_safe(&path_str) {
                            let candidate = dir_path.join(&path_str);
                            if fs::symlink_metadata(&candidate)
                                .map(|m| m.file_type().is_file())
                                .unwrap_or(false)
                            {
                                obj.insert(
                                    "path".to_string(),
                                    Value::String(format!("{dir_name}/{path_str}")),
                                );
                                break;
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

/// Inspects a sing-box JSON configuration to determine whether elevated privileges
/// are required (e.g., TUN, redirect, tproxy, system endpoints, or privileged ports < 1024 on Unix).
pub fn inspect_config_privileges(config_json: &str) -> PrivilegeRequirement {
    let Ok(root) = serde_json::from_str::<Value>(config_json) else {
        return PrivilegeRequirement {
            required: false,
            reasons: Vec::new(),
        };
    };

    let mut reasons = Vec::new();
    if let Some(inbounds) = root.get("inbounds").and_then(|v| v.as_array()) {
        for inbound in inbounds {
            let Some(inbound_type) = inbound.get("type").and_then(|v| v.as_str()) else {
                continue;
            };
            match inbound_type {
                "tun" => push_unique(&mut reasons, "tun_inbound"),
                "redirect" => push_unique(&mut reasons, "redirect_inbound"),
                "tproxy" => push_unique(&mut reasons, "tproxy_inbound"),
                _ => {}
            }

            #[cfg(unix)]
            if let Some(port) = inbound.get("listen_port").and_then(|v| v.as_u64()) {
                if (1..1024).contains(&port) {
                    push_unique(&mut reasons, "privileged_port");
                }
            }
        }
    }

    if let Some(endpoints) = root.get("endpoints").and_then(|v| v.as_array()) {
        for endpoint in endpoints {
            let Some(endpoint_type) = endpoint.get("type").and_then(|v| v.as_str()) else {
                continue;
            };
            match endpoint_type {
                "wireguard" => {
                    if endpoint
                        .get("system")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false)
                    {
                        push_unique(&mut reasons, "wireguard_system_endpoint");
                    }
                    #[cfg(unix)]
                    if let Some(port) = endpoint.get("listen_port").and_then(|v| v.as_u64()) {
                        if (1..1024).contains(&port) {
                            push_unique(&mut reasons, "privileged_port");
                        }
                    }
                }
                "tailscale" => {
                    if endpoint
                        .get("system_interface")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false)
                    {
                        push_unique(&mut reasons, "tailscale_system_interface");
                    }
                }
                _ => {}
            }
        }
    }

    PrivilegeRequirement {
        required: !reasons.is_empty(),
        reasons,
    }
}

fn push_unique(vec: &mut Vec<String>, item: &str) {
    if !vec.iter().any(|existing| existing == item) {
        vec.push(item.to_string());
    }
}

pub fn parse_external_controller(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return Err("Empty external_controller".to_string());
    }

    let (scheme, host_port) = if let Some(rest) = trimmed.strip_prefix("http://") {
        ("http://", rest)
    } else if let Some(rest) = trimmed.strip_prefix("https://") {
        ("https://", rest)
    } else {
        ("http://", trimmed)
    };

    if let Some(port) = host_port.strip_prefix(':') {
        if port.is_empty() {
            return Err(format!("Invalid external_controller: {raw}"));
        }
        return Ok(format!("{scheme}127.0.0.1:{port}"));
    }

    if let Some(rest) = host_port.strip_prefix('[') {
        if let Some((host, port_part)) = rest.split_once(']') {
            let port = port_part.strip_prefix(':').unwrap_or("");
            if port.is_empty() {
                return Err(format!("Invalid external_controller: {raw}"));
            }
            if host == "::" || host.is_empty() {
                return Ok(format!("{scheme}127.0.0.1:{port}"));
            }
            return Ok(format!("{scheme}[{host}]:{port}"));
        }
        return Err(format!("Invalid external_controller: {raw}"));
    }

    if let Some((host, port)) = host_port.rsplit_once(':') {
        if port.is_empty() {
            return Err(format!("Invalid external_controller: {raw}"));
        }
        let connect_host = if host.is_empty() || host == "0.0.0.0" || host == "::" {
            "127.0.0.1"
        } else {
            host
        };
        return Ok(format!("{scheme}{connect_host}:{port}"));
    }

    Err(format!("Invalid external_controller: {raw}"))
}

fn pick_free_local_port() -> Result<u16, String> {
    let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    listener
        .local_addr()
        .map(|addr| addr.port())
        .map_err(|e| e.to_string())
}

/// Validates a sing-box JSON configuration payload, ensures a local Clash API controller is
/// available, and atomically writes the sanitized runtime config into `runtime_dir`.
///
/// The privileged daemon ONLY runs configs written into its own protected `runtime_dir`, never
/// directly following arbitrary user-supplied filesystem paths (preventing symlink / TOCTOU
/// attacks).
pub fn prepare_runtime_config_json(
    config_json: &str,
    runtime_dir: &Path,
) -> Result<(PathBuf, Option<ClashApiInfo>), String> {
    if config_json.len() > MAX_CONFIG_BYTES {
        return Err(format!(
            "Configuration exceeds maximum size of {} bytes",
            MAX_CONFIG_BYTES
        ));
    }

    let mut root: Value =
        serde_json::from_str(config_json).map_err(|e| format!("Invalid sing-box JSON config: {e}"))?;
    if !root.is_object() {
        return Err("sing-box configuration root must be a JSON object".to_string());
    }

    let cache_file_enabled = root
        .get("experimental")
        .and_then(|e| e.get("cache_file"))
        .and_then(|c| c.get("enabled"))
        .and_then(|v| v.as_bool())
        .unwrap_or(false);

    let existing_controller = root
        .get("experimental")
        .and_then(|e| e.get("clash_api"))
        .and_then(|c| c.get("external_controller"))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    let clash_api = if let Some(controller) = existing_controller {
        let base_url = parse_external_controller(&controller)?;
        let secret = root
            .get("experimental")
            .and_then(|e| e.get("clash_api"))
            .and_then(|c| c.get("secret"))
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .map(str::to_string);

        Some(ClashApiInfo {
            base_url,
            secret,
            cache_file_enabled,
        })
    } else {
        let port = pick_free_local_port()?;
        let secret = generate_secure_secret()?;
        let controller_addr = format!("127.0.0.1:{port}");

        let root_obj = root.as_object_mut().expect("verified object above");
        let experimental = root_obj
            .entry("experimental".to_string())
            .or_insert_with(|| Value::Object(Map::new()));
        if !experimental.is_object() {
            *experimental = Value::Object(Map::new());
        }
        let exp_obj = experimental.as_object_mut().expect("experimental is object");

        let clash_api_val = exp_obj
            .entry("clash_api".to_string())
            .or_insert_with(|| Value::Object(Map::new()));
        if !clash_api_val.is_object() {
            *clash_api_val = Value::Object(Map::new());
        }
        let clash_obj = clash_api_val.as_object_mut().expect("clash_api is object");
        clash_obj.insert(
            "external_controller".to_string(),
            Value::String(controller_addr.clone()),
        );
        clash_obj.insert("secret".to_string(), Value::String(secret.clone()));

        Some(ClashApiInfo {
            base_url: format!("http://{controller_addr}"),
            secret: Some(secret),
            cache_file_enabled,
        })
    };

    apply_builtin_rule_sets(&mut root, runtime_dir);

    fs::create_dir_all(runtime_dir).map_err(|e| e.to_string())?;
    let runtime_config_path = runtime_dir.join("runtime-config.json");
    let tmp_path = runtime_dir.join("runtime-config.json.tmp");
    let serialized = serde_json::to_string_pretty(&root).map_err(|e| e.to_string())?;
    fs::write(&tmp_path, serialized).map_err(|e| e.to_string())?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&tmp_path, fs::Permissions::from_mode(0o600));
    }

    fs::rename(&tmp_path, &runtime_config_path).map_err(|e| e.to_string())?;
    Ok((runtime_config_path, clash_api))
}

/// Validates a Windows SID string to avoid SDDL injection when embedding it into an ACL.
pub fn is_valid_windows_sid(sid: &str) -> bool {
    let Some(rest) = sid.strip_prefix("S-1-") else {
        return false;
    };
    if rest.is_empty() || sid.len() > 184 {
        return false;
    }
    rest.split('-')
        .all(|seg| !seg.is_empty() && seg.bytes().all(|b| b.is_ascii_digit()))
}

/// Validates a relative sing-box `cache_file.path` to prevent path traversal or arbitrary file deletion.
/// Only allows relative POSIX-style paths ending in `.db` without `..`, drive letters, or backslashes.
pub fn is_safe_cache_relative_path(raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 180 {
        return false;
    }
    if trimmed.starts_with('/') || trimmed.contains('\\') || trimmed.contains(':') {
        return false;
    }
    let segments: Vec<&str> = trimmed.split('/').collect();
    if segments.is_empty() {
        return false;
    }
    for seg in &segments {
        if seg.is_empty() || *seg == "." || *seg == ".." {
            return false;
        }
        if !seg
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        {
            return false;
        }
    }
    let file_name = segments.last().copied().unwrap_or("");
    let lower = file_name.to_ascii_lowercase();
    lower.ends_with(".db") && lower.len() > ".db".len()
}

/// Resolves a safe cache file path strictly inside `runtime_dir` (defaulting to `cache.db`),
/// rejecting symlinks along intermediate segments.
pub fn resolve_safe_cache_path(
    runtime_dir: &Path,
    relative_path: Option<&str>,
) -> Result<PathBuf, String> {
    let rel = relative_path
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(DEFAULT_CACHE_FILE_NAME);
    if !is_safe_cache_relative_path(rel) {
        return Err(format!("Unsafe cache file path '{rel}'"));
    }

    let mut current = runtime_dir.to_path_buf();
    let segments: Vec<&str> = rel.split('/').collect();
    for (idx, seg) in segments.iter().enumerate() {
        current.push(seg);
        if idx + 1 < segments.len() {
            if let Ok(meta) = fs::symlink_metadata(&current) {
                if !meta.file_type().is_dir() {
                    return Err(format!(
                        "Cache directory segment is not a regular directory: {}",
                        current.display()
                    ));
                }
            }
        }
    }

    Ok(current)
}

fn cache_candidate_paths(primary: &Path) -> Vec<PathBuf> {
    let mut out = vec![primary.to_path_buf()];
    if let Some(file_name) = primary.file_name().and_then(|n| n.to_str()) {
        for suffix in CACHE_SIDECAR_SUFFIXES {
            out.push(primary.with_file_name(format!("{file_name}{suffix}")));
        }
    }
    out
}

/// Inspects `cache.db` (and any sidecar files) inside `runtime_dir`.
pub fn inspect_cache_file(
    runtime_dir: &Path,
    relative_path: Option<&str>,
) -> Result<CacheFileMetadata, String> {
    let primary = resolve_safe_cache_path(runtime_dir, relative_path)?;
    let mut exists = false;
    let mut total_size: u64 = 0;
    let mut latest_modified_ms: Option<i64> = None;

    for candidate in cache_candidate_paths(&primary) {
        let meta = match fs::symlink_metadata(&candidate) {
            Ok(m) => m,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => {
                return Err(format!(
                    "Failed to inspect cache file {}: {e}",
                    candidate.display()
                ))
            }
        };
        if !meta.file_type().is_file() {
            continue;
        }
        exists = true;
        total_size = total_size.saturating_add(meta.len());
        if let Ok(modified) = meta.modified() {
            if let Ok(dur) = modified.duration_since(UNIX_EPOCH) {
                let ms = dur.as_millis() as i64;
                latest_modified_ms = Some(match latest_modified_ms {
                    Some(prev) => prev.max(ms),
                    None => ms,
                });
            }
        }
    }

    Ok(CacheFileMetadata {
        exists,
        size_bytes: total_size,
        modified_ms: latest_modified_ms,
    })
}

/// Deletes `cache.db` (and any SQLite/bbolt sidecar files) strictly inside `runtime_dir`.
/// Callers must ensure sing-box is stopped first so file locks are released on Windows.
pub fn clear_cache_file(
    runtime_dir: &Path,
    relative_path: Option<&str>,
) -> Result<CacheClearStats, String> {
    let primary = resolve_safe_cache_path(runtime_dir, relative_path)?;
    let mut removed_bytes: u64 = 0;
    let mut removed_files: u32 = 0;

    for candidate in cache_candidate_paths(&primary) {
        let meta = match fs::symlink_metadata(&candidate) {
            Ok(m) => m,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => {
                return Err(format!(
                    "Failed to inspect cache file {}: {e}",
                    candidate.display()
                ))
            }
        };
        if !meta.file_type().is_file() {
            return Err(format!(
                "Refusing to remove non-regular cache path: {}",
                candidate.display()
            ));
        }
        let len = meta.len();
        fs::remove_file(&candidate).map_err(|e| {
            format!("Failed to remove cache file {}: {e}", candidate.display())
        })?;
        removed_bytes = removed_bytes.saturating_add(len);
        removed_files = removed_files.saturating_add(1);
    }

    Ok(CacheClearStats {
        removed_bytes,
        removed_files,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn generates_and_verifies_secrets_in_constant_time() {
        let s1 = generate_secure_secret().unwrap();
        let s2 = generate_secure_secret().unwrap();
        assert_eq!(s1.len(), TOKEN_HEX_LEN);
        assert_ne!(s1, s2);
        assert!(verify_secret_constant_time(&s1, &s1));
        assert!(!verify_secret_constant_time(&s1, &s2));
        assert!(!verify_secret_constant_time(&s1, "short"));
        assert!(!verify_secret_constant_time("", ""));
    }

    #[test]
    fn detects_privileged_inbounds() {
        let tun_cfg = r#"{"inbounds":[{"type":"tun","interface_name":"singtun0"}]}"#;
        let res = inspect_config_privileges(tun_cfg);
        assert!(res.required);
        assert_eq!(res.reasons, vec!["tun_inbound"]);

        let mixed_cfg = r#"{"inbounds":[{"type":"mixed","listen_port":7890}]}"#;
        let res2 = inspect_config_privileges(mixed_cfg);
        assert!(!res2.required);
        assert!(res2.reasons.is_empty());

        let tproxy_cfg = r#"{"inbounds":[{"type":"redirect"},{"type":"tproxy"}]}"#;
        let res3 = inspect_config_privileges(tproxy_cfg);
        assert!(res3.required);
        assert_eq!(res3.reasons, vec!["redirect_inbound", "tproxy_inbound"]);
    }

    #[test]
    fn detects_privileged_endpoints() {
        let userspace_cfg = r#"{
            "endpoints": [
                {"type": "wireguard", "tag": "wg-u", "system": false},
                {"type": "tailscale", "tag": "ts-u", "system_interface": false}
            ]
        }"#;
        let res = inspect_config_privileges(userspace_cfg);
        assert!(!res.required);
        assert!(res.reasons.is_empty());

        let system_cfg = r#"{
            "endpoints": [
                {"type": "wireguard", "tag": "wg-s", "system": true},
                {"type": "tailscale", "tag": "ts-s", "system_interface": true}
            ]
        }"#;
        let res2 = inspect_config_privileges(system_cfg);
        assert!(res2.required);
        assert_eq!(
            res2.reasons,
            vec!["wireguard_system_endpoint", "tailscale_system_interface"]
        );
    }

    #[test]
    fn validates_windows_sids() {
        assert!(is_valid_windows_sid("S-1-5-21-3623811015-3361044348-30300820-1013"));
        assert!(is_valid_windows_sid("S-1-5-18"));
        assert!(!is_valid_windows_sid("S-1-5-21)(A;;GA;;;WD"));
        assert!(!is_valid_windows_sid(""));
        assert!(!is_valid_windows_sid("invalid"));
    }

    #[test]
    fn prepares_runtime_config_json_safely() {
        let tmp_dir = std::env::temp_dir().join(format!(
            "singland-proto-test-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&tmp_dir).unwrap();

        let (path, info) =
            prepare_runtime_config_json(r#"{"outbounds":[]}"#, &tmp_dir).unwrap();
        assert!(path.exists());
        let info = info.expect("clash api injected");
        assert!(info.base_url.starts_with("http://127.0.0.1:"));
        assert_eq!(info.secret.as_deref().map(str::len), Some(TOKEN_HEX_LEN));

        assert!(prepare_runtime_config_json("not json", &tmp_dir).is_err());
        assert!(prepare_runtime_config_json("[1,2,3]", &tmp_dir).is_err());

        let _ = fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn validates_syncs_and_fingerprints_geoip_dir() {
        assert!(is_safe_geoip_filename("geoip-cn.srs"));
        assert!(is_safe_geoip_filename("geoip-us.srs"));
        assert!(!is_safe_geoip_filename("../geoip-cn.srs"));
        assert!(!is_safe_geoip_filename("geoip-cn.db"));
        assert!(!is_safe_geoip_filename("geosite-cn.srs"));
        assert!(!is_safe_geoip_filename("geoip-.srs"));

        let base = std::env::temp_dir().join(format!(
            "singland-geoip-test-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let src = base.join("src");
        let dst = base.join("dst");
        fs::create_dir_all(&src).unwrap();
        fs::write(src.join("geoip-cn.srs"), b"cn-v1").unwrap();
        fs::write(src.join("geoip-us.srs"), b"us-v1").unwrap();
        fs::write(src.join("ignored.txt"), b"nope").unwrap();

        let count = sync_geoip_dir(&src, &dst).unwrap();
        assert_eq!(count, 2);
        assert!(dst.join("geoip-cn.srs").is_file());
        assert!(dst.join("geoip-us.srs").is_file());
        assert!(!dst.join("ignored.txt").exists());
        assert_eq!(geoip_dir_fingerprint(&src), geoip_dir_fingerprint(&dst));

        // Remove geoip-us from src and update geoip-cn; stale dst file must be cleaned up.
        fs::remove_file(src.join("geoip-us.srs")).unwrap();
        fs::write(src.join("geoip-cn.srs"), b"cn-v2").unwrap();
        let prev_fp = geoip_dir_fingerprint(&dst);
        let count2 = sync_geoip_dir(&src, &dst).unwrap();
        assert_eq!(count2, 1);
        assert!(!dst.join("geoip-us.srs").exists());
        assert_ne!(prev_fp, geoip_dir_fingerprint(&dst));
        assert_eq!(geoip_dir_fingerprint(&src), geoip_dir_fingerprint(&dst));

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn injects_builtin_geoip_rule_sets_into_runtime_config() {
        let runtime_dir = std::env::temp_dir().join(format!(
            "singland-geoip-cfg-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let geoip_dir = runtime_dir.join(GEOIP_DIR_NAME);
        fs::create_dir_all(&geoip_dir).unwrap();
        fs::write(geoip_dir.join("geoip-cn.srs"), b"dummy-cn").unwrap();
        fs::write(geoip_dir.join("geoip-jp.srs"), b"dummy-jp").unwrap();

        let raw = r#"{
            "outbounds": [],
            "route": {
                "rule_set": [
                    {
                        "type": "remote",
                        "tag": "geoip-cn",
                        "format": "binary",
                        "url": "https://raw.githubusercontent.com/SagerNet/sing-geoip/rule-set/geoip-cn.srs"
                    },
                    {
                        "type": "remote",
                        "tag": "custom-jp",
                        "format": "binary",
                        "url": "https://example.com/rules/geoip-jp.srs?v=1",
                        "initial_path": "custom/jp.srs"
                    },
                    {
                        "type": "local",
                        "tag": "local-cn",
                        "format": "binary",
                        "path": "geoip-cn.srs"
                    },
                    {
                        "type": "remote",
                        "tag": "geoip-missing",
                        "format": "binary",
                        "url": "https://example.com/geoip-missing.srs"
                    }
                ]
            }
        }"#;

        let (cfg_path, _) = prepare_runtime_config_json(raw, &runtime_dir).unwrap();
        let parsed: Value = serde_json::from_str(&fs::read_to_string(&cfg_path).unwrap()).unwrap();
        let rule_sets = parsed["route"]["rule_set"].as_array().unwrap();

        assert_eq!(rule_sets[0]["initial_path"].as_str(), Some("geoip/geoip-cn.srs"));
        // Explicit initial_path must be preserved untouched.
        assert_eq!(rule_sets[1]["initial_path"].as_str(), Some("custom/jp.srs"));
        // Bare local filename resolves into bundled geoip/ directory.
        assert_eq!(rule_sets[2]["path"].as_str(), Some("geoip/geoip-cn.srs"));
        // Missing bundled file leaves remote rule-set unmodified.
        assert!(rule_sets[3].get("initial_path").is_none());

        let _ = fs::remove_dir_all(&runtime_dir);
    }

    #[test]
    fn validates_syncs_and_injects_builtin_geosite_rule_sets() {
        assert!(is_safe_geosite_filename("geosite-cn.srs"));
        assert!(is_safe_geosite_filename("geosite-geolocation-!cn.srs"));
        assert!(is_safe_geosite_filename("geosite-apple@cn.srs"));
        assert!(!is_safe_geosite_filename("../geosite-cn.srs"));
        assert!(!is_safe_geosite_filename("geoip-cn.srs"));
        assert!(!is_safe_geosite_filename("geosite-.srs"));

        let base = std::env::temp_dir().join(format!(
            "singland-geosite-test-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let src = base.join("src");
        let runtime_dir = base.join("runtime");
        let geosite_dir = runtime_dir.join(GEOSITE_DIR_NAME);
        fs::create_dir_all(&src).unwrap();
        fs::write(src.join("geosite-cn.srs"), b"site-cn").unwrap();
        fs::write(src.join("geosite-geolocation-!cn.srs"), b"site-not-cn").unwrap();
        fs::write(src.join("geosite-apple@cn.srs"), b"site-apple-cn").unwrap();
        fs::write(src.join("ignored.txt"), b"nope").unwrap();

        let count = sync_geosite_dir(&src, &geosite_dir).unwrap();
        assert_eq!(count, 3);
        assert_eq!(geosite_dir_fingerprint(&src), geosite_dir_fingerprint(&geosite_dir));

        let raw = r#"{
            "outbounds": [],
            "route": {
                "rule_set": [
                    {
                        "type": "remote",
                        "tag": "geosite-cn",
                        "format": "binary",
                        "url": "https://raw.githubusercontent.com/SagerNet/sing-geosite/rule-set/geosite-cn.srs"
                    },
                    {
                        "type": "remote",
                        "tag": "non-cn",
                        "format": "binary",
                        "url": "https://raw.githubusercontent.com/SagerNet/sing-geosite/rule-set/geosite-geolocation-%21cn.srs"
                    },
                    {
                        "type": "local",
                        "tag": "apple-cn",
                        "format": "binary",
                        "path": "geosite-apple@cn.srs"
                    },
                    {
                        "type": "remote",
                        "tag": "geosite-unknown",
                        "format": "binary",
                        "url": "https://example.com/geosite-unknown.srs"
                    }
                ]
            }
        }"#;

        let (cfg_path, _) = prepare_runtime_config_json(raw, &runtime_dir).unwrap();
        let parsed: Value = serde_json::from_str(&fs::read_to_string(&cfg_path).unwrap()).unwrap();
        let rule_sets = parsed["route"]["rule_set"].as_array().unwrap();

        assert_eq!(
            rule_sets[0]["initial_path"].as_str(),
            Some("geosite/geosite-cn.srs")
        );
        assert_eq!(
            rule_sets[1]["initial_path"].as_str(),
            Some("geosite/geosite-geolocation-!cn.srs")
        );
        assert_eq!(
            rule_sets[2]["path"].as_str(),
            Some("geosite/geosite-apple@cn.srs")
        );
        assert!(rule_sets[3].get("initial_path").is_none());

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn validates_inspects_and_clears_cache_files_safely() {
        assert!(is_safe_cache_relative_path("cache.db"));
        assert!(is_safe_cache_relative_path("sub/my_cache-1.db"));
        assert!(!is_safe_cache_relative_path(""));
        assert!(!is_safe_cache_relative_path("../cache.db"));
        assert!(!is_safe_cache_relative_path("/etc/cache.db"));
        assert!(!is_safe_cache_relative_path(r"C:\cache.db"));
        assert!(!is_safe_cache_relative_path("sub\\cache.db"));
        assert!(!is_safe_cache_relative_path("runtime-config.json"));
        assert!(!is_safe_cache_relative_path(".db"));

        let runtime_dir = std::env::temp_dir().join(format!(
            "singland-cache-sec-test-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&runtime_dir).unwrap();

        let empty = inspect_cache_file(&runtime_dir, None).unwrap();
        assert!(!empty.exists);
        assert_eq!(empty.size_bytes, 0);

        fs::write(runtime_dir.join("cache.db"), b"1234567890").unwrap();
        fs::write(runtime_dir.join("cache.db-wal"), b"abcd").unwrap();

        let info = inspect_cache_file(&runtime_dir, None).unwrap();
        assert!(info.exists);
        assert_eq!(info.size_bytes, 14);
        assert!(info.modified_ms.is_some());

        let stats = clear_cache_file(&runtime_dir, None).unwrap();
        assert_eq!(stats.removed_files, 2);
        assert_eq!(stats.removed_bytes, 14);
        assert!(!runtime_dir.join("cache.db").exists());
        assert!(!runtime_dir.join("cache.db-wal").exists());

        // Second clear is idempotent
        let stats2 = clear_cache_file(&runtime_dir, None).unwrap();
        assert_eq!(stats2.removed_files, 0);
        assert_eq!(stats2.removed_bytes, 0);

        // Unsafe path rejected
        assert!(clear_cache_file(&runtime_dir, Some("../evil.db")).is_err());

        let _ = fs::remove_dir_all(&runtime_dir);
    }
}
