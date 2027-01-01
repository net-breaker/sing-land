use crate::config::AppConfig;
use serde::Deserialize;
use singland_service_protocol::paths;
use singland_service_protocol::protocol::{
    read_json_line, write_json_line, ClashApiInfo, ClientRequest, DaemonEvent, RpcEnvelope,
    ServerResponse, ServiceStatusPayload, SingboxLogEntry,
};
use singland_service_protocol::security::{
    geoip_dir_fingerprint, geosite_dir_fingerprint, sha256_file, CacheClearStats,
    CacheFileMetadata,
};
use singland_service_protocol::transport::{connect_ipc, IpcStream};
use singland_service_protocol::{PROTOCOL_VERSION, SERVICE_VERSION};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::io::{BufReader, ReadHalf};
use tokio::sync::{Mutex, OnceCell};

#[derive(Debug, Clone)]
pub struct PingResult {
    pub protocol_version: u32,
    pub service_version: String,
    pub singbox_version: String,
    pub singbox_sha256: Option<String>,
    pub geoip_sha256: Option<String>,
    pub geosite_sha256: Option<String>,
    pub pid: u32,
}

#[derive(Debug, Clone, Default)]
struct ExpectedFingerprints {
    singbox_sha256: Option<String>,
    geoip_sha256: Option<String>,
    geosite_sha256: Option<String>,
}

#[derive(Clone)]
struct FingerprintSources {
    resource_singbox_path: PathBuf,
    singbox_directory: PathBuf,
    resource_geoip_dir: PathBuf,
    resource_geosite_dir: PathBuf,
}

#[derive(Clone)]
pub struct PrivilegedServiceClient {
    endpoint: String,
    user_token_path: PathBuf,
    expected_singbox_version: String,
    fingerprint_sources: FingerprintSources,
    expected_fingerprints: Arc<OnceCell<ExpectedFingerprints>>,
    ensure_lock: Arc<Mutex<()>>,
    ensure_epoch: Arc<AtomicU64>,
    verified_ready: Arc<AtomicBool>,
    elevation_declined: Arc<AtomicBool>,
}

impl PrivilegedServiceClient {
    pub fn new(config: &AppConfig) -> Self {
        Self {
            endpoint: paths::default_ipc_endpoint(),
            user_token_path: config.service_directory.join("ipc.token"),
            expected_singbox_version: config.singbox_version_in_package.clone(),
            fingerprint_sources: FingerprintSources {
                resource_singbox_path: config.resource_singbox_path.clone(),
                singbox_directory: config.singbox_directory.clone(),
                resource_geoip_dir: config.resource_geoip_dir.clone(),
                resource_geosite_dir: config.resource_geosite_dir.clone(),
            },
            expected_fingerprints: Arc::new(OnceCell::new()),
            ensure_lock: Arc::new(Mutex::new(())),
            ensure_epoch: Arc::new(AtomicU64::new(0)),
            verified_ready: Arc::new(AtomicBool::new(false)),
            elevation_declined: Arc::new(AtomicBool::new(false)),
        }
    }

    async fn expected_fingerprints(&self) -> &ExpectedFingerprints {
        self.expected_fingerprints
            .get_or_init(|| async {
                let sources = self.fingerprint_sources.clone();
                tokio::task::spawn_blocking(move || {
                    let singbox_sha256 = resolve_singbox_source_paths(
                        &sources.resource_singbox_path,
                        &sources.singbox_directory,
                    )
                    .ok()
                    .and_then(|p| sha256_file(&p).ok());
                    let geoip_sha256 = geoip_dir_fingerprint(&sources.resource_geoip_dir);
                    let geosite_sha256 = geosite_dir_fingerprint(&sources.resource_geosite_dir);
                    ExpectedFingerprints {
                        singbox_sha256,
                        geoip_sha256,
                        geosite_sha256,
                    }
                })
                .await
                .unwrap_or_default()
            })
            .await
    }

    pub fn is_verified_ready(&self) -> bool {
        self.verified_ready.load(Ordering::Acquire)
    }

