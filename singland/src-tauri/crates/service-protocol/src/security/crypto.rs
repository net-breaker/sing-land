#[allow(unused_imports)]
use super::*;

pub const DEFAULT_CACHE_FILE_NAME: &str = "cache.db";
pub(super) const CACHE_SIDECAR_SUFFIXES: &[&str] = &["-wal", "-shm", "-journal", ".lock"];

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

