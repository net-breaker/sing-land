use crate::config::AppConfig;
use crate::deep_link::percent_decode_utf8;
use crate::profiles::{resolve_profile_path, write_file_atomic};
use chrono::Utc;
use reqwest::header::{HeaderMap, CONTENT_DISPOSITION, USER_AGENT};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Duration;
use tauri::State;
use url::Url;

const MAX_SUBSCRIPTION_BYTES: usize = 20 * 1024 * 1024; // 20 MB
const REQUEST_TIMEOUT_SECS: u64 = 30;
const MIN_UPDATE_INTERVAL_HOURS: u32 = 1;
const MAX_UPDATE_INTERVAL_HOURS: u32 = 720;

static HTTP_CLIENT: OnceLock<reqwest::Client> = OnceLock::new();

fn http_client() -> Result<&'static reqwest::Client, String> {
    if let Some(client) = HTTP_CLIENT.get() {
        return Ok(client);
    }
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(REQUEST_TIMEOUT_SECS))
        .redirect(reqwest::redirect::Policy::limited(10))
        .build()
        .map_err(|e| format!("Failed to initialize HTTP client: {e}"))?;
    let _ = HTTP_CLIENT.set(client);
    HTTP_CLIENT
        .get()
        .ok_or_else(|| "Failed to access HTTP client".to_string())
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubscriptionUserinfo {
    pub upload: Option<u64>,
    pub download: Option<u64>,
    pub total: Option<u64>,
    pub expire: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteProfileFetchResult {
    pub path: String,
    pub suggested_name: Option<String>,
    pub update_interval_hours: Option<u32>,
    pub userinfo: Option<SubscriptionUserinfo>,
    pub updated_at: i64,
}

pub fn validate_subscription_url(raw_url: &str) -> Result<Url, String> {
    let trimmed = raw_url.trim();
    if trimmed.is_empty() {
        return Err("Subscription URL is required".to_string());
    }
    let parsed = Url::parse(trimmed).map_err(|e| format!("Invalid subscription URL: {e}"))?;
    let scheme = parsed.scheme();
    if scheme != "http" && scheme != "https" {
        return Err("Subscription URL must use http:// or https://".to_string());
    }
    if parsed.host_str().is_none() {
        return Err("Subscription URL must include a valid host".to_string());
    }
    Ok(parsed)
}

pub fn validate_subscription_json(body: &str) -> Result<(), String> {
    let value: serde_json::Value = serde_json::from_str(body)
        .map_err(|e| format!("Subscription response is not valid JSON: {e}"))?;
    if !value.is_object() {
        return Err("Subscription response must be a JSON object".to_string());
    }
    Ok(())
}

pub fn parse_subscription_userinfo(header_value: &str) -> Option<SubscriptionUserinfo> {
    let mut upload = None;
    let mut download = None;
    let mut total = None;
    let mut expire = None;

    for part in header_value.split(';') {
        let Some((k, v)) = part.split_once('=') else {
            continue;
        };
        let key = k.trim().to_ascii_lowercase();
        let val = v.trim();
        let parsed = val.parse::<u64>().ok();
        match key.as_str() {
            "upload" => upload = parsed,
            "download" => download = parsed,
            "total" => total = parsed,
            "expire" => expire = parsed,
            _ => {}
        }
    }

    if upload.is_none() && download.is_none() && total.is_none() && expire.is_none() {
        None
    } else {
        Some(SubscriptionUserinfo {
            upload,
            download,
            total,
            expire,
        })
    }
}

pub fn parse_update_interval_hours(header_value: &str) -> Option<u32> {
    let parsed = header_value.trim().parse::<u32>().ok()?;
    Some(parsed.clamp(MIN_UPDATE_INTERVAL_HOURS, MAX_UPDATE_INTERVAL_HOURS))
}

pub fn parse_content_disposition_filename(header_value: &str) -> Option<String> {
    let mut fallback_filename: Option<String> = None;

    for part in header_value.split(';').skip(1) {
        let trimmed = part.trim();
        let Some((key_raw, val_raw)) = trimmed.split_once('=') else {
            continue;
        };
        let key = key_raw.trim().to_ascii_lowercase();
        let val = val_raw.trim().trim_matches('"');

        if key == "filename*" {
            let encoded = if let Some((_, rest)) = val.split_once("''") {
                rest
            } else {
                val
            };
            let decoded = percent_decode_utf8(encoded);
            if let Some(clean) = sanitize_suggested_name(&decoded) {
                return Some(clean);
            }
        } else if key == "filename" {
            let decoded = percent_decode_utf8(val);
            if let Some(clean) = sanitize_suggested_name(&decoded) {
                fallback_filename = Some(clean);
            }
        }
    }

    fallback_filename
}

fn sanitize_suggested_name(raw: &str) -> Option<String> {
    let base = raw
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(raw)
        .trim();
    if base.is_empty() {
        return None;
    }
    let stripped = base
        .strip_suffix(".json")
        .or_else(|| base.strip_suffix(".JSON"))
        .unwrap_or(base)
        .trim();
    if stripped.is_empty() {
        None
    } else {
        Some(stripped.to_string())
    }
}

fn extract_headers(
    headers: &HeaderMap,
) -> (
    Option<String>,
    Option<u32>,
    Option<SubscriptionUserinfo>,
) {
    let suggested_name = headers
        .get(CONTENT_DISPOSITION)
        .and_then(|v| v.to_str().ok())
        .and_then(parse_content_disposition_filename);

    let update_interval_hours = headers
        .get("profile-update-interval")
        .and_then(|v| v.to_str().ok())
        .and_then(parse_update_interval_hours);

    let userinfo = headers
        .get("subscription-userinfo")
        .and_then(|v| v.to_str().ok())
        .and_then(parse_subscription_userinfo);

    (suggested_name, update_interval_hours, userinfo)
}

fn allocate_new_profile_path(profiles_dir: &Path) -> PathBuf {
    let base_ts = Utc::now().timestamp_millis();
    let mut suffix: u64 = 0;
    loop {
        let filename = if suffix == 0 {
            format!("{base_ts}.json")
        } else {
            format!("{base_ts}-{suffix}.json")
        };
        let candidate = profiles_dir.join(filename);
        if !candidate.exists() {
            return candidate;
        }
        suffix += 1;
    }
}

#[tauri::command]
pub async fn fetch_remote_profile(
    url: String,
    existing_path: Option<String>,
    config: State<'_, AppConfig>,
) -> Result<RemoteProfileFetchResult, String> {
    let parsed_url = validate_subscription_url(&url)?;
    let target_path = if let Some(ref existing) = existing_path {
        resolve_profile_path(existing, &config.profiles_directory, true)?
    } else {
        allocate_new_profile_path(&config.profiles_directory)
    };

    let user_agent = format!(
        "sing-box/{} Singland/{}",
        config.singbox_version_in_package, config.version
    );

    let client = http_client()?;
    let mut response = client
        .get(parsed_url)
        .header(USER_AGENT, user_agent)
        .send()
        .await
        .map_err(|e| format!("Failed to fetch subscription: {e}"))?;

    let status = response.status();
    if !status.is_success() {
        return Err(format!(
            "Subscription server returned HTTP {}",
            status.as_u16()
        ));
    }

    let (suggested_name, update_interval_hours, userinfo) = extract_headers(response.headers());

    if let Some(content_len) = response.content_length() {
        if content_len as usize > MAX_SUBSCRIPTION_BYTES {
            return Err("Subscription response exceeds maximum allowed size (20 MB)".to_string());
        }
    }

    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|e| format!("Failed to read subscription body: {e}"))?
    {
        if bytes.len().saturating_add(chunk.len()) > MAX_SUBSCRIPTION_BYTES {
            return Err("Subscription response exceeds maximum allowed size (20 MB)".to_string());
        }
        bytes.extend_from_slice(&chunk);
    }

    let body_text = String::from_utf8(bytes)
        .map_err(|_| "Subscription response is not valid UTF-8 text".to_string())?;
    validate_subscription_json(&body_text)?;

    write_file_atomic(&target_path, &body_text)?;

    Ok(RemoteProfileFetchResult {
        path: target_path.to_string_lossy().to_string(),
        suggested_name,
        update_interval_hours,
        userinfo,
        updated_at: Utc::now().timestamp_millis(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_subscription_userinfo_header() {
        let info = parse_subscription_userinfo(
            "upload=1048576; download=2097152; total=10737418240; expire=1767225600",
        )
        .expect("should parse userinfo");
        assert_eq!(info.upload, Some(1048576));
        assert_eq!(info.download, Some(2097152));
        assert_eq!(info.total, Some(10737418240));
        assert_eq!(info.expire, Some(1767225600));
    }

    #[test]
    fn parses_content_disposition_utf8_filename() {
        let header = "attachment; filename=\"fallback.json\"; filename*=UTF-8''%E6%B5%8B%E8%AF%95%E8%AE%A2%E9%98%85.json";
        assert_eq!(
            parse_content_disposition_filename(header).as_deref(),
            Some("测试订阅")
        );

        let simple = "attachment; filename=\"MyProvider.json\"";
        assert_eq!(
            parse_content_disposition_filename(simple).as_deref(),
            Some("MyProvider")
        );
    }

    #[test]
    fn clamps_update_interval_hours() {
        assert_eq!(parse_update_interval_hours("24"), Some(24));
        assert_eq!(parse_update_interval_hours("0"), Some(1));
        assert_eq!(parse_update_interval_hours("9999"), Some(720));
        assert_eq!(parse_update_interval_hours("abc"), None);
    }

    #[test]
    fn validates_url_and_json() {
        assert!(validate_subscription_url("https://example.com/sub.json").is_ok());
        assert!(validate_subscription_url("file:///etc/passwd").is_err());
        assert!(validate_subscription_json(r#"{"inbounds":[]}"#).is_ok());
        assert!(validate_subscription_json("not json").is_err());
        assert!(validate_subscription_json("[1,2,3]").is_err());
    }
}
