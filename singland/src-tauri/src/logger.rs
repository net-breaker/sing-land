use std::fs;
use std::path::Path;
use std::time::{Duration, SystemTime};
use tracing_appender::non_blocking::WorkerGuard;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::EnvFilter;

pub struct LogGuard(#[allow(dead_code)] WorkerGuard);

pub fn init_logger(log_dir: &Path, level: &str) -> LogGuard {
    cleanup_old_logs(log_dir, 15);

    let file_appender = tracing_appender::rolling::daily(log_dir, "singland.log");
    let (non_blocking, guard) = tracing_appender::non_blocking(file_appender);

    let filter_level = match level.to_lowercase().as_str() {
        "all" | "trace" => "trace",
        "debug" => "debug",
        "info" => "info",
        "warn" | "warning" => "warn",
        "error" | "fatal" => "error",
        _ => "info",
    };

    let env_filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(filter_level));

    let file_layer = tracing_subscriber::fmt::layer()
        .with_writer(non_blocking)
        .with_ansi(false)
        .with_target(true);

    let stdout_layer = tracing_subscriber::fmt::layer().with_target(true);

    let _ = tracing_subscriber::registry()
        .with(env_filter)
        .with(file_layer)
        .with(stdout_layer)
        .try_init();

    LogGuard(guard)
}

fn cleanup_old_logs(log_dir: &Path, days_to_keep: u64) {
    let max_age = Duration::from_secs(days_to_keep * 24 * 60 * 60);
    let Ok(entries) = fs::read_dir(log_dir) else {
        return;
    };
    let now = SystemTime::now();
    for entry in entries.flatten() {
        if let Ok(meta) = entry.metadata() {
            if meta.is_file() {
                if let Ok(modified) = meta.modified() {
                    if let Ok(age) = now.duration_since(modified) {
                        if age > max_age {
                            let _ = fs::remove_file(entry.path());
                        }
                    }
                }
            }
        }
    }
}

#[tauri::command]
pub fn log_message(level: String, target: String, message: String) {
    match level.to_lowercase().as_str() {
        "trace" => tracing::trace!(category = %target, "{}", message),
        "debug" => tracing::debug!(category = %target, "{}", message),
        "warn" | "warning" => tracing::warn!(category = %target, "{}", message),
        "error" | "fatal" => tracing::error!(category = %target, "{}", message),
        _ => tracing::info!(category = %target, "{}", message),
    }
}
