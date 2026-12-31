#[allow(unused_imports)]
use super::*;

#[tauri::command]
pub async fn get_rules(manager: State<'_, SingboxManager>) -> Result<Vec<ClashRuleDto>, String> {
    let ep = resolve_endpoint(&manager).await?;
    let client = http_client()?;
    let url = build_api_url(&ep.base_url, &["rules"], &[])?;

    let req = apply_auth(client.get(url), ep.secret.as_deref());
    let response = req.send().await.map_err(|e| e.to_string())?;

    if !response.status().is_success() {
        return Err(extract_error_message(response).await);
    }

    let payload: ClashRulesPayload = response.json().await.map_err(|e| e.to_string())?;
    let rules = payload
        .rules
        .into_iter()
        .filter(|rule| !rule.payload.contains(INTERNAL_PROBE_INBOUND_TAG))
        .collect();
    Ok(rules)
}

#[tauri::command]
pub fn get_profile_rules_overview(
    profile_path: String,
    config: State<'_, AppConfig>,
) -> Result<ProfileRulesOverviewDto, String> {
    let content = fs::read_to_string(&profile_path)
        .map_err(|e| format!("Failed to read profile {profile_path}: {e}"))?;
    let geoip_dir = if config.geoip_directory.is_dir() {
        &config.geoip_directory
    } else {
        &config.resource_geoip_dir
    };
    let geosite_dir = if config.geosite_directory.is_dir() {
        &config.geosite_directory
    } else {
        &config.resource_geosite_dir
    };
    parse_profile_overview_json(&content, geoip_dir, geosite_dir)
}

#[tauri::command]
pub fn get_custom_rules(settings: State<'_, SettingsManager>) -> Vec<CustomRule> {
    load_custom_rules(&settings)
}

#[tauri::command]
pub fn save_custom_rules(
    rules: Vec<CustomRule>,
    app: AppHandle,
    settings: State<'_, SettingsManager>,
) -> Result<Vec<CustomRule>, String> {
    let saved = persist_custom_rules(&settings, &rules)?;
    let _ = app.emit("rules://custom-changed", &saved);
    Ok(saved)
}

