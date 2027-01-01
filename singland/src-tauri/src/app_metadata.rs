//! Cross-platform application metadata (display name & icon) resolver for process paths.
//!
//! Resolves human-readable application names and PNG/SVG icon Data URLs from executable
//! paths reported by sing-box (`metadata.processPath`), backed by an in-memory cache so
//! 1-second connection polling never triggers repeated OS/disk I/O.

use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use base64::Engine;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::RwLock;
use tauri::State;

const MAX_BATCH_PATHS: usize = 64;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AppMetadataDto {
    pub process_path: String,
    pub display_name: String,
    pub icon_data_url: Option<String>,
}

#[derive(Default)]
pub struct AppMetadataCache {
    entries: RwLock<HashMap<String, AppMetadataDto>>,
}

impl AppMetadataCache {
    pub(crate) fn get(&self, key: &str) -> Option<AppMetadataDto> {
        self.entries
            .read()
            .ok()
            .and_then(|map| map.get(key).cloned())
    }

    pub(crate) fn insert(&self, key: String, value: AppMetadataDto) {
        if let Ok(mut map) = self.entries.write() {
            map.insert(key, value);
        }
    }

    pub(crate) fn snapshot_values(&self) -> Vec<AppMetadataDto> {
        self.entries
            .read()
            .ok()
            .map(|map| map.values().cloned().collect())
            .unwrap_or_default()
    }
}

pub fn normalize_cache_key(path: &str) -> String {
    let trimmed = path.trim();
    if cfg!(windows) {
        trimmed.replace('/', "\\").to_ascii_lowercase()
    } else {
        trimmed.to_string()
    }
}

pub fn fallback_display_name_from_path(path: &str) -> String {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let basename = trimmed
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(trimmed)
        .trim();
    if basename.is_empty() {
        return trimmed.to_string();
    }
    if let Some(stem) = strip_exe_suffix(basename) {
        if !stem.is_empty() {
            return stem.to_string();
        }
    }
    basename.to_string()
}

fn strip_exe_suffix(name: &str) -> Option<&str> {
    let bytes = name.as_bytes();
    if bytes.len() > 4 && bytes[bytes.len() - 4..].eq_ignore_ascii_case(b".exe") {
        Some(name[..bytes.len() - 4].trim())
    } else {
        None
    }
}

#[cfg_attr(not(any(windows, test)), allow(dead_code))]
fn is_generic_windows_product_name(name: &str) -> bool {
    let lower = name.trim().to_ascii_lowercase();
    lower.is_empty()
        || lower == "microsoft® windows® operating system"
        || lower == "microsoft windows operating system"
        || lower == "windows operating system"
}