    pub fn invalidate_ready_cache(&self) {
        self.verified_ready.store(false, Ordering::Release);
    }

    fn read_token(&self) -> Result<String, String> {
        // Prefer the authoritative machine-level service token (updated atomically by installer
        // hooks and silent upgrades), falling back to legacy per-user token path if present.
        let candidates = [
            paths::service_token_path(),
            self.user_token_path.clone(),
        ];
        for candidate in candidates {
            if let Ok(content) = fs::read_to_string(&candidate) {
                let trimmed = content.trim().to_string();
                if !trimmed.is_empty() {
                    return Ok(trimmed);
                }
            }
        }
        Err("IPC authentication token not found".to_string())
    }

    async fn send_rpc(&self, request: ClientRequest) -> Result<ServerResponse, String> {
        let token = match self.read_token() {
            Ok(t) => t,
            Err(err) => {
                self.invalidate_ready_cache();
                return Err(err);
            }
        };
        let stream = match tokio::time::timeout(Duration::from_secs(3), connect_ipc(&self.endpoint))
            .await
        {
            Ok(Ok(stream)) => stream,
            Ok(Err(e)) => {
                self.invalidate_ready_cache();
                return Err(format!("Failed to connect to privileged service: {e}"));
            }
            Err(_) => {
                self.invalidate_ready_cache();
                return Err("Timed out connecting to privileged service".to_string());
            }
        };

        let (read_half, mut write_half) = tokio::io::split(stream);
        let mut reader = BufReader::new(read_half);

        if let Err(e) = write_json_line(&mut write_half, &RpcEnvelope { token, request }).await {
            self.invalidate_ready_cache();
            return Err(format!("Failed to send IPC request: {e}"));
        }

        let resp = match tokio::time::timeout(Duration::from_secs(15), read_json_line(&mut reader))
            .await
        {
            Ok(Ok(Some(resp))) => resp,
            Ok(Ok(None)) => {
                self.invalidate_ready_cache();
                return Err("Privileged service closed IPC connection unexpectedly".to_string());
            }
            Ok(Err(e)) => {
                self.invalidate_ready_cache();
                return Err(format!("Failed to read IPC response: {e}"));
            }
            Err(_) => {
                self.invalidate_ready_cache();
                return Err("Timed out waiting for privileged service response".to_string());
            }
        };

        Ok(resp)
    }

    pub async fn ping(&self) -> Result<PingResult, String> {
        match self.send_rpc(ClientRequest::Ping).await? {
            ServerResponse::Pong {
                protocol_version,
                service_version,
                singbox_version,
                singbox_sha256,
                geoip_sha256,
                geosite_sha256,
                pid,
            } => Ok(PingResult {
                protocol_version,
                service_version,
                singbox_version,
                singbox_sha256,
                geoip_sha256,
                geosite_sha256,
                pid,
            }),
            ServerResponse::Error { code, message } => Err(format!("{code}: {message}")),
            other => Err(format!("Unexpected ping response: {:?}", other)),
        }
    }

    fn is_up_to_date_with(&self, expected: &ExpectedFingerprints, pong: &PingResult) -> bool {
        if pong.protocol_version != PROTOCOL_VERSION
            || pong.service_version != SERVICE_VERSION
            || pong.singbox_version != self.expected_singbox_version
        {
            return false;
        }
        if let (Some(expected_hash), Some(actual_hash)) = (
            expected.singbox_sha256.as_deref(),
            pong.singbox_sha256.as_deref(),
        ) {
            if expected_hash != actual_hash {
                return false;
            }
        }
        if let Some(expected_geoip) = expected.geoip_sha256.as_deref() {
            if pong.geoip_sha256.as_deref() != Some(expected_geoip) {
                return false;
            }
        }
        if let Some(expected_geosite) = expected.geosite_sha256.as_deref() {
            if pong.geosite_sha256.as_deref() != Some(expected_geosite) {
                return false;
            }
        }
        true
    }

