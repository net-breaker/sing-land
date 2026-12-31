use crate::nodes::{
    apply_auth, build_api_url, build_http_client, extract_error_message, resolve_endpoint,
    INTERNAL_PROBE_INBOUND_TAG,
};
use crate::singbox::SingboxManager;
use serde::{Deserialize, Deserializer, Serialize};
use std::sync::OnceLock;
use std::time::Duration;
use tauri::State;

static SHARED_CLIENT: OnceLock<reqwest::Client> = OnceLock::new();

fn http_client() -> Result<&'static reqwest::Client, String> {
    if let Some(client) = SHARED_CLIENT.get() {
        return Ok(client);
    }
    let client = build_http_client(Duration::from_secs(5))?;
    let _ = SHARED_CLIENT.set(client);
    Ok(SHARED_CLIENT.get().expect("SHARED_CLIENT initialized"))
}

fn deserialize_null_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    T: Default + Deserialize<'de>,
    D: Deserializer<'de>,
{
    Ok(Option::deserialize(deserializer)?.unwrap_or_default())
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ConnectionMetadataDto {
    #[serde(default)]
    pub network: String,
    #[serde(rename = "type", default)]
    pub connection_type: String,
    #[serde(rename = "sourceIP", default)]
    pub source_ip: String,
    #[serde(rename = "sourcePort", default)]
    pub source_port: String,
    #[serde(rename = "destinationIP", default)]
    pub destination_ip: String,
    #[serde(rename = "destinationPort", default)]
    pub destination_port: String,
    #[serde(default)]
    pub host: String,
    #[serde(rename = "dnsMode", default)]
    pub dns_mode: String,
    #[serde(rename = "processPath", default)]
    pub process_path: String,
    #[serde(rename = "specialProxy", default)]
    pub special_proxy: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectionDto {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub metadata: ConnectionMetadataDto,
    #[serde(default)]
    pub upload: u64,
    #[serde(default)]
    pub download: u64,
    #[serde(default)]
    pub start: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub chains: Vec<String>,
    #[serde(default)]
    pub rule: String,
    #[serde(rename = "rulePayload", default)]
    pub rule_payload: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ConnectionsSnapshotDto {
    #[serde(rename = "downloadTotal", default)]
    pub download_total: u64,
    #[serde(rename = "uploadTotal", default)]
    pub upload_total: u64,
    #[serde(default)]
    pub memory: u64,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub connections: Vec<ConnectionDto>,
}

pub(crate) async fn fetch_connections_snapshot(
    manager: &SingboxManager,
) -> Result<ConnectionsSnapshotDto, String> {
    let ep = resolve_endpoint(manager).await?;
    let client = http_client()?;
    let url = build_api_url(&ep.base_url, &["connections"], &[])?;

    let req = apply_auth(client.get(url), ep.secret.as_deref());
    let response = req.send().await.map_err(|e| e.to_string())?;

    if !response.status().is_success() {
        return Err(extract_error_message(response).await);
    }

    let mut snapshot: ConnectionsSnapshotDto = response.json().await.map_err(|e| e.to_string())?;
    snapshot.connections.retain(|conn| {
        !conn.rule_payload.contains(INTERNAL_PROBE_INBOUND_TAG)
            && !conn.metadata.connection_type.contains(INTERNAL_PROBE_INBOUND_TAG)
    });
    Ok(snapshot)
}

#[tauri::command]
pub async fn get_connections(
    manager: State<'_, SingboxManager>,
) -> Result<ConnectionsSnapshotDto, String> {
    fetch_connections_snapshot(&manager).await
}

#[tauri::command]
pub async fn close_connection(
    id: String,
    manager: State<'_, SingboxManager>,
) -> Result<(), String> {
    let trimmed = id.trim();
    if trimmed.is_empty() {
        return Err("Connection ID cannot be empty".to_string());
    }

    let ep = resolve_endpoint(&manager).await?;
    let client = http_client()?;
    let url = build_api_url(&ep.base_url, &["connections", trimmed], &[])?;

    let req = apply_auth(client.delete(url), ep.secret.as_deref());
    let response = req.send().await.map_err(|e| e.to_string())?;

    if !response.status().is_success() && response.status().as_u16() != 404 {
        return Err(extract_error_message(response).await);
    }

    Ok(())
}

#[tauri::command]
pub async fn close_all_connections(manager: State<'_, SingboxManager>) -> Result<(), String> {
    let ep = resolve_endpoint(&manager).await?;
    let client = http_client()?;
    let url = build_api_url(&ep.base_url, &["connections"], &[])?;

    let req = apply_auth(client.delete(url), ep.secret.as_deref());
    let response = req.send().await.map_err(|e| e.to_string())?;

    if !response.status().is_success() {
        return Err(extract_error_message(response).await);
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deserializes_full_clash_connections_snapshot() {
        let raw = r#"{
            "downloadTotal": 1048576,
            "uploadTotal": 20480,
            "memory": 33554432,
            "connections": [
                {
                    "id": "550e8400-e29b-41d4-a716-446655440000",
                    "metadata": {
                        "network": "tcp",
                        "type": "mixed/http",
                        "sourceIP": "127.0.0.1",
                        "sourcePort": "54321",
                        "destinationIP": "140.82.121.4",
                        "destinationPort": "443",
                        "host": "github.com",
                        "dnsMode": "normal",
                        "processPath": "C:\\Program Files\\Google\\Chrome\\chrome.exe",
                        "specialProxy": ""
                    },
                    "upload": 4096,
                    "download": 65536,
                    "start": "2026-12-30T11:00:00.123456Z",
                    "chains": ["HK-01", "Proxy"],
                    "rule": "domain_suffix=github.com",
                    "rulePayload": "github.com"
                }
            ]
        }"#;

        let snapshot: ConnectionsSnapshotDto = serde_json::from_str(raw).unwrap();
        assert_eq!(snapshot.download_total, 1_048_576);
        assert_eq!(snapshot.upload_total, 20_480);
        assert_eq!(snapshot.memory, 33_554_432);
        assert_eq!(snapshot.connections.len(), 1);

        let conn = &snapshot.connections[0];
        assert_eq!(conn.id, "550e8400-e29b-41d4-a716-446655440000");
        assert_eq!(conn.metadata.network, "tcp");
        assert_eq!(conn.metadata.connection_type, "mixed/http");
        assert_eq!(conn.metadata.host, "github.com");
        assert_eq!(conn.metadata.destination_port, "443");
        assert_eq!(conn.chains, vec!["HK-01", "Proxy"]);
        assert_eq!(conn.rule, "domain_suffix=github.com");
        assert_eq!(conn.rule_payload, "github.com");
    }

    #[test]
    fn deserializes_null_connections_and_chains_as_empty() {
        let raw = r#"{
            "downloadTotal": 0,
            "uploadTotal": 0,
            "connections": null
        }"#;
        let snapshot: ConnectionsSnapshotDto = serde_json::from_str(raw).unwrap();
        assert_eq!(snapshot.memory, 0);
        assert!(snapshot.connections.is_empty());

        let raw_item = r#"{
            "downloadTotal": 10,
            "uploadTotal": 20,
            "connections": [
                {
                    "id": "conn-1",
                    "chains": null
                }
            ]
        }"#;
        let snapshot2: ConnectionsSnapshotDto = serde_json::from_str(raw_item).unwrap();
        assert_eq!(snapshot2.connections.len(), 1);
        assert!(snapshot2.connections[0].chains.is_empty());
    }

    #[test]
    fn builds_close_connection_url_safely() {
        let url = build_api_url(
            "http://127.0.0.1:9090",
            &["connections", "id/with space"],
            &[],
        )
        .unwrap();
        assert_eq!(
            url.as_str(),
            "http://127.0.0.1:9090/connections/id%2Fwith%20space"
        );
    }
}