#[cfg_attr(not(any(windows, test)), allow(dead_code))]
fn clean_version_string(raw: Option<&str>) -> Option<String> {
    let trimmed = raw?.trim();
    if trimmed.is_empty() {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("todo:") || lower == "application" {
        return None;
    }
    Some(trimmed.to_string())
}

#[cfg_attr(not(any(windows, test)), allow(dead_code))]
fn select_windows_display_name(
    file_description: Option<&str>,
    product_name: Option<&str>,
) -> Option<String> {
    let desc = clean_version_string(file_description);
    let prod = clean_version_string(product_name);

    if let Some(ref d) = desc {
        if strip_exe_suffix(d).is_none() {
            return Some(d.clone());
        }
    }
    if let Some(ref p) = prod {
        if !is_generic_windows_product_name(p) && strip_exe_suffix(p).is_none() {
            return Some(p.clone());
        }
    }
    if let Some(d) = desc {
        return Some(strip_exe_suffix(&d).unwrap_or(&d).to_string());
    }
    if let Some(p) = prod {
        if !is_generic_windows_product_name(&p) {
            return Some(strip_exe_suffix(&p).unwrap_or(&p).to_string());
        }
    }
    None
}

#[cfg_attr(not(any(windows, test)), allow(dead_code))]
fn bgra_to_rgba_with_mask(bgra: &[u8], mask_bgra: Option<&[u8]>) -> Vec<u8> {
    let pixel_count = bgra.len() / 4;
    let mut rgba = Vec::with_capacity(pixel_count * 4);
    let mut has_non_zero_alpha = false;

    for chunk in bgra.chunks_exact(4) {
        if chunk[3] != 0 {
            has_non_zero_alpha = true;
        }
        rgba.push(chunk[2]); // R
        rgba.push(chunk[1]); // G
        rgba.push(chunk[0]); // B
        rgba.push(chunk[3]); // A
    }

    if !has_non_zero_alpha {
        if let Some(mask) = mask_bgra.filter(|m| m.len() >= pixel_count * 4) {
            for i in 0..pixel_count {
                let m = &mask[i * 4..i * 4 + 4];
                // In Windows icon AND masks, black (0,0,0) = opaque, white = transparent.
                let is_opaque = m[0] == 0 && m[1] == 0 && m[2] == 0;
                rgba[i * 4 + 3] = if is_opaque { 255 } else { 0 };
            }
        } else {
            for i in 0..pixel_count {
                rgba[i * 4 + 3] = 255;
            }
        }
    }

    rgba
}

#[cfg_attr(not(any(windows, test)), allow(dead_code))]
fn encode_rgba_to_png_data_url(width: u32, height: u32, rgba: &[u8]) -> Option<String> {
    if width == 0 || height == 0 || rgba.len() != (width as usize) * (height as usize) * 4 {
        return None;
    }

    let mut png_bytes = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut png_bytes, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().ok()?;
        writer.write_image_data(rgba).ok()?;
    }

    let encoded = BASE64_STANDARD.encode(&png_bytes);
    Some(format!("data:image/png;base64,{encoded}"))
}

#[cfg(windows)]
mod platform {
    use super::{
        bgra_to_rgba_with_mask, encode_rgba_to_png_data_url, fallback_display_name_from_path,
        select_windows_display_name, AppMetadataDto,
    };
    use std::ffi::OsStr;
    use std::mem::{size_of, zeroed};
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Foundation::{S_FALSE, S_OK};
    use windows_sys::Win32::Graphics::Gdi::{
        DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, BITMAPINFO,
        BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP, HDC,
    };
    use windows_sys::Win32::Storage::FileSystem::{
        GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
    };
    use windows_sys::Win32::System::Com::{
        CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED,
    };
    use windows_sys::Win32::UI::Shell::{
        SHGetFileInfoW, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        DestroyIcon, GetIconInfo, HICON, ICONINFO,
    };