    pub async fn is_up_to_date(&self, pong: &PingResult) -> bool {
        let expected = self.expected_fingerprints().await;
        self.is_up_to_date_with(expected, pong)
    }

    /// Transparently ensures the privileged daemon service and its managed `sing-box` binary
    /// are installed, running, and up to date with the current app bundle.
    ///
    /// - When already installed/upgraded by the OS package installer (e.g., Windows NSIS or
    ///   Linux deb/rpm hooks), this completes with a single silent IPC ping and zero prompts.
    /// - When missing, stopped, or outdated (e.g., macOS DMG drag-upgrade or portable run),
    ///   this triggers an elevated install/upgrade to update both the service and `sing-box`.
    pub async fn ensure_service_ready(
        &self,
        config: &AppConfig,
        force_prompt: bool,
    ) -> Result<bool, String> {
        if self.verified_ready.load(Ordering::Acquire) {
            return Ok(true);
        }

        let epoch_before = self.ensure_epoch.load(Ordering::Acquire);
        let (expected, first_ping) = tokio::join!(self.expected_fingerprints(), self.ping());
        if let Ok(ref pong) = first_ping {
            if self.is_up_to_date_with(expected, pong) {
                self.verified_ready.store(true, Ordering::Release);
                return Ok(true);
            }
        }

        let _guard = self.ensure_lock.lock().await;

        if self.verified_ready.load(Ordering::Acquire) {
            return Ok(true);
        }

        // Only re-ping if another task attempted installation while we were waiting on the lock.
        let latest_ping = if self.ensure_epoch.load(Ordering::Acquire) != epoch_before {
            self.ping().await
        } else {
            first_ping
        };

        let service_reachable = match latest_ping {
            Ok(ref pong) => {
                if self.is_up_to_date_with(expected, pong) {
                    self.verified_ready.store(true, Ordering::Release);
                    return Ok(true);
                }
                tracing::info!(
                    category = "PrivilegedService",
                    "Installed privileged service (pid={}) is outdated (service={} vs {}, sing-box={} vs {}, geoip_match={}, geosite_match={}); upgrading automatically",
                    pong.pid,
                    pong.service_version,
                    SERVICE_VERSION,
                    pong.singbox_version,
                    self.expected_singbox_version,
                    expected.geoip_sha256.is_none()
                        || pong.geoip_sha256.as_deref() == expected.geoip_sha256.as_deref(),
                    expected.geosite_sha256.is_none()
                        || pong.geosite_sha256.as_deref() == expected.geosite_sha256.as_deref()
                );
                true
            }
            Err(_) => false,
        };

        if !force_prompt && self.elevation_declined.load(Ordering::SeqCst) {
            return Ok(service_reachable);
        }

        if !config.resource_service_path.is_file() {
            tracing::debug!(
                category = "PrivilegedService",
                "Bundled singland-service binary not found at {}; skipping auto-install",
                config.resource_service_path.display()
            );
            return Ok(service_reachable);
        }

        self.ensure_epoch.fetch_add(1, Ordering::AcqRel);
        match run_elevated_install(config, self).await {
            Ok(true) => {
                self.elevation_declined.store(false, Ordering::SeqCst);
                self.verified_ready.store(true, Ordering::Release);
                tracing::info!(
                    category = "PrivilegedService",
                    "Privileged service is installed and up to date"
                );
                Ok(true)
            }
            Ok(false) => {
                if service_reachable {
                    Ok(true)
                } else {
                    Err("Privileged service did not become reachable after installation".to_string())
                }
            }
            Err(err) => {
                if err.contains("cancelled") {
                    self.elevation_declined.store(true, Ordering::SeqCst);
                }
                tracing::warn!(
                    category = "PrivilegedService",
                    "Automatic privileged service setup skipped/failed: {}",
                    err
                );
                if service_reachable {
                    Ok(true)
                } else {
                    Err(err)
                }
            }
        }
    }

    pub fn ensure_ready_in_background(&self, config: AppConfig) {
        let client = self.clone();
        tauri::async_runtime::spawn(async move {
            let _ = client.ensure_service_ready(&config, false).await;
        });
    }

