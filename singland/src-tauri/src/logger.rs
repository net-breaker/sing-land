use std::fs;
use std::io::IsTerminal;
use std::path::Path;
use std::time::{Duration, SystemTime};
use tracing_appender::non_blocking::WorkerGuard;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::EnvFilter;

pub struct LogGuard(#[allow(dead_code)] WorkerGuard);

fn stdout_supports_ansi() -> bool {
    std::io::stdout().is_terminal() && std::env::var_os("NO_COLOR").is_none_or(|v| v.is_empty())
}

pub fn init_logger(log_dir: &Path, level: &str) -> LogGuard {
    let cleanup_dir = log_dir.to_path_buf();
    let _ = std::thread::Builder::new()
        .name("singland-log-cleanup".to_string())
        .spawn(move || cleanup_old_logs(&cleanup_dir, 15));

    let file_appender = tracing_appender::rolling::daily(log_dir, "singland.log");
    let (non_blocking, guard) = tracing_appender::non_blocking(file_appender);

    let env_filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| build_default_env_filter(level));

    let file_layer = tracing_subscriber::fmt::layer()
        .with_writer(non_blocking)
        .with_ansi(false)
        .with_target(true);

    let stdout_layer = tracing_subscriber::fmt::layer()
        .with_ansi(stdout_supports_ansi())
        .with_target(true);

    let _ = tracing_subscriber::registry()
        .with(env_filter)
        .with(file_layer)
        .with(stdout_layer)
        .try_init();

    LogGuard(guard)
}

fn build_default_env_filter(level: &str) -> EnvFilter {
    let filter_spec = match level.to_lowercase().as_str() {
        "all" | "trace" => {
            "info,singland_lib=trace,singland=trace,singland_core=trace,singland_service_protocol=trace,sing-box=trace"
        }
        "debug" => {
            "info,singland_lib=debug,singland=debug,singland_core=debug,singland_service_protocol=debug,sing-box=debug"
        }
        "info" => "info",
        "warn" | "warning" => "warn",
        "error" | "fatal" => "error",
        _ => "info",
    };
    EnvFilter::new(filter_spec)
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

#[tauri::command]
pub fn export_logs(path: String, content: String) -> Result<(), String> {
    write_exported_logs(Path::new(&path), &content)
}

fn write_exported_logs(path: &Path, content: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() && !parent.exists() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
    }
    fs::write(path, content).map_err(|e| {
        tracing::error!(
            category = "Logger",
            "Failed to export logs to {}: {}",
            path.display(),
            e
        );
        e.to_string()
    })?;
    tracing::info!(category = "Logger", "Exported logs to: {}", path.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::UNIX_EPOCH;

    fn unique_temp_dir(name: &str) -> std::path::PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system time after epoch")
            .as_nanos();
        std::env::temp_dir().join(format!("singland-{name}-{nanos}"))
    }

    #[test]
    fn writes_exported_logs_and_creates_parent_dirs() {
        let base_dir = unique_temp_dir("export-logs");
        let target_path = base_dir.join("nested").join("sing-box.log");
        let content = "2026-12-30 17:20:00 INFO sing-box started\n";

        write_exported_logs(&target_path, content).expect("export should succeed");
        let saved = fs::read_to_string(&target_path).expect("exported file should be readable");
        assert_eq!(saved, content);

        let _ = fs::remove_dir_all(&base_dir);
    }

    #[test]
    fn overwrites_existing_exported_log_file() {
        let base_dir = unique_temp_dir("export-logs-overwrite");
        let target_path = base_dir.join("sing-box.log");

        write_exported_logs(&target_path, "old log\n").expect("first write should succeed");
        write_exported_logs(&target_path, "new log\n").expect("overwrite should succeed");

        let saved = fs::read_to_string(&target_path).expect("exported file should be readable");
        assert_eq!(saved, "new log\n");

        let _ = fs::remove_dir_all(&base_dir);
    }
}
