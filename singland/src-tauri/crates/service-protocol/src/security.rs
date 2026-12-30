use crate::protocol::ClashApiInfo;
use crate::{MAX_CONFIG_BYTES, TOKEN_HEX_LEN};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use std::fs;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use subtle::ConstantTimeEq;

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

/// Inspects a sing-box JSON configuration to determine whether elevated privileges
/// are required (e.g., TUN, redirect, tproxy, or privileged ports < 1024 on Unix).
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
}