    pub async fn start_core(
        &self,
        config_json: String,
        profile_id: Option<String>,
        client_pid: Option<u32>,
    ) -> Result<Option<ClashApiInfo>, String> {
        match self
            .send_rpc(ClientRequest::Start {
                config_json,
                profile_id,
                client_pid,
            })
            .await?
        {
            ServerResponse::Started { clash_api } => Ok(clash_api),
            ServerResponse::Error { code, message } => Err(format!("{code}: {message}")),
            other => Err(format!("Unexpected start response: {:?}", other)),
        }
    }

    pub async fn reload_core(
        &self,
        config_json: String,
        profile_id: Option<String>,
        client_pid: Option<u32>,
    ) -> Result<Option<ClashApiInfo>, String> {
        match self
            .send_rpc(ClientRequest::Reload {
                config_json,
                profile_id,
                client_pid,
            })
            .await?
        {
            ServerResponse::Started { clash_api } => Ok(clash_api),
            ServerResponse::Error { code, message } => Err(format!("{code}: {message}")),
            other => Err(format!("Unexpected reload response: {:?}", other)),
        }
    }

    pub async fn stop_core(&self) -> Result<(), String> {
        match self.send_rpc(ClientRequest::Stop).await? {
            ServerResponse::Stopped => Ok(()),
            ServerResponse::Error { code, message } => Err(format!("{code}: {message}")),
            other => Err(format!("Unexpected stop response: {:?}", other)),
        }
    }

    pub async fn cache_status(
        &self,
        relative_path: Option<String>,
    ) -> Result<CacheFileMetadata, String> {
        match self
            .send_rpc(ClientRequest::CacheStatus { relative_path })
            .await?
        {
            ServerResponse::CacheStatus {
                exists,
                size_bytes,
                modified_ms,
            } => Ok(CacheFileMetadata {
                exists,
                size_bytes,
                modified_ms,
            }),
            ServerResponse::Error { code, message } => Err(format!("{code}: {message}")),
            other => Err(format!("Unexpected cache_status response: {:?}", other)),
        }
    }

    pub async fn clear_cache(
        &self,
        relative_path: Option<String>,
    ) -> Result<CacheClearStats, String> {
        match self
            .send_rpc(ClientRequest::ClearCache { relative_path })
            .await?
        {
            ServerResponse::CacheCleared {
                removed_bytes,
                removed_files,
            } => Ok(CacheClearStats {
                removed_bytes,
                removed_files,
            }),
            ServerResponse::Error { code, message } => Err(format!("{code}: {message}")),
            other => Err(format!("Unexpected clear_cache response: {:?}", other)),
        }
    }

    pub async fn subscribe(
        &self,
        include_recent_logs: bool,
    ) -> Result<(ServiceStatusPayload, Vec<SingboxLogEntry>, BufReader<ReadHalf<IpcStream>>), String>
    {
        let token = self.read_token()?;
        let stream = tokio::time::timeout(Duration::from_secs(3), connect_ipc(&self.endpoint))
            .await
            .map_err(|_| "Timed out connecting to privileged service".to_string())?
            .map_err(|e| format!("Failed to connect to privileged service: {e}"))?;

        let (read_half, mut write_half) = tokio::io::split(stream);
        let mut reader = BufReader::new(read_half);

        write_json_line(
            &mut write_half,
            &RpcEnvelope {
                token,
                request: ClientRequest::Subscribe {
                    include_recent_logs,
                },
            },
        )
        .await
        .map_err(|e| format!("Failed to subscribe to privileged service: {e}"))?;

        let resp: ServerResponse =
            tokio::time::timeout(Duration::from_secs(5), read_json_line(&mut reader))
                .await
                .map_err(|_| "Timed out waiting for subscribe acknowledgement".to_string())?
                .map_err(|e| format!("Failed to read subscribe response: {e}"))?
                .ok_or_else(|| "Privileged service closed subscription early".to_string())?;

        match resp {
            ServerResponse::Subscribed {
                status,
                recent_logs,
            } => Ok((status, recent_logs, reader)),
            ServerResponse::Error { code, message } => Err(format!("{code}: {message}")),
            other => Err(format!("Unexpected subscribe response: {:?}", other)),
        }
    }
}

