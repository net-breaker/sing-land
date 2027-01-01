#[cfg_attr(not(unix), allow(dead_code))]
mod dispatch;
mod installer;
#[cfg(test)]
mod tests;

pub use installer::*;

#[cfg(unix)]
use crate::config::AppConfig;
#[cfg(unix)]
use singland_ctl::paths::{
    ctl_info_path_in, remove_ctl_info_if_owned, resolve_ctl_endpoint_in, write_ctl_info_atomic,
    ENV_CTL_INFO,
};
#[cfg(unix)]
use singland_ctl::protocol::{
    CtlConnectionInfo, CtlEnvelope, CtlResponse, ERR_BAD_REQUEST, ERR_PROTOCOL_MISMATCH,
    ERR_UNAUTHORIZED,
};
#[cfg(unix)]
use singland_ctl::CTL_PROTOCOL_VERSION;
#[cfg(unix)]
use singland_service_protocol::protocol::{read_json_line, write_json_line};
#[cfg(unix)]
use singland_service_protocol::security::{generate_secure_secret, verify_secret_constant_time};
#[cfg(unix)]
use singland_service_protocol::transport::{IpcListener, IpcSecurityConfig, IpcStream};
#[cfg(unix)]
use std::path::PathBuf;
#[cfg(unix)]
use std::sync::{Arc, Mutex};
#[cfg(unix)]
use std::time::Duration;
use tauri::AppHandle;
#[cfg(unix)]
use tauri::Manager;
#[cfg(unix)]
use tokio::io::BufReader;
#[cfg(unix)]
use tokio::sync::watch;

#[cfg(unix)]
const CLIENT_READ_TIMEOUT: Duration = Duration::from_secs(10);

/// Lifecycle guard for the per-user Unix control IPC server.
/// On non-Unix platforms this is a zero-cost no-op stub.
pub struct CtlServerHandle {
    #[cfg(unix)]
    inner: Mutex<Option<RunningServer>>,
}

#[cfg(unix)]
struct RunningServer {
    shutdown_tx: watch::Sender<bool>,
    info_path: PathBuf,
    pid: u32,
}

impl CtlServerHandle {
    #[cfg(unix)]
    pub fn start(app: AppHandle) -> Result<Self, String> {
        let config = app.state::<AppConfig>();
        let endpoint = resolve_ctl_endpoint_in(&config.app_home);
        let info_path = std::env::var(ENV_CTL_INFO)
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| ctl_info_path_in(&config.app_home));

        let token = generate_secure_secret()?;
        let pid = std::process::id();
        let app_version = config.version.clone();

        let security = IpcSecurityConfig {
            unix_socket_mode: Some(0o600),
            ..Default::default()
        };
        let mut listener = IpcListener::bind(&endpoint, security)
            .map_err(|e| format!("Failed to bind control IPC socket at {endpoint}: {e}"))?;

        let conn_info = CtlConnectionInfo {
            protocol_version: CTL_PROTOCOL_VERSION,
            pid,
            app_version,
            endpoint: endpoint.clone(),
            token: token.clone(),
        };
        if let Err(err) = write_ctl_info_atomic(&info_path, &conn_info) {
            drop(listener);
            return Err(err);
        }

        let (shutdown_tx, mut shutdown_rx) = watch::channel(false);
        let expected_token = Arc::new(token);

        tracing::info!(
            category = "CtlServer",
            endpoint = %endpoint,
            info_path = %info_path.display(),
            "Local control IPC server started"
        );

        tauri::async_runtime::spawn(async move {
            loop {
                tokio::select! {
                    changed = shutdown_rx.changed() => {
                        if changed.is_err() || *shutdown_rx.borrow() {
                            break;
                        }
                    }
                    accepted = listener.accept() => {
                        match accepted {
                            Ok(stream) => {
                                let app_clone = app.clone();
                                let token_clone = Arc::clone(&expected_token);
                                tauri::async_runtime::spawn(async move {
                                    handle_connection(stream, app_clone, token_clone).await;
                                });
                            }
                            Err(err) => {
                                tracing::warn!(
                                    category = "CtlServer",
                                    "Failed to accept control IPC connection: {}",
                                    err
                                );
                                tokio::time::sleep(Duration::from_millis(100)).await;
                            }
                        }
                    }
                }
            }
            drop(listener);
            tracing::info!(category = "CtlServer", "Local control IPC server stopped");
        });

        Ok(Self {
            inner: Mutex::new(Some(RunningServer {
                shutdown_tx,
                info_path,
                pid,
            })),
        })
    }

    #[cfg(not(unix))]
    pub fn start(_app: AppHandle) -> Result<Self, String> {
        Ok(Self {})
    }

    pub fn disabled() -> Self {
        Self {
            #[cfg(unix)]
            inner: Mutex::new(None),
        }
    }

    pub fn shutdown(&self) {
        #[cfg(unix)]
        {
            let running = self.inner.lock().ok().and_then(|mut g| g.take());
            if let Some(srv) = running {
                let _ = srv.shutdown_tx.send(true);
                remove_ctl_info_if_owned(&srv.info_path, srv.pid);
            }
        }
    }
}

impl Drop for CtlServerHandle {
    fn drop(&mut self) {
        self.shutdown();
    }
}

#[cfg(unix)]
async fn handle_connection(stream: IpcStream, app: AppHandle, expected_token: Arc<String>) {
    let (read_half, mut write_half) = tokio::io::split(stream);
    let mut reader = BufReader::new(read_half);

    let envelope: CtlEnvelope =
        match tokio::time::timeout(CLIENT_READ_TIMEOUT, read_json_line(&mut reader)).await {
            Ok(Ok(Some(env))) => env,
            Ok(Ok(None)) => return,
            Ok(Err(err)) => {
                let resp =
                    CtlResponse::err(ERR_BAD_REQUEST, format!("Malformed control request: {err}"));
                let _ = write_json_line(&mut write_half, &resp).await;
                return;
            }
            Err(_) => {
                tracing::warn!(
                    category = "CtlServer",
                    "Control IPC client timed out before sending request"
                );
                return;
            }
        };

    if envelope.protocol_version != CTL_PROTOCOL_VERSION {
        let resp = CtlResponse::err(
            ERR_PROTOCOL_MISMATCH,
            format!(
                "Unsupported control protocol version {} (server expects {})",
                envelope.protocol_version, CTL_PROTOCOL_VERSION
            ),
        );
        let _ = write_json_line(&mut write_half, &resp).await;
        return;
    }

    if !verify_secret_constant_time(&expected_token, &envelope.token) {
        tracing::warn!(
            category = "CtlServer",
            "Rejected unauthenticated control IPC request"
        );
        let resp = CtlResponse::err(ERR_UNAUTHORIZED, "Invalid control IPC token");
        let _ = write_json_line(&mut write_half, &resp).await;
        return;
    }

    let response = dispatch::dispatch_request(&app, envelope.request).await;
    let _ = write_json_line(&mut write_half, &response).await;
}
