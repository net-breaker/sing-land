#[cfg(windows)]
pub mod windows;

#[cfg(target_os = "macos")]
pub mod macos;

#[cfg(all(unix, not(target_os = "macos")))]
pub mod linux;

use std::path::Path;

pub fn stop_existing_service_if_present() -> Result<(), String> {
    #[cfg(windows)]
    {
        windows::stop_existing_service_if_present()
    }
    #[cfg(target_os = "macos")]
    {
        macos::stop_existing_service_if_present()
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        linux::stop_existing_service_if_present()
    }
}

#[allow(clippy::too_many_arguments)]
pub fn harden_installed_paths(
    install_dir: &Path,
    data_dir: &Path,
    service_bin: &Path,
    singbox_bin: &Path,
    service_token: &Path,
    user_token: Option<&Path>,
    owner_sid: Option<&str>,
    owner_uid: Option<u32>,
    owner_gid: Option<u32>,
) -> Result<(), String> {
    #[cfg(windows)]
    {
        let _ = (owner_uid, owner_gid);
        windows::harden_installed_paths(
            install_dir,
            data_dir,
            service_bin,
            singbox_bin,
            service_token,
            user_token,
            owner_sid,
        )
    }
    #[cfg(target_os = "macos")]
    {
        let _ = owner_sid;
        macos::harden_installed_paths(
            install_dir,
            data_dir,
            service_bin,
            singbox_bin,
            service_token,
            user_token,
            owner_uid,
            owner_gid,
        )
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = owner_sid;
        linux::harden_installed_paths(
            install_dir,
            data_dir,
            service_bin,
            singbox_bin,
            service_token,
            user_token,
            owner_uid,
            owner_gid,
        )
    }
}

pub fn register_and_start_service(service_bin: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        windows::register_and_start_service(service_bin)
    }
    #[cfg(target_os = "macos")]
    {
        macos::register_and_start_service(service_bin)
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        linux::register_and_start_service(service_bin)
    }
}

pub fn unregister_and_stop_service() -> Result<(), String> {
    #[cfg(windows)]
    {
        windows::unregister_and_stop_service()
    }
    #[cfg(target_os = "macos")]
    {
        macos::unregister_and_stop_service()
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        linux::unregister_and_stop_service()
    }
}
