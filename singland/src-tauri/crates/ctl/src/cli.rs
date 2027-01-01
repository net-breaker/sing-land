use crate::client::send_request;
use crate::format::{render_client_error, render_response};
use crate::protocol::{
    exit_code_for_error_code, CtlError, CtlRequest, ERR_BAD_REQUEST, EXIT_ERROR, EXIT_OK,
    EXIT_USAGE,
};
use crate::CTL_VERSION;
use clap::{Args, CommandFactory, Parser, Subcommand, ValueEnum};
use std::ffi::OsString;
use std::time::Duration;

const DEFAULT_TIMEOUT_SECS: u64 = 15;
const DEFAULT_NODE_TEST_TIMEOUT_SECS: u64 = 30;

#[derive(Parser, Debug)]
#[command(
    name = "singland-ctl",
    version = CTL_VERSION,
    about = "Local CLI & automation remote control for Singland",
    arg_required_else_help = true
)]
pub struct Cli {
    /// Emit structured JSON output to stdout
    #[arg(long, global = true)]
    pub json: bool,

    /// Suppress human-readable output on success (ignored when --json is set)
    #[arg(short, long, global = true)]
    pub quiet: bool,

    /// IPC response timeout in seconds (defaults to 15s, or 30s for `node test`)
    #[arg(long, global = true, value_name = "SECS")]
    pub timeout: Option<u64>,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand, Debug)]
pub enum Command {
    /// Show Singland, sing-box core, proxy, TUN, profile, and active group status
    Status,

    /// Get or switch proxy routing mode (rule, global, direct, toggle, cycle)
    Mode {
        #[arg(value_enum)]
        action: Option<ModeAction>,
    },

    /// Get or control TUN mode (on, off, toggle)
    Tun {
        #[arg(value_enum)]
        action: Option<ToggleAction>,
    },

    /// Get or control OS system proxy (on, off, toggle)
    #[command(visible_alias = "proxy")]
    Sysproxy {
        #[arg(value_enum)]
        action: Option<ToggleAction>,
    },

    /// Control sing-box core lifecycle (status, start, stop, restart, toggle)
    Core {
        #[arg(value_enum, default_value_t = CoreAction::Status)]
        action: CoreAction,
    },

    /// List or switch saved profiles (`profile`, `profile list`, `profile <name|id>`, `profile use <name|id>`)
    #[command(
        visible_alias = "profiles",
        after_help = "Examples:\n  singland-ctl profile\n  singland-ctl profile list --json\n  singland-ctl profile \"My Airport\"\n  singland-ctl profile use list"
    )]
    Profile(ProfileArgs),

    /// Inspect selector groups, switch active node, or measure latency
    #[command(visible_alias = "nodes")]
    Node {
        #[command(subcommand)]
        action: NodeCommand,
    },

    /// Print shell proxy environment export command (e.g. `eval "$(singland-ctl env)"`)
    Env {
        /// Target shell syntax (bash, zsh, sh, fish, pwsh, powershell, cmd)
        #[arg(long, value_name = "SHELL")]
        shell: Option<String>,
    },

    /// Show and focus the Singland window, optionally navigating to a route (e.g. `/nodes`)
    #[command(visible_alias = "open")]
    Ui {
        /// Optional in-app route path starting with `/` (e.g. `/nodes`, `/profiles`)
        route: Option<String>,
    },
}

#[derive(ValueEnum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModeAction {
    Rule,
    Global,
    Direct,
    /// Toggle between rule and global mode
    Toggle,
    /// Cycle rule -> global -> direct -> rule
    Cycle,
}

#[derive(ValueEnum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToggleAction {
    #[value(alias = "enable", alias = "true", alias = "1")]
    On,
    #[value(alias = "disable", alias = "false", alias = "0")]
    Off,
    Toggle,
}

#[derive(ValueEnum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoreAction {
    Status,
    Start,
    Stop,
    Restart,
    Toggle,
}

