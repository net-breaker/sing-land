use crate::singbox::SingboxManager;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::time::Duration;
use tauri::State;
use url::Url;

const DEFAULT_DELAY_TEST_URL: &str = "https://www.gstatic.com/generate_204";
const DEFAULT_DELAY_TIMEOUT_MS: u64 = 5000;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteClashEndpoint {
    pub base_url: String,
    pub secret: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProxyHistoryItem {
    #[serde(default)]
    pub time: String,
    #[serde(default)]
    pub delay: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProxyNodeDto {
    #[serde(default)]
    pub name: String,
    #[serde(rename = "type", default)]
    pub proxy_type: String,
    #[serde(default)]
    pub now: Option<String>,
    #[serde(default)]
    pub all: Vec<String>,
    #[serde(default)]
    pub history: Vec<ProxyHistoryItem>,
    #[serde(default)]
    pub udp: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProxiesResponseDto {
    pub proxies: HashMap<String, ProxyNodeDto>,
    pub cache_file_enabled: bool,
}

#[derive(Debug, Deserialize)]
struct ClashProxiesPayload {
    #[serde(default)]
    proxies: HashMap<String, ProxyNodeDto>,
}

struct ResolvedEndpoint {
    base_url: String,
    secret: Option<String>,
    cache_file_enabled: bool,
    bypass_proxy: bool,
}

async fn resolve_endpoint(
    remote: Option<RemoteClashEndpoint>,
    manager: &SingboxManager,
) -> Result<ResolvedEndpoint, String> {
    if let Some(ep) = remote {
        let base_url = ep.base_url.trim().trim_end_matches('/').to_string();
        if base_url.is_empty() {
            return Err("Remote Clash API base URL is empty".to_string());
        }
        let bypass_proxy = is_loopback_url(&base_url);
        let secret = ep.secret.filter(|s| !s.is_empty());
        return Ok(ResolvedEndpoint {
            base_url,
            secret,
            cache_file_enabled: true,
            bypass_proxy,
        });
    }

    let local = manager
        .clash_api_endpoint()
        .await
        .ok_or_else(|| "Clash API is not available for the active sing-box instance".to_string())?;

    Ok(ResolvedEndpoint {
        base_url: local.base_url,
        secret: local.secret,
        cache_file_enabled: local.cache_file_enabled,
        bypass_proxy: true,
    })
}

fn is_loopback_url(base_url: &str) -> bool {
    Url::parse(base_url)
        .ok()
        .and_then(|u| u.host_str().map(str::to_lowercase))
        .is_some_and(|host| host == "127.0.0.1" || host == "localhost" || host == "::1" || host == "[::1]")
}

fn build_http_client(timeout: Duration, bypass_proxy: bool) -> Result<reqwest::Client, String> {
    let mut builder = reqwest::Client::builder().timeout(timeout);
    if bypass_proxy {
        builder = builder.no_proxy();
    }
    builder.build().map_err(|e| e.to_string())
}

fn build_api_url(
    base_url: &str,
    segments: &[&str],
    query: &[(&str, String)],
) -> Result<Url, String> {
    let mut url = Url::parse(base_url).map_err(|e| format!("Invalid Clash API URL: {e}"))?;
    {
        let mut path_segments = url
            .path_segments_mut()
            .map_err(|_| "Clash API URL cannot be a base".to_string())?;
        path_segments.pop_if_empty();
        for segment in segments {
            path_segments.push(segment);
        }
    }
    if !query.is_empty() {
        let mut pairs = url.query_pairs_mut();
        for (key, value) in query {
            pairs.append_pair(key, value);
        }
    }
    Ok(url)
}

fn apply_auth(req: reqwest::RequestBuilder, secret: Option<&str>) -> reqwest::RequestBuilder {
    match secret {
        Some(token) if !token.is_empty() => req.header("Authorization", format!("Bearer {token}")),
        _ => req,
    }
}

async fn extract_error_message(response: reqwest::Response) -> String {
    let status = response.status();
    if let Ok(text) = response.text().await {
        if let Ok(json_val) = serde_json::from_str::<Value>(&text) {
            if let Some(msg) = json_val.get("message").and_then(|m| m.as_str()) {
                return format!("HTTP {}: {}", status.as_u16(), msg);
            }
        }
        let trimmed = text.trim();
        if !trimmed.is_empty() {
            return format!("HTTP {}: {}", status.as_u16(), trimmed);
        }
    }
    format!("HTTP {}", status.as_u16())
}

#[tauri::command]
pub async fn get_proxies(
    endpoint: Option<RemoteClashEndpoint>,
    manager: State<'_, SingboxManager>,
) -> Result<ProxiesResponseDto, String> {
    let ep = resolve_endpoint(endpoint, &manager).await?;
    let client = build_http_client(Duration::from_secs(5), ep.bypass_proxy)?;
    let url = build_api_url(&ep.base_url, &["proxies"], &[])?;

    let req = apply_auth(client.get(url), ep.secret.as_deref());
    let response = req.send().await.map_err(|e| e.to_string())?;

    if !response.status().is_success() {
        return Err(extract_error_message(response).await);
    }

    let payload: ClashProxiesPayload = response.json().await.map_err(|e| e.to_string())?;
    Ok(ProxiesResponseDto {
        proxies: payload.proxies,
        cache_file_enabled: ep.cache_file_enabled,
    })
}

#[tauri::command]
pub async fn select_proxy(
    group: String,
    node: String,
    endpoint: Option<RemoteClashEndpoint>,
    manager: State<'_, SingboxManager>,
) -> Result<(), String> {
    let ep = resolve_endpoint(endpoint, &manager).await?;
    let client = build_http_client(Duration::from_secs(5), ep.bypass_proxy)?;
    let url = build_api_url(&ep.base_url, &["proxies", &group], &[])?;

    let req = apply_auth(client.put(url), ep.secret.as_deref()).json(&json!({ "name": node }));
    let response = req.send().await.map_err(|e| e.to_string())?;

    if !response.status().is_success() {
        return Err(extract_error_message(response).await);
    }

    Ok(())
}

#[tauri::command]
pub async fn test_proxy_delay(
    name: String,
    url: Option<String>,
    timeout_ms: Option<u64>,
    endpoint: Option<RemoteClashEndpoint>,
    manager: State<'_, SingboxManager>,
) -> Result<Option<u64>, String> {
    let ep = resolve_endpoint(endpoint, &manager).await?;
    let test_timeout = timeout_ms.unwrap_or(DEFAULT_DELAY_TIMEOUT_MS);
    let test_url = url
        .filter(|u| !u.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_DELAY_TEST_URL.to_string());

    let client = build_http_client(Duration::from_millis(test_timeout + 3000), ep.bypass_proxy)?;
    let api_url = build_api_url(
        &ep.base_url,
        &["proxies", &name, "delay"],
        &[("url", test_url), ("timeout", test_timeout.to_string())],
    )?;

    let req = apply_auth(client.get(api_url), ep.secret.as_deref());
    let response = match req.send().await {
        Ok(resp) => resp,
        Err(e) if e.is_timeout() => return Ok(None),
        Err(e) => return Err(e.to_string()),
    };

    if !response.status().is_success() {
        // Clash API returns 503/504 when the node fails or times out the delay test.
        let status = response.status().as_u16();
        if status == 503 || status == 504 || status == 408 {
            return Ok(None);
        }
        return Err(extract_error_message(response).await);
    }

    let payload: Value = response.json().await.map_err(|e| e.to_string())?;
    let delay = payload
        .get("delay")
        .and_then(|v| v.as_u64())
        .filter(|&d| d > 0);
    Ok(delay)
}

#[tauri::command]
pub async fn test_group_delay(
    group: String,
    url: Option<String>,
    timeout_ms: Option<u64>,
    endpoint: Option<RemoteClashEndpoint>,
    manager: State<'_, SingboxManager>,
) -> Result<HashMap<String, u64>, String> {
    let ep = resolve_endpoint(endpoint, &manager).await?;
    let test_timeout = timeout_ms.unwrap_or(DEFAULT_DELAY_TIMEOUT_MS);
    let test_url = url
        .filter(|u| !u.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_DELAY_TEST_URL.to_string());

    let client = build_http_client(Duration::from_millis(test_timeout + 5000), ep.bypass_proxy)?;
    let api_url = build_api_url(
        &ep.base_url,
        &["group", &group, "delay"],
        &[("url", test_url), ("timeout", test_timeout.to_string())],
    )?;

    let req = apply_auth(client.get(api_url), ep.secret.as_deref());
    let response = match req.send().await {
        Ok(resp) => resp,
        Err(e) if e.is_timeout() => return Ok(HashMap::new()),
        Err(e) => return Err(e.to_string()),
    };

    if !response.status().is_success() {
        let status = response.status().as_u16();
        if status == 503 || status == 504 || status == 408 {
            return Ok(HashMap::new());
        }
        return Err(extract_error_message(response).await);
    }

    let delays: HashMap<String, u64> = response.json().await.map_err(|e| e.to_string())?;
    Ok(delays)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_encoded_clash_api_urls() {
        let url = build_api_url(
            "http://127.0.0.1:9090",
            &["proxies", "节点选择"],
            &[],
        )
        .unwrap();
        assert_eq!(
            url.as_str(),
            "http://127.0.0.1:9090/proxies/%E8%8A%82%E7%82%B9%E9%80%89%E6%8B%A9"
        );

        let delay_url = build_api_url(
            "http://127.0.0.1:9090/",
            &["proxies", "日本/东京 01", "delay"],
            &[
                ("url", DEFAULT_DELAY_TEST_URL.to_string()),
                ("timeout", "5000".to_string()),
            ],
        )
        .unwrap();
        assert_eq!(
            delay_url.path(),
            "/proxies/%E6%97%A5%E6%9C%AC%2F%E4%B8%9C%E4%BA%AC%2001/delay"
        );
        assert!(delay_url.query().unwrap().contains("timeout=5000"));
    }

    #[test]
    fn detects_loopback_urls() {
        assert!(is_loopback_url("http://127.0.0.1:9090"));
        assert!(is_loopback_url("http://localhost:9090"));
        assert!(is_loopback_url("http://[::1]:9090"));
        assert!(!is_loopback_url("https://proxy.example.com:9090"));
    }

    #[test]
    fn deserializes_clash_proxies_payload() {
        let raw = r#"{
            "proxies": {
                "Proxy": {
                    "type": "Selector",
                    "name": "Proxy",
                    "udp": true,
                    "now": "Node A",
                    "all": ["Node A", "Node B"],
                    "history": [{"time": "2026-01-01T00:00:00Z", "delay": 120}]
                },
                "Node A": {
                    "type": "Shadowsocks",
                    "name": "Node A",
                    "udp": true,
                    "history": [{"time": "2026-01-01T00:00:00Z", "delay": 120}]
                }
            }
        }"#;
        let parsed: ClashProxiesPayload = serde_json::from_str(raw).unwrap();
        let proxy = parsed.proxies.get("Proxy").unwrap();
        assert_eq!(proxy.proxy_type, "Selector");
        assert_eq!(proxy.now.as_deref(), Some("Node A"));
        assert_eq!(proxy.all, vec!["Node A", "Node B"]);
        assert_eq!(proxy.history.len(), 1);
        assert_eq!(proxy.history[0].delay, 120);
    }
}
