#[allow(unused_imports)]
use super::*;

#[tauri::command]
pub fn get_dns_settings(settings: State<'_, SettingsManager>) -> DnsSettings {
    load_dns_settings(&settings)
}

#[tauri::command]
pub async fn save_dns_settings(
    dns_settings: DnsSettings,
    app: AppHandle,
    settings: State<'_, SettingsManager>,
) -> Result<SaveDnsSettingsResult, String> {
    let previous = load_dns_settings(&settings);
    let saved = persist_dns_settings(&settings, &dns_settings)?;
    let core_restart_required = previous != saved;

    let _ = app.emit("dns://settings-changed", &saved);

    Ok(SaveDnsSettingsResult {
        settings: saved,
        core_restart_required,
    })
}

#[tauri::command]
pub async fn get_dns_overview(
    profile_path: Option<String>,
    config: State<'_, AppConfig>,
    settings: State<'_, SettingsManager>,
    singbox: State<'_, SingboxManager>,
    service_client: State<'_, PrivilegedServiceClient>,
) -> Result<DnsOverviewDto, String> {
    let dns_settings = load_dns_settings(&settings);
    let proxy_settings = load_proxy_settings(&settings);
    let managed_endpoints = load_managed_endpoints(&settings);

    let singbox_status = singbox.status().await;
    let active_backend = singbox.active_backend().await;

    let resolved_profile = profile_path
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .or(singbox.current_profile_path().await);

    let mut baseline_json: Option<String> = None;
    let mut effective_json: Option<String> = None;
    let mut cache_rel_path = DEFAULT_CACHE_FILE_NAME.to_string();

    if let Some(ref path) = resolved_profile {
        if Path::new(path).is_file() {
            if let Ok(raw) = fs::read_to_string(path) {
                if let Ok(migrated) = migrate_legacy_singbox_config(&raw) {
                    let with_proxy =
                        apply_proxy_settings_to_config(&migrated.config_json, &proxy_settings)
                            .unwrap_or_else(|_| migrated.config_json.clone());
                    let base_with_ep =
                        apply_endpoints_to_config(&with_proxy, &managed_endpoints)
                            .unwrap_or_else(|_| with_proxy.clone());

                    let with_dns = apply_dns_settings_to_config(&with_proxy, &dns_settings)
                        .unwrap_or_else(|_| with_proxy.clone());
                    let eff_with_ep =
                        apply_endpoints_to_config(&with_dns, &managed_endpoints)
                            .unwrap_or(with_dns);

                    if let Ok(eff_val) = serde_json::from_str::<Value>(&eff_with_ep) {
                        cache_rel_path = extract_safe_cache_rel_path_from_root(&eff_val);
                    }

                    baseline_json = Some(base_with_ep);
                    effective_json = Some(eff_with_ep);
                }
            }
        }
    }

    let direct_cache = inspect_cache_file(&config.singbox_directory, Some(&cache_rel_path))
        .unwrap_or_default();

    let service_cache = match service_client
        .cache_status(Some(cache_rel_path.clone()))
        .await
    {
        Ok(meta) => meta,
        Err(_) => CacheFileMetadata::default(),
    };

    Ok(build_overview_from_configs(
        baseline_json.as_deref(),
        effective_json.as_deref(),
        singbox_status,
        active_backend,
        direct_cache,
        service_cache,
    ))
}

#[tauri::command]
pub async fn flush_fakeip_cache(singbox: State<'_, SingboxManager>) -> Result<(), String> {
    let ep = resolve_endpoint(&singbox).await?;
    let client = build_http_client(Duration::from_secs(5))?;
    let url = build_api_url(&ep.base_url, &["cache", "fakeip", "flush"], &[])?;

    let req = apply_auth(client.post(url), ep.secret.as_deref());
    let response = req.send().await.map_err(|e| e.to_string())?;

    if !response.status().is_success() {
        return Err(extract_error_message(response).await);
    }

    tracing::info!(
        category = "DnsSettings",
        "Flushed FakeIP cache via Clash API"
    );
    Ok(())
}

#[tauri::command]
pub async fn clear_cache_db(
    profile_path: Option<String>,
    app: AppHandle,
    singbox: State<'_, SingboxManager>,
) -> Result<ClearCacheResultDto, String> {
    let resolved_profile = profile_path
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .or(singbox.current_profile_path().await);

    let relative_path = extract_cache_relative_path_for_profile(resolved_profile.as_deref());
    let res = singbox.clear_cache_db(app, relative_path).await?;
    Ok(ClearCacheResultDto::from(res))
}

