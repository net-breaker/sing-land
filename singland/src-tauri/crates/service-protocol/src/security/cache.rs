#[allow(unused_imports)]
use super::*;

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

pub(super) fn cache_candidate_paths(primary: &Path) -> Vec<PathBuf> {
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

