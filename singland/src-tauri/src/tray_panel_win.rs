//! Windows native integration for the tray quick panel flyout.
//!
//! Inspired by Argus's `shell/flyout.rs` & `shell/foreground.rs`:
//! - Windows 11 native rounded corners, system border, and dark/light DWM frame.
//! - `WS_EX_TOOLWINDOW` to guarantee no taskbar button or Alt+Tab entry.
//! - Layered alpha (`WS_EX_LAYERED` + `SetLayeredWindowAttributes`) for
//!   zero-flash placement and smooth fade-in respecting Windows animation settings.
//! - Hidden-icons overflow detection (`TopLevelWindowForOverflowXamlIsland` /
//!   `NotifyIconOverflowWindow`), passive `WM_MOUSEACTIVATE -> MA_NOACTIVATE`
//!   subclassing, and `EVENT_SYSTEM_FOREGROUND` dismissal hook.

#![cfg(target_os = "windows")]

use crate::tray_anchor::{OverflowAnchor, TrayAnchor};
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::{Mutex, OnceLock};
use tauri::{AppHandle, WebviewWindow};
use windows_sys::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_COLOR_DEFAULT, DWMWA_USE_IMMERSIVE_DARK_MODE,
    DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
};
use windows_sys::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromRect, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows_sys::Win32::System::Registry::{
    RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD,
};
use windows_sys::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows_sys::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GetAncestor, GetClassNameW, GetCursorPos, GetWindowLongPtrW, GetWindowRect,
    GetWindowThreadProcessId, IsWindowVisible, SetForegroundWindow, SetLayeredWindowAttributes,
    SetWindowLongPtrW, SetWindowPos, SystemParametersInfoW, WindowFromPoint,
    EVENT_SYSTEM_FOREGROUND, GA_ROOT, GWL_EXSTYLE, HWND_TOPMOST, LWA_ALPHA, MA_NOACTIVATE,
    SPI_GETCLIENTAREAANIMATION, SWP_HIDEWINDOW, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SWP_NOZORDER, SWP_SHOWWINDOW, WINEVENT_OUTOFCONTEXT, WM_MOUSEACTIVATE, WM_NCDESTROY,
    WS_EX_APPWINDOW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
};

const SUBCLASS_ID: usize = 0x534C_5450; // "SLTP"

static PASSIVE_MODE: AtomicBool = AtomicBool::new(false);
static SUBCLASSED_HWND: AtomicIsize = AtomicIsize::new(0);
static APP_HANDLE: OnceLock<Mutex<Option<AppHandle>>> = OnceLock::new();
static DISMISS_HOOK: OnceLock<Mutex<Option<(isize, isize, isize)>>> = OnceLock::new();

fn app_slot() -> &'static Mutex<Option<AppHandle>> {
    APP_HANDLE.get_or_init(|| Mutex::new(None))
}

fn dismiss_slot() -> &'static Mutex<Option<(isize, isize, isize)>> {
    DISMISS_HOOK.get_or_init(|| Mutex::new(None))
}

fn wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

pub fn hwnd_of(window: &WebviewWindow) -> Option<HWND> {
    window.hwnd().ok().map(|h| h.0 as HWND)
}

unsafe extern "system" fn flyout_subclass_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    _ref_data: usize,
) -> LRESULT {
    if msg == WM_MOUSEACTIVATE && PASSIVE_MODE.load(Ordering::Relaxed) {
        return MA_NOACTIVATE as LRESULT;
    }
    if msg == WM_NCDESTROY {
        clear_dismiss_hook();
        SUBCLASSED_HWND.compare_exchange(
            hwnd as isize,
            0,
            Ordering::SeqCst,
            Ordering::Relaxed,
        )
        .ok();
        let _ = unsafe { RemoveWindowSubclass(hwnd, Some(flyout_subclass_proc), SUBCLASS_ID) };
    }
    unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
}

/// Applies Windows 11 rounded corners, border, tool-window style, dark mode,
/// and installs the passive-activation subclass on the tray panel window.
pub fn install_flyout_window(app: &AppHandle, window: &WebviewWindow, dark: bool) {
    if let Ok(mut guard) = app_slot().lock() {
        *guard = Some(app.clone());
    }
    let Some(hwnd) = hwnd_of(window) else {
        return;
    };

    unsafe {
        // Ensure tool window style (no Alt+Tab / no taskbar item).
        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let next_style = (ex_style | WS_EX_TOOLWINDOW as isize) & !(WS_EX_APPWINDOW as isize);
        if next_style != ex_style {
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, next_style);
        }

        // Windows 11 rounded corners & default system border (fails silently on Win10).
        let corner_pref: u32 = DWMWCP_ROUND as u32;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            (&corner_pref as *const u32).cast(),
            std::mem::size_of::<u32>() as u32,
        );
        let border_color: u32 = DWMWA_COLOR_DEFAULT;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR as u32,
            (&border_color as *const u32).cast(),
            std::mem::size_of::<u32>() as u32,
        );

        let prev = SUBCLASSED_HWND.swap(hwnd as isize, Ordering::SeqCst);
        if prev != hwnd as isize {
            let _ = SetWindowSubclass(hwnd, Some(flyout_subclass_proc), SUBCLASS_ID, 0);
        }
    }

    apply_dark_mode(window, dark);
}

