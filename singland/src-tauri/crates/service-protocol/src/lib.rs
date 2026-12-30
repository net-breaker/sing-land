pub mod paths;
pub mod protocol;
pub mod security;
pub mod transport;

pub const PROTOCOL_VERSION: u32 = 1;
pub const SERVICE_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Platform service identifier.
pub const WINDOWS_SERVICE_NAME: &str = "SinglandService";
pub const WINDOWS_SERVICE_DISPLAY_NAME: &str = "Singland Privileged Service";
pub const WINDOWS_SERVICE_DESCRIPTION: &str =
    "Manages the sing-box core with elevated network privileges for Singland.";

pub const MACOS_LAUNCHD_LABEL: &str = "com.anonysoul.singland.service";
pub const LINUX_SYSTEMD_UNIT: &str = "singland-service.service";

/// Safety caps on IPC frames and uploaded config payloads.
pub const MAX_IPC_LINE_BYTES: usize = 20 * 1024 * 1024; // 20 MiB
pub const MAX_CONFIG_BYTES: usize = 16 * 1024 * 1024; // 16 MiB
pub const TOKEN_HEX_LEN: usize = 64; // 32 bytes = 256-bit secret
