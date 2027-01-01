use crate::core::CoreManager;
use singland_service_protocol::paths;
use singland_service_protocol::protocol::{
    read_json_line, write_json_line, ClientRequest, RpcEnvelope, ServerResponse, ServiceMetadata,
};
use singland_service_protocol::security::{
    generate_secure_secret, geoip_dir_fingerprint, geosite_dir_fingerprint,
    verify_secret_constant_time,
};
use singland_service_protocol::transport::{IpcListener, IpcSecurityConfig, IpcStream};
use singland_service_protocol::{PROTOCOL_VERSION, SERVICE_VERSION};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::BufReader;
use tokio::sync::{broadcast, watch};

#[derive(Debug, Clone)]
pub struct ServerConfig {
    pub endpoint: String,
    pub singbox_binary: PathBuf,
    pub runtime_dir: PathBuf,
    pub token_path: PathBuf,
    pub metadata_path: PathBuf,
}

impl ServerConfig {
    pub fn default_installed() -> Self {
        Self {
            endpoint: paths::default_ipc_endpoint(),
            singbox_binary: paths::installed_singbox_binary_path(),
            runtime_dir: paths::service_runtime_dir(),
            token_path: paths::service_token_path(),
            metadata_path: paths::service_metadata_path(),
        }
    }
}

pub async fn run_server(
    config: ServerConfig,
    mut shutdown_rx: watch::Receiver<bool>,
) -> Result<(), String> {
    fs::create_dir_all(&config.runtime_dir)
        .map_err(|e| format!("Failed to create runtime dir {}: {e}", config.runtime_dir.display()))?;

    let token = load_or_create_token(&config.token_path)?;
    let metadata = load_metadata(&config.metadata_path);

    let singbox_version = metadata
        .as_ref()
        .map(|m| m.singbox_version.clone())
        .unwrap_or_else(|| "unknown".to_string());
    let singbox_sha256 = metadata
        .as_ref()
        .and_then(|m| m.singbox_sha256.clone())
        .or_else(|| singland_service_protocol::security::sha256_file(&config.singbox_binary).ok());
    let geoip_sha256 = metadata
        .as_ref()
        .and_then(|m| m.geoip_sha256.clone())
        .or_else(|| geoip_dir_fingerprint(&config.runtime_dir.join(paths::GEOIP_DIR_NAME)));
    let geosite_sha256 = metadata
        .as_ref()
        .and_then(|m| m.geosite_sha256.clone())
        .or_else(|| geosite_dir_fingerprint(&config.runtime_dir.join(paths::GEOSITE_DIR_NAME)));

    let ipc_security = IpcSecurityConfig {
        windows_owner_sid: metadata.as_ref().and_then(|m| m.owner_sid.clone()),
        unix_owner_gid: metadata.as_ref().and_then(|m| m.owner_gid),
        ..Default::default()
    };

    let mut listener = IpcListener::bind(&config.endpoint, ipc_security)
        .map_err(|e| format!("Failed to bind IPC endpoint {}: {e}", config.endpoint))?;

    tracing::info!(
        "singland-service {} listening on {} (sing-box {})",
        SERVICE_VERSION,
        listener.endpoint(),
        singbox_version
    );

    let core = CoreManager::new(
        config.singbox_binary.clone(),
        config.runtime_dir.clone(),
        singbox_version,
        singbox_sha256,
        geoip_sha256,
        geosite_sha256,
    );
    let expected_token = Arc::new(token);

    loop {
        tokio::select! {
            changed = shutdown_rx.changed() => {
                if changed.is_err() || *shutdown_rx.borrow() {
                    tracing::info!("Shutdown signal received, stopping sing-box and IPC server...");
                    break;
                }
            }
            accepted = listener.accept() => {
                match accepted {
                    Ok(stream) => {
                        let core_clone = Arc::clone(&core);
                        let token_clone = Arc::clone(&expected_token);
                        let conn_shutdown = shutdown_rx.clone();
                        tokio::spawn(async move {
                            handle_connection(stream, core_clone, token_clone, conn_shutdown).await;
                        });
                    }
                    Err(e) => {
                        tracing::error!("Failed to accept IPC client: {}", e);
                        tokio::time::sleep(Duration::from_millis(100)).await;
                    }
                }
            }
        }
    }

    core.shutdown().await;
    tracing::info!("singland-service stopped cleanly");
    Ok(())
}

