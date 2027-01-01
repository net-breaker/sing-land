use singland_service_protocol::protocol::{
    parse_singbox_log_line, ClashApiInfo, DaemonEvent, ServiceStatusPayload, SingboxLogEntry,
};
use singland_service_protocol::security::{
    clear_cache_file, inspect_cache_file, prepare_runtime_config_json, CacheClearStats,
    CacheFileMetadata,
};
use singland_service_protocol::SERVICE_VERSION;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio::sync::{broadcast, oneshot, Mutex, Notify};

const MAX_RECENT_LOGS: usize = 300;
const EVENT_CHANNEL_CAPACITY: usize = 512;

struct CoreState {
    status: String,
    profile_id: Option<String>,
    clash_api: Option<ClashApiInfo>,
    singbox_pid: Option<u32>,
    last_error: Option<String>,
    stop_tx: Option<oneshot::Sender<()>>,
    client_watch_cancel: Option<oneshot::Sender<()>>,
    stopped_notify: Arc<Notify>,
    shutting_down: bool,
}

pub struct CoreManager {
    singbox_binary: PathBuf,
    runtime_dir: PathBuf,
    singbox_version: String,
    singbox_sha256: Option<String>,
    geoip_sha256: Option<String>,
    geosite_sha256: Option<String>,
    lifecycle_lock: Mutex<()>,
    state: Mutex<CoreState>,
    recent_logs: Mutex<VecDeque<SingboxLogEntry>>,
    event_tx: broadcast::Sender<DaemonEvent>,
    #[cfg(windows)]
    job_guard: Option<crate::platform::windows::WindowsJobGuard>,
}

impl CoreManager {
    pub fn new(
        singbox_binary: PathBuf,
        runtime_dir: PathBuf,
        singbox_version: String,
        singbox_sha256: Option<String>,
        geoip_sha256: Option<String>,
        geosite_sha256: Option<String>,
    ) -> Arc<Self> {
        let (event_tx, _) = broadcast::channel(EVENT_CHANNEL_CAPACITY);

        #[cfg(windows)]
        let job_guard = match crate::platform::windows::WindowsJobGuard::create() {
            Ok(guard) => Some(guard),
            Err(e) => {
                tracing::warn!("Failed to create Windows Job Object for sing-box cleanup: {}", e);
                None
            }
        };

        Arc::new(Self {
            singbox_binary,
            runtime_dir,
            singbox_version,
            singbox_sha256,
            geoip_sha256,
            geosite_sha256,
            lifecycle_lock: Mutex::new(()),
            state: Mutex::new(CoreState {
                status: "stopped".to_string(),
                profile_id: None,
                clash_api: None,
                singbox_pid: None,
                last_error: None,
                stop_tx: None,
                client_watch_cancel: None,
                stopped_notify: Arc::new(Notify::new()),
                shutting_down: false,
            }),
            recent_logs: Mutex::new(VecDeque::with_capacity(MAX_RECENT_LOGS)),
            event_tx,
            #[cfg(windows)]
            job_guard,
        })
    }

    pub fn singbox_version(&self) -> &str {
        &self.singbox_version
    }

    pub fn singbox_sha256(&self) -> Option<&str> {
        self.singbox_sha256.as_deref()
    }

    pub fn geoip_sha256(&self) -> Option<&str> {
        self.geoip_sha256.as_deref()
    }

    pub fn geosite_sha256(&self) -> Option<&str> {
        self.geosite_sha256.as_deref()
    }

    pub fn subscribe(&self) -> broadcast::Receiver<DaemonEvent> {
        self.event_tx.subscribe()
    }

    pub async fn recent_logs(&self) -> Vec<SingboxLogEntry> {
        self.recent_logs.lock().await.iter().cloned().collect()
    }

    pub async fn status(&self) -> ServiceStatusPayload {
        let st = self.state.lock().await;
        self.build_status_payload(&st)
    }

    fn build_status_payload(&self, st: &CoreState) -> ServiceStatusPayload {
        ServiceStatusPayload {
            state: st.status.clone(),
            profile_id: st.profile_id.clone(),
            clash_api: if st.status == "running" {
                st.clash_api.clone()
            } else {
                None
            },
            singbox_pid: st.singbox_pid,
            service_version: SERVICE_VERSION.to_string(),
            singbox_version: self.singbox_version.clone(),
            last_error: st.last_error.clone(),
        }
    }

    fn broadcast_status(&self, payload: ServiceStatusPayload) {
        let _ = self.event_tx.send(DaemonEvent::StatusChanged(payload));
    }

