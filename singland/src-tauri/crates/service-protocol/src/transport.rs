use std::io;
use std::pin::Pin;
use std::task::{Context, Poll};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};

#[cfg(windows)]
use tokio::net::windows::named_pipe::{ClientOptions, NamedPipeClient, NamedPipeServer, ServerOptions};

#[cfg(unix)]
use tokio::net::{UnixListener, UnixStream};

/// Unified bidirectional async IPC stream across Windows Named Pipes and Unix Domain Sockets.
pub enum IpcStream {
    #[cfg(windows)]
    WindowsServer(NamedPipeServer),
    #[cfg(windows)]
    WindowsClient(NamedPipeClient),
    #[cfg(unix)]
    Unix(UnixStream),
}

impl AsyncRead for IpcStream {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        match self.get_mut() {
            #[cfg(windows)]
            IpcStream::WindowsServer(s) => Pin::new(s).poll_read(cx, buf),
            #[cfg(windows)]
            IpcStream::WindowsClient(s) => Pin::new(s).poll_read(cx, buf),
            #[cfg(unix)]
            IpcStream::Unix(s) => Pin::new(s).poll_read(cx, buf),
        }
    }
}

impl AsyncWrite for IpcStream {
    fn poll_write(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        match self.get_mut() {
            #[cfg(windows)]
            IpcStream::WindowsServer(s) => Pin::new(s).poll_write(cx, buf),
            #[cfg(windows)]
            IpcStream::WindowsClient(s) => Pin::new(s).poll_write(cx, buf),
            #[cfg(unix)]
            IpcStream::Unix(s) => Pin::new(s).poll_write(cx, buf),
        }
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match self.get_mut() {
            #[cfg(windows)]
            IpcStream::WindowsServer(s) => Pin::new(s).poll_flush(cx),
            #[cfg(windows)]
            IpcStream::WindowsClient(s) => Pin::new(s).poll_flush(cx),
            #[cfg(unix)]
            IpcStream::Unix(s) => Pin::new(s).poll_flush(cx),
        }
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match self.get_mut() {
            #[cfg(windows)]
            IpcStream::WindowsServer(s) => Pin::new(s).poll_shutdown(cx),
            #[cfg(windows)]
            IpcStream::WindowsClient(s) => Pin::new(s).poll_shutdown(cx),
            #[cfg(unix)]
            IpcStream::Unix(s) => Pin::new(s).poll_shutdown(cx),
        }
    }
}

/// Optional OS-level access control hint for the IPC listener endpoint.
#[derive(Debug, Clone, Default)]
pub struct IpcSecurityConfig {
    /// Windows SID of the desktop user who installed the service (validated before SDDL use).
    pub windows_owner_sid: Option<String>,
    /// Unix GID of the desktop user who installed the service.
    pub unix_owner_gid: Option<u32>,
    /// Explicit Unix socket file permissions (e.g. `Some(0o600)` for per-user control IPC).
    /// When set, `chown` is skipped and parent directory permissions are left untouched.
    pub unix_socket_mode: Option<u32>,
}

/// Cross-platform async IPC listener.
pub struct IpcListener {
    endpoint: String,
    #[cfg(windows)]
    security: IpcSecurityConfig,
    #[cfg(windows)]
    next_server: Option<NamedPipeServer>,
    #[cfg(unix)]
    listener: UnixListener,
}