/// Updates Windows DWM immersive dark mode attribute for the flyout frame/border.
pub fn apply_dark_mode(window: &WebviewWindow, dark: bool) {
    let Some(hwnd) = hwnd_of(window) else {
        return;
    };
    let dark_flag: i32 = i32::from(dark);
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            (&dark_flag as *const i32).cast(),
            std::mem::size_of::<i32>() as u32,
        );
    }
}

/// Reads whether Windows apps are currently in dark mode (`AppsUseLightTheme == 0`).
pub fn system_uses_dark_theme() -> bool {
    let subkey = wide_null(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
    let value = wide_null("AppsUseLightTheme");
    let mut light: u32 = 1;
    let mut size: u32 = std::mem::size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            (&mut light as *mut u32).cast(),
            &mut size,
        )
    };
    status == 0 && light == 0
}

/// Whether Windows client-area animations are enabled.
pub fn animations_enabled() -> bool {
    let mut enabled: i32 = 1;
    unsafe {
        let _ = SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            (&mut enabled as *mut i32).cast(),
            0,
        );
    }
    enabled != 0
}

/// Sets whether mouse clicks inside the flyout avoid activating it (used for
/// the hover card and when the quick panel opens from Windows' overflow flyout).
pub fn set_passive(passive: bool) {
    PASSIVE_MODE.store(passive, Ordering::Relaxed);
}

/// Toggles `WS_EX_NOACTIVATE` so non-interactive hover cards never steal
/// foreground focus from active apps, while normal quick panels can still take
/// keyboard input (e.g. node search).
pub fn set_no_activate(window: &WebviewWindow, no_activate: bool) {
    let Some(hwnd) = hwnd_of(window) else {
        return;
    };
    unsafe {
        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let next_style = if no_activate {
            ex_style | WS_EX_NOACTIVATE as isize
        } else {
            ex_style & !(WS_EX_NOACTIVATE as isize)
        };
        if next_style != ex_style {
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, next_style);
        }
    }
}

/// Returns the current cursor position in physical screen coordinates.
pub fn cursor_position() -> Option<(i32, i32)> {
    let mut pt = POINT { x: 0, y: 0 };
    let ok = unsafe { GetCursorPos(&mut pt) != 0 };
    ok.then_some((pt.x, pt.y))
}

/// Sets layered window alpha (`Some(0..=255)`), or removes `WS_EX_LAYERED`
/// (`None`) for native opaque DWM composition.
pub fn set_window_alpha(window: &WebviewWindow, alpha: Option<u8>) {
    let Some(hwnd) = hwnd_of(window) else {
        return;
    };
    unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let is_layered = (style & WS_EX_LAYERED as isize) != 0;
        match alpha {
            Some(a) => {
                if !is_layered {
                    SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style | WS_EX_LAYERED as isize);
                }
                let _ = SetLayeredWindowAttributes(hwnd, 0 as COLORREF, a, LWA_ALPHA);
            }
            None if is_layered => {
                SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style & !(WS_EX_LAYERED as isize));
            }
            None => {}
        }
    }
}

/// Places and shows the flyout topmost at physical `(x, y, width, height)`
/// without activating it yet.
pub fn place_and_show_noactivate(
    window: &WebviewWindow,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
) {
    let Some(hwnd) = hwnd_of(window) else {
        return;
    };
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            x,
            y,
            width,
            height,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
    }
}

/// Brings the flyout window to the foreground.
pub fn activate_window(window: &WebviewWindow) {
    let Some(hwnd) = hwnd_of(window) else {
        return;
    };
    unsafe {
        let _ = SetForegroundWindow(hwnd);
    }
}

/// Hides the flyout without activating or moving it.
pub fn hide_window_noactivate(window: &WebviewWindow) {
    let Some(hwnd) = hwnd_of(window) else {
        return;
    };
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            std::ptr::null_mut(),
            0,
            0,
            0,
            0,
            SWP_HIDEWINDOW | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
}