#[derive(Args, Debug)]
pub struct ProfileArgs {
    /// Omit or pass `list` to list profiles; pass `<name|id>` or `use <name|id>` to switch
    #[arg(value_name = "TARGET")]
    pub args: Vec<String>,
}

#[derive(Subcommand, Debug)]
pub enum NodeCommand {
    /// List selector groups and candidate nodes
    List {
        /// Optional group name filter
        group: Option<String>,
    },
    /// Select a proxy node inside a selector group
    Select {
        /// Selector group name
        group: String,
        /// Target node name
        node: String,
    },
    /// Measure latency for a single node or an entire proxy group
    Test {
        /// Node or proxy group name
        target: String,
        /// Force testing as a proxy group
        #[arg(long)]
        group: bool,
        /// Custom probe URL override
        #[arg(long)]
        url: Option<String>,
        /// Per-probe timeout in milliseconds
        #[arg(long, value_name = "MS")]
        timeout_ms: Option<u64>,
    },
}

impl Command {
    pub fn into_request(self) -> Result<CtlRequest, String> {
        match self {
            Command::Status => Ok(CtlRequest::Status),
            Command::Mode { action } => Ok(match action {
                None => CtlRequest::ModeGet,
                Some(ModeAction::Rule) => CtlRequest::ModeSet {
                    mode: "rule".to_string(),
                },
                Some(ModeAction::Global) => CtlRequest::ModeSet {
                    mode: "global".to_string(),
                },
                Some(ModeAction::Direct) => CtlRequest::ModeSet {
                    mode: "direct".to_string(),
                },
                Some(ModeAction::Toggle) => CtlRequest::ModeToggle,
                Some(ModeAction::Cycle) => CtlRequest::ModeCycle,
            }),
            Command::Tun { action } => Ok(match action {
                None => CtlRequest::TunGet,
                Some(ToggleAction::On) => CtlRequest::TunSet { enabled: true },
                Some(ToggleAction::Off) => CtlRequest::TunSet { enabled: false },
                Some(ToggleAction::Toggle) => CtlRequest::TunToggle,
            }),
            Command::Sysproxy { action } => Ok(match action {
                None => CtlRequest::SysproxyGet,
                Some(ToggleAction::On) => CtlRequest::SysproxySet { enabled: true },
                Some(ToggleAction::Off) => CtlRequest::SysproxySet { enabled: false },
                Some(ToggleAction::Toggle) => CtlRequest::SysproxyToggle,
            }),
            Command::Core { action } => Ok(match action {
                CoreAction::Status => CtlRequest::CoreStatus,
                CoreAction::Start => CtlRequest::CoreStart,
                CoreAction::Stop => CtlRequest::CoreStop,
                CoreAction::Restart => CtlRequest::CoreRestart,
                CoreAction::Toggle => CtlRequest::CoreToggle,
            }),
            Command::Profile(profile_args) => parse_profile_args(&profile_args.args),
            Command::Node { action } => Ok(match action {
                NodeCommand::List { group } => CtlRequest::NodeList { group },
                NodeCommand::Select { group, node } => CtlRequest::NodeSelect { group, node },
                NodeCommand::Test {
                    target,
                    group,
                    url,
                    timeout_ms,
                } => CtlRequest::NodeTest {
                    target,
                    is_group: group,
                    url,
                    timeout_ms,
                },
            }),
            Command::Env { shell } => Ok(CtlRequest::EnvCommand { shell }),
            Command::Ui { route } => {
                if let Some(ref r) = route {
                    if !r.starts_with('/') {
                        return Err(format!(
                            "UI route must start with '/' (got '{r}', e.g. '/nodes')"
                        ));
                    }
                }
                Ok(CtlRequest::OpenUi { route })
            }
        }
    }
}

