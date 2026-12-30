//! GitHub Releases updater with manual checks, background auto-checks,
//! optional background downloads, proxy-aware networking, and clean
//! `sing-box` shutdown before installing updates.

use crate::proxy_settings::load_proxy_settings;
use crate::settings::SettingsManager;
use crate::singbox::SingboxManager;
use crate::tray;
use semver::Version;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_updater::{Update, UpdaterExt};
use tokio::sync::Mutex;
use url::Url;

pub const UPDATER_SETTINGS_KEY: &str = "updater";
pub const GITHUB_REPO: &str = "net-breaker/sing-land";
pub const GITHUB_LATEST_MANIFEST_URL: &str =
    "https://github.com/net-breaker/sing-land/releases/latest/download/latest.json";
pub const GITHUB_RELEASES_API_URL: &str =
    "https://api.github.com/repos/net-breaker/sing-land/releases?per_page=15";
pub const GITHUB_RELEASES_PAGE_URL: &str = "https://github.com/net-breaker/sing-land/releases";

const STARTUP_CHECK_DELAY_SECS: u64 = 15;
const BACKGROUND_CHECK_INTERVAL_SECS: u64 = 12 * 60 * 60;
const REQUEST_TIMEOUT_SECS: u64 = 20;
const DOWNLOAD_TIMEOUT_SECS: u64 = 300;
const PROGRESS_EMIT_MIN_BYTES: u64 = 64 * 1024;

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct UpdaterSettings {
    #[serde(default = "default_true")]
    pub auto_check: bool,
    #[serde(default)]
    pub auto_download: bool,
    #[serde(default)]
    pub include_prerelease: bool,
    #[serde(default)]
    pub skipped_version: Option<String>,
}

