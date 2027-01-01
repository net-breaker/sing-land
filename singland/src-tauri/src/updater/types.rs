#[allow(unused_imports)]
use super::*;

pub const UPDATER_SETTINGS_KEY: &str = "updater";
pub const GITHUB_REPO: &str = "anonysoul/Singland";
pub const GITHUB_LATEST_MANIFEST_URL: &str =
    "https://github.com/anonysoul/Singland/releases/latest/download/latest.json";
pub const GITHUB_RELEASES_API_URL: &str =
    "https://api.github.com/repos/anonysoul/Singland/releases?per_page=15";
pub const GITHUB_RELEASES_PAGE_URL: &str = "https://github.com/anonysoul/Singland/releases";

pub(super) const STARTUP_CHECK_DELAY_SECS: u64 = 15;
pub(super) const BACKGROUND_CHECK_INTERVAL_SECS: u64 = 12 * 60 * 60;
pub(super) const REQUEST_TIMEOUT_SECS: u64 = 20;
pub(super) const DOWNLOAD_TIMEOUT_SECS: u64 = 300;
pub(super) const PROGRESS_EMIT_MIN_BYTES: u64 = 64 * 1024;

pub(super) fn default_true() -> bool {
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

pub(super) struct PendingUpdate {
    pub(super) update: Update,
    pub(super) downloaded_bytes: Option<Vec<u8>>,
}

pub(super) struct UpdaterInner {
    pub(super) state: Mutex<UpdaterStateDto>,
    pub(super) pending: Mutex<Option<PendingUpdate>>,
}

#[derive(Clone)]
pub struct UpdaterManager {
    pub(super) inner: Arc<UpdaterInner>,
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
pub(super) struct GitHubReleaseAsset {
    pub(super) name: String,
    pub(super) browser_download_url: String,
}

#[derive(Debug, Clone, Deserialize)]
pub(super) struct GitHubRelease {
    pub(super) tag_name: String,
    #[serde(default)]
    pub(super) html_url: String,
    #[serde(default)]
    pub(super) body: Option<String>,
    #[serde(default)]
    pub(super) published_at: Option<String>,
    #[serde(default)]
    pub(super) draft: bool,
    #[serde(default)]
    pub(super) prerelease: bool,
    #[serde(default)]
    pub(super) assets: Vec<GitHubReleaseAsset>,
}