/// Builds a `TrayAnchor` from the tray icon physical rectangle, querying the
/// true Windows monitor work area (excluding taskbar), DPI, and whether the
/// icon currently lives inside the hidden-icons overflow popup.
pub fn anchor_from_icon_rect(icon: [i32; 4]) -> TrayAnchor {
    let rect = RECT {
        left: icon[0],
        top: icon[1],
        right: icon[2],
        bottom: icon[3],
    };

    let (work, monitor_rect, scale) = unsafe {
        let hmon = MonitorFromRect(&rect, MONITOR_DEFAULTTONEAREST);
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        let ok = GetMonitorInfoW(hmon, &mut info) != 0;

        let mut dpi_x: u32 = 96;
        let mut dpi_y: u32 = 96;
        let _ = GetDpiForMonitor(hmon, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y);
        let scale = f64::from(dpi_x.max(96)) / 96.0;

        if ok {
            (
                [
                    info.rcWork.left,
                    info.rcWork.top,
                    info.rcWork.right,
                    info.rcWork.bottom,
                ],
                [
                    info.rcMonitor.left,
                    info.rcMonitor.top,
                    info.rcMonitor.right,
                    info.rcMonitor.bottom,
                ],
                scale,
            )
        } else {
            ([0, 0, 1920, 1040], [0, 0, 1920, 1080], scale)
        }
    };

    let overflow = detect_overflow_at(&rect);

    TrayAnchor {
        icon,
        work,
        monitor: monitor_rect,
        scale,
        overflow,
    }
}

/// Detects whether `icon` lies inside Windows' hidden-icons overflow popup.
fn detect_overflow_at(icon: &RECT) -> Option<OverflowAnchor> {
    let center = POINT {
        x: (icon.left + icon.right) / 2,
        y: (icon.top + icon.bottom) / 2,
    };

    unsafe {
        let hit = WindowFromPoint(center);
        let root = GetAncestor(hit, GA_ROOT);
        if root.is_null() || IsWindowVisible(root) == 0 {
            return None;
        }

        let mut class_buf = [0u16; 64];
        let len = GetClassNameW(root, class_buf.as_mut_ptr(), class_buf.len() as i32) as usize;
        let class_name = String::from_utf16_lossy(&class_buf[..len]);
        if matches!(
            class_name.as_str(),
            "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
        ) {
            return None;
        }

        let tray_class = wide_null("Shell_TrayWnd");
        let taskbar = FindWindowW(tray_class.as_ptr(), std::ptr::null());
        if taskbar.is_null() {
            return None;
        }

        let mut shell_pid: u32 = 0;
        let mut owner_pid: u32 = 0;
        GetWindowThreadProcessId(taskbar, &mut shell_pid);
        GetWindowThreadProcessId(root, &mut owner_pid);
        if shell_pid == 0 || owner_pid != shell_pid {
            return None;
        }

        let mut popup_rect: RECT = std::mem::zeroed();
        let mut taskbar_rect: RECT = std::mem::zeroed();
        if GetWindowRect(root, &mut popup_rect) == 0
            || GetWindowRect(taskbar, &mut taskbar_rect) == 0
        {
            return None;
        }

        let taskbar_span = (taskbar_rect.right - taskbar_rect.left)
            .max(taskbar_rect.bottom - taskbar_rect.top);
        let is_flyout = (popup_rect.right - popup_rect.left) < taskbar_span / 2
            && (popup_rect.bottom - popup_rect.top) < taskbar_span / 2;

        if is_flyout {
            Some(OverflowAnchor {
                rect: [
                    popup_rect.left,
                    popup_rect.top,
                    popup_rect.right,
                    popup_rect.bottom,
                ],
                window: root as isize,
            })
        } else {
            None
        }
    }
}

/// Installs an `EVENT_SYSTEM_FOREGROUND` WinEvent hook that dismisses a
/// passive flyout whenever any window other than the flyout or its opener
/// takes the foreground.
pub fn watch_foreground_dismiss(window: &WebviewWindow, opener_hwnd: isize) {
    clear_dismiss_hook();
    let Some(flyout_hwnd) = hwnd_of(window) else {
        return;
    };
    let hook = unsafe {
        SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_FOREGROUND,
            std::ptr::null_mut(),
            Some(foreground_event_proc),
            0,
            0,
            WINEVENT_OUTOFCONTEXT,
        )
    };
    if !hook.is_null() {
        if let Ok(mut guard) = dismiss_slot().lock() {
            *guard = Some((hook as isize, flyout_hwnd as isize, opener_hwnd));
        }
    }
}

pub fn clear_dismiss_hook() {
    let taken = dismiss_slot().lock().ok().and_then(|mut g| g.take());
    if let Some((hook, _, _)) = taken {
        unsafe {
            let _ = UnhookWinEvent(hook as HWINEVENTHOOK);
        }
    }
}

unsafe extern "system" fn foreground_event_proc(
    _hook: HWINEVENTHOOK,
    _event: u32,
    hwnd: HWND,
    _id_object: i32,
    _id_child: i32,
    _event_thread: u32,
    _event_time: u32,
) {
    let entry = dismiss_slot().lock().ok().and_then(|g| *g);
    let Some((_, flyout, opener)) = entry else {
        return;
    };
    let root = unsafe { GetAncestor(hwnd, GA_ROOT) };
    let target = if root.is_null() { hwnd } else { root } as isize;
    if target != flyout && target != opener {
        if let Some(app) = app_slot().lock().ok().and_then(|g| g.clone()) {
            crate::tray_panel::hide_panel(&app);
        }
    }
}
