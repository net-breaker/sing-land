import { ConnectionRecord } from "src/app/core/service/connections.service";
export { formatTrafficBytes, formatTrafficSpeed } from "src/app/shared/utils/traffic-format.util";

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