fn parse_profile_args(args: &[String]) -> Result<CtlRequest, String> {
    match args {
        [] => Ok(CtlRequest::ProfileList),
        [single] if single == "list" => Ok(CtlRequest::ProfileList),
        [cmd] if cmd == "use" => {
            Err("Missing profile name or ID after 'profile use'".to_string())
        }
        [cmd, target] if cmd == "use" => Ok(CtlRequest::ProfileSelect {
            target: target.clone(),
        }),
        [target] => Ok(CtlRequest::ProfileSelect {
            target: target.clone(),
        }),
        _ => Err(
            "Too many arguments for 'profile'. Usage: profile [list | <name-or-id> | use <name-or-id>]"
                .to_string(),
        ),
    }
}

fn parse_cli(bin_name: &'static str, args: Vec<OsString>) -> Result<Cli, clap::Error> {
    let mut cmd = Cli::command().name(bin_name);
    let matches = cmd.try_get_matches_from_mut(args)?;
    <Cli as clap::FromArgMatches>::from_arg_matches(&matches)
}

/// Runs the standalone `singland-ctl` binary from `std::env::args_os()`.
pub fn run_standalone() -> i32 {
    let args: Vec<OsString> = std::env::args_os().collect();
    run_with_argv("singland-ctl", args)
}

/// Runs the CLI when invoked via `singland ctl ...` (`rest` omits the program name and `ctl`).
pub fn run_subcommand(bin_name: &'static str, rest: Vec<OsString>) -> i32 {
    let mut argv = Vec::with_capacity(rest.len() + 1);
    argv.push(OsString::from(bin_name));
    argv.extend(rest);
    run_with_argv(bin_name, argv)
}

