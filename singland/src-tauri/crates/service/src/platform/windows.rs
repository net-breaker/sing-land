use crate::server::{run_server, ServerConfig};
use singland_service_protocol::{
    WINDOWS_SERVICE_DESCRIPTION, WINDOWS_SERVICE_DISPLAY_NAME, WINDOWS_SERVICE_NAME,
};
use std::ffi::c_void;
use std::path::Path;
use std::process::Command;
use std::ptr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use tokio::sync::watch;
use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_SERVICE_ALREADY_RUNNING, ERROR_SERVICE_DOES_NOT_EXIST,
    ERROR_SERVICE_NOT_ACTIVE, FALSE, HANDLE, INVALID_HANDLE_VALUE, NO_ERROR,
};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
    SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
};
use windows_sys::Win32::System::Services::{
    ChangeServiceConfig2W, ChangeServiceConfigW, CloseServiceHandle, ControlService,
    CreateServiceW, DeleteService, OpenSCManagerW, OpenServiceW, QueryServiceStatus,
    RegisterServiceCtrlHandlerExW, SetServiceStatus, StartServiceCtrlDispatcherW, StartServiceW,
    SC_ACTION, SC_ACTION_RESTART, SC_HANDLE, SC_MANAGER_ALL_ACCESS, SERVICE_ACCEPT_SHUTDOWN,
    SERVICE_ACCEPT_STOP, SERVICE_ALL_ACCESS, SERVICE_AUTO_START, SERVICE_CONFIG_DESCRIPTION,
    SERVICE_CONFIG_FAILURE_ACTIONS, SERVICE_CONTROL_INTERROGATE, SERVICE_CONTROL_SHUTDOWN,
    SERVICE_CONTROL_STOP, SERVICE_DESCRIPTIONW, SERVICE_ERROR_NORMAL, SERVICE_FAILURE_ACTIONSW,
    SERVICE_NO_CHANGE, SERVICE_RUNNING, SERVICE_START_PENDING, SERVICE_STATUS,
    SERVICE_STATUS_HANDLE, SERVICE_STOPPED, SERVICE_STOP_PENDING, SERVICE_TABLE_ENTRYW,
    SERVICE_WIN32_OWN_PROCESS,
};
use windows_sys::Win32::System::Threading::{
    GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_QUOTA,
    PROCESS_TERMINATE,
};

static SERVICE_SHUTDOWN_TX: OnceLock<Mutex<Option<watch::Sender<bool>>>> = OnceLock::new();
static SERVICE_STATUS_HANDLE_ADDR: AtomicUsize = AtomicUsize::new(0);

pub fn is_process_alive(pid: u32) -> bool {
    const STILL_ACTIVE: u32 = 259;
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, FALSE, pid) };
    if handle.is_null() {
        return false;
    }
    let mut exit_code: u32 = 0;
    let ok = unsafe { GetExitCodeProcess(handle, &mut exit_code) };
    unsafe { CloseHandle(handle) };
    ok != 0 && exit_code == STILL_ACTIVE
}

fn to_wide_null(s: &str) -> Vec<u16> {
    let mut wide: Vec<u16> = s.encode_utf16().collect();
    wide.push(0);
    wide
}

/// Keeps a Windows Job Object with `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` so any spawned
/// `sing-box.exe` is automatically terminated by the OS kernel if the daemon exits unexpectedly.
pub struct WindowsJobGuard {
    handle: HANDLE,
}

unsafe impl Send for WindowsJobGuard {}
unsafe impl Sync for WindowsJobGuard {}

impl WindowsJobGuard {
    pub fn create() -> Result<Self, String> {
        let handle = unsafe { CreateJobObjectW(ptr::null(), ptr::null()) };
        if handle.is_null() || handle == INVALID_HANDLE_VALUE {
            return Err(format!(
                "CreateJobObjectW failed: {}",
                std::io::Error::last_os_error()
            ));
        }

        let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { std::mem::zeroed() };
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;

        let ok = unsafe {
            SetInformationJobObject(
                handle,
                JobObjectExtendedLimitInformation,
                &info as *const _ as *const c_void,
                std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            )
        };
        if ok == 0 {
            let err = std::io::Error::last_os_error();
            unsafe { CloseHandle(handle) };
            return Err(format!("SetInformationJobObject failed: {err}"));
        }

        Ok(Self { handle })
    }