impl IpcListener {
    pub fn bind(endpoint: &str, security: IpcSecurityConfig) -> io::Result<Self> {
        #[cfg(windows)]
        {
            let first = create_windows_pipe_instance(endpoint, &security, true)?;
            Ok(Self {
                endpoint: endpoint.to_string(),
                security,
                next_server: Some(first),
            })
        }

        #[cfg(unix)]
        {
            use std::fs;
            use std::os::unix::fs::PermissionsExt;
            use std::path::Path;

            let sock_path = Path::new(endpoint);
            if let Some(parent) = sock_path.parent() {
                if !parent.as_os_str().is_empty() {
                    fs::create_dir_all(parent)?;
                    if security.unix_socket_mode.is_none() {
                        let _ = fs::set_permissions(parent, fs::Permissions::from_mode(0o755));
                    }
                }
            }
            if sock_path.exists() {
                let _ = fs::remove_file(sock_path);
            }

            let listener = UnixListener::bind(sock_path)?;

            if let Some(mode) = security.unix_socket_mode {
                fs::set_permissions(sock_path, fs::Permissions::from_mode(mode))?;
            } else if let Some(gid) = security.unix_owner_gid {
                use std::ffi::CString;
                if let Ok(c_path) = CString::new(endpoint) {
                    unsafe {
                        // Keep root as owner (uid = u32::MAX means unchanged), set group to owner_gid
                        libc::chown(c_path.as_ptr(), u32::MAX, gid);
                    }
                }
                let _ = fs::set_permissions(sock_path, fs::Permissions::from_mode(0o660));
            } else {
                // Token authentication enforces access control even when socket is mode 0666.
                let _ = fs::set_permissions(sock_path, fs::Permissions::from_mode(0o666));
            }

            Ok(Self {
                endpoint: endpoint.to_string(),
                listener,
            })
        }
    }

    pub fn endpoint(&self) -> &str {
        &self.endpoint
    }

    pub async fn accept(&mut self) -> io::Result<IpcStream> {
        #[cfg(windows)]
        {
            let server = match self.next_server.take() {
                Some(s) => s,
                None => create_windows_pipe_instance(&self.endpoint, &self.security, false)?,
            };
            server.connect().await?;
            // Immediately prepare the next pipe instance so concurrent clients never see ERROR_PIPE_BUSY.
            self.next_server = Some(create_windows_pipe_instance(
                &self.endpoint,
                &self.security,
                false,
            )?);
            Ok(IpcStream::WindowsServer(server))
        }

        #[cfg(unix)]
        {
            let (stream, _) = self.listener.accept().await?;
            Ok(IpcStream::Unix(stream))
        }
    }
}

#[cfg(unix)]
impl Drop for IpcListener {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.endpoint);
    }
}

/// Connects to an IPC server endpoint with brief retry on Windows `ERROR_PIPE_BUSY`.
pub async fn connect_ipc(endpoint: &str) -> io::Result<IpcStream> {
    #[cfg(windows)]
    {
        use std::time::Duration;
        const ERROR_PIPE_BUSY: i32 = 231;

        for attempt in 0..20 {
            match ClientOptions::new().open(endpoint) {
                Ok(client) => return Ok(IpcStream::WindowsClient(client)),
                Err(e) if e.raw_os_error() == Some(ERROR_PIPE_BUSY) && attempt < 19 => {
                    tokio::time::sleep(Duration::from_millis(25)).await;
                }
                Err(e) => return Err(e),
            }
        }
        Err(io::Error::new(
            io::ErrorKind::TimedOut,
            "Named pipe remained busy",
        ))
    }

    #[cfg(unix)]
    {
        let stream = UnixStream::connect(endpoint).await?;
        Ok(IpcStream::Unix(stream))
    }
}

#[cfg(windows)]
fn build_pipe_sddl(security: &IpcSecurityConfig) -> String {
    // Allow SYSTEM (SY) and Built-in Administrators (BA) full access, and either the specific
    // installer user SID or local Interactive Users (IU / S-1-5-4) read/write access.
    // Remote network access is additionally blocked via PIPE_REJECT_REMOTE_CLIENTS, and all
    // requests require the 256-bit secret token.
    if let Some(sid) = security
        .windows_owner_sid
        .as_deref()
        .filter(|s| crate::security::is_valid_windows_sid(s))
    {
        format!("D:(A;;GA;;;SY)(A;;GA;;;BA)(A;;GRGW;;;{sid})")
    } else {
        "D:(A;;GA;;;SY)(A;;GA;;;BA)(A;;GRGW;;;IU)".to_string()
    }
}

