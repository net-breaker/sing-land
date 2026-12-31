use crate::clash_converter::{
    convert_clash_yaml_to_singbox, is_likely_singbox_json, try_convert_clash_yaml, ProfileFormat,
};
use crate::config::AppConfig;
use crate::deep_link::percent_decode_utf8;
use crate::profiles::{resolve_profile_path, write_file_atomic};
use crate::singbox_migrator::migrate_legacy_singbox_config;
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
    pub detected_format: String,
    pub warnings: Vec<String>,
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
    let stripped = [".json", ".yaml", ".yml"]
        .iter()
        .find_map(|ext| {
            if base.len() >= ext.len()
                && base[base.len() - ext.len()..].eq_ignore_ascii_case(ext)
            {
                Some(&base[..base.len() - ext.len()])
            } else {
                None
            }
        })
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

struct FetchedSubscriptionResponse {
    body_text: String,
    suggested_name: Option<String>,
    update_interval_hours: Option<u32>,
    userinfo: Option<SubscriptionUserinfo>,
}

async fn download_subscription_body(
    parsed_url: &Url,
    user_agent: &str,
) -> Result<FetchedSubscriptionResponse, String> {
    let client = http_client()?;
    let mut response = client
        .get(parsed_url.clone())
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

    Ok(FetchedSubscriptionResponse {
        body_text,
        suggested_name,
        update_interval_hours,
        userinfo,
    })
}

async fn convert_clash_off_thread(body: String) -> Result<(String, Vec<String>), String> {
    tokio::task::spawn_blocking(move || {
        convert_clash_yaml_to_singbox(&body).map(|c| (c.singbox_json, c.warnings))
    })
    .await
    .map_err(|e| format!("Clash converter worker failed: {e}"))?
}

async fn try_convert_clash_off_thread(
    body: String,
) -> Result<Option<(String, Vec<String>)>, String> {
    tokio::task::spawn_blocking(move || {
        try_convert_clash_yaml(&body).map(|opt| opt.map(|c| (c.singbox_json, c.warnings)))
    })
    .await
    .map_err(|e| format!("Clash converter worker failed: {e}"))?
}

async fn fetch_and_convert_subscription(
    parsed_url: &Url,
    format: ProfileFormat,
    singbox_ua: &str,
    clash_ua: &str,
) -> Result<(String, String, Vec<String>, FetchedSubscriptionResponse), String> {
    match format {
        ProfileFormat::Singbox => {
            let resp = download_subscription_body(parsed_url, singbox_ua).await?;
            validate_subscription_json(&resp.body_text)?;
            let migrated = migrate_legacy_singbox_config(&resp.body_text)?;
            Ok((
                migrated.config_json,
                "singbox".to_string(),
                migrated.warnings,
                resp,
            ))
        }
        ProfileFormat::Clash => {
            let resp = download_subscription_body(parsed_url, clash_ua).await?;
            let (singbox_json, warnings) = convert_clash_off_thread(resp.body_text.clone()).await?;
            Ok((singbox_json, "clash".to_string(), warnings, resp))
        }
        ProfileFormat::Auto => {
            let primary = download_subscription_body(parsed_url, singbox_ua).await?;
            if is_likely_singbox_json(&primary.body_text) {
                let migrated = migrate_legacy_singbox_config(&primary.body_text)?;
                return Ok((
                    migrated.config_json,
                    "singbox".to_string(),
                    migrated.warnings,
                    primary,
                ));
            }
            if let Some((singbox_json, warnings)) =
                try_convert_clash_off_thread(primary.body_text.clone()).await?
            {
                return Ok((singbox_json, "clash".to_string(), warnings, primary));
            }

            // Fallback: retry once using a Clash Meta User-Agent in case the subscription server
            // serves Base64 or plain-text by default when it does not recognize sing-box UA.
            let fallback = download_subscription_body(parsed_url, clash_ua).await?;
            if let Some((singbox_json, warnings)) =
                try_convert_clash_off_thread(fallback.body_text.clone()).await?
            {
                return Ok((
                    singbox_json,
                    "clash".to_string(),
                    warnings,
                    FetchedSubscriptionResponse {
                        suggested_name: fallback.suggested_name.or(primary.suggested_name),
                        update_interval_hours: fallback
                            .update_interval_hours
                            .or(primary.update_interval_hours),
                        userinfo: fallback.userinfo.or(primary.userinfo),
                        body_text: fallback.body_text,
                    },
                ));
            }
            if is_likely_singbox_json(&fallback.body_text) {
                let migrated = migrate_legacy_singbox_config(&fallback.body_text)?;
                return Ok((
                    migrated.config_json,
                    "singbox".to_string(),
                    migrated.warnings,
                    fallback,
                ));
            }

            Err(
                "Subscription response is neither valid sing-box JSON nor a supported Clash YAML configuration"
                    .to_string(),
            )
        }
    }
}