    pub async fn start(
        self: &Arc<Self>,
        config_json: String,
        profile_id: Option<String>,
        client_pid: Option<u32>,
    ) -> Result<Option<ClashApiInfo>, String> {
        let _lifecycle = self.lifecycle_lock.lock().await;
        if !self.singbox_binary.is_file() {
            return Err(format!(
                "Installed sing-box binary not found at {}",
                self.singbox_binary.display()
            ));
        }

        // Ensure any running instance is stopped cleanly before launching a new one.
        self.stop_inner().await?;

        let (runtime_config_path, clash_api) =
            prepare_runtime_config_json(&config_json, &self.runtime_dir)?;

        {
            let mut st = self.state.lock().await;
            st.status = "starting".to_string();
            st.profile_id = profile_id.clone();
            st.clash_api = clash_api.clone();
            st.last_error = None;
            st.singbox_pid = None;
            let payload = self.build_status_payload(&st);
            self.broadcast_status(payload);
        }

        let args = vec![
            "run".to_string(),
            "--directory".to_string(),
            self.runtime_dir.to_string_lossy().to_string(),
            "--config".to_string(),
            runtime_config_path.to_string_lossy().to_string(),
            "--disable-color".to_string(),
        ];

        tracing::info!(
            "Starting privileged sing-box: {} {}",
            self.singbox_binary.display(),
            args.join(" ")
        );

        let mut cmd = Command::new(&self.singbox_binary);
        cmd.args(&args)
            .current_dir(&self.runtime_dir)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);

        #[cfg(windows)]
        {
            const CREATE_NO_WINDOW: u32 = 0x08000000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                let err_msg = format!("Failed to spawn sing-box: {e}");
                tracing::error!("{}", err_msg);
                let mut st = self.state.lock().await;
                st.status = "stopped".to_string();
                st.clash_api = None;
                st.singbox_pid = None;
                st.last_error = Some(err_msg.clone());
                let payload = self.build_status_payload(&st);
                self.broadcast_status(payload);
                return Err(err_msg);
            }
        };

        let child_pid = child.id();

        #[cfg(windows)]
        if let (Some(job), Some(pid)) = (&self.job_guard, child_pid) {
            if let Err(e) = job.assign_pid(pid) {
                tracing::warn!("Failed to bind sing-box PID {} to Job Object: {}", pid, e);
            }
        }

        if let Some(stdout) = child.stdout.take() {
            let mgr = Arc::clone(self);
            tokio::spawn(async move {
                let mut lines = BufReader::new(stdout).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    mgr.handle_log_line(&line).await;
                }
            });
        }

        if let Some(stderr) = child.stderr.take() {
            let mgr = Arc::clone(self);
            tokio::spawn(async move {
                let mut lines = BufReader::new(stderr).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    mgr.handle_log_line(&line).await;
                }
            });
        }

        let (stop_tx, stop_rx) = oneshot::channel::<()>();
        let stopped_notify = Arc::new(Notify::new());
        let client_watch_cancel = if let Some(pid) = client_pid.filter(|&p| p > 0) {
            let (cancel_tx, cancel_rx) = oneshot::channel::<()>();
            let mgr_watch = Arc::clone(self);
            tokio::spawn(async move {
                watch_client_process_exit(pid, cancel_rx, mgr_watch).await;
            });
            Some(cancel_tx)
        } else {
            None
        };

        {
            let mut st = self.state.lock().await;
            if let Some(prev_watch) = st.client_watch_cancel.replace(client_watch_cancel.unwrap_or_else(|| {
                let (tx, _rx) = oneshot::channel();
                tx
            })) {
                let _ = prev_watch.send(());
            }
            st.stop_tx = Some(stop_tx);
            st.stopped_notify = stopped_notify.clone();
            st.singbox_pid = child_pid;
            st.status = "running".to_string();
            let payload = self.build_status_payload(&st);
            self.broadcast_status(payload);
        }

        let mgr_supervisor = Arc::clone(self);
        tokio::spawn(async move {
            let exit_error: Option<String> = tokio::select! {
                wait_res = child.wait() => {
                    match wait_res {
                        Ok(status) if status.success() => None,
                        Ok(status) => {
                            let msg = format!("sing-box exited with code {:?}", status.code());
                            tracing::error!("{}", msg);
                            Some(msg)
                        }
                        Err(e) => {
                            let msg = format!("Failed waiting on sing-box: {e}");
                            tracing::error!("{}", msg);
                            Some(msg)
                        }
                    }
                }
                _ = stop_rx => {
                    graceful_terminate_child(&mut child, child_pid).await;
                    None
                }
            };

            let payload = {
                let mut st = mgr_supervisor.state.lock().await;
                st.stop_tx = None;
                if let Some(cancel) = st.client_watch_cancel.take() {
                    let _ = cancel.send(());
                }
                st.clash_api = None;
                st.singbox_pid = None;
                st.status = "stopped".to_string();
                if st.last_error.is_none() && exit_error.is_some() {
                    st.last_error = exit_error;
                }
                mgr_supervisor.build_status_payload(&st)
            };

            mgr_supervisor.broadcast_status(payload);
            stopped_notify.notify_waiters();
        });

        Ok(clash_api)
    }

    pub async fn stop(&self) -> Result<(), String> {
        let _lifecycle = self.lifecycle_lock.lock().await;
        self.stop_inner().await
    }

    pub async fn cache_status(
        &self,
        relative_path: Option<String>,
    ) -> Result<CacheFileMetadata, String> {
        inspect_cache_file(&self.runtime_dir, relative_path.as_deref())
    }

    pub async fn clear_cache(
        &self,
        relative_path: Option<String>,
    ) -> Result<CacheClearStats, String> {
        let _lifecycle = self.lifecycle_lock.lock().await;
        // Always ensure sing-box has exited before unlinking cache.db so file handles are released.
        self.stop_inner().await?;
        clear_cache_file(&self.runtime_dir, relative_path.as_deref())
    }

    async fn stop_inner(&self) -> Result<(), String> {
        let (stop_tx, notify, watch_cancel) = {
            let mut st = self.state.lock().await;
            if st.status != "running" && st.status != "starting" {
                return Ok(());
            }
            st.status = "stopping".to_string();
            let payload = self.build_status_payload(&st);
            self.broadcast_status(payload);
            (
                st.stop_tx.take(),
                st.stopped_notify.clone(),
                st.client_watch_cancel.take(),
            )
        };

        if let Some(cancel) = watch_cancel {
            let _ = cancel.send(());
        }

        if let Some(tx) = stop_tx {
            let _ = tx.send(());
            let _ = tokio::time::timeout(Duration::from_secs(10), notify.notified()).await;
        }

        Ok(())
    }

    pub async fn shutdown(&self) {
        let _lifecycle = self.lifecycle_lock.lock().await;
        {
            let mut st = self.state.lock().await;
            st.shutting_down = true;
        }
        let _ = self.stop_inner().await;
    }

    async fn handle_log_line(&self, raw_line: &str) {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            return;
        }
        let entry = parse_singbox_log_line(trimmed);

        {
            let mut buf = self.recent_logs.lock().await;
            if buf.len() >= MAX_RECENT_LOGS {
                buf.pop_front();
            }
            buf.push_back(entry.clone());
        }

        let _ = self.event_tx.send(DaemonEvent::Log(entry.clone()));

        match entry.level.as_str() {
            "FATAL" => {
                tracing::error!(target: "sing-box", "FATAL: {}", entry.message);
                let mut st = self.state.lock().await;
                st.last_error = Some(entry.message.clone());
                if st.status == "running" || st.status == "starting" {
                    st.status = "stopping".to_string();
                    let payload = self.build_status_payload(&st);
                    self.broadcast_status(payload);
                }
            }
            "ERROR" => tracing::error!(target: "sing-box", "{}", entry.message),
            "WARN" => tracing::warn!(target: "sing-box", "{}", entry.message),
            "DEBUG" => tracing::debug!(target: "sing-box", "{}", entry.message),
            "TRACE" => tracing::trace!(target: "sing-box", "{}", entry.message),
            _ => tracing::info!(target: "sing-box", "{}", entry.message),
        }
    }
}

