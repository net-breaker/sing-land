import { ConnectionRecord } from "src/app/core/service/connections.service";

export function formatTrafficBytes(bytes: number | null | undefined): string {
  const value = bytes ?? 0;
  if (!Number.isFinite(value) || value <= 0) return "0 B";
  const units = ["B", "KB", "MB", "GB", "TB"];
  const idx = Math.min(Math.floor(Math.log(value) / Math.log(1024)), units.length - 1);
  const scaled = value / Math.pow(1024, idx);
  const decimals = idx === 0 ? 0 : scaled >= 100 ? 0 : scaled >= 10 ? 1 : 2;
  return `${scaled.toFixed(decimals)} ${units[idx]}`;
}

export function formatTrafficSpeed(bytesPerSec: number): string {
  return `${formatTrafficBytes(bytesPerSec)}/s`;
}

export function formatConnectionElapsed(conn: ConnectionRecord, nowMs: number): string {
  const end = conn.active ? nowMs : (conn.closedAtMs ?? conn.startMs);
  const totalSec = Math.max(0, Math.floor((end - conn.startMs) / 1000));
  if (totalSec < 60) return `${totalSec}s`;
  const mins = Math.floor(totalSec / 60);
  const secs = totalSec % 60;
  if (mins < 60) return `${mins}m ${secs}s`;
  const hours = Math.floor(mins / 60);
  const remMins = mins % 60;
  if (hours < 24) return `${hours}h ${remMins}m`;
  const days = Math.floor(hours / 24);
  const remHours = hours % 24;
  return `${days}d ${remHours}h`;
}

export function formatConnectionStartTime(start: string): string {
  if (!start) return "--";
  const d = new Date(start);
  if (!Number.isFinite(d.getTime())) return start;
  const pad = (n: number): string => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())} ${pad(d.getHours())}:${pad(d.getMinutes())}:${pad(d.getSeconds())}`;
}

export function getNetworkTone(network: string): "info" | "warn" | "muted" {
  switch (network.toUpperCase()) {
    case "TCP":
      return "info";
    case "UDP":
      return "warn";
    default:
      return "muted";
  }
}
