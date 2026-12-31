import type { TrayStrings } from "./i18n";
import type { TrayPanelState } from "./types";

export function esc(value: string): string {
  return value
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;")
    .replaceAll("'", "&#39;");
}

export function applyThemeAndLocale(s: TrayPanelState): void {
  const docEl = document.documentElement;
  if (s.theme === "light" || s.theme === "dark") {
    docEl.setAttribute("data-theme", s.theme);
  } else {
    docEl.removeAttribute("data-theme");
  }
  docEl.lang = s.locale || "en";
  docEl.dir = s.locale === "ar" ? "rtl" : "ltr";
}

export function isCoreBusy(status: string): boolean {
  return (
    status === "starting" ||
    status === "installing" ||
    status === "restarting" ||
    status === "stopping"
  );
}

export function statusLabel(status: string, t: TrayStrings): string {
  switch (status) {
    case "running":
      return t.statusRunning;
    case "starting":
    case "installing":
      return t.statusStarting;
    case "restarting":
      return t.statusRestarting;
    case "stopping":
      return t.statusStopping;
    default:
      return t.statusStopped;
  }
}

export function formatTerminalCommandLocal(shell: string, port: number): string {
  if (shell === "cmd") {
    return `set HTTP_PROXY=http://127.0.0.1:${port} && set HTTPS_PROXY=http://127.0.0.1:${port} && set ALL_PROXY=socks5://127.0.0.1:${port}`;
  }
  if (shell === "bash") {
    return `export HTTP_PROXY=http://127.0.0.1:${port} HTTPS_PROXY=http://127.0.0.1:${port} ALL_PROXY=socks5://127.0.0.1:${port} http_proxy=http://127.0.0.1:${port} https_proxy=http://127.0.0.1:${port} all_proxy=socks5://127.0.0.1:${port}`;
  }
  return `$env:HTTP_PROXY="http://127.0.0.1:${port}"; $env:HTTPS_PROXY="http://127.0.0.1:${port}"; $env:ALL_PROXY="socks5://127.0.0.1:${port}"`;
}

export function delayClass(delayMs: number | null): string {
  if (delayMs === null || delayMs <= 0) return "";
  if (delayMs < 150) return "good";
  if (delayMs < 400) return "warn";
  return "bad";
}

export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 B";
  const units = ["B", "KB", "MB", "GB", "TB"];
  let value = bytes;
  let idx = 0;
  while (value >= 1024 && idx < units.length - 1) {
    value /= 1024;
    idx += 1;
  }
  const decimals = idx === 0 ? 0 : value >= 100 ? 0 : value >= 10 ? 1 : 2;
  return `${value.toFixed(decimals)} ${units[idx]}`;
}

export function formatSpeed(bytesPerSec: number): string {
  return `${formatBytes(bytesPerSec)}/s`;
}

export function modeLabel(mode: string, t: TrayStrings): string {
  if (mode === "global") return t.modeGlobal;
  if (mode === "direct") return t.modeDirect;
  return t.modeRule;
}

export const PRIVILEGE_REQUIRED_PREFIX = "PRIVILEGE_REQUIRED:";

export function isPrivilegeRequiredError(err: unknown): boolean {
  if (typeof err === "object" && err !== null && "code" in err && err.code === "PRIVILEGE_REQUIRED") {
    return true;
  }
  const msg = err instanceof Error ? err.message : String(err);
  return msg.startsWith(PRIVILEGE_REQUIRED_PREFIX);
}