impl Default for UpdaterSettings {
    fn default() -> Self {
        Self {
            auto_check: true,
            auto_download: false,
            include_prerelease: false,
            skipped_version: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AvailableUpdateDto {
    pub version: String,
    pub notes: Option<String>,
    pub pub_date: Option<String>,
    pub release_url: String,
    pub can_in_app_install: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdaterProgressDto {
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdaterStateDto {
    pub status: String,
    pub current_version: String,
    pub available: Option<AvailableUpdateDto>,
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
    pub last_checked_at: Option<i64>,
    pub error: Option<String>,
    pub is_manual: bool,
}

struct PendingUpdate {
    update: Update,
    downloaded_bytes: Option<Vec<u8>>,
}

struct UpdaterInner {
    state: Mutex<UpdaterStateDto>,
    pending: Mutex<Option<PendingUpdate>>,
}

#[derive(Clone)]
pub struct UpdaterManager {
    inner: Arc<UpdaterInner>,
}

impl UpdaterManager {
    pub fn new(current_version: String) -> Self {
        Self {
            inner: Arc::new(UpdaterInner {
                state: Mutex::new(UpdaterStateDto {
                    status: "idle".to_string(),
                    current_version,
                    available: None,
                    downloaded_bytes: 0,
                    total_bytes: None,
                    last_checked_at: None,
                    error: None,
                    is_manual: false,
                }),
                pending: Mutex::new(None),
            }),
        }
    }

    pub async fn snapshot(&self) -> UpdaterStateDto {
        self.inner.state.lock().await.clone()
    }
}

#[derive(Debug, Clone, Deserialize)]
struct GitHubReleaseAsset {
    name: String,
    browser_download_url: String,
}

#[derive(Debug, Clone, Deserialize)]
struct GitHubRelease {
    tag_name: String,
    #[serde(default)]
    html_url: String,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    published_at: Option<String>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<GitHubReleaseAsset>,
}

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

fn now_epoch_millis() -> i64 {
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

fn select_github_release<'a>(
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

fn find_manifest_asset_url(release: &GitHubRelease) -> Option<Url> {
    release
        .assets
        .iter()
        .find(|asset| asset.name.eq_ignore_ascii_case("latest.json"))
        .and_then(|asset| Url::parse(&asset.browser_download_url).ok())
}

fn build_http_client(proxy: Option<&Url>, timeout_secs: u64) -> Result<reqwest::Client, String> {
    let mut builder = reqwest::Client::builder()
        .timeout(Duration::from_secs(timeout_secs))
        .user_agent(format!("Singland/{}", env!("CARGO_PKG_VERSION")));
    if let Some(proxy_url) = proxy {
        let reqwest_proxy = reqwest::Proxy::all(proxy_url.as_str()).map_err(|e| e.to_string())?;
        builder = builder.proxy(reqwest_proxy);
    }
    builder.build().map_err(|e| e.to_string())
}

async fn fetch_github_releases_with_proxy(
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

async fn fetch_github_releases(proxy: Option<&Url>) -> Result<Vec<GitHubRelease>, String> {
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

async fn check_updater_endpoint(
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

async fn check_updater_with_proxy_fallback(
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

async fn current_local_proxy(app: &AppHandle) -> Option<Url> {
    let singbox = app.try_state::<SingboxManager>()?;
    let settings = app.try_state::<SettingsManager>()?;
    let running = singbox.status().await == "running";
    let port = load_proxy_settings(&settings).port;
    resolve_local_proxy_url(running, port)
}

async fn update_and_emit_state(app: &AppHandle, state: UpdaterStateDto) -> UpdaterStateDto {
    let manager = app.state::<UpdaterManager>();
    {
        let mut guard = manager.inner.state.lock().await;
        *guard = state.clone();
    }
    let _ = app.emit("updater://state", &state);
    state
}

fn is_busy_status(status: &str) -> bool {
    matches!(status, "checking" | "downloading" | "installing")
}

async fn run_check_for_updates(app: &AppHandle, manual: bool) -> Result<UpdaterStateDto, String> {
    let manager = app.state::<UpdaterManager>();
    let settings_mgr = app.state::<SettingsManager>();
    let updater_settings = load_updater_settings(&settings_mgr);

    let (current_version, previous_available, previous_last_checked, already_busy) = {
        let mut state = manager.inner.state.lock().await;
        if is_busy_status(&state.status) {
            return Ok(state.clone());
        }
        let prev_available = state.available.clone();
        let prev_checked = state.last_checked_at;
        let current_version = state.current_version.clone();
        state.status = "checking".to_string();
        state.error = None;
        state.is_manual = manual;
        let snapshot = state.clone();
        let _ = app.emit("updater://state", &snapshot);
        (current_version, prev_available, prev_checked, false)
    };
    let _ = already_busy;

    let proxy = current_local_proxy(app).await;
    let checked_at = now_epoch_millis();

    let mut manifest_endpoint = Url::parse(GITHUB_LATEST_MANIFEST_URL).ok();
    let mut cached_releases: Option<Vec<GitHubRelease>> = None;

    if updater_settings.include_prerelease {
        match fetch_github_releases(proxy.as_ref()).await {
            Ok(releases) => {
                manifest_endpoint = select_github_release(&releases, true, true)
                    .and_then(find_manifest_asset_url)
                    .or(manifest_endpoint);
                cached_releases = Some(releases);
            }
            Err(err) => {
                tracing::warn!(
                    category = "Updater",
                    "Failed to query GitHub prereleases, falling back to latest manifest: {}",
                    err
                );
            }
        }
    }

    let check_result = match manifest_endpoint {
        Some(url) => check_updater_with_proxy_fallback(app, url, proxy.clone()).await,
        None => Err("Invalid updater endpoint URL".to_string()),
    };

    match check_result {
        Ok(Some(update)) => {
            let version = update.version.clone();
            let notes = update
                .body
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string);
            let pub_date = update.date.map(|d| d.to_string());
            let release_url = build_release_url(&version);

            if !manual && is_version_skipped(&updater_settings, &version) {
                tracing::info!(
                    category = "Updater",
                    "Skipping update v{} per user preference",
                    version
                );
                let mut pending = manager.inner.pending.lock().await;
                *pending = None;
                let state = UpdaterStateDto {
                    status: "upToDate".to_string(),
                    current_version,
                    available: None,
                    downloaded_bytes: 0,
                    total_bytes: None,
                    last_checked_at: Some(checked_at),
                    error: None,
                    is_manual: manual,
                };
                return Ok(update_and_emit_state(app, state).await);
            }

            {
                let mut pending = manager.inner.pending.lock().await;
                *pending = Some(PendingUpdate {
                    update,
                    downloaded_bytes: None,
                });
            }

            let available = AvailableUpdateDto {
                version: version.clone(),
                notes,
                pub_date,
                release_url,
                can_in_app_install: true,
            };

            let state = UpdaterStateDto {
                status: "available".to_string(),
                current_version,
                available: Some(available),
                downloaded_bytes: 0,
                total_bytes: None,
                last_checked_at: Some(checked_at),
                error: None,
                is_manual: manual,
            };
            let emitted = update_and_emit_state(app, state).await;

            if !manual && updater_settings.auto_download {
                let app_clone = app.clone();
                tauri::async_runtime::spawn(async move {
                    if let Err(err) = run_download_update(&app_clone).await {
                        tracing::warn!(
                            category = "Updater",
                            "Automatic background update download failed: {}",
                            err
                        );
                    }
                });
            }

            Ok(emitted)
        }
        Ok(None) => {
            {
                let mut pending = manager.inner.pending.lock().await;
                *pending = None;
            }
            let state = UpdaterStateDto {
                status: "upToDate".to_string(),
                current_version,
                available: None,
                downloaded_bytes: 0,
                total_bytes: None,
                last_checked_at: Some(checked_at),
                error: None,
                is_manual: manual,
            };
            Ok(update_and_emit_state(app, state).await)
        }
        Err(updater_err) => {
            tracing::warn!(
                category = "Updater",
                "Signed updater manifest check failed ({}), checking GitHub Releases API fallback",
                updater_err
            );

            let releases_res = match cached_releases {
                Some(releases) => Ok(releases),
                None => fetch_github_releases(proxy.as_ref()).await,
            };

            match releases_res {
                Ok(releases) => {
                    // First, if a matching release actually has a `latest.json` (for example,
                    // when `releases/latest` is not set yet because all releases are pre-releases),
                    // retry `tauri-plugin-updater` against that asset when appropriate.
                    if let Some(release) =
                        select_github_release(&releases, updater_settings.include_prerelease, false)
                    {
                        let tag_clean = release.tag_name.trim().trim_start_matches(['v', 'V']);
                        if is_newer_version(&current_version, tag_clean) {
                            if !manual && is_version_skipped(&updater_settings, tag_clean) {
                                let state = UpdaterStateDto {
                                    status: "upToDate".to_string(),
                                    current_version,
                                    available: None,
                                    downloaded_bytes: 0,
                                    total_bytes: None,
                                    last_checked_at: Some(checked_at),
                                    error: None,
                                    is_manual: manual,
                                };
                                return Ok(update_and_emit_state(app, state).await);
                            }

                            let release_url = if release.html_url.trim().is_empty() {
                                build_release_url(tag_clean)
                            } else {
                                release.html_url.clone()
                            };
                            let available = AvailableUpdateDto {
                                version: tag_clean.to_string(),
                                notes: release
                                    .body
                                    .as_deref()
                                    .map(str::trim)
                                    .filter(|s| !s.is_empty())
                                    .map(str::to_string),
                                pub_date: release.published_at.clone(),
                                release_url,
                                can_in_app_install: false,
                            };
                            {
                                let mut pending = manager.inner.pending.lock().await;
                                *pending = None;
                            }
                            let state = UpdaterStateDto {
                                status: "available".to_string(),
                                current_version,
                                available: Some(available),
                                downloaded_bytes: 0,
                                total_bytes: None,
                                last_checked_at: Some(checked_at),
                                error: None,
                                is_manual: manual,
                            };
                            return Ok(update_and_emit_state(app, state).await);
                        }
                    }

                    // No newer release found on GitHub Releases.
                    {
                        let mut pending = manager.inner.pending.lock().await;
                        *pending = None;
                    }
                    let state = UpdaterStateDto {
                        status: "upToDate".to_string(),
                        current_version,
                        available: None,
                        downloaded_bytes: 0,
                        total_bytes: None,
                        last_checked_at: Some(checked_at),
                        error: None,
                        is_manual: manual,
                    };
                    Ok(update_and_emit_state(app, state).await)
                }
                Err(api_err) => {
                    let message = format!("{updater_err} ({api_err})");
                    let state = UpdaterStateDto {
                        status: "error".to_string(),
                        current_version,
                        available: previous_available,
                        downloaded_bytes: 0,
                        total_bytes: None,
                        last_checked_at: previous_last_checked.or(Some(checked_at)),
                        error: Some(message.clone()),
                        is_manual: manual,
                    };
                    update_and_emit_state(app, state).await;
                    Err(message)
                }
            }
        }
    }
}

async fn run_download_update(app: &AppHandle) -> Result<UpdaterStateDto, String> {
    let manager = app.state::<UpdaterManager>();

    // Clone the `Update` handle if available, or return immediately if already downloaded.
    let update_to_download = {
        let state = manager.inner.state.lock().await;
        if state.status == "downloading" || state.status == "installing" {
            return Ok(state.clone());
        }
        drop(state);

        let pending = manager.inner.pending.lock().await;
        match pending.as_ref() {
            Some(entry) if entry.downloaded_bytes.is_some() => {
                let state = manager.inner.state.lock().await;
                return Ok(state.clone());
            }
            Some(entry) => entry.update.clone(),
            None => {
                return Err("No downloadable in-app update is currently available".to_string());
            }
        }
    };

    {
        let mut state = manager.inner.state.lock().await;
        state.status = "downloading".to_string();
        state.downloaded_bytes = 0;
        state.total_bytes = None;
        state.error = None;
        let snapshot = state.clone();
        let _ = app.emit("updater://state", &snapshot);
    }

    let downloaded_acc = Arc::new(AtomicU64::new(0));
    let last_emitted = Arc::new(AtomicU64::new(0));
    let total_acc = Arc::new(AtomicU64::new(0));
    let app_for_progress = app.clone();
    let downloaded_for_cb = downloaded_acc.clone();
    let last_emitted_for_cb = last_emitted.clone();
    let total_for_cb = total_acc.clone();

    let download_result = tokio::time::timeout(
        Duration::from_secs(DOWNLOAD_TIMEOUT_SECS),
        update_to_download.download(
            move |chunk_len, content_len| {
                let current =
                    downloaded_for_cb.fetch_add(chunk_len as u64, Ordering::Relaxed) + chunk_len as u64;
                if let Some(total) = content_len {
                    total_for_cb.store(total, Ordering::Relaxed);
                }
                let prev = last_emitted_for_cb.load(Ordering::Relaxed);
                let total_opt = content_len.or_else(|| {
                    let stored = total_for_cb.load(Ordering::Relaxed);
                    (stored > 0).then_some(stored)
                });
                let reached_end = total_opt.is_some_and(|t| current >= t);
                if current.saturating_sub(prev) >= PROGRESS_EMIT_MIN_BYTES || reached_end {
                    last_emitted_for_cb.store(current, Ordering::Relaxed);
                    let _ = app_for_progress.emit(
                        "updater://progress",
                        UpdaterProgressDto {
                            downloaded_bytes: current,
                            total_bytes: total_opt,
                        },
                    );
                }
            },
            || {},
        ),
    )
    .await;

    match download_result {
        Ok(Ok(bytes)) => {
            let final_size = bytes.len() as u64;
            {
                let mut pending = manager.inner.pending.lock().await;
                if let Some(entry) = pending.as_mut() {
                    entry.downloaded_bytes = Some(bytes);
                } else {
                    return Err("Update state cleared during download".to_string());
                }
            }

            let state = {
                let mut state = manager.inner.state.lock().await;
                state.status = "ready".to_string();
                state.downloaded_bytes = final_size;
                state.total_bytes = Some(final_size);
                state.error = None;
                state.clone()
            };
            let _ = app.emit("updater://state", &state);
            Ok(state)
        }
        Ok(Err(err)) => {
            let message = err.to_string();
            let state = {
                let mut state = manager.inner.state.lock().await;
                state.status = "error".to_string();
                state.error = Some(message.clone());
                state.clone()
            };
            let _ = app.emit("updater://state", &state);
            Err(message)
        }
        Err(_) => {
            let message = "Update download timed out".to_string();
            let state = {
                let mut state = manager.inner.state.lock().await;
                state.status = "error".to_string();
                state.error = Some(message.clone());
                state.clone()
            };
            let _ = app.emit("updater://state", &state);
            Err(message)
        }
    }
}

async fn run_install_and_restart(app: &AppHandle) -> Result<(), String> {
    let manager = app.state::<UpdaterManager>();

    // Ensure bytes are downloaded before installing.
    let needs_download = {
        let pending = manager.inner.pending.lock().await;
        match pending.as_ref() {
            Some(entry) => entry.downloaded_bytes.is_none(),
            None => return Err("No pending update to install".to_string()),
        }
    };
    if needs_download {
        run_download_update(app).await?;
    }

    let (update, bytes) = {
        let mut pending = manager.inner.pending.lock().await;
        let Some(entry) = pending.take() else {
            return Err("No pending update to install".to_string());
        };
        let Some(bytes) = entry.downloaded_bytes else {
            *pending = Some(entry);
            return Err("Update package has not been downloaded yet".to_string());
        };
        (entry.update, bytes)
    };

    {
        let mut state = manager.inner.state.lock().await;
        state.status = "installing".to_string();
        state.error = None;
        let snapshot = state.clone();
        let _ = app.emit("updater://state", &snapshot);
    }

    // Always cleanly stop sing-box and disable OS system proxy before replacing binaries or launching installer.
    if let Some(singbox) = app.try_state::<SingboxManager>() {
        tracing::info!(
            category = "Updater",
            "Shutting down sing-box and system proxy before installing update v{}",
            update.version
        );
        singbox.shutdown().await;
    }

    if let Err(err) = update.install(bytes) {
        let message = err.to_string();
        let state = {
            let mut state = manager.inner.state.lock().await;
            state.status = "error".to_string();
            state.error = Some(message.clone());
            state.clone()
        };
        let _ = app.emit("updater://state", &state);
        return Err(message);
    }

    tracing::info!(
        category = "Updater",
        "Update v{} installed successfully; restarting application",
        update.version
    );
    app.restart();
}

pub fn spawn_background_checker(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(STARTUP_CHECK_DELAY_SECS)).await;

        loop {
            let should_check = app
                .try_state::<SettingsManager>()
                .map(|s| load_updater_settings(&s).auto_check)
                .unwrap_or(true);

            if should_check {
                if let Err(err) = run_check_for_updates(&app, false).await {
                    tracing::debug!(
                        category = "Updater",
                        "Background update check did not succeed: {}",
                        err
                    );
                }
            }

            tokio::time::sleep(Duration::from_secs(BACKGROUND_CHECK_INTERVAL_SECS)).await;
        }
    });
}

pub fn trigger_tray_update_check(app: AppHandle) {
    tray::show_main_window(&app);
    let _ = app.emit("updater://open-modal", ());
    tauri::async_runtime::spawn(async move {
        if let Err(err) = run_check_for_updates(&app, true).await {
            tracing::warn!(
                category = "Updater",
                "Tray-initiated update check failed: {}",
                err
            );
        }
    });
}

#[tauri::command]
pub async fn get_updater_state(manager: State<'_, UpdaterManager>) -> Result<UpdaterStateDto, String> {
    Ok(manager.snapshot().await)
}

#[tauri::command]
pub fn get_updater_settings(settings: State<'_, SettingsManager>) -> UpdaterSettings {
    load_updater_settings(&settings)
}

#[tauri::command]
pub fn save_updater_settings(
    updater_settings: UpdaterSettings,
    app: AppHandle,
    settings: State<'_, SettingsManager>,
) -> Result<UpdaterSettings, String> {
    let saved = persist_updater_settings(&settings, &updater_settings)?;
    let _ = app.emit("updater://settings-changed", &saved);
    Ok(saved)
}

#[tauri::command]
pub async fn check_for_updates(
    manual: bool,
    app: AppHandle,
) -> Result<UpdaterStateDto, String> {
    run_check_for_updates(&app, manual).await
}

#[tauri::command]
pub async fn download_update(app: AppHandle) -> Result<UpdaterStateDto, String> {
    run_download_update(&app).await
}

#[tauri::command]
pub async fn install_update_and_restart(app: AppHandle) -> Result<(), String> {
    run_install_and_restart(&app).await
}

#[tauri::command]
pub async fn skip_update_version(
    version: String,
    app: AppHandle,
    settings: State<'_, SettingsManager>,
    manager: State<'_, UpdaterManager>,
) -> Result<UpdaterSettings, String> {
    let mut current = load_updater_settings(&settings);
    let trimmed = version.trim();
    current.skipped_version = if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    };
    let saved = persist_updater_settings(&settings, &current)?;
    {
        let mut pending = manager.inner.pending.lock().await;
        *pending = None;
    }
    let next_state = {
        let mut state = manager.inner.state.lock().await;
        if state
            .available
            .as_ref()
            .is_some_and(|a| is_version_skipped(&saved, &a.version))
        {
            state.status = "idle".to_string();
            state.available = None;
            state.downloaded_bytes = 0;
            state.total_bytes = None;
            state.error = None;
        }
        state.clone()
    };
    let _ = app.emit("updater://settings-changed", &saved);
    let _ = app.emit("updater://state", &next_state);
    Ok(saved)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_release(
        tag: &str,
        draft: bool,
        prerelease: bool,
        has_manifest: bool,
    ) -> GitHubRelease {
        GitHubRelease {
            tag_name: tag.to_string(),
            html_url: format!("https://github.com/{GITHUB_REPO}/releases/tag/{tag}"),
            body: Some(format!("Notes for {tag}")),
            published_at: Some("2026-12-30T00:00:00Z".to_string()),
            draft,
            prerelease,
            assets: if has_manifest {
                vec![GitHubReleaseAsset {
                    name: "latest.json".to_string(),
                    browser_download_url: format!(
                        "https://github.com/{GITHUB_REPO}/releases/download/{tag}/latest.json"
                    ),
                }]
            } else {
                vec![]
            },
        }
    }

    #[test]
    fn parses_and_compares_semver_tags() {
        assert_eq!(parse_semver_tag("v0.0.6"), Some(Version::new(0, 0, 6)));
        assert_eq!(parse_semver_tag("0.1.0-alpha.2"), Version::parse("0.1.0-alpha.2").ok());
        assert_eq!(parse_semver_tag("pre-alpha-4"), None);

        assert!(is_newer_version("0.0.5", "0.0.6"));
        assert!(is_newer_version("0.0.5", "v0.0.6-alpha.1"));
        assert!(is_newer_version("0.0.6-alpha.1", "0.0.6"));
        assert!(!is_newer_version("0.0.5", "0.0.5"));
        assert!(!is_newer_version("0.0.6", "0.0.5"));
    }

    #[test]
    fn selects_highest_eligible_github_release() {
        let releases = vec![
            sample_release("v0.0.8", true, false, true),
            sample_release("v0.0.7-alpha.1", false, true, true),
            sample_release("v0.0.6", false, false, true),
            sample_release("v0.0.5", false, false, false),
            sample_release("pre-alpha-4", false, true, false),
        ];

        let stable = select_github_release(&releases, false, true).unwrap();
        assert_eq!(stable.tag_name, "v0.0.6");

        let pre = select_github_release(&releases, true, true).unwrap();
        assert_eq!(pre.tag_name, "v0.0.7-alpha.1");
        assert!(find_manifest_asset_url(pre)
            .unwrap()
            .as_str()
            .ends_with("/v0.0.7-alpha.1/latest.json"));
    }

    #[test]
    fn checks_skipped_version_matching_and_local_proxy_url() {
        let settings = UpdaterSettings {
            skipped_version: Some("v0.0.6".to_string()),
            ..UpdaterSettings::default()
        };
        assert!(is_version_skipped(&settings, "0.0.6"));
        assert!(is_version_skipped(&settings, "v0.0.6"));
        assert!(!is_version_skipped(&settings, "0.0.7"));

        assert_eq!(resolve_local_proxy_url(false, 7890), None);
        assert_eq!(resolve_local_proxy_url(true, 0), None);
        assert_eq!(
            resolve_local_proxy_url(true, 7890).unwrap().as_str(),
            "http://127.0.0.1:7890/"
        );
    }

    #[test]
    fn persists_and_loads_updater_settings() {
        let temp_dir = std::env::temp_dir().join(format!(
            "singland-updater-test-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&temp_dir);
        std::fs::create_dir_all(&temp_dir).unwrap();

        let mgr = SettingsManager::new(&temp_dir).unwrap();
        assert_eq!(load_updater_settings(&mgr), UpdaterSettings::default());

        let updated = UpdaterSettings {
            auto_check: false,
            auto_download: true,
            include_prerelease: true,
            skipped_version: Some("0.0.9".to_string()),
        };
        let saved = persist_updater_settings(&mgr, &updated).unwrap();
        assert_eq!(saved, updated);
        assert_eq!(load_updater_settings(&mgr), updated);

        let _ = std::fs::remove_dir_all(&temp_dir);
    }
}
