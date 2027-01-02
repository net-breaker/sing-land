mod core;
mod installer;
mod platform;
mod server;

use crate::installer::{InstallOptions, UninstallOptions};
use crate::server::ServerConfig;
use singland_service_protocol::paths;
use std::io::IsTerminal;
use std::path::PathBuf;
use std::process::ExitCode;
use tracing_appender::non_blocking::WorkerGuard;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::EnvFilter;

fn stdout_supports_ansi() -> bool {
    std::io::stdout().is_terminal() && std::env::var_os("NO_COLOR").is_none_or(|v| v.is_empty())
}

fn init_logging(log_dir: Option<&std::path::Path>) -> Option<WorkerGuard> {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let stdout_ansi = stdout_supports_ansi();

    if let Some(dir) = log_dir {
        if std::fs::create_dir_all(dir).is_ok() {
            let file_appender = tracing_appender::rolling::daily(dir, "singland-service.log");
            let (non_blocking, guard) = tracing_appender::non_blocking(file_appender);
            let file_layer = tracing_subscriber::fmt::layer()
                .with_writer(non_blocking)
                .with_ansi(false)
                .with_target(true);
            let stdout_layer = tracing_subscriber::fmt::layer()
                .with_ansi(stdout_ansi)
                .with_target(true);
            let _ = tracing_subscriber::registry()
                .with(filter)
                .with(file_layer)
                .with(stdout_layer)
                .try_init();
            return Some(guard);
        }
    }

    let _ = tracing_subscriber::registry()
        .with(filter)
        .with(
            tracing_subscriber::fmt::layer()
                .with_ansi(stdout_ansi)
                .with_target(true),
        )
        .try_init();
    None
}

