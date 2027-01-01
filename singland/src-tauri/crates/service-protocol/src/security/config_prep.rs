#[allow(unused_imports)]
use super::*;

/// Inspects a parsed sing-box JSON `Value` to determine whether elevated privileges
/// are required (e.g., TUN, redirect, tproxy, system endpoints, or privileged ports < 1024 on Unix).
pub fn inspect_config_privileges_value(root: &Value) -> PrivilegeRequirement {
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
                "tailscale"
                    if endpoint
                        .get("system_interface")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false) =>
                {
                    push_unique(&mut reasons, "tailscale_system_interface");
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

/// Inspects a sing-box JSON configuration to determine whether elevated privileges
/// are required (e.g., TUN, redirect, tproxy, system endpoints, or privileged ports < 1024 on Unix).
pub fn inspect_config_privileges(config_json: &str) -> PrivilegeRequirement {
    let Ok(root) = serde_json::from_str::<Value>(config_json) else {
        return PrivilegeRequirement {
            required: false,
            reasons: Vec::new(),
        };
    };
    inspect_config_privileges_value(&root)
}

pub(super) fn push_unique(vec: &mut Vec<String>, item: &str) {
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

pub(super) fn pick_free_local_port() -> Result<u16, String> {
    let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    listener
        .local_addr()
        .map(|addr| addr.port())
        .map_err(|e| e.to_string())
}

/// Validates an already-parsed sing-box JSON `Value`, ensures a local Clash API controller is
/// available, wires bundled rule-sets, and atomically writes the sanitized runtime config into
/// `runtime_dir` using compact JSON serialization.
pub fn prepare_runtime_config_value(
    root: &mut Value,
    runtime_dir: &Path,
) -> Result<(PathBuf, Option<ClashApiInfo>), String> {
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

    apply_builtin_rule_sets(root, runtime_dir);

    fs::create_dir_all(runtime_dir).map_err(|e| e.to_string())?;
    let runtime_config_path = runtime_dir.join("runtime-config.json");
    let tmp_path = runtime_dir.join("runtime-config.json.tmp");
    let serialized = serde_json::to_string(root).map_err(|e| e.to_string())?;
    if serialized.len() > MAX_CONFIG_BYTES {
        return Err(format!(
            "Configuration exceeds maximum size of {} bytes",
            MAX_CONFIG_BYTES
        ));
    }
    fs::write(&tmp_path, serialized).map_err(|e| e.to_string())?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&tmp_path, fs::Permissions::from_mode(0o600));
    }

    fs::rename(&tmp_path, &runtime_config_path).map_err(|e| e.to_string())?;
    Ok((runtime_config_path, clash_api))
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
    prepare_runtime_config_value(&mut root, runtime_dir)
}