    pub fn assign_pid(&self, pid: u32) -> Result<(), String> {
        let proc_handle =
            unsafe { OpenProcess(PROCESS_SET_QUOTA | PROCESS_TERMINATE, FALSE, pid) };
        if proc_handle.is_null() {
            return Err(format!(
                "OpenProcess({pid}) failed: {}",
                std::io::Error::last_os_error()
            ));
        }

        let ok = unsafe { AssignProcessToJobObject(self.handle, proc_handle) };
        let err = std::io::Error::last_os_error();
        unsafe { CloseHandle(proc_handle) };

        if ok == 0 {
            return Err(format!("AssignProcessToJobObject failed: {err}"));
        }
        Ok(())
    }
}

impl Drop for WindowsJobGuard {
    fn drop(&mut self) {
        if !self.handle.is_null() && self.handle != INVALID_HANDLE_VALUE {
            unsafe { CloseHandle(self.handle) };
        }
    }
}

fn update_service_status(state: u32, exit_code: u32, wait_hint_ms: u32) {
    let raw = SERVICE_STATUS_HANDLE_ADDR.load(Ordering::SeqCst);
    if raw == 0 {
        return;
    }
    let status_handle = raw as SERVICE_STATUS_HANDLE;

    let controls_accepted = if state == SERVICE_RUNNING {
        SERVICE_ACCEPT_STOP | SERVICE_ACCEPT_SHUTDOWN
    } else {
        0
    };

    let status = SERVICE_STATUS {
        dwServiceType: SERVICE_WIN32_OWN_PROCESS,
        dwCurrentState: state,
        dwControlsAccepted: controls_accepted,
        dwWin32ExitCode: exit_code,
        dwServiceSpecificExitCode: 0,
        dwCheckPoint: 0,
        dwWaitHint: wait_hint_ms,
    };

    unsafe {
        SetServiceStatus(status_handle, &status);
    }
}

unsafe extern "system" fn service_control_handler(
    control: u32,
    _event_type: u32,
    _event_data: *mut c_void,
    _context: *mut c_void,
) -> u32 {
    match control {
        SERVICE_CONTROL_STOP | SERVICE_CONTROL_SHUTDOWN => {
            update_service_status(SERVICE_STOP_PENDING, NO_ERROR, 10_000);
            if let Some(cell) = SERVICE_SHUTDOWN_TX.get() {
                if let Ok(guard) = cell.lock() {
                    if let Some(tx) = guard.as_ref() {
                        let _ = tx.send(true);
                    }
                }
            }
            NO_ERROR
        }
        SERVICE_CONTROL_INTERROGATE => NO_ERROR,
        _ => NO_ERROR,
    }
}

unsafe extern "system" fn service_main(_argc: u32, _argv: *mut *mut u16) {
    let service_name = to_wide_null(WINDOWS_SERVICE_NAME);
    let status_handle = unsafe {
        RegisterServiceCtrlHandlerExW(
            service_name.as_ptr(),
            Some(service_control_handler),
            ptr::null_mut(),
        )
    };
    if status_handle.is_null() {
        return;
    }

    SERVICE_STATUS_HANDLE_ADDR.store(status_handle as usize, Ordering::SeqCst);

    update_service_status(SERVICE_START_PENDING, NO_ERROR, 10_000);

    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let tx_cell = SERVICE_SHUTDOWN_TX.get_or_init(|| Mutex::new(None));
    if let Ok(mut guard) = tx_cell.lock() {
        *guard = Some(shutdown_tx);
    }

    let rt = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(e) => {
            tracing::error!("Failed to build tokio runtime inside Windows service: {}", e);
            update_service_status(SERVICE_STOPPED, 1, 0);
            return;
        }
    };

    update_service_status(SERVICE_RUNNING, NO_ERROR, 0);

    let cfg = ServerConfig::default_installed();
    let exit_code = match rt.block_on(run_server(cfg, shutdown_rx)) {
        Ok(()) => NO_ERROR,
        Err(e) => {
            tracing::error!("Windows service runtime error: {}", e);
            1
        }
    };

    update_service_status(SERVICE_STOPPED, exit_code, 0);
}