fn next_arg(args: &mut impl Iterator<Item = String>, flag: &str) -> Result<String, String> {
    args.next()
        .ok_or_else(|| format!("Missing value for argument {flag}"))
}

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let subcommand = args.next().unwrap_or_else(|| "run".to_string());

    match subcommand.as_str() {
        "run" => {
            let mut cfg = ServerConfig::default_installed();
            while let Some(arg) = args.next() {
                match arg.as_str() {
                    "--endpoint" => match next_arg(&mut args, "--endpoint") {
                        Ok(v) => cfg.endpoint = v,
                        Err(e) => {
                            eprintln!("{e}");
                            return ExitCode::FAILURE;
                        }
                    },
                    "--singbox-bin" => match next_arg(&mut args, "--singbox-bin") {
                        Ok(v) => cfg.singbox_binary = PathBuf::from(v),
                        Err(e) => {
                            eprintln!("{e}");
                            return ExitCode::FAILURE;
                        }
                    },
                    "--runtime-dir" => match next_arg(&mut args, "--runtime-dir") {
                        Ok(v) => cfg.runtime_dir = PathBuf::from(v),
                        Err(e) => {
                            eprintln!("{e}");
                            return ExitCode::FAILURE;
                        }
                    },
                    "--token-file" => match next_arg(&mut args, "--token-file") {
                        Ok(v) => cfg.token_path = PathBuf::from(v),
                        Err(e) => {
                            eprintln!("{e}");
                            return ExitCode::FAILURE;
                        }
                    },
                    "--meta-file" => match next_arg(&mut args, "--meta-file") {
                        Ok(v) => cfg.metadata_path = PathBuf::from(v),
                        Err(e) => {
                            eprintln!("{e}");
                            return ExitCode::FAILURE;
                        }
                    },
                    other => {
                        eprintln!("Unknown argument for 'run': {other}");
                        return ExitCode::FAILURE;
                    }
                }
            }

            let _guard = init_logging(Some(&paths::service_log_dir()));
            let rt = match tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
            {
                Ok(rt) => rt,
                Err(e) => {
                    eprintln!("Failed to initialize tokio runtime: {e}");
                    return ExitCode::FAILURE;
                }
            };

            let result = rt.block_on(async {
                let (shutdown_tx, shutdown_rx) = tokio::sync::watch::channel(false);
                tokio::spawn(async move {
                    wait_for_os_shutdown_signal().await;
                    let _ = shutdown_tx.send(true);
                });
                server::run_server(cfg, shutdown_rx).await
            });

            match result {
                Ok(()) => ExitCode::SUCCESS,
                Err(e) => {
                    tracing::error!("singland-service exited with error: {}", e);
                    eprintln!("singland-service failed: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        "service" => {
            let _guard = init_logging(Some(&paths::service_log_dir()));
            #[cfg(windows)]
            {
                if let Err(e) = platform::windows::run_as_windows_service() {
                    tracing::error!("Windows service dispatcher failed: {}", e);
                    eprintln!("Windows service dispatcher failed: {e}");
                    return ExitCode::FAILURE;
                }
                ExitCode::SUCCESS
            }
            #[cfg(not(windows))]
            {
                let cfg = ServerConfig::default_installed();
                let rt = match tokio::runtime::Builder::new_multi_thread()
                    .enable_all()
                    .build()
                {
                    Ok(rt) => rt,
                    Err(e) => {
                        eprintln!("Failed to initialize tokio runtime: {e}");
                        return ExitCode::FAILURE;
                    }
                };
                let result = rt.block_on(async {
                    let (shutdown_tx, shutdown_rx) = tokio::sync::watch::channel(false);
                    tokio::spawn(async move {
                        wait_for_os_shutdown_signal().await;
                        let _ = shutdown_tx.send(true);
                    });
                    server::run_server(cfg, shutdown_rx).await
                });
                match result {
                    Ok(()) => ExitCode::SUCCESS,
                    Err(e) => {
                        tracing::error!("singland-service exited with error: {}", e);
                        ExitCode::FAILURE
                    }
                }
            }
        }
        "install" => {
            let _guard = init_logging(None);
            let mut opts = InstallOptions::default();
            while let Some(arg) = args.next() {
                match arg.as_str() {
                    "--singbox-src" => match next_arg(&mut args, "--singbox-src") {
                        Ok(v) => opts.singbox_src = Some(PathBuf::from(v)),
                        Err(e) => return report_cli_error(opts.result_file.as_deref(), e),
                    },
                    "--singbox-version" => match next_arg(&mut args, "--singbox-version") {
                        Ok(v) => opts.singbox_version = v,
                        Err(e) => return report_cli_error(opts.result_file.as_deref(), e),
                    },
                    "--geoip-src" => match next_arg(&mut args, "--geoip-src") {
                        Ok(v) => opts.geoip_src = Some(PathBuf::from(v)),
                        Err(e) => return report_cli_error(opts.result_file.as_deref(), e),
                    },
                    "--geosite-src" => match next_arg(&mut args, "--geosite-src") {
                        Ok(v) => opts.geosite_src = Some(PathBuf::from(v)),
                        Err(e) => return report_cli_error(opts.result_file.as_deref(), e),
                    },
                    "--default-config" => match next_arg(&mut args, "--default-config") {
                        Ok(v) => opts.default_config = Some(PathBuf::from(v)),
                        Err(e) => return report_cli_error(opts.result_file.as_deref(), e),
                    },
                    "--token-out" => match next_arg(&mut args, "--token-out") {
                        Ok(v) => opts.token_out = Some(PathBuf::from(v)),
                        Err(e) => return report_cli_error(opts.result_file.as_deref(), e),
                    },
                    "--owner-sid" => match next_arg(&mut args, "--owner-sid") {
                        Ok(v) => opts.owner_sid = Some(v),
                        Err(e) => return report_cli_error(opts.result_file.as_deref(), e),
                    },
                    "--owner-uid" => match next_arg(&mut args, "--owner-uid") {
                        Ok(v) => match v.parse::<u32>() {
                            Ok(uid) => opts.owner_uid = Some(uid),
                            Err(_) => {
                                return report_cli_error(
                                    opts.result_file.as_deref(),
                                    format!("Invalid --owner-uid: {v}"),
                                );
                            }
                        },
                        Err(e) => return report_cli_error(opts.result_file.as_deref(), e),
                    },
                    "--owner-gid" => match next_arg(&mut args, "--owner-gid") {
                        Ok(v) => match v.parse::<u32>() {
                            Ok(gid) => opts.owner_gid = Some(gid),
                            Err(_) => {
                                return report_cli_error(
                                    opts.result_file.as_deref(),
                                    format!("Invalid --owner-gid: {v}"),
                                );
                            }
                        },
                        Err(e) => return report_cli_error(opts.result_file.as_deref(), e),
                    },
                    "--result-file" => match next_arg(&mut args, "--result-file") {
                        Ok(v) => opts.result_file = Some(PathBuf::from(v)),
                        Err(e) => return report_cli_error(opts.result_file.as_deref(), e),
                    },
                    other => {
                        return report_cli_error(
                            opts.result_file.as_deref(),
                            format!("Unknown argument for 'install': {other}"),
                        );
                    }
                }
            }

            match installer::install_service(&opts) {
                Ok(()) => {
                    installer::write_result_file(opts.result_file.as_deref(), Ok(()));
                    ExitCode::SUCCESS
                }
                Err(e) => report_cli_error(opts.result_file.as_deref(), e),
            }
        }
        "uninstall" => {
            let _guard = init_logging(None);
            let mut opts = UninstallOptions::default();
            while let Some(arg) = args.next() {
                match arg.as_str() {
                    "--token-path" => match next_arg(&mut args, "--token-path") {
                        Ok(v) => opts.token_path = Some(PathBuf::from(v)),
                        Err(e) => return report_cli_error(opts.result_file.as_deref(), e),
                    },
                    "--result-file" => match next_arg(&mut args, "--result-file") {
                        Ok(v) => opts.result_file = Some(PathBuf::from(v)),
                        Err(e) => return report_cli_error(opts.result_file.as_deref(), e),
                    },
                    other => {
                        return report_cli_error(
                            opts.result_file.as_deref(),
                            format!("Unknown argument for 'uninstall': {other}"),
                        );
                    }
                }
            }

            match installer::uninstall_service(&opts) {
                Ok(()) => {
                    installer::write_result_file(opts.result_file.as_deref(), Ok(()));
                    ExitCode::SUCCESS
                }
                Err(e) => report_cli_error(opts.result_file.as_deref(), e),
            }
        }
        "version" | "--version" | "-V" => {
            println!("singland-service {}", singland_service_protocol::SERVICE_VERSION);
            ExitCode::SUCCESS
        }
        other => {
            eprintln!(
                "Unknown subcommand '{other}'. Usage: singland-service <run|service|install|uninstall|version>"
            );
            ExitCode::FAILURE
        }
    }
}

fn report_cli_error(result_file: Option<&std::path::Path>, err: String) -> ExitCode {
    eprintln!("{err}");
    installer::write_result_file(result_file, Err(&err));
    ExitCode::FAILURE
}

async fn wait_for_os_shutdown_signal() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{signal, SignalKind};
        let mut sigterm = signal(SignalKind::terminate()).ok();
        let mut sigint = signal(SignalKind::interrupt()).ok();
        tokio::select! {
            _ = async {
                if let Some(ref mut s) = sigterm {
                    s.recv().await;
                } else {
                    std::future::pending::<()>().await;
                }
            } => {}
            _ = async {
                if let Some(ref mut s) = sigint {
                    s.recv().await;
                } else {
                    std::future::pending::<()>().await;
                }
            } => {}
        }
    }

    #[cfg(not(unix))]
    {
        let _ = tokio::signal::ctrl_c().await;
    }
}