pub async fn read_next_daemon_event(
    reader: &mut BufReader<ReadHalf<IpcStream>>,
) -> std::io::Result<Option<DaemonEvent>> {
    read_json_line(reader).await
}

#[derive(Deserialize)]
struct InstallerResultFile {
    ok: bool,
    error: Option<String>,
}

fn unique_result_file_path(action: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!(
        "singland-service-{action}-{}-{nanos}.json",
        std::process::id()
    ))
}

fn read_and_cleanup_result_file(path: &Path) -> Option<Result<(), String>> {
    let content = fs::read_to_string(path).ok();
    let _ = fs::remove_file(path);
    let parsed: InstallerResultFile = serde_json::from_str(&content?).ok()?;
    if parsed.ok {
        Some(Ok(()))
    } else {
        Some(Err(parsed
            .error
            .unwrap_or_else(|| "Privileged installer failed".to_string())))
    }
}

fn resolve_singbox_source_paths(
    resource_singbox_path: &Path,
    singbox_directory: &Path,
) -> Result<PathBuf, String> {
    if resource_singbox_path.is_file() {
        return Ok(resource_singbox_path.to_path_buf());
    }
    let runtime_bin = singbox_directory.join(paths::singbox_binary_name());
    if runtime_bin.is_file() {
        return Ok(runtime_bin);
    }
    let installed_bin = paths::installed_singbox_binary_path();
    if installed_bin.is_file() {
        return Ok(installed_bin);
    }
    Err(format!(
        "Bundled sing-box binary not found at {}",
        resource_singbox_path.display()
    ))
}

fn resolve_singbox_source_for_install(config: &AppConfig) -> Result<PathBuf, String> {
    resolve_singbox_source_paths(&config.resource_singbox_path, &config.singbox_directory)
}

