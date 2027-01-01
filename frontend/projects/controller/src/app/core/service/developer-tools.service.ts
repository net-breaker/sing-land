import { Injectable, OnDestroy, inject, signal } from "@angular/core";
import { invoke } from "@tauri-apps/api/core";
import { listen, UnlistenFn } from "@tauri-apps/api/event";
import { ConfigManager } from "../manager/config.manager";
import { getLogger } from "../infrastructure/logger.infrastructure";

export type TerminalShell = "powershell" | "cmd" | "bash";

export const TERMINAL_SHELLS: readonly TerminalShell[] = ["powershell", "cmd", "bash"];

export interface TerminalProxyCommandDto {
  shell: TerminalShell;
  shellLabel: string;
  port: number;
  command: string;
}

export interface LanAddressDto {
  ip: string;
  interfaceName: string;
  recommended: boolean;
  isVirtual: boolean;
}

export interface LanShareInfoDto {
  allowLan: boolean;
  port: number;
  coreRunning: boolean;
  addresses: LanAddressDto[];
}

export interface QrSvgPathDto {
  viewSize: number;
  pathData: string;
}

export interface ShortcutSettings {
  toggleSystemProxy: string | null;
  toggleTun: string | null;
  toggleMode: string | null;
  toggleCore: string | null;
}

export interface CliInstallStatusDto {
  supported: boolean;
  installed: boolean;
  needsUpdate: boolean;
  installedPath: string | null;
  targetPath: string | null;
  sourcePath: string | null;
  binaryAvailable: boolean;
}

export const DEFAULT_CLI_INSTALL_STATUS: CliInstallStatusDto = {
  supported: false,
  installed: false,
  needsUpdate: false,
  installedPath: null,
  targetPath: null,
  sourcePath: null,
  binaryAvailable: false
};

export const DEFAULT_SHORTCUT_SETTINGS: ShortcutSettings = {
  toggleSystemProxy: null,
  toggleTun: null,
  toggleMode: null,
  toggleCore: null
};

function defaultShellForPlatform(platform: string): TerminalShell {
  return platform === "win32" ? "powershell" : "bash";
}

export function formatTerminalProxyCommandLocal(shell: TerminalShell, port: number): string {
  switch (shell) {
    case "powershell":
      return `$env:HTTP_PROXY="http://127.0.0.1:${port}"; $env:HTTPS_PROXY="http://127.0.0.1:${port}"; $env:ALL_PROXY="socks5://127.0.0.1:${port}"`;
    case "cmd":
      return `set HTTP_PROXY=http://127.0.0.1:${port} && set HTTPS_PROXY=http://127.0.0.1:${port} && set ALL_PROXY=socks5://127.0.0.1:${port}`;
    case "bash":
      return `export HTTP_PROXY=http://127.0.0.1:${port} HTTPS_PROXY=http://127.0.0.1:${port} ALL_PROXY=socks5://127.0.0.1:${port} http_proxy=http://127.0.0.1:${port} https_proxy=http://127.0.0.1:${port} all_proxy=socks5://127.0.0.1:${port}`;
  }
}

export function terminalShellLabel(shell: TerminalShell): string {
  switch (shell) {
    case "powershell":
      return "PowerShell";
    case "bash":
      return "Bash / Zsh";
    case "cmd":
      return "CMD";
  }
}

export function terminalShellHint(shell: TerminalShell): string {
  switch (shell) {
    case "powershell":
      return "$env:HTTP_PROXY";
    case "cmd":
      return "set HTTP_PROXY";
    case "bash":
      return "export HTTP_PROXY";
  }
}

@Injectable({
  providedIn: "root"
})
export class DeveloperToolsService implements OnDestroy {
  private readonly logger = getLogger("DeveloperToolsService");
  private readonly configManager = inject(ConfigManager);

  readonly preferredShell = signal<TerminalShell>(
    defaultShellForPlatform(this.configManager.platform)
  );
  readonly copiedTerminalFeedback = signal(false);

  readonly lanInfo = signal<LanShareInfoDto | null>(null);
  readonly loadingLanInfo = signal(false);

  readonly shortcuts = signal<ShortcutSettings>({ ...DEFAULT_SHORTCUT_SETTINGS });
  readonly savingShortcuts = signal(false);
  readonly shortcutsSavedFeedback = signal(false);
  readonly shortcutsError = signal<string | null>(null);

