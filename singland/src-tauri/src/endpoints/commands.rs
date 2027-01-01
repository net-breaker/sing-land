#[allow(unused_imports)]
use super::*;

#[tauri::command]
pub fn get_managed_endpoints(settings: State<'_, SettingsManager>) -> Vec<ManagedEndpoint> {
    load_managed_endpoints(&settings)
}

#[tauri::command]
pub async fn save_managed_endpoints(
    app: AppHandle,
    endpoints: Vec<ManagedEndpoint>,
    settings: State<'_, SettingsManager>,
    singbox: State<'_, SingboxManager>,
) -> Result<Vec<ManagedEndpoint>, String> {
    let prev = load_managed_endpoints(&settings);
    let saved = persist_managed_endpoints(&settings, &endpoints)?;
    let _ = app.emit("endpoints://updated", &saved);

    if prev != saved && singbox.status().await == "running" {
        if let Some(profile_path) = singbox.current_profile_path().await {
            if let Err(err) = singbox.restart(app.clone(), profile_path).await {
                tracing::error!(
                    category = "Endpoints",
                    "Failed to restart sing-box after saving endpoints: {}",
                    err
                );
                return Err(err);
            }
        }
    }

    Ok(saved)
}

#[tauri::command]
pub fn get_endpoints_overview(
    profile_path: Option<String>,
    settings: State<'_, SettingsManager>,
) -> Result<EndpointsOverviewDto, String> {
    let managed = load_managed_endpoints(&settings);
    let (profile_endpoints, outbounds) =
        inspect_profile_endpoints(profile_path.as_deref(), &managed)?;
    let runtime_hints = get_runtime_hints_snapshot();
    Ok(EndpointsOverviewDto {
        profile_endpoints,
        outbounds,
        runtime_hints,
    })
}

#[tauri::command]
pub async fn generate_wireguard_keypair(
    config: State<'_, AppConfig>,
) -> Result<WireGuardKeypairDto, String> {
    let bin = config.resolve_singbox_binary()?;
    let mut cmd = Command::new(&bin);
    cmd.args(["generate", "wg-keypair"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    #[cfg(target_os = "windows")]
    {
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let output = cmd
        .output()
        .await
        .map_err(|e| format!("Failed to execute sing-box generate wg-keypair: {e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "sing-box generate wg-keypair failed: {}",
            stderr.trim()
        ));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut private_key = String::new();
    let mut public_key = String::new();

    for line in stdout.lines() {
        let trimmed = line.trim();
        if let Some(val) = trimmed.strip_prefix("PrivateKey:") {
            private_key = val.trim().to_string();
        } else if let Some(val) = trimmed.strip_prefix("PublicKey:") {
            public_key = val.trim().to_string();
        }
    }

    if private_key.is_empty() || public_key.is_empty() {
        return Err(format!(
            "Unexpected output from sing-box generate wg-keypair: {}",
            stdout.trim()
        ));
    }

    Ok(WireGuardKeypairDto {
        private_key,
        public_key,
    })
}

#[tauri::command]
pub fn parse_wireguard_conf(content: String) -> Result<ParsedWireGuardConfDto, String> {
    parse_wireguard_conf_text(&content)
}

#[tauri::command]
pub fn format_wireguard_conf(
    tag: String,
    config: WireGuardEndpointConfig,
) -> Result<String, String> {
    format_wireguard_conf_text(&tag, &config)
}

#[tauri::command]
pub fn export_wireguard_conf(path: String, content: String) -> Result<(), String> {
    let target = Path::new(path.trim());
    if path.trim().is_empty() {
        return Err("Export path cannot be empty".to_string());
    }
    let ext = target
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();
    if ext != "conf" && ext != "txt" {
        return Err("WireGuard export path must use .conf or .txt extension".to_string());
    }
    if let Some(parent) = target.parent() {
        if !parent.as_os_str().is_empty() && !parent.exists() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create export directory: {e}"))?;
        }
    }
    crate::profiles::write_file_atomic(target, &content)
        .map_err(|e| format!("Failed to write WireGuard config file: {e}"))?;
    tracing::info!(
        category = "Endpoints",
        "Exported WireGuard config to {}",
        target.display()
    );
    Ok(())
}

#[tauri::command]
pub async fn clear_tailscale_state(
    app: AppHandle,
    endpoint_id: String,
    config: State<'_, AppConfig>,
    singbox: State<'_, SingboxManager>,
) -> Result<(), String> {
    let segment = sanitize_state_dir_segment(endpoint_id.trim());
    let state_dir = config
        .singbox_directory
        .join("endpoints")
        .join("tailscale")
        .join(&segment);

    if state_dir.exists() {
        fs::remove_dir_all(&state_dir)
            .map_err(|e| format!("Failed to clear Tailscale state directory: {e}"))?;
    }

    // Also clear any cached runtime hint so UI reflects fresh auth state.
    reset_runtime_hints(&app);

    if singbox.status().await == "running" {
        if let Some(profile_path) = singbox.current_profile_path().await {
            let _ = singbox.restart(app, profile_path).await;
        }
    }

    Ok(())
}