async fn graceful_terminate_child(child: &mut tokio::process::Child, pid: Option<u32>) {
    #[cfg(unix)]
    if let Some(pid) = pid {
        // Send SIGTERM first so sing-box cleanly tears down TUN interfaces and routing rules.
        unsafe {
            libc::kill(pid as libc::pid_t, libc::SIGTERM);
        }
        if tokio::time::timeout(Duration::from_secs(5), child.wait())
            .await
            .is_ok()
        {
            return;
        }
    }

    #[cfg(not(unix))]
    let _ = pid;

    let _ = child.kill().await;
    let _ = tokio::time::timeout(Duration::from_secs(5), child.wait()).await;
}

/// Watches the GUI client PID that started sing-box. If the GUI terminates unexpectedly
/// (crash / task kill) without sending `Stop`, the daemon automatically stops sing-box
/// so proxy routes and TUN interfaces are always cleaned up when the app exits.
async fn watch_client_process_exit(
    client_pid: u32,
    mut cancel_rx: oneshot::Receiver<()>,
    core: Arc<CoreManager>,
) {
    let mut ticker = tokio::time::interval(Duration::from_secs(2));
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    ticker.tick().await; // skip immediate tick

    loop {
        tokio::select! {
            _ = &mut cancel_rx => return,
            _ = ticker.tick() => {
                if !is_process_alive(client_pid) {
                    tracing::info!(
                        "Owner GUI process (PID {}) exited; automatically stopping sing-box core",
                        client_pid
                    );
                    let _ = core.stop().await;
                    return;
                }
            }
        }
    }
}

fn is_process_alive(pid: u32) -> bool {
    #[cfg(windows)]
    {
        crate::platform::windows::is_process_alive(pid)
    }

    #[cfg(unix)]
    {
        let rc = unsafe { libc::kill(pid as libc::pid_t, 0) };
        if rc == 0 {
            return true;
        }
        // EPERM means the process exists even if we lacked permission (unlikely for root).
        std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
    }
}