pub fn run_as_windows_service() -> Result<(), String> {
    let mut service_name = to_wide_null(WINDOWS_SERVICE_NAME);
    let table = [
        SERVICE_TABLE_ENTRYW {
            lpServiceName: service_name.as_mut_ptr(),
            lpServiceProc: Some(service_main),
        },
        SERVICE_TABLE_ENTRYW {
            lpServiceName: ptr::null_mut(),
            lpServiceProc: None,
        },
    ];

    let ok = unsafe { StartServiceCtrlDispatcherW(table.as_ptr()) };
    if ok == 0 {
        return Err(format!(
            "StartServiceCtrlDispatcherW failed: {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(())
}

struct ScHandleGuard(SC_HANDLE);
impl Drop for ScHandleGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { CloseServiceHandle(self.0) };
        }
    }
}

fn open_scm() -> Result<ScHandleGuard, String> {
    let scm = unsafe { OpenSCManagerW(ptr::null(), ptr::null(), SC_MANAGER_ALL_ACCESS) };
    if scm.is_null() {
        return Err(format!(
            "Failed to open Windows Service Control Manager (administrator privileges required): {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(ScHandleGuard(scm))
}

fn stop_service_handle(service: SC_HANDLE) -> Result<(), String> {
    let mut status: SERVICE_STATUS = unsafe { std::mem::zeroed() };
    let ok = unsafe { ControlService(service, SERVICE_CONTROL_STOP, &mut status) };
    if ok == 0 {
        let code = unsafe { GetLastError() };
        if code != ERROR_SERVICE_NOT_ACTIVE {
            return Err(format!(
                "ControlService(STOP) failed with error code {code}"
            ));
        }
        return Ok(());
    }

    let deadline = Instant::now() + Duration::from_secs(15);
    while Instant::now() < deadline {
        let q_ok = unsafe { QueryServiceStatus(service, &mut status) };
        if q_ok != 0 && status.dwCurrentState == SERVICE_STOPPED {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(200));
    }

    Err("Timed out waiting for Windows service to stop".to_string())
}

pub fn stop_existing_service_if_present() -> Result<(), String> {
    let scm = open_scm()?;
    let name = to_wide_null(WINDOWS_SERVICE_NAME);
    let svc = unsafe { OpenServiceW(scm.0, name.as_ptr(), SERVICE_ALL_ACCESS) };
    if svc.is_null() {
        let code = unsafe { GetLastError() };
        if code == ERROR_SERVICE_DOES_NOT_EXIST {
            return Ok(());
        }
        return Err(format!("OpenServiceW failed with error code {code}"));
    }
    let _svc_guard = ScHandleGuard(svc);
    stop_service_handle(svc)?;
    // Brief settle time so Windows releases the executable image lock before upgrade copy.
    std::thread::sleep(Duration::from_millis(250));
    Ok(())
}

pub fn register_and_start_service(service_bin: &Path) -> Result<(), String> {
    let scm = open_scm()?;
    let name = to_wide_null(WINDOWS_SERVICE_NAME);
    let display = to_wide_null(WINDOWS_SERVICE_DISPLAY_NAME);
    let cmd_line = format!("\"{}\" service", service_bin.display());
    let bin_path = to_wide_null(&cmd_line);

    let existing = unsafe { OpenServiceW(scm.0, name.as_ptr(), SERVICE_ALL_ACCESS) };
    let svc = if !existing.is_null() {
        let ok = unsafe {
            ChangeServiceConfigW(
                existing,
                SERVICE_WIN32_OWN_PROCESS,
                SERVICE_AUTO_START,
                SERVICE_ERROR_NORMAL,
                bin_path.as_ptr(),
                ptr::null(),
                ptr::null_mut(),
                ptr::null(),
                ptr::null(),
                ptr::null(),
                display.as_ptr(),
            )
        };
        if ok == 0 {
            let err = std::io::Error::last_os_error();
            unsafe { CloseServiceHandle(existing) };
            return Err(format!("ChangeServiceConfigW failed: {err}"));
        }
        existing
    } else {
        let created = unsafe {
            CreateServiceW(
                scm.0,
                name.as_ptr(),
                display.as_ptr(),
                SERVICE_ALL_ACCESS,
                SERVICE_WIN32_OWN_PROCESS,
                SERVICE_AUTO_START,
                SERVICE_ERROR_NORMAL,
                bin_path.as_ptr(),
                ptr::null(),
                ptr::null_mut(),
                ptr::null(),
                ptr::null(),
                ptr::null(),
            )
        };
        if created.is_null() {
            return Err(format!(
                "CreateServiceW failed: {}",
                std::io::Error::last_os_error()
            ));
        }
        created
    };

    let _svc_guard = ScHandleGuard(svc);

    // Configure service description.
    let mut desc_wide = to_wide_null(WINDOWS_SERVICE_DESCRIPTION);
    let desc = SERVICE_DESCRIPTIONW {
        lpDescription: desc_wide.as_mut_ptr(),
    };
    unsafe {
        ChangeServiceConfig2W(
            svc,
            SERVICE_CONFIG_DESCRIPTION,
            &desc as *const _ as *const c_void,
        );
    }

    // Configure automatic restart recovery policy on failure.
    let mut actions = [
        SC_ACTION {
            Type: SC_ACTION_RESTART,
            Delay: 3_000,
        },
        SC_ACTION {
            Type: SC_ACTION_RESTART,
            Delay: 5_000,
        },
        SC_ACTION {
            Type: SC_ACTION_RESTART,
            Delay: 10_000,
        },
    ];
    let failure_actions = SERVICE_FAILURE_ACTIONSW {
        dwResetPeriod: 86_400,
        lpRebootMsg: ptr::null_mut(),
        lpCommand: ptr::null_mut(),
        cActions: actions.len() as u32,
        lpsaActions: actions.as_mut_ptr(),
    };
    unsafe {
        ChangeServiceConfig2W(
            svc,
            SERVICE_CONFIG_FAILURE_ACTIONS,
            &failure_actions as *const _ as *const c_void,
        );
    }

    // Ensure the service is started.
    let start_ok = unsafe { StartServiceW(svc, 0, ptr::null()) };
    if start_ok == 0 {
        let code = unsafe { GetLastError() };
        if code != ERROR_SERVICE_ALREADY_RUNNING {
            return Err(format!(
                "StartServiceW failed: {}",
                std::io::Error::last_os_error()
            ));
        }
    }

    let deadline = Instant::now() + Duration::from_secs(15);
    let mut status: SERVICE_STATUS = unsafe { std::mem::zeroed() };
    while Instant::now() < deadline {
        if unsafe { QueryServiceStatus(svc, &mut status) } != 0
            && status.dwCurrentState == SERVICE_RUNNING
        {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(200));
    }

    Err("Timed out waiting for Windows service to reach RUNNING state".to_string())
}

pub fn unregister_and_stop_service() -> Result<(), String> {
    let scm = open_scm()?;
    let name = to_wide_null(WINDOWS_SERVICE_NAME);
    let svc = unsafe { OpenServiceW(scm.0, name.as_ptr(), SERVICE_ALL_ACCESS) };
    if svc.is_null() {
        let code = unsafe { GetLastError() };
        if code == ERROR_SERVICE_DOES_NOT_EXIST {
            return Ok(());
        }
        return Err(format!("OpenServiceW failed with error code {code}"));
    }
    let _svc_guard = ScHandleGuard(svc);

    let _ = stop_service_handle(svc);

    let del_ok = unsafe { DeleteService(svc) };
    if del_ok == 0 {
        return Err(format!(
            "DeleteService failed: {}",
            std::io::Error::last_os_error()
        ));
    }

    // Wait briefly for the service executable lock to release before deleting install directory.
    std::thread::sleep(Duration::from_millis(300));
    Ok(())
}

fn run_icacls(args: &[&str]) -> Result<(), String> {
    let output = Command::new("icacls")
        .args(args)
        .output()
        .map_err(|e| format!("Failed to invoke icacls: {e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        return Err(format!(
            "icacls {:?} failed: {} {}",
            args,
            stderr.trim(),
            stdout.trim()
        ));
    }
    Ok(())
}

/// Hardens Windows ACLs using locale-independent Well-Known SIDs:
/// - `*S-1-5-18`: LocalSystem (SYSTEM)
/// - `*S-1-5-32-544`: Built-in Administrators
/// - `*S-1-5-32-545`: Built-in Users
#[allow(clippy::too_many_arguments)]
pub fn harden_installed_paths(
    install_dir: &Path,
    data_dir: &Path,
    _service_bin: &Path,
    _singbox_bin: &Path,
    service_token: &Path,
    user_token: Option<&Path>,
    owner_sid: Option<&str>,
) -> Result<(), String> {
    let install_str = install_dir.to_string_lossy().to_string();
    // Install dir: SYSTEM + Admins full control, Users read-and-execute only (no write).
    run_icacls(&[
        &install_str,
        "/inheritance:r",
        "/grant:r",
        "*S-1-5-18:(OI)(CI)F",
        "/grant:r",
        "*S-1-5-32-544:(OI)(CI)F",
        "/grant:r",
        "*S-1-5-32-545:(OI)(CI)RX",
    ])?;

    let data_str = data_dir.to_string_lossy().to_string();
    let runtime_str = data_dir.join("runtime").to_string_lossy().to_string();
    let srv_token_str = service_token.to_string_lossy().to_string();

    if let Some(u_token) = user_token {
        // User-scoped installation: keep service data dir strictly SYSTEM + Admins and copy token
        // exclusively to the invoking user's profile with owner-only read ACL.
        run_icacls(&[
            &data_str,
            "/inheritance:r",
            "/grant:r",
            "*S-1-5-18:(OI)(CI)F",
            "/grant:r",
            "*S-1-5-32-544:(OI)(CI)F",
        ])?;
        run_icacls(&[
            &srv_token_str,
            "/inheritance:r",
            "/grant:r",
            "*S-1-5-18:F",
            "/grant:r",
            "*S-1-5-32-544:F",
        ])?;
        let u_token_str = u_token.to_string_lossy().to_string();
        if let Some(sid) = owner_sid {
            let owner_grant = format!("*{sid}:R");
            run_icacls(&[
                &u_token_str,
                "/inheritance:r",
                "/grant:r",
                "*S-1-5-18:F",
                "/grant:r",
                "*S-1-5-32-544:F",
                "/grant:r",
                &owner_grant,
            ])?;
        }
    } else {
        // Machine-wide default installation (NSIS / MSI perMachine): allow local Interactive Users
        // (*S-1-5-4) read-only access to the token file while locking down runtime/ to SYSTEM+Admins.
        run_icacls(&[
            &data_str,
            "/inheritance:r",
            "/grant:r",
            "*S-1-5-18:(OI)(CI)F",
            "/grant:r",
            "*S-1-5-32-544:(OI)(CI)F",
            "/grant:r",
            "*S-1-5-4:(RX)",
        ])?;
        run_icacls(&[
            &runtime_str,
            "/inheritance:r",
            "/grant:r",
            "*S-1-5-18:(OI)(CI)F",
            "/grant:r",
            "*S-1-5-32-544:(OI)(CI)F",
        ])?;
        run_icacls(&[
            &srv_token_str,
            "/inheritance:r",
            "/grant:r",
            "*S-1-5-18:F",
            "/grant:r",
            "*S-1-5-32-544:F",
            "/grant:r",
            "*S-1-5-4:R",
        ])?;
    }

    let _ = SERVICE_NO_CHANGE;
    Ok(())
}