  readonly cliStatus = signal<CliInstallStatusDto>({ ...DEFAULT_CLI_INSTALL_STATUS });
  readonly cliBusy = signal(false);
  readonly cliSavedFeedback = signal(false);
  readonly cliError = signal<string | null>(null);

  private copiedTimer?: ReturnType<typeof setTimeout>;
  private shortcutsSavedTimer?: ReturnType<typeof setTimeout>;
  private cliSavedTimer?: ReturnType<typeof setTimeout>;
  private unlistenShortcuts?: UnlistenFn;
  private unlistenTerminalShell?: UnlistenFn;
  private destroyed = false;

  constructor() {
    void this.loadTerminalShellPreference();
    void this.loadShortcutSettings();
    void this.listenShortcutsChanged();
    void this.listenTerminalShellChanged();
  }

  ngOnDestroy(): void {
    this.destroyed = true;
    this.unlistenShortcuts?.();
    this.unlistenTerminalShell?.();
    if (this.copiedTimer) clearTimeout(this.copiedTimer);
    if (this.shortcutsSavedTimer) clearTimeout(this.shortcutsSavedTimer);
    if (this.cliSavedTimer) clearTimeout(this.cliSavedTimer);
  }

  async loadTerminalShellPreference(): Promise<TerminalShell> {
    try {
      const shell = await invoke<TerminalShell>("get_terminal_shell_preference");
      this.preferredShell.set(shell);
      return shell;
    } catch {
      return this.preferredShell();
    }
  }

  async setTerminalShellPreference(shell: TerminalShell): Promise<TerminalShell> {
    this.preferredShell.set(shell);
    try {
      const saved = await invoke<TerminalShell>("set_terminal_shell_preference", { shell });
      this.preferredShell.set(saved);
      return saved;
    } catch (err) {
      this.logger.warn("Failed to persist terminal shell preference:", err);
      return shell;
    }
  }

  async copyTerminalProxyCommand(shell?: TerminalShell, fallbackPort = 7890): Promise<boolean> {
    const targetShell = shell ?? this.preferredShell();
    try {
      await invoke<TerminalProxyCommandDto>("copy_terminal_proxy_command", {
        shell: targetShell
      });
      this.triggerCopiedFeedback();
      return true;
    } catch (err) {
      this.logger.warn("Backend clipboard copy failed, falling back to browser clipboard:", err);
      try {
        await navigator.clipboard.writeText(
          formatTerminalProxyCommandLocal(targetShell, fallbackPort)
        );
        this.triggerCopiedFeedback();
        return true;
      } catch {
        return false;
      }
    }
  }

  async refreshLanShareInfo(): Promise<LanShareInfoDto | null> {
    this.loadingLanInfo.set(true);
    try {
      const info = await invoke<LanShareInfoDto>("get_lan_share_info");
      this.lanInfo.set(info);
      return info;
    } catch (err) {
      this.logger.warn("Failed to discover LAN addresses:", err);
      return null;
    } finally {
      this.loadingLanInfo.set(false);
    }
  }

  async generateQrSvgPath(content: string): Promise<QrSvgPathDto | null> {
    try {
      return await invoke<QrSvgPathDto>("generate_qr_svg_path", { content });
    } catch (err) {
      this.logger.warn("Failed to generate QR code:", err);
      return null;
    }
  }

  async loadShortcutSettings(): Promise<ShortcutSettings> {
    try {
      const current = await invoke<ShortcutSettings>("get_shortcut_settings");
      const normalized = { ...DEFAULT_SHORTCUT_SETTINGS, ...current };
      this.shortcuts.set(normalized);
      return normalized;
    } catch (err) {
      this.logger.warn("Failed to load shortcut settings:", err);
      return this.shortcuts();
    }
  }

  async saveShortcutSettings(next: ShortcutSettings): Promise<ShortcutSettings | null> {
    this.savingShortcuts.set(true);
    this.shortcutsError.set(null);
    try {
      const saved = await invoke<ShortcutSettings>("save_shortcut_settings", {
        shortcutSettings: next
      });
      const normalized = { ...DEFAULT_SHORTCUT_SETTINGS, ...saved };
      this.shortcuts.set(normalized);
      this.triggerShortcutsSavedFeedback();
      return normalized;
    } catch (err) {
      const message = err instanceof Error ? err.message : String(err);
      this.shortcutsError.set(message);
      this.logger.error("Failed to save global shortcuts:", message);
      return null;
    } finally {
      this.savingShortcuts.set(false);
    }
  }

