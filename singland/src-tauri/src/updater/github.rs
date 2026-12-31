#[allow(unused_imports)]
use super::*;

pub fn load_updater_settings(settings: &SettingsManager) -> UpdaterSettings {
    settings
        .get_value(UPDATER_SETTINGS_KEY)
        .and_then(|value| serde_json::from_value::<UpdaterSettings>(value).ok())
        .unwrap_or_default()
}

pub fn persist_updater_settings(
    settings: &SettingsManager,
    updater_settings: &UpdaterSettings,
) -> Result<UpdaterSettings, String> {
    let normalized = UpdaterSettings {
        skipped_version: updater_settings
            .skipped_version
            .as_deref()
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .map(str::to_string),
        ..updater_settings.clone()
    };
    let value = serde_json::to_value(&normalized).map_err(|e| e.to_string())?;
    settings.set(UPDATER_SETTINGS_KEY, value)?;
    Ok(normalized)
}

pub(super) fn now_epoch_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

pub fn parse_semver_tag(raw: &str) -> Option<Version> {
    let trimmed = raw.trim().trim_start_matches(['v', 'V']);
    Version::parse(trimmed).ok()
}

pub fn is_newer_version(current_raw: &str, candidate_raw: &str) -> bool {
    match (parse_semver_tag(current_raw), parse_semver_tag(candidate_raw)) {
        (Some(current), Some(candidate)) => candidate > current,
        _ => false,
    }
}

pub fn is_version_skipped(settings: &UpdaterSettings, candidate_version: &str) -> bool {
    let Some(skipped) = settings.skipped_version.as_deref() else {
        return false;
    };
    match (parse_semver_tag(skipped), parse_semver_tag(candidate_version)) {
        (Some(a), Some(b)) => a == b,
        _ => skipped.trim().eq_ignore_ascii_case(candidate_version.trim()),
    }
}

pub fn build_release_url(version: &str) -> String {
    let clean = version.trim().trim_start_matches(['v', 'V']);
    if clean.is_empty() {
        GITHUB_RELEASES_PAGE_URL.to_string()
    } else {
        format!("https://github.com/{GITHUB_REPO}/releases/tag/v{clean}")
    }
}

pub fn resolve_local_proxy_url(singbox_running: bool, proxy_port: u16) -> Option<Url> {
    if !singbox_running || proxy_port == 0 {
        return None;
    }
    Url::parse(&format!("http://127.0.0.1:{proxy_port}")).ok()
}

pub(super) fn select_github_release<'a>(
    releases: &'a [GitHubRelease],
    include_prerelease: bool,
    require_manifest_asset: bool,
) -> Option<&'a GitHubRelease> {
    releases
        .iter()
        .filter(|rel| !rel.draft)
        .filter(|rel| include_prerelease || !rel.prerelease)
        .filter(|rel| {
            !require_manifest_asset
                || rel
                    .assets
                    .iter()
                    .any(|asset| asset.name.eq_ignore_ascii_case("latest.json"))
        })
        .filter_map(|rel| parse_semver_tag(&rel.tag_name).map(|ver| (ver, rel)))
        .max_by(|(ver_a, _), (ver_b, _)| ver_a.cmp(ver_b))
        .map(|(_, rel)| rel)
}

pub(super) fn find_manifest_asset_url(release: &GitHubRelease) -> Option<Url> {
    release
        .assets
        .iter()
        .find(|asset| asset.name.eq_ignore_ascii_case("latest.json"))
        .and_then(|asset| Url::parse(&asset.browser_download_url).ok())
}

pub(super) fn build_http_client(proxy: Option<&Url>, timeout_secs: u64) -> Result<reqwest::Client, String> {
    let mut builder = reqwest::Client::builder()
        .timeout(Duration::from_secs(timeout_secs))
        .user_agent(format!("Singland/{}", env!("CARGO_PKG_VERSION")));
    if let Some(proxy_url) = proxy {
        let reqwest_proxy = reqwest::Proxy::all(proxy_url.as_str()).map_err(|e| e.to_string())?;
        builder = builder.proxy(reqwest_proxy);
    }
    builder.build().map_err(|e| e.to_string())
}

pub(super) async fn fetch_github_releases_with_proxy(
    proxy: Option<&Url>,
) -> Result<Vec<GitHubRelease>, String> {
    let client = build_http_client(proxy, REQUEST_TIMEOUT_SECS)?;
    let resp = client
        .get(GITHUB_RELEASES_API_URL)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| format!("Failed to reach GitHub Releases API: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!(
            "GitHub Releases API returned HTTP {}",
            resp.status().as_u16()
        ));
    }

    resp.json::<Vec<GitHubRelease>>()
        .await
        .map_err(|e| format!("Failed to parse GitHub Releases response: {e}"))
}

pub(super) async fn fetch_github_releases(proxy: Option<&Url>) -> Result<Vec<GitHubRelease>, String> {
    if let Some(proxy_url) = proxy {
        match fetch_github_releases_with_proxy(Some(proxy_url)).await {
            Ok(releases) => return Ok(releases),
            Err(err) => {
                tracing::debug!(
                    category = "Updater",
                    "GitHub Releases API via local proxy failed ({}), retrying direct",
                    err
                );
            }
        }
    }
    fetch_github_releases_with_proxy(None).await
}

pub(super) async fn check_updater_endpoint(
    app: &AppHandle,
    endpoint: Url,
    proxy: Option<Url>,
    timeout_secs: u64,
) -> Result<Option<Update>, String> {
    let mut builder = app
        .updater_builder()
        .endpoints(vec![endpoint])
        .map_err(|e| e.to_string())?
        .timeout(Duration::from_secs(timeout_secs));
    if let Some(proxy_url) = proxy {
        builder = builder.proxy(proxy_url);
    }
    let updater = builder.build().map_err(|e| e.to_string())?;
    updater.check().await.map_err(|e| e.to_string())
}

pub(super) async fn check_updater_with_proxy_fallback(
    app: &AppHandle,
    endpoint: Url,
    proxy: Option<Url>,
) -> Result<Option<Update>, String> {
    if let Some(proxy_url) = proxy {
        match check_updater_endpoint(app, endpoint.clone(), Some(proxy_url), REQUEST_TIMEOUT_SECS)
            .await
        {
            Ok(result) => return Ok(result),
            Err(err) => {
                tracing::debug!(
                    category = "Updater",
                    "Update check via local proxy failed ({}), retrying direct",
                    err
                );
            }
        }
    }
    check_updater_endpoint(app, endpoint, None, REQUEST_TIMEOUT_SECS).await
}

pub(super) async fn current_local_proxy(app: &AppHandle) -> Option<Url> {
    let singbox = app.try_state::<SingboxManager>()?;
    let settings = app.try_state::<SettingsManager>()?;
    let running = singbox.status().await == "running";
    let port = load_proxy_settings(&settings).port;
    resolve_local_proxy_url(running, port)
}

pub(super) async fn update_and_emit_state(app: &AppHandle, state: UpdaterStateDto) -> UpdaterStateDto {
    let manager = app.state::<UpdaterManager>();
    {
        let mut guard = manager.inner.state.lock().await;
        *guard = state.clone();
    }
    let _ = app.emit("updater://state", &state);
    state
}