#[tauri::command]
pub async fn fetch_remote_profile(
    url: String,
    existing_path: Option<String>,
    format: Option<ProfileFormat>,
    config: State<'_, AppConfig>,
) -> Result<RemoteProfileFetchResult, String> {
    let parsed_url = validate_subscription_url(&url)?;
    let target_path = if let Some(ref existing) = existing_path {
        resolve_profile_path(existing, &config.profiles_directory, true)?
    } else {
        allocate_new_profile_path(&config.profiles_directory)
    };

    let requested_format = format.unwrap_or(ProfileFormat::Auto);
    let singbox_ua = format!(
        "sing-box/{} Singland/{}",
        config.singbox_version_in_package, config.version
    );
    let clash_ua = format!("clash.meta/1.18.0 Singland/{}", config.version);

    let (final_json, detected_format, warnings, resp) =
        fetch_and_convert_subscription(&parsed_url, requested_format, &singbox_ua, &clash_ua)
            .await?;

    write_file_atomic(&target_path, &final_json)?;

    Ok(RemoteProfileFetchResult {
        path: target_path.to_string_lossy().to_string(),
        suggested_name: resp.suggested_name,
        update_interval_hours: resp.update_interval_hours,
        userinfo: resp.userinfo,
        updated_at: Utc::now().timestamp_millis(),
        detected_format,
        warnings,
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

        let yaml = "attachment; filename=\"Airport.yaml\"";
        assert_eq!(
            parse_content_disposition_filename(yaml).as_deref(),
            Some("Airport")
        );

        let yml = "attachment; filename=\"Airport.YML\"";
        assert_eq!(
            parse_content_disposition_filename(yml).as_deref(),
            Some("Airport")
        );
    }

    #[tokio::test]
    async fn auto_format_falls_back_to_clash_ua_when_singbox_ua_returns_base64() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        use tokio::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        let server = tokio::spawn(async move {
            for _ in 0..2 {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut buf = [0u8; 4096];
                let n = stream.read(&mut buf).await.unwrap();
                let req = String::from_utf8_lossy(&buf[..n]);
                let is_clash = req.to_ascii_lowercase().contains("user-agent: clash.meta");
                let body = if is_clash {
                    "proxies:\n  - name: Node1\n    type: ss\n    server: 1.2.3.4\n    port: 8388\n    cipher: aes-256-gcm\n    password: pass\nrules:\n  - MATCH,Node1\n"
                } else {
                    "c3M6Ly9ZV1Z6TFRJMU5pMW5ZMjA2Y0dGemMwQTEuMi4zLjQ6ODM4OCNOb2RlMQ=="
                };
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nContent-Disposition: attachment; filename=\"Sub.yaml\"\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                stream.write_all(resp.as_bytes()).await.unwrap();
            }
        });

        let url = Url::parse(&format!("http://{addr}/sub")).unwrap();
        let (json_text, detected, _warnings, resp) = fetch_and_convert_subscription(
            &url,
            ProfileFormat::Auto,
            "sing-box/1.14.12 Singland/0.1.0",
            "clash.meta/1.18.0 Singland/0.1.0",
        )
        .await
        .expect("should auto fallback to Clash UA and convert");

        assert_eq!(detected, "clash");
        assert_eq!(resp.suggested_name.as_deref(), Some("Sub"));
        let parsed: serde_json::Value = serde_json::from_str(&json_text).unwrap();
        assert!(parsed["outbounds"].is_array());
        server.await.unwrap();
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

    #[tokio::test]
    async fn auto_format_migrates_legacy_singbox_dns_subscription() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        use tokio::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        let server = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut buf = [0u8; 4096];
            let _ = stream.read(&mut buf).await.unwrap();
            let body = r#"{
                "dns": {
                    "servers": [
                        { "tag": "remote", "address": "https://1.1.1.1/dns-query", "detour": "Proxy" },
                        { "tag": "local", "address": "https://223.5.5.5/dns-query", "detour": "direct" },
                        { "tag": "block", "address": "rcode://success" }
                    ],
                    "rules": [
                        { "outbound": ["any"], "server": "local" }
                    ]
                },
                "outbounds": [
                    { "type": "selector", "tag": "Proxy", "outbounds": ["direct"] },
                    { "type": "direct", "tag": "direct" }
                ]
            }"#;
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            stream.write_all(resp.as_bytes()).await.unwrap();
        });

        let url = Url::parse(&format!("http://{addr}/sub")).unwrap();
        let (json_text, detected, warnings, _resp) = fetch_and_convert_subscription(
            &url,
            ProfileFormat::Auto,
            "sing-box/1.14.12 Singland/0.1.0",
            "clash.meta/1.18.0 Singland/0.1.0",
        )
        .await
        .expect("should migrate legacy sing-box subscription");

        assert_eq!(detected, "singbox");
        assert!(!warnings.is_empty());
        let parsed: serde_json::Value = serde_json::from_str(&json_text).unwrap();
        assert_eq!(parsed["dns"]["servers"].as_array().unwrap().len(), 2);
        assert_eq!(parsed["dns"]["servers"][0]["type"], "https");
        assert_eq!(parsed["dns"]["servers"][0]["server"], "1.1.1.1");
        assert_eq!(parsed["dns"]["servers"][1]["type"], "https");
        assert!(parsed["dns"]["servers"][1].get("detour").is_none());
        assert_eq!(parsed["route"]["default_domain_resolver"], "local");
        server.await.unwrap();
    }
}