  async setShortcutsPaused(paused: boolean): Promise<void> {
    try {
      await invoke<void>("set_shortcuts_paused", { paused });
    } catch {
      // Ignore outside Tauri runtime
    }
  }

  clearShortcutsError(): void {
    this.shortcutsError.set(null);
  }

  async loadCliInstallStatus(): Promise<CliInstallStatusDto> {
    try {
      const status = await invoke<CliInstallStatusDto>("get_cli_install_status");
      this.cliStatus.set(status);
      return status;
    } catch {
      this.cliStatus.set({ ...DEFAULT_CLI_INSTALL_STATUS });
      return this.cliStatus();
    }
  }

  async installCliTool(): Promise<CliInstallStatusDto | null> {
    if (this.cliBusy()) return null;
    this.cliBusy.set(true);
    this.cliError.set(null);
    try {
      const status = await invoke<CliInstallStatusDto>("install_cli_tool");
      this.cliStatus.set(status);
      this.triggerCliSavedFeedback();
      return status;
    } catch (err) {
      const message = err instanceof Error ? err.message : String(err);
      this.cliError.set(message);
      this.logger.error("Failed to install CLI tool:", message);
      return null;
    } finally {
      this.cliBusy.set(false);
    }
  }

  async uninstallCliTool(): Promise<CliInstallStatusDto | null> {
    if (this.cliBusy()) return null;
    this.cliBusy.set(true);
    this.cliError.set(null);
    try {
      const status = await invoke<CliInstallStatusDto>("uninstall_cli_tool");
      this.cliStatus.set(status);
      this.triggerCliSavedFeedback();
      return status;
    } catch (err) {
      const message = err instanceof Error ? err.message : String(err);
      this.cliError.set(message);
      this.logger.error("Failed to uninstall CLI tool:", message);
      return null;
    } finally {
      this.cliBusy.set(false);
    }
  }

  clearCliError(): void {
    this.cliError.set(null);
  }

  private async listenShortcutsChanged(): Promise<void> {
    try {
      const unlisten = await listen<ShortcutSettings>("shortcuts://settings-changed", (event) => {
        if (event.payload) {
          this.shortcuts.set({ ...DEFAULT_SHORTCUT_SETTINGS, ...event.payload });
        }
      });
      if (this.destroyed) {
        unlisten();
        return;
      }
      this.unlistenShortcuts = unlisten;
    } catch {
      // Ignore outside Tauri runtime
    }
  }

  private async listenTerminalShellChanged(): Promise<void> {
    try {
      const unlisten = await listen<TerminalShell>(
        "developer://terminal-shell-changed",
        (event) => {
          if (event.payload) {
            this.preferredShell.set(event.payload);
          }
        }
      );
      if (this.destroyed) {
        unlisten();
        return;
      }
      this.unlistenTerminalShell = unlisten;
    } catch {
      // Ignore outside Tauri runtime
    }
  }

  private triggerCopiedFeedback(): void {
    this.copiedTerminalFeedback.set(true);
    if (this.copiedTimer) clearTimeout(this.copiedTimer);
    this.copiedTimer = setTimeout(() => {
      this.copiedTerminalFeedback.set(false);
      this.copiedTimer = undefined;
    }, 1800);
  }

  private triggerShortcutsSavedFeedback(): void {
    this.shortcutsSavedFeedback.set(true);
    if (this.shortcutsSavedTimer) clearTimeout(this.shortcutsSavedTimer);
    this.shortcutsSavedTimer = setTimeout(() => {
      this.shortcutsSavedFeedback.set(false);
      this.shortcutsSavedTimer = undefined;
    }, 2200);
  }

  private triggerCliSavedFeedback(): void {
    this.cliSavedFeedback.set(true);
    if (this.cliSavedTimer) clearTimeout(this.cliSavedTimer);
    this.cliSavedTimer = setTimeout(() => {
      this.cliSavedFeedback.set(false);
      this.cliSavedTimer = undefined;
    }, 2200);
  }
}