async fn handle_connection(
    stream: IpcStream,
    core: Arc<CoreManager>,
    expected_token: Arc<String>,
    mut shutdown_rx: watch::Receiver<bool>,
) {
    let (read_half, mut write_half) = tokio::io::split(stream);
    let mut reader = BufReader::new(read_half);

    let envelope: RpcEnvelope = match tokio::time::timeout(
        Duration::from_secs(10),
        read_json_line(&mut reader),
    )
    .await
    {
        Ok(Ok(Some(env))) => env,
        Ok(Ok(None)) => return,
        Ok(Err(e)) => {
            let _ = write_json_line(
                &mut write_half,
                &ServerResponse::Error {
                    code: "bad_request".to_string(),
                    message: format!("Malformed IPC request: {e}"),
                },
            )
            .await;
            return;
        }
        Err(_) => {
            tracing::warn!("IPC client timed out before sending request");
            return;
        }
    };

    if !verify_secret_constant_time(&expected_token, &envelope.token) {
        tracing::warn!("Rejected unauthenticated IPC request");
        let _ = write_json_line(
            &mut write_half,
            &ServerResponse::Error {
                code: "unauthorized".to_string(),
                message: "Invalid IPC authentication token".to_string(),
            },
        )
        .await;
        return;
    }

    match envelope.request {
        ClientRequest::Ping => {
            let resp = ServerResponse::Pong {
                protocol_version: PROTOCOL_VERSION,
                service_version: SERVICE_VERSION.to_string(),
                singbox_version: core.singbox_version().to_string(),
                singbox_sha256: core.singbox_sha256().map(str::to_string),
                geoip_sha256: core.geoip_sha256().map(str::to_string),
                geosite_sha256: core.geosite_sha256().map(str::to_string),
                pid: std::process::id(),
            };
            let _ = write_json_line(&mut write_half, &resp).await;
        }
        ClientRequest::Status => {
            let status = core.status().await;
            let _ = write_json_line(&mut write_half, &ServerResponse::Status(status)).await;
        }
        ClientRequest::Start {
            config_json,
            profile_id,
            client_pid,
        }
        | ClientRequest::Reload {
            config_json,
            profile_id,
            client_pid,
        } => {
            let resp = match core.start(config_json, profile_id, client_pid).await {
                Ok(clash_api) => ServerResponse::Started { clash_api },
                Err(message) => ServerResponse::Error {
                    code: "start_failed".to_string(),
                    message,
                },
            };
            let _ = write_json_line(&mut write_half, &resp).await;
        }
        ClientRequest::Stop => {
            let resp = match core.stop().await {
                Ok(()) => ServerResponse::Stopped,
                Err(message) => ServerResponse::Error {
                    code: "stop_failed".to_string(),
                    message,
                },
            };
            let _ = write_json_line(&mut write_half, &resp).await;
        }
        ClientRequest::CacheStatus { relative_path } => {
            let resp = match core.cache_status(relative_path).await {
                Ok(meta) => ServerResponse::CacheStatus {
                    exists: meta.exists,
                    size_bytes: meta.size_bytes,
                    modified_ms: meta.modified_ms,
                },
                Err(message) => ServerResponse::Error {
                    code: "cache_status_failed".to_string(),
                    message,
                },
            };
            let _ = write_json_line(&mut write_half, &resp).await;
        }
        ClientRequest::ClearCache { relative_path } => {
            let resp = match core.clear_cache(relative_path).await {
                Ok(stats) => ServerResponse::CacheCleared {
                    removed_bytes: stats.removed_bytes,
                    removed_files: stats.removed_files,
                },
                Err(message) => ServerResponse::Error {
                    code: "clear_cache_failed".to_string(),
                    message,
                },
            };
            let _ = write_json_line(&mut write_half, &resp).await;
        }
        ClientRequest::Subscribe {
            include_recent_logs,
        } => {
            let mut events = core.subscribe();
            let status = core.status().await;
            let recent_logs = if include_recent_logs {
                core.recent_logs().await
            } else {
                Vec::new()
            };

            if write_json_line(
                &mut write_half,
                &ServerResponse::Subscribed {
                    status,
                    recent_logs,
                },
            )
            .await
            .is_err()
            {
                return;
            }

            loop {
                tokio::select! {
                    changed = shutdown_rx.changed() => {
                        if changed.is_err() || *shutdown_rx.borrow() {
                            break;
                        }
                    }
                    event = events.recv() => {
                        match event {
                            Ok(ev) => {
                                if write_json_line(&mut write_half, &ev).await.is_err() {
                                    break;
                                }
                            }
                            Err(broadcast::error::RecvError::Lagged(skipped)) => {
                                tracing::warn!("IPC subscriber lagged by {} events", skipped);
                            }
                            Err(broadcast::error::RecvError::Closed) => break,
                        }
                    }
                }
            }
        }
    }
}

