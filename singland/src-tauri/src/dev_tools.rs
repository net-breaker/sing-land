//! Developer efficiency utilities: OS-aware terminal proxy command generation & clipboard copy.

use crate::proxy_settings::load_proxy_settings;
use crate::settings::SettingsManager;
use crate::tray;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_clipboard_manager::ClipboardExt;

pub const TERMINAL_SHELL_SETTINGS_KEY: &str = "developer.terminalShell";
pub const TERMINAL_SHELL_CHANGED_EVENT: &str = "developer://terminal-shell-changed";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TerminalShell {
    Powershell,
    Bash,
    Cmd,
}

impl TerminalShell {
    pub fn default_for_os() -> Self {
        #[cfg(windows)]
        {
            Self::Powershell
        }
        #[cfg(not(windows))]
        {
            Self::Bash
        }
    }

    pub fn from_str_opt(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "powershell" | "pwsh" | "ps" => Some(Self::Powershell),
            "bash" | "zsh" | "sh" => Some(Self::Bash),
            "cmd" => Some(Self::Cmd),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Powershell => "powershell",
            Self::Bash => "bash",
            Self::Cmd => "cmd",
        }
    }

    pub fn display_label(self) -> &'static str {
        match self {
            Self::Powershell => "PowerShell",
            Self::Bash => "Bash / Zsh",
            Self::Cmd => "CMD",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalProxyCommandDto {
    pub shell: TerminalShell,
    pub shell_label: String,
    pub port: u16,
    pub command: String,
}

pub fn format_terminal_proxy_command(shell: TerminalShell, port: u16) -> String {
    match shell {
        TerminalShell::Powershell => format!(
            "$env:HTTP_PROXY=\"http://127.0.0.1:{port}\"; $env:HTTPS_PROXY=\"http://127.0.0.1:{port}\"; $env:ALL_PROXY=\"socks5://127.0.0.1:{port}\""
        ),
        TerminalShell::Cmd => format!(
            "set HTTP_PROXY=http://127.0.0.1:{port} && set HTTPS_PROXY=http://127.0.0.1:{port} && set ALL_PROXY=socks5://127.0.0.1:{port}"
        ),
        TerminalShell::Bash => format!(
            "export HTTP_PROXY=http://127.0.0.1:{port} HTTPS_PROXY=http://127.0.0.1:{port} ALL_PROXY=socks5://127.0.0.1:{port} http_proxy=http://127.0.0.1:{port} https_proxy=http://127.0.0.1:{port} all_proxy=socks5://127.0.0.1:{port}"
        ),
    }
}

pub fn load_preferred_shell(settings: &SettingsManager) -> TerminalShell {
    settings
        .get_string(TERMINAL_SHELL_SETTINGS_KEY)
        .and_then(|s| TerminalShell::from_str_opt(&s))
        .unwrap_or_else(TerminalShell::default_for_os)
}

pub fn persist_preferred_shell(
    settings: &SettingsManager,
    shell: TerminalShell,
) -> Result<(), String> {
    settings.set(
        TERMINAL_SHELL_SETTINGS_KEY,
        Value::String(shell.as_str().to_string()),
    )
}

pub fn notify_terminal_shell_changed(app: &AppHandle, shell: TerminalShell) {
    let _ = app.emit(TERMINAL_SHELL_CHANGED_EVENT, shell);
    let _ = tray::update_tray_menu_current(app);
}

pub fn build_terminal_proxy_dto(
    settings: &SettingsManager,
    shell_override: Option<TerminalShell>,
) -> TerminalProxyCommandDto {
    let proxy = load_proxy_settings(settings);
    let shell = shell_override.unwrap_or_else(|| load_preferred_shell(settings));
    let command = format_terminal_proxy_command(shell, proxy.port);
    TerminalProxyCommandDto {
        shell,
        shell_label: shell.display_label().to_string(),
        port: proxy.port,
        command,
    }
}

pub fn copy_terminal_proxy_to_clipboard(
    app: &AppHandle,
    shell_override: Option<TerminalShell>,
) -> Result<TerminalProxyCommandDto, String> {
    let settings = app.state::<SettingsManager>();
    let dto = build_terminal_proxy_dto(&settings, shell_override);
    app.clipboard()
        .write_text(dto.command.clone())
        .map_err(|e| format!("Failed to write to clipboard: {e}"))?;
    Ok(dto)
}

#[tauri::command]
pub fn get_terminal_shell_preference(settings: State<'_, SettingsManager>) -> TerminalShell {
    load_preferred_shell(&settings)
}

#[tauri::command]
pub fn set_terminal_shell_preference(
    shell: String,
    app: AppHandle,
    settings: State<'_, SettingsManager>,
) -> Result<TerminalShell, String> {
    let parsed = TerminalShell::from_str_opt(&shell)
        .ok_or_else(|| format!("Unsupported terminal shell '{shell}'"))?;
    persist_preferred_shell(&settings, parsed)?;
    notify_terminal_shell_changed(&app, parsed);
    Ok(parsed)
}

#[tauri::command]
pub fn get_terminal_proxy_command(
    shell: Option<String>,
    settings: State<'_, SettingsManager>,
) -> Result<TerminalProxyCommandDto, String> {
    let parsed = match shell {
        Some(raw) if !raw.trim().is_empty() => Some(
            TerminalShell::from_str_opt(&raw)
                .ok_or_else(|| format!("Unsupported terminal shell '{raw}'"))?,
        ),
        _ => None,
    };
    Ok(build_terminal_proxy_dto(&settings, parsed))
}

#[tauri::command]
pub fn copy_terminal_proxy_command(
    shell: Option<String>,
    app: AppHandle,
) -> Result<TerminalProxyCommandDto, String> {
    let parsed = match shell {
        Some(raw) if !raw.trim().is_empty() => Some(
            TerminalShell::from_str_opt(&raw)
                .ok_or_else(|| format!("Unsupported terminal shell '{raw}'"))?,
        ),
        _ => None,
    };
    copy_terminal_proxy_to_clipboard(&app, parsed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_terminal_commands_for_all_shells() {
        let ps = format_terminal_proxy_command(TerminalShell::Powershell, 7890);
        assert!(ps.contains("$env:HTTP_PROXY=\"http://127.0.0.1:7890\""));
        assert!(ps.contains("$env:HTTPS_PROXY=\"http://127.0.0.1:7890\""));
        assert!(ps.contains("$env:ALL_PROXY=\"socks5://127.0.0.1:7890\""));

        let cmd = format_terminal_proxy_command(TerminalShell::Cmd, 10809);
        assert!(cmd.contains("set HTTP_PROXY=http://127.0.0.1:10809"));
        assert!(cmd.contains("set HTTPS_PROXY=http://127.0.0.1:10809"));
        assert!(cmd.contains("set ALL_PROXY=socks5://127.0.0.1:10809"));

        let bash = format_terminal_proxy_command(TerminalShell::Bash, 8080);
        assert!(bash.starts_with("export "));
        assert!(bash.contains("HTTP_PROXY=http://127.0.0.1:8080"));
        assert!(bash.contains("ALL_PROXY=socks5://127.0.0.1:8080"));
        assert!(bash.contains("http_proxy=http://127.0.0.1:8080"));
        assert!(bash.contains("all_proxy=socks5://127.0.0.1:8080"));
    }

    #[test]
    fn parses_shell_aliases() {
        assert_eq!(TerminalShell::from_str_opt("pwsh"), Some(TerminalShell::Powershell));
        assert_eq!(TerminalShell::from_str_opt("PowerShell"), Some(TerminalShell::Powershell));
        assert_eq!(TerminalShell::from_str_opt("zsh"), Some(TerminalShell::Bash));
        assert_eq!(TerminalShell::from_str_opt("bash"), Some(TerminalShell::Bash));
        assert_eq!(TerminalShell::from_str_opt("CMD"), Some(TerminalShell::Cmd));
        assert_eq!(TerminalShell::from_str_opt("invalid"), None);
    }
}