#[cfg(windows)]
fn create_windows_pipe_instance(
    endpoint: &str,
    security: &IpcSecurityConfig,
    first_instance: bool,
) -> io::Result<NamedPipeServer> {
    use std::ffi::c_void;
    use std::ptr;
    use windows_sys::Win32::Foundation::{LocalFree, FALSE};
    use windows_sys::Win32::Security::Authorization::{
        ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
    };
    use windows_sys::Win32::Security::SECURITY_ATTRIBUTES;

    let mut opts = ServerOptions::new();
    opts.first_pipe_instance(first_instance)
        .reject_remote_clients(true);

    let sddl = build_pipe_sddl(security);
    let mut sddl_wide: Vec<u16> = sddl.encode_utf16().collect();
    sddl_wide.push(0);

    let mut sd: *mut c_void = ptr::null_mut();
    let ok = unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            sddl_wide.as_ptr(),
            SDDL_REVISION_1,
            &mut sd,
            ptr::null_mut(),
        )
    };

    if ok == 0 || sd.is_null() {
        return Err(io::Error::last_os_error());
    }

    let mut sa = SECURITY_ATTRIBUTES {
        nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: sd,
        bInheritHandle: FALSE,
    };

    let result = unsafe {
        opts.create_with_security_attributes_raw(endpoint, &mut sa as *mut _ as *mut c_void)
    };

    unsafe {
        LocalFree(sd);
    }

    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::{read_json_line, write_json_line, ClientRequest, RpcEnvelope};
    use std::time::{SystemTime, UNIX_EPOCH};
    use tokio::io::BufReader;

    fn test_endpoint(tag: &str) -> String {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        #[cfg(windows)]
        {
            format!(r"\\.\pipe\singland-test-{tag}-{nanos}")
        }
        #[cfg(unix)]
        {
            std::env::temp_dir()
                .join(format!("singland-test-{tag}-{nanos}.sock"))
                .to_string_lossy()
                .to_string()
        }
    }

    #[tokio::test]
    async fn ipc_listener_and_client_exchange_messages() {
        let endpoint = test_endpoint("exchange");
        let mut listener = IpcListener::bind(&endpoint, IpcSecurityConfig::default()).unwrap();

        let server_task = tokio::spawn(async move {
            let stream = listener.accept().await.unwrap();
            let (read_half, mut write_half) = tokio::io::split(stream);
            let mut reader = BufReader::new(read_half);
            let env: RpcEnvelope = read_json_line(&mut reader).await.unwrap().unwrap();
            assert_eq!(env.token, "secret-token");
            write_json_line(&mut write_half, &env).await.unwrap();
        });

        let client = connect_ipc(&endpoint).await.unwrap();
        let (read_half, mut write_half) = tokio::io::split(client);
        let mut reader = BufReader::new(read_half);
        let sent = RpcEnvelope {
            token: "secret-token".to_string(),
            request: ClientRequest::Ping,
        };
        write_json_line(&mut write_half, &sent).await.unwrap();
        let echoed: RpcEnvelope = read_json_line(&mut reader).await.unwrap().unwrap();
        assert_eq!(echoed.token, "secret-token");

        server_task.await.unwrap();
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn unix_listener_applies_explicit_owner_only_socket_mode() {
        use std::os::unix::fs::PermissionsExt;

        let endpoint = test_endpoint("mode-0600");
        let security = IpcSecurityConfig {
            unix_socket_mode: Some(0o600),
            ..Default::default()
        };
        let listener = IpcListener::bind(&endpoint, security).unwrap();
        let mode = std::fs::metadata(&endpoint).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        drop(listener);
        assert!(!std::path::Path::new(&endpoint).exists());
    }
}