fn load_or_create_token(path: &Path) -> Result<String, String> {
    if path.exists() {
        let content = fs::read_to_string(path)
            .map_err(|e| format!("Failed to read IPC token at {}: {e}", path.display()))?;
        let trimmed = content.trim().to_string();
        if trimmed.len() == singland_service_protocol::TOKEN_HEX_LEN {
            return Ok(trimmed);
        }
    }

    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
    }
    let secret = generate_secure_secret()?;
    fs::write(path, &secret).map_err(|e| format!("Failed to write IPC token: {e}"))?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
    }

    Ok(secret)
}

fn load_metadata(path: &Path) -> Option<ServiceMetadata> {
    let content = fs::read_to_string(path).ok()?;
    serde_json::from_str(&content).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use singland_service_protocol::transport::connect_ipc;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn unique_tmp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("singland-srv-{tag}-{nanos}"))
    }

    fn unique_endpoint(tag: &str) -> String {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        #[cfg(windows)]
        {
            format!(r"\\.\pipe\singland-srv-test-{tag}-{nanos}")
        }
        #[cfg(unix)]
        {
            std::env::temp_dir()
                .join(format!("singland-srv-test-{tag}-{nanos}.sock"))
                .to_string_lossy()
                .to_string()
        }
    }

    #[tokio::test]
    async fn ipc_server_enforces_auth_and_serves_ping_status_subscribe() {
        let tmp = unique_tmp_dir("auth");
        fs::create_dir_all(&tmp).unwrap();

        let token = generate_secure_secret().unwrap();
        let token_path = tmp.join("ipc.token");
        fs::write(&token_path, &token).unwrap();

        let meta_path = tmp.join("service-meta.json");
        let meta = ServiceMetadata {
            service_version: SERVICE_VERSION.to_string(),
            singbox_version: "1.14.12".to_string(),
            singbox_sha256: None,
            geoip_sha256: None,
            geosite_sha256: None,
            owner_sid: None,
            owner_uid: None,
            owner_gid: None,
        };
        fs::write(&meta_path, serde_json::to_string(&meta).unwrap()).unwrap();

        let endpoint = unique_endpoint("auth");
        let cfg = ServerConfig {
            endpoint: endpoint.clone(),
            singbox_binary: tmp.join("nonexistent-sing-box"),
            runtime_dir: tmp.join("runtime"),
            token_path,
            metadata_path: meta_path,
        };

        let (tx, rx) = watch::channel(false);
        let server_handle = tokio::spawn(run_server(cfg, rx));

        // Give listener a brief moment to bind
        tokio::time::sleep(Duration::from_millis(80)).await;

        // 1. Unauthorized token must be rejected
        {
            let stream = connect_ipc(&endpoint).await.unwrap();
            let (r, mut w) = tokio::io::split(stream);
            let mut reader = BufReader::new(r);
            write_json_line(
                &mut w,
                &RpcEnvelope {
                    token: "0".repeat(64),
                    request: ClientRequest::Ping,
                },
            )
            .await
            .unwrap();
            let resp: ServerResponse = read_json_line(&mut reader).await.unwrap().unwrap();
            match resp {
                ServerResponse::Error { code, .. } => assert_eq!(code, "unauthorized"),
                other => panic!("expected unauthorized error, got {:?}", other),
            }
        }

        // 2. Valid token succeeds for Ping & Status
        {
            let stream = connect_ipc(&endpoint).await.unwrap();
            let (r, mut w) = tokio::io::split(stream);
            let mut reader = BufReader::new(r);
            write_json_line(
                &mut w,
                &RpcEnvelope {
                    token: token.clone(),
                    request: ClientRequest::Ping,
                },
            )
            .await
            .unwrap();
            let resp: ServerResponse = read_json_line(&mut reader).await.unwrap().unwrap();
            match resp {
                ServerResponse::Pong {
                    protocol_version,
                    singbox_version,
                    ..
                } => {
                    assert_eq!(protocol_version, PROTOCOL_VERSION);
                    assert_eq!(singbox_version, "1.14.12");
                }
                other => panic!("expected Pong, got {:?}", other),
            }
        }

        // 3. Subscribe receives initial status snapshot
        {
            let stream = connect_ipc(&endpoint).await.unwrap();
            let (r, mut w) = tokio::io::split(stream);
            let mut reader = BufReader::new(r);
            write_json_line(
                &mut w,
                &RpcEnvelope {
                    token: token.clone(),
                    request: ClientRequest::Subscribe {
                        include_recent_logs: true,
                    },
                },
            )
            .await
            .unwrap();
            let resp: ServerResponse = read_json_line(&mut reader).await.unwrap().unwrap();
            match resp {
                ServerResponse::Subscribed { status, recent_logs } => {
                    assert_eq!(status.state, "stopped");
                    assert_eq!(status.singbox_version, "1.14.12");
                    assert!(recent_logs.is_empty());
                }
                other => panic!("expected Subscribed, got {:?}", other),
            }
        }

        // 4. Start with missing sing-box binary returns structured start_failed error
        {
            let stream = connect_ipc(&endpoint).await.unwrap();
            let (r, mut w) = tokio::io::split(stream);
            let mut reader = BufReader::new(r);
            write_json_line(
                &mut w,
                &RpcEnvelope {
                    token: token.clone(),
                    request: ClientRequest::Start {
                        config_json: r#"{"outbounds":[]}"#.to_string(),
                        profile_id: Some("test-profile".to_string()),
                        client_pid: None,
                    },
                },
            )
            .await
            .unwrap();
            let resp: ServerResponse = read_json_line(&mut reader).await.unwrap().unwrap();
            match resp {
                ServerResponse::Error { code, .. } => assert_eq!(code, "start_failed"),
                other => panic!("expected start_failed, got {:?}", other),
            }
        }

        // 5. Stop is idempotent when already stopped
        {
            let stream = connect_ipc(&endpoint).await.unwrap();
            let (r, mut w) = tokio::io::split(stream);
            let mut reader = BufReader::new(r);
            write_json_line(
                &mut w,
                &RpcEnvelope {
                    token: token.clone(),
                    request: ClientRequest::Stop,
                },
            )
            .await
            .unwrap();
            let resp: ServerResponse = read_json_line(&mut reader).await.unwrap().unwrap();
            assert!(matches!(resp, ServerResponse::Stopped));
        }

        // 6. CacheStatus and ClearCache work for valid paths and reject traversal paths
        {
            let cache_path = tmp.join("runtime").join("cache.db");
            fs::write(&cache_path, b"fakeip-cache-bytes").unwrap();

            let stream = connect_ipc(&endpoint).await.unwrap();
            let (r, mut w) = tokio::io::split(stream);
            let mut reader = BufReader::new(r);
            write_json_line(
                &mut w,
                &RpcEnvelope {
                    token: token.clone(),
                    request: ClientRequest::CacheStatus {
                        relative_path: None,
                    },
                },
            )
            .await
            .unwrap();
            let resp: ServerResponse = read_json_line(&mut reader).await.unwrap().unwrap();
            match resp {
                ServerResponse::CacheStatus {
                    exists, size_bytes, ..
                } => {
                    assert!(exists);
                    assert_eq!(size_bytes, 18);
                }
                other => panic!("expected CacheStatus, got {:?}", other),
            }

            let stream = connect_ipc(&endpoint).await.unwrap();
            let (r, mut w) = tokio::io::split(stream);
            let mut reader = BufReader::new(r);
            write_json_line(
                &mut w,
                &RpcEnvelope {
                    token: token.clone(),
                    request: ClientRequest::ClearCache {
                        relative_path: Some("../escape.db".to_string()),
                    },
                },
            )
            .await
            .unwrap();
            let resp: ServerResponse = read_json_line(&mut reader).await.unwrap().unwrap();
            match resp {
                ServerResponse::Error { code, .. } => assert_eq!(code, "clear_cache_failed"),
                other => panic!("expected clear_cache_failed error, got {:?}", other),
            }

            let stream = connect_ipc(&endpoint).await.unwrap();
            let (r, mut w) = tokio::io::split(stream);
            let mut reader = BufReader::new(r);
            write_json_line(
                &mut w,
                &RpcEnvelope {
                    token: token.clone(),
                    request: ClientRequest::ClearCache {
                        relative_path: None,
                    },
                },
            )
            .await
            .unwrap();
            let resp: ServerResponse = read_json_line(&mut reader).await.unwrap().unwrap();
            match resp {
                ServerResponse::CacheCleared {
                    removed_bytes,
                    removed_files,
                } => {
                    assert_eq!(removed_bytes, 18);
                    assert_eq!(removed_files, 1);
                }
                other => panic!("expected CacheCleared, got {:?}", other),
            }
            assert!(!cache_path.exists());
        }

        let _ = tx.send(true);
        server_handle.await.unwrap().unwrap();
        let _ = fs::remove_dir_all(&tmp);
    }
}
