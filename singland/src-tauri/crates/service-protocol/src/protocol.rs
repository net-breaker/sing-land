use crate::MAX_IPC_LINE_BYTES;
use chrono::Local;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;
use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncWrite, AsyncWriteExt};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SingboxLogEntry {
    pub level: String,
    pub time: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ClashApiInfo {
    pub base_url: String,
    pub secret: Option<String>,
    pub cache_file_enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ServiceMetadata {
    pub service_version: String,
    pub singbox_version: String,
    #[serde(default)]
    pub singbox_sha256: Option<String>,
    #[serde(default)]
    pub geoip_sha256: Option<String>,
    #[serde(default)]
    pub geosite_sha256: Option<String>,
    #[serde(default)]
    pub owner_sid: Option<String>,
    #[serde(default)]
    pub owner_uid: Option<u32>,
    #[serde(default)]
    pub owner_gid: Option<u32>,
}

/// Authenticated RPC request envelope sent from GUI client to privileged daemon.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RpcEnvelope {
    pub token: String,
    pub request: ClientRequest,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientRequest {
    Ping,
    Status,
    Start {
        config_json: String,
        #[serde(default)]
        profile_id: Option<String>,
        #[serde(default)]
        client_pid: Option<u32>,
    },
    Reload {
        config_json: String,
        #[serde(default)]
        profile_id: Option<String>,
        #[serde(default)]
        client_pid: Option<u32>,
    },
    Stop,
    Subscribe {
        #[serde(default)]
        include_recent_logs: bool,
    },
    CacheStatus {
        #[serde(default)]
        relative_path: Option<String>,
    },
    ClearCache {
        #[serde(default)]
        relative_path: Option<String>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerResponse {
    Pong {
        protocol_version: u32,
        service_version: String,
        singbox_version: String,
        #[serde(default)]
        singbox_sha256: Option<String>,
        #[serde(default)]
        geoip_sha256: Option<String>,
        #[serde(default)]
        geosite_sha256: Option<String>,
        pid: u32,
    },
    Status(ServiceStatusPayload),
    Started {
        clash_api: Option<ClashApiInfo>,
    },
    Stopped,
    Subscribed {
        status: ServiceStatusPayload,
        recent_logs: Vec<SingboxLogEntry>,
    },
    CacheStatus {
        exists: bool,
        size_bytes: u64,
        #[serde(default)]
        modified_ms: Option<i64>,
    },
    CacheCleared {
        removed_bytes: u64,
        removed_files: u32,
    },
    Error {
        code: String,
        message: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ServiceStatusPayload {
    pub state: String,
    pub profile_id: Option<String>,
    pub clash_api: Option<ClashApiInfo>,
    pub singbox_pid: Option<u32>,
    pub service_version: String,
    pub singbox_version: String,
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum DaemonEvent {
    StatusChanged(ServiceStatusPayload),
    Log(SingboxLogEntry),
}

pub async fn write_json_line<W, T>(writer: &mut W, value: &T) -> std::io::Result<()>
where
    W: AsyncWrite + Unpin,
    T: Serialize,
{
    let mut encoded = serde_json::to_vec(value)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    if encoded.len() > MAX_IPC_LINE_BYTES {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "IPC message exceeds maximum allowed frame size",
        ));
    }
    encoded.push(b'\n');
    writer.write_all(&encoded).await?;
    writer.flush().await
}

pub async fn read_json_line<R, T>(reader: &mut R) -> std::io::Result<Option<T>>
where
    R: AsyncBufRead + Unpin,
    T: for<'de> Deserialize<'de>,
{
    let mut buf = Vec::new();
    let mut total = 0usize;
    loop {
        let available = reader.fill_buf().await?;
        if available.is_empty() {
            if buf.is_empty() {
                return Ok(None);
            }
            break;
        }
        if let Some(pos) = available.iter().position(|&b| b == b'\n') {
            let chunk_len = pos + 1;
            total += chunk_len;
            if total > MAX_IPC_LINE_BYTES {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "IPC frame exceeded maximum allowed size",
                ));
            }
            buf.extend_from_slice(&available[..pos]);
            reader.consume(chunk_len);
            break;
        } else {
            let len = available.len();
            total += len;
            if total > MAX_IPC_LINE_BYTES {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "IPC frame exceeded maximum allowed size",
                ));
            }
            buf.extend_from_slice(available);
            reader.consume(len);
        }
    }

    if let Some(b'\r') = buf.last() {
        buf.pop();
    }
    if buf.is_empty() {
        return Ok(None);
    }

    let parsed = serde_json::from_slice(&buf)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    Ok(Some(parsed))
}

pub fn parse_singbox_log_line(line: &str) -> SingboxLogEntry {
    static LOG_REGEX: OnceLock<Regex> = OnceLock::new();
    let re = LOG_REGEX.get_or_init(|| {
        Regex::new(
            r"^([+-]\d{4})?\s?(\d{4}-\d{2}-\d{2}\s\d{2}:\d{2}:\d{2})?\s?([A-Z]+)(\s?\[\d*\]\s?)?\s(.*)$",
        )
        .expect("valid sing-box log regex")
    });

    let now_str = || Local::now().format("%Y-%m-%d %H:%M:%S").to_string();

    if let Some(caps) = re.captures(line) {
        let time = caps
            .get(2)
            .map(|m| m.as_str().to_string())
            .unwrap_or_else(now_str);
        let level = caps
            .get(3)
            .map(|m| m.as_str().to_string())
            .unwrap_or_else(|| "UNKNOWN".to_string());
        let message = caps
            .get(5)
            .map(|m| m.as_str().to_string())
            .unwrap_or_default();
        SingboxLogEntry {
            level,
            time,
            message,
        }
    } else {
        SingboxLogEntry {
            level: "UNKNOWN".to_string(),
            time: now_str(),
            message: line.to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::BufReader;

    #[tokio::test]
    async fn roundtrips_ndjson_frames() {
        let (mut tx, rx) = tokio::io::duplex(4096);
        let req = RpcEnvelope {
            token: "abc".to_string(),
            request: ClientRequest::Ping,
        };
        write_json_line(&mut tx, &req).await.unwrap();
        drop(tx);

        let mut reader = BufReader::new(rx);
        let decoded: RpcEnvelope = read_json_line(&mut reader).await.unwrap().unwrap();
        assert_eq!(decoded.token, "abc");
        assert!(matches!(decoded.request, ClientRequest::Ping));
        let eof: Option<RpcEnvelope> = read_json_line(&mut reader).await.unwrap();
        assert!(eof.is_none());
    }

    #[test]
    fn parses_standard_singbox_logs() {
        let line1 = "+0800 2023-03-11 23:08:57 INFO sing-box started (0.99s)";
        let parsed1 = parse_singbox_log_line(line1);
        assert_eq!(parsed1.level, "INFO");
        assert_eq!(parsed1.time, "2023-03-11 23:08:57");
        assert_eq!(parsed1.message, "sing-box started (0.99s)");

        let line2 = "FATAL[0000] decode config: json: unknown field \"encrypted\"";
        let parsed2 = parse_singbox_log_line(line2);
        assert_eq!(parsed2.level, "FATAL");
        assert_eq!(
            parsed2.message,
            "decode config: json: unknown field \"encrypted\""
        );
    }
}