async fn run_elevated_install(
    config: &AppConfig,
    client: &PrivilegedServiceClient,
) -> Result<bool, String> {
    let service_bin = config.resource_service_path.clone();
    if !service_bin.is_file() {
        return Err(format!(
            "Privileged service binary not found at {}",
            service_bin.display()
        ));
    }

    let singbox_src = resolve_singbox_source_for_install(config)?;
    let result_file = unique_result_file_path("install");

    let mut args = vec![
        "install".to_string(),
        "--singbox-src".to_string(),
        singbox_src.to_string_lossy().to_string(),
        "--singbox-version".to_string(),
        config.singbox_version_in_package.clone(),
        "--result-file".to_string(),
        result_file.to_string_lossy().to_string(),
    ];
    if config.resource_geoip_dir.is_dir() {
        args.push("--geoip-src".to_string());
        args.push(config.resource_geoip_dir.to_string_lossy().to_string());
    }
    if config.resource_geosite_dir.is_dir() {
        args.push("--geosite-src".to_string());
        args.push(config.resource_geosite_dir.to_string_lossy().to_string());
    }

    let svc_bin_clone = service_bin.clone();
    let res_file_clone = result_file.clone();
    tokio::task::spawn_blocking(move || run_elevated_command(&svc_bin_clone, &args, &res_file_clone))
        .await
        .map_err(|e| format!("Failed joining installer task: {e}"))??;

    // Wait up to 6 seconds for the newly installed/upgraded daemon to accept IPC requests.
    for _ in 0..24 {
        if let Ok(pong) = client.ping().await {
            if client.is_up_to_date(&pong).await {
                return Ok(true);
            }
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }

    Ok(client.ping().await.is_ok())
}

#[cfg(windows)]
fn quote_windows_arg(arg: &str) -> String {
    if arg.is_empty() || arg.contains([' ', '\t', '"']) {
        let mut out = String::with_capacity(arg.len() + 2);
        out.push('"');
        let mut backslashes = 0;
        for ch in arg.chars() {
            match ch {
                '\\' => {
                    backslashes += 1;
                }
                '"' => {
                    for _ in 0..(backslashes * 2 + 1) {
                        out.push('\\');
                    }
                    out.push('"');
                    backslashes = 0;
                }
                _ => {
                    for _ in 0..backslashes {
                        out.push('\\');
                    }
                    backslashes = 0;
                    out.push(ch);
                }
            }
        }
        for _ in 0..(backslashes * 2) {
            out.push('\\');
        }
        out.push('"');
        out
    } else {
        arg.to_string()
    }
}

#[cfg(windows)]
fn run_elevated_command(
    binary: &Path,
    args: &[String],
    result_file: &Path,
) -> Result<(), String> {
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_CANCELLED};
    use windows_sys::Win32::System::Threading::{
        GetExitCodeProcess, WaitForSingleObject, INFINITE,
    };
    use windows_sys::Win32::UI::Shell::{
        ShellExecuteExW, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE;

    fn to_wide_null(s: &str) -> Vec<u16> {
        let mut w: Vec<u16> = s.encode_utf16().collect();
        w.push(0);
        w
    }

    let verb = to_wide_null("runas");
    let file = to_wide_null(&binary.to_string_lossy());
    let params_str = args
        .iter()
        .map(|a| quote_windows_arg(a))
        .collect::<Vec<_>>()
        .join(" ");
    let params = to_wide_null(&params_str);

    let mut sei: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    sei.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
    sei.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC;
    sei.lpVerb = verb.as_ptr();
    sei.lpFile = file.as_ptr();
    sei.lpParameters = params.as_ptr();
    sei.nShow = SW_HIDE;

    let ok = unsafe { ShellExecuteExW(&mut sei) };
    if ok == 0 {
        let code = unsafe { GetLastError() };
        let _ = fs::remove_file(result_file);
        if code == ERROR_CANCELLED {
            return Err("Administrator authorization was cancelled by the user".to_string());
        }
        return Err(format!(
            "Failed to request Windows administrator privileges (error {code})"
        ));
    }

    let mut exit_code: u32 = 1;
    if !sei.hProcess.is_null() {
        unsafe {
            WaitForSingleObject(sei.hProcess, INFINITE);
            GetExitCodeProcess(sei.hProcess, &mut exit_code);
            CloseHandle(sei.hProcess);
        }
    }

    if let Some(detailed) = read_and_cleanup_result_file(result_file) {
        return detailed;
    }

    if exit_code == 0 {
        Ok(())
    } else {
        Err(format!(
            "Privileged service installer exited with code {exit_code}"
        ))
    }
}

#[cfg(target_os = "macos")]
fn shell_single_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', r"'\''"))
}

