use crate::protocol::{
    CtlError, CtlRequest, CtlResponse, ERR_APP_NOT_RUNNING, ERR_INTERNAL, ERR_PROTOCOL_MISMATCH,
    ERR_TIMEOUT, ERR_UNSUPPORTED_PLATFORM,
};
use std::time::Duration;

#[cfg(unix)]
use crate::paths::{explicit_env_endpoint_and_token, read_ctl_info, resolve_ctl_info_path};
#[cfg(unix)]
use crate::protocol::CtlEnvelope;
#[cfg(unix)]
use crate::CTL_PROTOCOL_VERSION;
#[cfg(unix)]
use singland_service_protocol::protocol::{read_json_line, write_json_line};
#[cfg(unix)]
use singland_service_protocol::transport::connect_ipc;
#[cfg(unix)]
use std::io::ErrorKind;
#[cfg(unix)]
use tokio::io::BufReader;

#[cfg(unix)]
const CONNECT_TIMEOUT: Duration = Duration::from_secs(3);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CtlClientError {
    AppNotRunning(String),
    UnsupportedPlatform(String),
    ProtocolMismatch(String),
    Timeout(String),
    Transport(String),
}

impl CtlClientError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::AppNotRunning(_) => ERR_APP_NOT_RUNNING,
            Self::UnsupportedPlatform(_) => ERR_UNSUPPORTED_PLATFORM,
            Self::ProtocolMismatch(_) => ERR_PROTOCOL_MISMATCH,
            Self::Timeout(_) => ERR_TIMEOUT,
            Self::Transport(_) => ERR_INTERNAL,
        }
    }

    pub fn message(&self) -> &str {
        match self {
            Self::AppNotRunning(m)
            | Self::UnsupportedPlatform(m)
            | Self::ProtocolMismatch(m)
            | Self::Timeout(m)
            | Self::Transport(m) => m,
        }
    }

    pub fn to_ctl_error(&self) -> CtlError {
        CtlError {
            code: self.code().to_string(),
            message: self.message().to_string(),
        }
    }
}

/// Sends a control request to the running Singland instance discovered via environment or
/// `~/.singland/ctl.json`.
#[cfg(unix)]
pub async fn send_request(
    request: CtlRequest,
    timeout: Duration,
) -> Result<CtlResponse, CtlClientError> {
    let (endpoint, token) = resolve_connection()?;
    send_to_endpoint(&endpoint, &token, request, timeout).await
}

#[cfg(not(unix))]
pub async fn send_request(
    _request: CtlRequest,
    _timeout: Duration,
) -> Result<CtlResponse, CtlClientError> {
    Err(CtlClientError::UnsupportedPlatform(
        "Local CLI remote control is only supported on macOS and Linux".to_string(),
    ))
}

#[cfg(unix)]
fn resolve_connection() -> Result<(String, String), CtlClientError> {
    if let Some(pair) = explicit_env_endpoint_and_token() {
        return Ok(pair);
    }

    let info_path = resolve_ctl_info_path().ok_or_else(|| {
        CtlClientError::Transport(
            "Unable to determine Singland home directory (set SINGLAND_HOME or SINGLAND_CTL_INFO)"
                .to_string(),
        )
    })?;

    let info = match read_ctl_info(&info_path) {
        Ok(info) => info,
        Err(err) if err.kind() == ErrorKind::NotFound => {
            return Err(CtlClientError::AppNotRunning(
                "Singland is not running".to_string(),
            ));
        }
        Err(err) => {
            return Err(CtlClientError::Transport(format!(
                "Failed to read {}: {err}",
                info_path.display()
            )));
        }
    };

    if info.protocol_version != CTL_PROTOCOL_VERSION {
        return Err(CtlClientError::ProtocolMismatch(format!(
            "CLI protocol v{} does not match running Singland v{}",
            CTL_PROTOCOL_VERSION, info.protocol_version
        )));
    }

    Ok((info.endpoint, info.token))
}