    struct ComGuard(bool);
    impl ComGuard {
        fn init() -> Self {
            // SAFETY: Initializes COM apartment on the current blocking worker thread.
            let hr = unsafe { CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32) };
            Self(hr == S_OK || hr == S_FALSE)
        }
    }
    impl Drop for ComGuard {
        fn drop(&mut self) {
            if self.0 {
                // SAFETY: Matches a successful CoInitializeEx on the same thread.
                unsafe { CoUninitialize() };
            }
        }
    }

    struct HiconGuard(HICON);
    impl Drop for HiconGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                // SAFETY: Owns the HICON returned by SHGetFileInfoW.
                unsafe { DestroyIcon(self.0) };
            }
        }
    }

    struct HbitmapGuard(HBITMAP);
    impl Drop for HbitmapGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                // SAFETY: Owns the HBITMAP returned by GetIconInfo.
                unsafe { DeleteObject(self.0 as _) };
            }
        }
    }

    struct DcGuard(HDC);
    impl Drop for DcGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                // SAFETY: Releases the screen DC acquired via GetDC(null_mut()).
                unsafe { ReleaseDC(null_mut(), self.0) };
            }
        }
    }

    fn to_wide_null(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(Some(0)).collect()
    }

    fn query_version_string(
        buf: &[u8],
        lang: u16,
        codepage: u16,
        key: &str,
    ) -> Option<String> {
        let sub_block = to_wide_null(&format!(
            "\\StringFileInfo\\{lang:04x}{codepage:04x}\\{key}"
        ));
        let mut ptr = null_mut();
        let mut len: u32 = 0;
        // SAFETY: `buf` holds valid version info bytes populated by GetFileVersionInfoW;
        // `VerQueryValueW` returns a pointer into `buf` valid for `len` UTF-16 code units.
        let ok = unsafe {
            VerQueryValueW(
                buf.as_ptr() as _,
                sub_block.as_ptr(),
                &mut ptr,
                &mut len,
            )
        };
        if ok == 0 || ptr.is_null() || len == 0 {
            return None;
        }
        // SAFETY: `ptr` points to `len` u16 values inside `buf`.
        let slice = unsafe { std::slice::from_raw_parts(ptr as *const u16, len as usize) };
        let nul_pos = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
        let decoded = String::from_utf16_lossy(&slice[..nul_pos]).trim().to_string();
        if decoded.is_empty() {
            None
        } else {
            Some(decoded)
        }
    }

    fn extract_windows_display_name(wide_path: &[u16]) -> Option<String> {
        let mut dummy: u32 = 0;
        // SAFETY: `wide_path` is null-terminated UTF-16.
        let size = unsafe { GetFileVersionInfoSizeW(wide_path.as_ptr(), &mut dummy) };
        if size == 0 {
            return None;
        }

        let mut buf = vec![0u8; size as usize];
        // SAFETY: `buf` has length `size` bytes matching GetFileVersionInfoSizeW.
        let ok = unsafe {
            GetFileVersionInfoW(wide_path.as_ptr(), 0, size, buf.as_mut_ptr() as _)
        };
        if ok == 0 {
            return None;
        }

        let mut candidates: Vec<(u16, u16)> = Vec::new();
        let trans_block = to_wide_null("\\VarFileInfo\\Translation");
        let mut trans_ptr = null_mut();
        let mut trans_bytes: u32 = 0;
        // SAFETY: Queries translation table inside `buf`.
        let trans_ok = unsafe {
            VerQueryValueW(
                buf.as_ptr() as _,
                trans_block.as_ptr(),
                &mut trans_ptr,
                &mut trans_bytes,
            )
        };
        if trans_ok != 0 && !trans_ptr.is_null() && trans_bytes >= 4 {
            let count = (trans_bytes as usize) / 4;
            // SAFETY: Each translation entry is two u16 values (lang_id, codepage).
            let pairs =
                unsafe { std::slice::from_raw_parts(trans_ptr as *const [u16; 2], count) };
            for &[lang, cp] in pairs {
                if !candidates.contains(&(lang, cp)) {
                    candidates.push((lang, cp));
                }
            }
        }

        for fallback in [(0x0409, 0x04B0), (0x0409, 0x04E4), (0x0000, 0x04B0)] {
            if !candidates.contains(&fallback) {
                candidates.push(fallback);
            }
        }

        for (lang, cp) in candidates {
            let desc = query_version_string(&buf, lang, cp, "FileDescription");
            let prod = query_version_string(&buf, lang, cp, "ProductName");
            if let Some(name) = select_windows_display_name(desc.as_deref(), prod.as_deref()) {
                return Some(name);
            }
        }

        None
    }

    fn read_bitmap_bgra(hdc: HDC, hbm: HBITMAP, width: i32, height: i32) -> Option<Vec<u8>> {
        let mut bmi: BITMAPINFO = unsafe { zeroed() };
        bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = width;
        bmi.bmiHeader.biHeight = -height; // Top-down DIB
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = BI_RGB;

        let mut bytes = vec![0u8; (width as usize) * (height as usize) * 4];
        // SAFETY: `bytes` is sized for `width * height * 4` 32-bit BGRA pixels.
        let lines = unsafe {
            GetDIBits(
                hdc,
                hbm,
                0,
                height as u32,
                bytes.as_mut_ptr() as _,
                &mut bmi,
                DIB_RGB_COLORS,
            )
        };
        if lines == 0 {
            None
        } else {
            Some(bytes)
        }
    }

    fn extract_windows_icon_data_url(wide_path: &[u16]) -> Option<String> {
        let _com = ComGuard::init();
        let mut shfi: SHFILEINFOW = unsafe { zeroed() };
        // SAFETY: `wide_path` is null-terminated UTF-16 and `shfi` is properly sized.
        let res = unsafe {
            SHGetFileInfoW(
                wide_path.as_ptr(),
                0,
                &mut shfi,
                size_of::<SHFILEINFOW>() as u32,
                SHGFI_ICON | SHGFI_LARGEICON,
            )
        };
        if res == 0 || shfi.hIcon.is_null() {
            return None;
        }
        let hicon = HiconGuard(shfi.hIcon);

        let mut icon_info: ICONINFO = unsafe { zeroed() };
        // SAFETY: Queries icon bitmaps for our owned HICON.
        if unsafe { GetIconInfo(hicon.0, &mut icon_info) } == 0 {
            return None;
        }
        let hbm_color = HbitmapGuard(icon_info.hbmColor);
        let hbm_mask = HbitmapGuard(icon_info.hbmMask);

        if hbm_color.0.is_null() {
            return None;
        }

        let mut bm: BITMAP = unsafe { zeroed() };
        // SAFETY: Retrieves BITMAP dimensions for `hbm_color`.
        let got = unsafe {
            GetObjectW(
                hbm_color.0 as _,
                size_of::<BITMAP>() as i32,
                &mut bm as *mut BITMAP as _,
            )
        };
        if got == 0 {
            return None;
        }

        let width = bm.bmWidth;
        let height = bm.bmHeight.abs();
        if !(1..=256).contains(&width) || !(1..=256).contains(&height) {
            return None;
        }

        // SAFETY: Acquires screen DC for GetDIBits; released by DcGuard.
        let hdc = DcGuard(unsafe { GetDC(null_mut()) });
        if hdc.0.is_null() {
            return None;
        }

        let color_bgra = read_bitmap_bgra(hdc.0, hbm_color.0, width, height)?;
        let all_alpha_zero = color_bgra.chunks_exact(4).all(|px| px[3] == 0);
        let mask_bgra = if all_alpha_zero && !hbm_mask.0.is_null() {
            read_bitmap_bgra(hdc.0, hbm_mask.0, width, height)
        } else {
            None
        };

        let rgba = bgra_to_rgba_with_mask(&color_bgra, mask_bgra.as_deref());
        encode_rgba_to_png_data_url(width as u32, height as u32, &rgba)
    }

    pub fn resolve_one(process_path: &str) -> AppMetadataDto {
        let trimmed = process_path.trim();
        let fallback_name = fallback_display_name_from_path(trimmed);
        if trimmed.is_empty() || !Path::new(trimmed).exists() {
            return AppMetadataDto {
                process_path: trimmed.to_string(),
                display_name: fallback_name,
                icon_data_url: None,
            };
        }

        let wide_path = to_wide_null(trimmed);
        let display_name =
            extract_windows_display_name(&wide_path).unwrap_or(fallback_name);
        let icon_data_url = extract_windows_icon_data_url(&wide_path);

        AppMetadataDto {
            process_path: trimmed.to_string(),
            display_name,
            icon_data_url,
        }
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use super::{fallback_display_name_from_path, AppMetadataDto, BASE64_STANDARD};
    use base64::Engine;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEMP_ICON_SEQ: AtomicU64 = AtomicU64::new(0);

    fn find_outermost_app_bundle(path: &Path) -> Option<PathBuf> {
        let mut found: Option<PathBuf> = None;
        for ancestor in path.ancestors() {
            if ancestor
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("app"))
            {
                found = Some(ancestor.to_path_buf());
            }
        }
        found
    }

    fn convert_icns_to_png_data_url(icns_path: &Path) -> Option<String> {
        if !icns_path.is_file() {
            return None;
        }
        let seq = TEMP_ICON_SEQ.fetch_add(1, Ordering::Relaxed);
        let tmp_png = std::env::temp_dir().join(format!(
            "singland-app-icon-{}-{seq}.png",
            std::process::id()
        ));

        let status = Command::new("/usr/bin/sips")
            .args(["-s", "format", "png", "-z", "64", "64"])
            .arg(icns_path)
            .arg("--out")
            .arg(&tmp_png)
            .output()
            .ok()?;

        let bytes = if status.status.success() {
            fs::read(&tmp_png).ok()
        } else {
            None
        };
        let _ = fs::remove_file(&tmp_png);

        let png_bytes = bytes?;
        if png_bytes.is_empty() {
            return None;
        }
        let encoded = BASE64_STANDARD.encode(&png_bytes);
        Some(format!("data:image/png;base64,{encoded}"))
    }

    pub(crate) fn resolve_bundle_executable(path: &Path) -> Option<PathBuf> {
        if !path.is_dir()
            || !path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("app"))
        {
            return None;
        }

        let macos_dir = path.join("Contents").join("MacOS");
        let info_plist_path = path.join("Contents").join("Info.plist");
        if let Some(exec_name) = plist::Value::from_file(&info_plist_path)
            .ok()
            .and_then(|v| v.into_dictionary())
            .and_then(|dict| {
                dict.get("CFBundleExecutable")
                    .and_then(plist::Value::as_string)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
            })
        {
            let candidate = macos_dir.join(exec_name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }

        if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
            let candidate = macos_dir.join(stem);
            if candidate.is_file() {
                return Some(candidate);
            }
        }

        fs::read_dir(&macos_dir)
            .ok()?
            .flatten()
            .map(|entry| entry.path())
            .find(|candidate| candidate.is_file())
    }

    pub fn resolve_one(process_path: &str) -> AppMetadataDto {
        let trimmed = process_path.trim();
        let fallback_name = fallback_display_name_from_path(trimmed);
        let path = Path::new(trimmed);

        let Some(bundle_dir) = find_outermost_app_bundle(path) else {
            return AppMetadataDto {
                process_path: trimmed.to_string(),
                display_name: fallback_name,
                icon_data_url: None,
            };
        };

        let bundle_stem = bundle_dir
            .file_stem()
            .and_then(|s| s.to_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);

        let info_plist_path = bundle_dir.join("Contents").join("Info.plist");
        let plist_dict = plist::Value::from_file(&info_plist_path)
            .ok()
            .and_then(|v| v.into_dictionary());

        let display_name = plist_dict
            .as_ref()
            .and_then(|dict| {
                dict.get("CFBundleDisplayName")
                    .or_else(|| dict.get("CFBundleName"))
                    .and_then(plist::Value::as_string)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
            })
            .or(bundle_stem)
            .unwrap_or(fallback_name);

        let icon_data_url = plist_dict
            .as_ref()
            .and_then(|dict| {
                dict.get("CFBundleIconFile")
                    .or_else(|| dict.get("CFBundleIconName"))
                    .and_then(plist::Value::as_string)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
            })
            .and_then(|icon_name| {
                let resources = bundle_dir.join("Contents").join("Resources");
                let direct = resources.join(icon_name);
                let candidate = if direct.is_file() {
                    direct
                } else {
                    resources.join(format!("{icon_name}.icns"))
                };
                convert_icns_to_png_data_url(&candidate)
            });

        AppMetadataDto {
            process_path: trimmed.to_string(),
            display_name,
            icon_data_url,
        }
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
mod platform {
    use super::{fallback_display_name_from_path, AppMetadataDto, BASE64_STANDARD};
    use base64::Engine;
    use std::collections::HashMap;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::sync::OnceLock;

    #[derive(Clone)]
    struct DesktopEntryInfo {
        name: String,
        icon: Option<String>,
    }

    static DESKTOP_INDEX: OnceLock<HashMap<String, DesktopEntryInfo>> = OnceLock::new();

    fn parse_exec_basename(exec_val: &str) -> Option<String> {
        for tok in exec_val.split_whitespace() {
            let unquoted = tok.trim_matches(['"', '\'']);
            if unquoted.is_empty() || unquoted == "env" || unquoted.contains('=') {
                continue;
            }
            let base = Path::new(unquoted)
                .file_name()
                .and_then(|s| s.to_str())?
                .trim();
            if !base.is_empty() {
                return Some(base.to_ascii_lowercase());
            }
        }
        None
    }

    fn parse_desktop_file(path: &Path) -> Option<(String, DesktopEntryInfo)> {
        let content = fs::read_to_string(path).ok()?;
        let mut in_entry = false;
        let mut name: Option<String> = None;
        let mut exec: Option<String> = None;
        let mut icon: Option<String> = None;

        for line in content.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            if trimmed.starts_with('[') {
                if in_entry {
                    break;
                }
                in_entry = trimmed == "[Desktop Entry]";
                continue;
            }
            if !in_entry {
                continue;
            }
            if let Some((k, v)) = trimmed.split_once('=') {
                let key = k.trim();
                let val = v.trim();
                if val.is_empty() {
                    continue;
                }
                if key == "Name" && name.is_none() {
                    name = Some(val.to_string());
                } else if key == "Exec" && exec.is_none() {
                    exec = Some(val.to_string());
                } else if key == "Icon" && icon.is_none() {
                    icon = Some(val.to_string());
                }
            }
        }

        let bin = parse_exec_basename(exec.as_deref()?)?;
        let display_name = name?;
        Some((bin, DesktopEntryInfo { name: display_name, icon }))
    }

    fn desktop_index() -> &'static HashMap<String, DesktopEntryInfo> {
        DESKTOP_INDEX.get_or_init(|| {
            let mut dirs_to_scan: Vec<PathBuf> = vec![
                PathBuf::from("/usr/share/applications"),
                PathBuf::from("/usr/local/share/applications"),
                PathBuf::from("/var/lib/flatpak/exports/share/applications"),
                PathBuf::from("/var/lib/snapd/desktop/applications"),
            ];
            if let Some(home) = dirs::home_dir() {
                dirs_to_scan.push(home.join(".local/share/applications"));
            }

            let mut index = HashMap::new();
            for dir in dirs_to_scan {
                let Ok(entries) = fs::read_dir(dir) else {
                    continue;
                };
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.extension().and_then(|e| e.to_str()) != Some("desktop") {
                        continue;
                    }
                    if let Some((bin, info)) = parse_desktop_file(&path) {
                        index.entry(bin).or_insert(info);
                    }
                }
            }
            index
        })
    }

    fn encode_icon_file(path: &Path) -> Option<String> {
        if !path.is_file() {
            return None;
        }
        let ext = path.extension()?.to_str()?.to_ascii_lowercase();
        let mime = match ext.as_str() {
            "png" => "image/png",
            "svg" => "image/svg+xml",
            _ => return None,
        };
        let bytes = fs::read(path).ok()?;
        if bytes.is_empty() || bytes.len() > 256 * 1024 {
            return None;
        }
        let encoded = BASE64_STANDARD.encode(&bytes);
        Some(format!("data:{mime};base64,{encoded}"))
    }

    fn resolve_linux_icon(icon_spec: &str) -> Option<String> {
        let p = Path::new(icon_spec);
        if p.is_absolute() {
            return encode_icon_file(p);
        }

        let mut search_dirs: Vec<PathBuf> = vec![
            PathBuf::from("/usr/share/icons/hicolor/64x64/apps"),
            PathBuf::from("/usr/share/icons/hicolor/48x48/apps"),
            PathBuf::from("/usr/share/icons/hicolor/32x32/apps"),
            PathBuf::from("/usr/share/icons/hicolor/128x128/apps"),
            PathBuf::from("/usr/share/icons/hicolor/scalable/apps"),
            PathBuf::from("/usr/share/pixmaps"),
        ];
        if let Some(home) = dirs::home_dir() {
            search_dirs.insert(0, home.join(".local/share/icons/hicolor/64x64/apps"));
            search_dirs.insert(1, home.join(".local/share/icons/hicolor/scalable/apps"));
        }

        for dir in search_dirs {
            for ext in ["png", "svg"] {
                let candidate = dir.join(format!("{icon_spec}.{ext}"));
                if let Some(url) = encode_icon_file(&candidate) {
                    return Some(url);
                }
            }
        }
        None
    }

    pub(crate) fn is_known_desktop_binary(process_path: &str) -> bool {
        let trimmed = process_path.trim();
        if trimmed.is_empty() {
            return false;
        }
        let index = desktop_index();
        if let Some(base) = Path::new(trimmed).file_name().and_then(|s| s.to_str()) {
            if index.contains_key(&base.to_ascii_lowercase()) {
                return true;
            }
        }
        if let Ok(canon) = fs::canonicalize(trimmed) {
            if let Some(base) = canon.file_name().and_then(|s| s.to_str()) {
                if index.contains_key(&base.to_ascii_lowercase()) {
                    return true;
                }
            }
        }
        false
    }

    pub fn resolve_one(process_path: &str) -> AppMetadataDto {
        let trimmed = process_path.trim();
        let fallback_name = fallback_display_name_from_path(trimmed);
        let index = desktop_index();

        let mut lookup_keys = Vec::new();
        if let Some(base) = Path::new(trimmed).file_name().and_then(|s| s.to_str()) {
            lookup_keys.push(base.to_ascii_lowercase());
        }
        if let Ok(canon) = fs::canonicalize(trimmed) {
            if let Some(base) = canon.file_name().and_then(|s| s.to_str()) {
                let lower = base.to_ascii_lowercase();
                if !lookup_keys.contains(&lower) {
                    lookup_keys.push(lower);
                }
            }
        }

        for key in lookup_keys {
            if let Some(entry) = index.get(&key) {
                let icon_data_url = entry.icon.as_deref().and_then(resolve_linux_icon);
                return AppMetadataDto {
                    process_path: trimmed.to_string(),
                    display_name: entry.name.clone(),
                    icon_data_url,
                };
            }
        }

        AppMetadataDto {
            process_path: trimmed.to_string(),
            display_name: fallback_name,
            icon_data_url: None,
        }
    }
}