fn run_with_argv(bin_name: &'static str, argv: Vec<OsString>) -> i32 {
    let parsed = match parse_cli(bin_name, argv) {
        Ok(cli) => cli,
        Err(err) => {
            let code = match err.kind() {
                clap::error::ErrorKind::DisplayHelp | clap::error::ErrorKind::DisplayVersion => {
                    EXIT_OK
                }
                _ => EXIT_USAGE,
            };
            let _ = err.print();
            return code;
        }
    };

    let as_json = parsed.json;
    let quiet = parsed.quiet;
    let timeout_override = parsed.timeout;

    let request = match parsed.command.into_request() {
        Ok(req) => req,
        Err(msg) => {
            let err = CtlError {
                code: ERR_BAD_REQUEST.to_string(),
                message: msg,
            };
            let (out, stderr) = render_client_error(&CtlRequest::Status, &err, as_json);
            if let Some(text) = out {
                println!("{text}");
            }
            if let Some(text) = stderr {
                eprintln!("{text}");
            }
            return EXIT_USAGE;
        }
    };

    let timeout_secs = timeout_override.unwrap_or(if matches!(request, CtlRequest::NodeTest { .. }) {
        DEFAULT_NODE_TEST_TIMEOUT_SECS
    } else {
        DEFAULT_TIMEOUT_SECS
    });
    let timeout = Duration::from_secs(timeout_secs.max(1));

    let rt = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(e) => {
            eprintln!("error: failed to initialize async runtime: {e}");
            return EXIT_ERROR;
        }
    };

    match rt.block_on(send_request(request.clone(), timeout)) {
        Ok(resp) => {
            let (out, stderr) = render_response(&resp, as_json, quiet);
            if let Some(text) = out {
                println!("{text}");
            }
            if let Some(text) = stderr {
                eprintln!("{text}");
            }
            if resp.ok {
                EXIT_OK
            } else {
                resp.error
                    .as_ref()
                    .map(|e| exit_code_for_error_code(&e.code))
                    .unwrap_or(EXIT_ERROR)
            }
        }
        Err(client_err) => {
            let ctl_err = client_err.to_ctl_error();
            let (out, stderr) = render_client_error(&request, &ctl_err, as_json);
            if let Some(text) = out {
                println!("{text}");
            }
            if let Some(text) = stderr {
                eprintln!("{text}");
            }
            exit_code_for_error_code(&ctl_err.code)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Cli {
        let argv: Vec<OsString> = args.iter().map(OsString::from).collect();
        parse_cli("singland-ctl", argv).expect("should parse")
    }

    #[test]
    fn parses_global_flags_before_and_after_subcommand() {
        let a = parse(&["singland-ctl", "--json", "status"]);
        assert!(a.json);
        assert_eq!(a.command.into_request().unwrap(), CtlRequest::Status);

        let b = parse(&["singland-ctl", "status", "--json", "--timeout", "5"]);
        assert!(b.json);
        assert_eq!(b.timeout, Some(5));
        assert_eq!(b.command.into_request().unwrap(), CtlRequest::Status);
    }

    #[test]
    fn parses_mode_tun_sysproxy_core_and_aliases() {
        assert_eq!(
            parse(&["singland-ctl", "mode"]).command.into_request().unwrap(),
            CtlRequest::ModeGet
        );
        assert_eq!(
            parse(&["singland-ctl", "mode", "rule"])
                .command
                .into_request()
                .unwrap(),
            CtlRequest::ModeSet {
                mode: "rule".to_string()
            }
        );
        assert_eq!(
            parse(&["singland-ctl", "mode", "toggle"])
                .command
                .into_request()
                .unwrap(),
            CtlRequest::ModeToggle
        );
        assert_eq!(
            parse(&["singland-ctl", "tun", "toggle"])
                .command
                .into_request()
                .unwrap(),
            CtlRequest::TunToggle
        );
        assert_eq!(
            parse(&["singland-ctl", "proxy", "on"])
                .command
                .into_request()
                .unwrap(),
            CtlRequest::SysproxySet { enabled: true }
        );
        assert_eq!(
            parse(&["singland-ctl", "core", "restart"])
                .command
                .into_request()
                .unwrap(),
            CtlRequest::CoreRestart
        );
    }

    #[test]
    fn parses_profile_list_shorthand_and_explicit_use() {
        assert_eq!(
            parse(&["singland-ctl", "profile"])
                .command
                .into_request()
                .unwrap(),
            CtlRequest::ProfileList
        );
        assert_eq!(
            parse(&["singland-ctl", "profile", "list"])
                .command
                .into_request()
                .unwrap(),
            CtlRequest::ProfileList
        );
        assert_eq!(
            parse(&["singland-ctl", "profile", "My Airport"])
                .command
                .into_request()
                .unwrap(),
            CtlRequest::ProfileSelect {
                target: "My Airport".to_string()
            }
        );
        assert_eq!(
            parse(&["singland-ctl", "profile", "use", "list"])
                .command
                .into_request()
                .unwrap(),
            CtlRequest::ProfileSelect {
                target: "list".to_string()
            }
        );
        assert!(
            parse(&["singland-ctl", "profile", "use"])
                .command
                .into_request()
                .is_err()
        );
    }

    #[test]
    fn parses_node_env_and_ui_commands() {
        assert_eq!(
            parse(&["singland-ctl", "node", "select", "Proxy", "JP-01"])
                .command
                .into_request()
                .unwrap(),
            CtlRequest::NodeSelect {
                group: "Proxy".to_string(),
                node: "JP-01".to_string(),
            }
        );
        assert_eq!(
            parse(&[
                "singland-ctl",
                "node",
                "test",
                "Proxy",
                "--group",
                "--timeout-ms",
                "3000"
            ])
            .command
            .into_request()
            .unwrap(),
            CtlRequest::NodeTest {
                target: "Proxy".to_string(),
                is_group: true,
                url: None,
                timeout_ms: Some(3000),
            }
        );
        assert_eq!(
            parse(&["singland-ctl", "env", "--shell", "fish"])
                .command
                .into_request()
                .unwrap(),
            CtlRequest::EnvCommand {
                shell: Some("fish".to_string())
            }
        );
        assert_eq!(
            parse(&["singland-ctl", "open", "/nodes"])
                .command
                .into_request()
                .unwrap(),
            CtlRequest::OpenUi {
                route: Some("/nodes".to_string())
            }
        );
        assert!(
            parse(&["singland-ctl", "ui", "nodes"])
                .command
                .into_request()
                .is_err()
        );
    }
}
