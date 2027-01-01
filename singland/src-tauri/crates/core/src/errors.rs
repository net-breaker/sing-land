//! Structured application error types and shared IPC error helpers.

use serde::Serialize;
use std::fmt;

/// Canonical wire prefix used for privilege-elevation errors across Tauri IPC.
pub const PRIVILEGE_REQUIRED_PREFIX: &str = "PRIVILEGE_REQUIRED:";

/// Structured error representation for Tauri commands.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(tag = "code", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AppError {
    PrivilegeRequired { reasons: String },
    Message { message: String },
}

impl AppError {
    pub fn privilege_required(reasons: impl Into<String>) -> Self {
        Self::PrivilegeRequired {
            reasons: reasons.into(),
        }
    }

    pub fn message(message: impl Into<String>) -> Self {
        Self::Message {
            message: message.into(),
        }
    }

    pub fn is_privilege_required(&self) -> bool {
        matches!(self, Self::PrivilegeRequired { .. })
    }
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PrivilegeRequired { reasons } => {
                write!(f, "{PRIVILEGE_REQUIRED_PREFIX}{reasons}")
            }
            Self::Message { message } => f.write_str(message),
        }
    }
}

impl From<String> for AppError {
    fn from(value: String) -> Self {
        if let Some(reasons) = value.strip_prefix(PRIVILEGE_REQUIRED_PREFIX) {
            Self::PrivilegeRequired {
                reasons: reasons.to_string(),
            }
        } else {
            Self::Message { message: value }
        }
    }
}

/// Formats a privilege-required error string using the canonical wire prefix.
pub fn privilege_required_error(reasons: impl AsRef<str>) -> String {
    format!("{PRIVILEGE_REQUIRED_PREFIX}{}", reasons.as_ref())
}

/// Returns true if an IPC error string indicates that privileged elevation is required.
pub fn is_privilege_required_error(err: &str) -> bool {
    err.starts_with(PRIVILEGE_REQUIRED_PREFIX)
}