/// Sends a single authenticated `CtlRequest` directly to an explicit Unix domain socket endpoint.
#[cfg(unix)]
pub async fn send_to_endpoint(
    endpoint: &str,
    token: &str,
    request: CtlRequest,
    timeout: Duration,
) -> Result<CtlResponse, CtlClientError> {
    let stream = match tokio::time::timeout(CONNECT_TIMEOUT, connect_ipc(endpoint)).await {
        Ok(Ok(stream)) => stream,
        Ok(Err(err))
            if matches!(
                err.kind(),
                ErrorKind::NotFound | ErrorKind::ConnectionRefused | ErrorKind::ConnectionReset
            ) =>
        {
            return Err(CtlClientError::AppNotRunning(
                "Singland is not running".to_string(),
            ));
        }
        Ok(Err(err)) => {
            return Err(CtlClientError::Transport(format!(
                "Failed to connect to Singland at {endpoint}: {err}"
            )));
        }
        Err(_) => {
            return Err(CtlClientError::Timeout(
                "Timed out connecting to Singland control socket".to_string(),
            ));
        }
    };

    let (read_half, mut write_half) = tokio::io::split(stream);
    let mut reader = BufReader::new(read_half);

    let envelope = CtlEnvelope {
        protocol_version: CTL_PROTOCOL_VERSION,
        token: token.to_string(),
        request,
    };

    write_json_line(&mut write_half, &envelope)
        .await
        .map_err(|e| CtlClientError::Transport(format!("Failed to send control request: {e}")))?;

    match tokio::time::timeout(timeout, read_json_line::<_, CtlResponse>(&mut reader)).await {
        Ok(Ok(Some(resp))) => Ok(resp),
        Ok(Ok(None)) => Err(CtlClientError::Transport(
            "Singland closed the control connection without responding".to_string(),
        )),
        Ok(Err(e)) => Err(CtlClientError::Transport(format!(
            "Failed to decode response from Singland: {e}"
        ))),
        Err(_) => Err(CtlClientError::Timeout(format!(
            "Timed out waiting for Singland response after {}s",
            timeout.as_secs()
        ))),
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::protocol::{CtlData, ModePayload, ERR_UNAUTHORIZED};
    use singland_service_protocol::security::verify_secret_constant_time;
    use singland_service_protocol::transport::{IpcListener, IpcSecurityConfig};
    use std::time::{SystemTime, UNIX_EPOCH};

    fn unique_sock(tag: &str) -> String {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir()
            .join(format!("singland-ctl-client-{tag}-{nanos}.sock"))
            .to_string_lossy()
            .to_string()
    }

    #[tokio::test]
    async fn client_handles_missing_endpoint_as_app_not_running() {
        let endpoint = unique_sock("missing");
        let err = send_to_endpoint(
            &endpoint,
            &"a".repeat(64),
            CtlRequest::Status,
            Duration::from_secs(2),
        )
        .await
        .unwrap_err();
        assert!(matches!(err, CtlClientError::AppNotRunning(_)));
    }

    #[tokio::test]
    async fn client_and_mock_server_enforce_token_and_roundtrip() {
        let endpoint = unique_sock("roundtrip");
        let secret = "0123456789abcdef".repeat(4);
        let mut listener = IpcListener::bind(
            &endpoint,
            IpcSecurityConfig {
                unix_socket_mode: Some(0o600),
                ..Default::default()
            },
        )
        .unwrap();

        let expected = secret.clone();
        let server = tokio::spawn(async move {
            for _ in 0..2 {
                let stream = listener.accept().await.unwrap();
                let (read_half, mut write_half) = tokio::io::split(stream);
                let mut reader = BufReader::new(read_half);
                let env: CtlEnvelope = read_json_line(&mut reader).await.unwrap().unwrap();
                let resp = if !verify_secret_constant_time(&expected, &env.token) {
                    CtlResponse::err(ERR_UNAUTHORIZED, "Invalid token")
                } else {
                    CtlResponse::ok(CtlData::Mode(ModePayload {
                        mode: "rule".to_string(),
                        previous_mode: "global".to_string(),
                        changed: true,
                    }))
                };
                write_json_line(&mut write_half, &resp).await.unwrap();
            }
        });

        let bad = send_to_endpoint(
            &endpoint,
            &"f".repeat(64),
            CtlRequest::ModeGet,
            Duration::from_secs(2),
        )
        .await
        .unwrap();
        assert!(!bad.ok);
        assert_eq!(bad.error.unwrap().code, ERR_UNAUTHORIZED);

        let good = send_to_endpoint(
            &endpoint,
            &secret,
            CtlRequest::ModeGet,
            Duration::from_secs(2),
        )
        .await
        .unwrap();
        assert!(good.ok);
        assert!(matches!(good.data, Some(CtlData::Mode(_))));

        server.await.unwrap();
    }
}