#[cfg(target_os = "macos")]
fn run_elevated_command(
    binary: &Path,
    args: &[String],
    result_file: &Path,
) -> Result<(), String> {
    use std::process::Command;

    let mut cmd_parts = vec![shell_single_quote(&binary.to_string_lossy())];
    cmd_parts.extend(args.iter().map(|a| shell_single_quote(a)));
    let shell_cmd = cmd_parts.join(" ");
    let escaped_for_applescript = shell_cmd.replace('\\', "\\\\").replace('"', "\\\"");
    let script = format!(
        "do shell script \"{escaped_for_applescript}\" with administrator privileges"
    );

    let output = Command::new("osascript")
        .args(["-e", &script])
        .output()
        .map_err(|e| format!("Failed to invoke osascript: {e}"))?;

    if let Some(detailed) = read_and_cleanup_result_file(result_file) {
        return detailed;
    }

    if output.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        if stderr.contains("User canceled") || stderr.contains("-128") {
            return Err("Administrator authorization was cancelled by the user".to_string());
        }
        Err(if stderr.is_empty() {
            "Privileged macOS installer failed".to_string()
        } else {
            stderr
        })
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
fn run_elevated_command(
    binary: &Path,
    args: &[String],
    result_file: &Path,
) -> Result<(), String> {
    use std::process::Command;

    let output = Command::new("pkexec")
        .arg(binary)
        .args(args)
        .output()
        .map_err(|e| {
            format!(
                "Failed to invoke pkexec ({e}). Please ensure PolicyKit (pkexec) is installed."
            )
        })?;

    if let Some(detailed) = read_and_cleanup_result_file(result_file) {
        return detailed;
    }

    if output.status.success() {
        Ok(())
    } else {
        let code = output.status.code().unwrap_or(1);
        if code == 126 || code == 127 {
            return Err("Administrator authorization was cancelled or pkexec is unavailable".to_string());
        }
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        Err(if stderr.is_empty() {
            format!("Privileged Linux installer exited with code {code}")
        } else {
            stderr
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_service_and_singbox_upgrade_need() {
        let expected = ExpectedFingerprints {
            singbox_sha256: Some("aaa".to_string()),
            geoip_sha256: Some("ggg".to_string()),
            geosite_sha256: Some("sss".to_string()),
        };
        let client = PrivilegedServiceClient {
            endpoint: "test".to_string(),
            user_token_path: PathBuf::from("token"),
            expected_singbox_version: "1.14.12".to_string(),
            fingerprint_sources: FingerprintSources {
                resource_singbox_path: PathBuf::new(),
                singbox_directory: PathBuf::new(),
                resource_geoip_dir: PathBuf::new(),
                resource_geosite_dir: PathBuf::new(),
            },
            expected_fingerprints: Arc::new(OnceCell::const_new()),
            ensure_lock: Arc::new(Mutex::new(())),
            ensure_epoch: Arc::new(AtomicU64::new(0)),
            verified_ready: Arc::new(AtomicBool::new(false)),
            elevation_declined: Arc::new(AtomicBool::new(false)),
        };

        let matching = PingResult {
            protocol_version: PROTOCOL_VERSION,
            service_version: SERVICE_VERSION.to_string(),
            singbox_version: "1.14.12".to_string(),
            singbox_sha256: Some("aaa".to_string()),
            geoip_sha256: Some("ggg".to_string()),
            geosite_sha256: Some("sss".to_string()),
            pid: 100,
        };
        assert!(client.is_up_to_date_with(&expected, &matching));

        let outdated_core = PingResult {
            singbox_version: "1.14.11".to_string(),
            ..matching.clone()
        };
        assert!(!client.is_up_to_date_with(&expected, &outdated_core));

        let outdated_hash = PingResult {
            singbox_sha256: Some("bbb".to_string()),
            ..matching.clone()
        };
        assert!(!client.is_up_to_date_with(&expected, &outdated_hash));

        let outdated_geoip = PingResult {
            geoip_sha256: Some("hhh".to_string()),
            ..matching.clone()
        };
        assert!(!client.is_up_to_date_with(&expected, &outdated_geoip));

        let missing_geoip = PingResult {
            geoip_sha256: None,
            ..matching.clone()
        };
        assert!(!client.is_up_to_date_with(&expected, &missing_geoip));

        let outdated_geosite = PingResult {
            geosite_sha256: Some("ttt".to_string()),
            ..matching.clone()
        };
        assert!(!client.is_up_to_date_with(&expected, &outdated_geosite));

        let missing_geosite = PingResult {
            geosite_sha256: None,
            ..matching.clone()
        };
        assert!(!client.is_up_to_date_with(&expected, &missing_geosite));

        let outdated_service = PingResult {
            service_version: "0.0.4".to_string(),
            ..matching
        };
        assert!(!client.is_up_to_date_with(&expected, &outdated_service));
    }

    #[cfg(windows)]
    #[test]
    fn quotes_windows_arguments_safely() {
        assert_eq!(super::quote_windows_arg("install"), "install");
        assert_eq!(
            super::quote_windows_arg(r"C:\Program Files\Singland\sing-box.exe"),
            r#""C:\Program Files\Singland\sing-box.exe""#
        );
    }
}