pub(crate) fn resolve_one_blocking(process_path: &str) -> AppMetadataDto {
    platform::resolve_one(process_path)
}

#[cfg(target_os = "macos")]
pub(crate) fn resolve_macos_bundle_executable(path: &std::path::Path) -> Option<std::path::PathBuf> {
    platform::resolve_bundle_executable(path)
}

#[cfg(all(unix, not(target_os = "macos")))]
pub(crate) fn is_known_desktop_binary(process_path: &str) -> bool {
    platform::is_known_desktop_binary(process_path)
}

#[tauri::command]
pub async fn resolve_app_metadata(
    paths: Vec<String>,
    cache: State<'_, AppMetadataCache>,
) -> Result<HashMap<String, AppMetadataDto>, String> {
    let mut results = HashMap::new();
    let mut missing: Vec<(String, String)> = Vec::new();

    for raw in paths.into_iter().take(MAX_BATCH_PATHS) {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let key = normalize_cache_key(trimmed);
        if results.contains_key(&key) {
            continue;
        }
        if let Some(cached) = cache.get(&key) {
            results.insert(key, cached);
        } else if !missing.iter().any(|(k, _)| k == &key) {
            missing.push((key, trimmed.to_string()));
        }
    }

    if !missing.is_empty() {
        let resolved = tokio::task::spawn_blocking(move || {
            missing
                .into_iter()
                .map(|(key, path)| {
                    let meta = platform::resolve_one(&path);
                    (key, meta)
                })
                .collect::<Vec<_>>()
        })
        .await
        .map_err(|e| format!("Failed to resolve app metadata: {e}"))?;

        for (key, meta) in resolved {
            cache.insert(key.clone(), meta.clone());
            results.insert(key, meta);
        }
    }

    Ok(results)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_clean_fallback_names() {
        assert_eq!(
            fallback_display_name_from_path(r"C:\Program Files\Google\Chrome\chrome.exe"),
            "chrome"
        );
        assert_eq!(
            fallback_display_name_from_path(r"C:\Users\me\AppData\Telegram.EXE"),
            "Telegram"
        );
        assert_eq!(fallback_display_name_from_path("/usr/bin/curl"), "curl");
        assert_eq!(fallback_display_name_from_path(""), "");
    }

    #[test]
    fn selects_windows_display_name_intelligently() {
        assert_eq!(
            select_windows_display_name(Some("Google Chrome"), Some("Google Chrome")),
            Some("Google Chrome".to_string())
        );
        assert_eq!(
            select_windows_display_name(
                Some("Host Process for Windows Services"),
                Some("Microsoft® Windows® Operating System")
            ),
            Some("Host Process for Windows Services".to_string())
        );
        assert_eq!(
            select_windows_display_name(Some("Windows 资源管理器"), Some("Microsoft® Windows® Operating System")),
            Some("Windows 资源管理器".to_string())
        );
        assert_eq!(
            select_windows_display_name(Some("微信"), Some("微信")),
            Some("微信".to_string())
        );
        assert_eq!(
            select_windows_display_name(Some("app.exe"), Some("Telegram Desktop")),
            Some("Telegram Desktop".to_string())
        );
        assert_eq!(
            select_windows_display_name(None, Some("Microsoft® Windows® Operating System")),
            None
        );
    }

    #[test]
    fn converts_bgra_to_rgba_and_reconstructs_mask_alpha() {
        // Native alpha present: preserve BGRA->RGBA directly
        let bgra = vec![10, 20, 30, 128, 40, 50, 60, 255];
        assert_eq!(
            bgra_to_rgba_with_mask(&bgra, None),
            vec![30, 20, 10, 128, 60, 50, 40, 255]
        );

        // All-zero alpha + mask: black mask pixel -> opaque (255), white -> transparent (0)
        let bgra_no_alpha = vec![10, 20, 30, 0, 40, 50, 60, 0];
        let mask = vec![0, 0, 0, 0, 255, 255, 255, 0];
        assert_eq!(
            bgra_to_rgba_with_mask(&bgra_no_alpha, Some(&mask)),
            vec![30, 20, 10, 255, 60, 50, 40, 0]
        );
    }

    #[test]
    fn encodes_rgba_pixels_into_png_data_url() {
        let rgba = vec![255, 0, 0, 255, 0, 255, 0, 128, 0, 0, 255, 255, 255, 255, 255, 0];
        let url = encode_rgba_to_png_data_url(2, 2, &rgba).expect("png data url");
        assert!(url.starts_with("data:image/png;base64,"));
        let raw = BASE64_STANDARD
            .decode(url.trim_start_matches("data:image/png;base64,"))
            .expect("valid base64");
        assert_eq!(&raw[..8], b"\x89PNG\r\n\x1a\n");
    }

    #[cfg(windows)]
    #[test]
    fn resolves_real_windows_executable_metadata_and_icon() {
        let explorer = r"C:\Windows\explorer.exe";
        if !std::path::Path::new(explorer).is_file() {
            return;
        }
        let meta = platform::resolve_one(explorer);
        assert!(!meta.display_name.is_empty());
        assert_ne!(meta.display_name.to_ascii_lowercase(), "explorer.exe");
        let icon = meta
            .icon_data_url
            .expect("expected explorer.exe to have an icon");
        assert!(icon.starts_with("data:image/png;base64,"));
    }
}
