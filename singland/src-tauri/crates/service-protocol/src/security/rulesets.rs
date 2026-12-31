#[allow(unused_imports)]
use super::*;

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

pub(super) fn ruleset_dir_fingerprint(dir: &Path, is_safe: fn(&str) -> bool) -> Option<String> {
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
        hasher.update((data.len() as u64).to_le_bytes());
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

pub(super) fn sync_ruleset_dir(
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

pub(super) fn decode_url_filename_segment(segment: &str) -> String {
    segment
        .replace("%21", "!")
        .replace("%40", "@")
}

pub(super) fn extract_safe_filename_from_url(url: &str, is_safe: fn(&str) -> bool) -> Option<String> {
    let without_query = url.split(['?', '#']).next()?;
    let segment = without_query.rsplit('/').next()?;
    let decoded = decode_url_filename_segment(segment);
    is_safe(&decoded).then(|| decoded.to_ascii_lowercase())
}

pub(super) fn resolve_builtin_ruleset_filename(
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
pub(super) fn apply_builtin_rule_sets(root: &mut Value, runtime_dir: &Path) {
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

    type RulesetDirSpec<'a> = (&'a str, &'a Path, fn(&str) -> bool);
    let dirs: &[RulesetDirSpec<'_>] = &[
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

