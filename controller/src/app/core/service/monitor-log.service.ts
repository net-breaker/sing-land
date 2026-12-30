import { Injectable } from "@angular/core";
import { invoke } from "@tauri-apps/api/core";
import { BehaviorSubject, filter } from "rxjs";
import { Log } from "../infrastructure/singbox.infrastructure";
import { SettingManager } from "../manager/setting.manager";
import { SingboxManager } from "../manager/singbox.manager";

function formatTimestampForFileName(date: Date): string {
  const pad = (value: number) => String(value).padStart(2, "0");
  return `${date.getFullYear()}${pad(date.getMonth() + 1)}${pad(date.getDate())}-${pad(date.getHours())}${pad(date.getMinutes())}${pad(date.getSeconds())}`;
}

export function formatLogsForExport(logs: readonly Log[]): string {
  if (logs.length === 0) return "";
  return `${[...logs]
    .reverse()
    .map((log) => [log.time, log.level, log.message].filter((part) => part !== "").join(" "))
    .join("\n")}\n`;
}

export function buildExportFileName(level: string, date: Date = new Date()): string {
  const timestamp = formatTimestampForFileName(date);
  const normalizedLevel = level.trim().toLowerCase();
  const levelSuffix = normalizedLevel && normalizedLevel !== "all" ? `-${normalizedLevel}` : "";
  return `sing-box${levelSuffix}-${timestamp}.log`;
}

@Injectable({
  providedIn: "root"
})
export class LogMonitorService {
  private cacheLogCount = 500;
  private logs: Log[] = [];
  private initialized = false;

  private logsBehaviorSubject = new BehaviorSubject<Log[]>([]);
  logs$ = this.logsBehaviorSubject.asObservable();

  constructor(private singboxManager: SingboxManager, private settingManager: SettingManager) {}

  init(): void {
    if (this.initialized) return;
    this.initialized = true;
    this.cacheLogCount = this.settingManager.get("logCacheCount", 500)!;
    this.monitorLogs();
  }

  private monitorLogs() {
    this.singboxManager.localSingboxLogs$.pipe(filter((log) => log !== null)).subscribe((log) => {
      this.logs.unshift(log!);
      if (this.logs.length > this.cacheLogCount) this.logs.pop();
      this.logsBehaviorSubject.next(this.logs);
    });
  }

  clearLogs() {
    this.logs = [];
    this.logsBehaviorSubject.next(this.logs);
  }

  async exportLogs(logs: readonly Log[], filePath: string): Promise<void> {
    const content = formatLogsForExport(logs);
    await invoke<void>("export_logs", { path: filePath, content });
  }
}
