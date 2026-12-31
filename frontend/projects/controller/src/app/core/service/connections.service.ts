import { Injectable, inject, signal } from "@angular/core";
import { invoke } from "@tauri-apps/api/core";
import { distinctUntilChanged, map } from "rxjs";
import { I18nService } from "../i18n/i18n.service";
import { getLogger } from "../infrastructure/logger.infrastructure";
import { SingboxStatus } from "../infrastructure/singbox.infrastructure";
import { NotificationProvider } from "../provider/notification.provider";
import { SingboxService } from "./singbox.service";

export interface ConnectionMetadataDto {
  network: string;
  type: string;
  sourceIP: string;
  sourcePort: string;
  destinationIP: string;
  destinationPort: string;
  host: string;
  dnsMode: string;
  processPath: string;
  specialProxy: string;
}

export interface ConnectionDto {
  id: string;
  metadata: ConnectionMetadataDto;
  upload: number;
  download: number;
  start: string;
  chains: string[];
  rule: string;
  rulePayload: string;
}

export interface ConnectionsSnapshotDto {
  downloadTotal: number;
  uploadTotal: number;
  memory?: number;
  connections: ConnectionDto[];
}

export interface TrafficSample {
  download: number;
  upload: number;
  timestamp: number;
}

export interface ConnectionRecord {
  id: string;
  metadata: ConnectionMetadataDto;
  upload: number;
  download: number;
  uploadSpeed: number;
  downloadSpeed: number;
  start: string;
  startMs: number;
  closedAtMs?: number;
  chains: string[];
  displayChains: string[];
  chainText: string;
  rule: string;
  rulePayload: string;
  ruleText: string;
  hostDisplay: string;
  destinationDisplay: string;
  sourceDisplay: string;
  processName: string;
  network: string;
  inboundType: string;
  active: boolean;
}

export type ConnectionsViewState = "stopped" | "connecting" | "ready" | "error";

const POLL_INTERVAL_MS = 1000;
const MAX_CLOSED_CONNECTIONS = 200;
const MAX_SPEED_HISTORY = 40;
const STARTUP_RETRY_DELAYS_MS = [250, 400, 600, 900, 1200];

function sleep(ms: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

function mapSingboxStatus(status: SingboxStatus): "running" | "connecting" | "stopped" {
  if (status === "running") {
    return "running";
  }
  if (status === "starting" || status === "installing" || status === "restarting") {
    return "connecting";
  }
  return "stopped";
}

function formatHostPort(host: string, port: string): string {
  const trimmedHost = host.trim();
  const trimmedPort = port.trim();
  if (!trimmedHost) {
    return trimmedPort ? `:${trimmedPort}` : "";
  }
  if (!trimmedPort) {
    return trimmedHost;
  }
  if (trimmedHost.includes(":") && !trimmedHost.startsWith("[")) {
    return `[${trimmedHost}]:${trimmedPort}`;
  }
  return `${trimmedHost}:${trimmedPort}`;
}

function extractProcessName(processPath: string): string {
  const trimmed = processPath.trim();
  if (!trimmed) return "";
  const parts = trimmed.split(/[/\\]/);
  return parts[parts.length - 1] || trimmed;
}

function formatRuleText(rule: string, rulePayload: string): string {
  const r = rule.trim();
  const p = rulePayload.trim();
  if (!r && !p) return "";
  if (!p || r.includes(p)) return r;
  if (!r) return p;
  return `${r} (${p})`;
}

function buildConnectionRecord(
  dto: ConnectionDto,
  prev: ConnectionRecord | undefined,
  elapsedSec: number
): ConnectionRecord {
  const meta = dto.metadata ?? {
    network: "",
    type: "",
    sourceIP: "",
    sourcePort: "",
    destinationIP: "",
    destinationPort: "",
    host: "",
    dnsMode: "",
    processPath: "",
    specialProxy: ""
  };
  const chains = Array.isArray(dto.chains) ? dto.chains : [];
  const displayChains = [...chains].reverse();
  const parsedStart = Date.parse(dto.start);
  const startMs = Number.isFinite(parsedStart) ? parsedStart : Date.now();

  let uploadSpeed = 0;
  let downloadSpeed = 0;
  if (prev && elapsedSec > 0) {
    uploadSpeed = Math.max(0, Math.round((dto.upload - prev.upload) / elapsedSec));
    downloadSpeed = Math.max(0, Math.round((dto.download - prev.download) / elapsedSec));
  }

  const hostTarget = meta.host.trim() || meta.destinationIP.trim();

  return {
    id: dto.id,
    metadata: meta,
    upload: dto.upload ?? 0,
    download: dto.download ?? 0,
    uploadSpeed,
    downloadSpeed,
    start: dto.start ?? "",
    startMs,
    chains,
    displayChains,
    chainText: displayChains.join(" → "),
    rule: dto.rule ?? "",
    rulePayload: dto.rulePayload ?? "",
    ruleText: formatRuleText(dto.rule ?? "", dto.rulePayload ?? ""),
    hostDisplay: formatHostPort(hostTarget, meta.destinationPort) || "--",
    destinationDisplay: formatHostPort(meta.destinationIP, meta.destinationPort),
    sourceDisplay: formatHostPort(meta.sourceIP, meta.sourcePort),
    processName: extractProcessName(meta.processPath),
    network: (meta.network || "").toUpperCase(),
    inboundType: meta.type || "",
    active: true
  };
}

@Injectable({
  providedIn: "root"
})
export class ConnectionsService {
  private readonly logger = getLogger("ConnectionsService");
  private readonly singboxService = inject(SingboxService);
  private readonly notificationProvider = inject(NotificationProvider);
  private readonly i18n = inject(I18nService);

  readonly connectionState = signal<ConnectionsViewState>("stopped");
  readonly activeConnections = signal<ConnectionRecord[]>([]);
  readonly closedConnections = signal<ConnectionRecord[]>([]);
  readonly downloadTotal = signal<number>(0);
  readonly uploadTotal = signal<number>(0);
  readonly downloadSpeed = signal<number>(0);
  readonly uploadSpeed = signal<number>(0);
  readonly memory = signal<number>(0);
  readonly speedHistory = signal<readonly TrafficSample[]>([]);
  readonly paused = signal<boolean>(false);
  readonly loading = signal<boolean>(false);
  readonly error = signal<string | null>(null);
  readonly closingIds = signal<ReadonlySet<string>>(new Set());
  readonly closingAll = signal<boolean>(false);
  readonly nowMs = signal<number>(Date.now());

  private effectiveStatus: "running" | "connecting" | "stopped" = "stopped";
  private activeConsumers = 0;
  private pollTimer: ReturnType<typeof setTimeout> | null = null;
  private fetchInFlight = false;
  private generation = 0;

  private lastSnapshotTimeMs: number | null = null;
  private lastDownloadTotal = 0;
  private lastUploadTotal = 0;
  private prevActiveById = new Map<string, ConnectionRecord>();

  constructor() {
    this.effectiveStatus = mapSingboxStatus(this.singboxService.currentStatus);
    if (this.effectiveStatus === "connecting") {
      this.connectionState.set("connecting");
    }

    this.singboxService.singboxStatusChanged$
      .pipe(map(mapSingboxStatus), distinctUntilChanged())
      .subscribe((status) => {
        this.effectiveStatus = status;
        switch (status) {
          case "running":
            this.resetTrackingState("connecting");
            if (this.activeConsumers > 0 && !this.paused()) {
              void this.fetchSnapshot({ retryOnStartup: true, showLoading: true });
            }
            break;
          case "connecting":
            this.resetTrackingState("connecting");
            break;
          default:
            this.resetTrackingState("stopped");
            break;
        }
      });
  }

  /**
   * Called by the Connections view when mounted. Returns a disposer to pause polling on destroy.
   */
  activate(): () => void {
    this.activeConsumers++;
    if (this.activeConsumers === 1 && this.effectiveStatus === "running" && !this.paused()) {
      this.lastSnapshotTimeMs = null;
      const shouldRetry = this.connectionState() !== "ready";
      void this.fetchSnapshot({ retryOnStartup: shouldRetry, showLoading: shouldRetry });
    }

    let released = false;
    return () => {
      if (released) return;
      released = true;
      this.activeConsumers = Math.max(0, this.activeConsumers - 1);
      if (this.activeConsumers === 0) {
        this.clearPollTimer();
        this.downloadSpeed.set(0);
        this.uploadSpeed.set(0);
        this.lastSnapshotTimeMs = null;
      }
    };
  }

  togglePause(): void {
    this.setPaused(!this.paused());
  }

  setPaused(next: boolean): void {
    if (this.paused() === next) return;
    this.paused.set(next);
    if (next) {
      this.clearPollTimer();
      this.downloadSpeed.set(0);
      this.uploadSpeed.set(0);
      this.lastSnapshotTimeMs = null;
    } else if (this.activeConsumers > 0 && this.effectiveStatus === "running") {
      this.lastSnapshotTimeMs = null;
      void this.fetchSnapshot({ showLoading: false });
    }
  }

  async refresh(): Promise<void> {
    if (this.effectiveStatus !== "running") {
      this.resetTrackingState("stopped");
      return;
    }
    await this.fetchSnapshot({ retryOnStartup: false, showLoading: true, force: true });
  }

  clearClosed(): void {
    this.closedConnections.set([]);
  }

  async closeConnection(id: string): Promise<boolean> {
    if (!id || this.effectiveStatus !== "running" || this.closingIds().has(id)) {
      return false;
    }

    const gen = this.generation;
    this.setClosingId(id, true);
    try {
      await invoke<void>("close_connection", { id });
      if (gen !== this.generation) return false;

      const existing = this.prevActiveById.get(id);
      if (existing) {
        this.prevActiveById.delete(id);
        this.activeConnections.set(this.activeConnections().filter((item) => item.id !== id));
        this.prependClosed([this.markClosed(existing, Date.now())]);
      }

      if (!this.paused() && this.activeConsumers > 0) {
        void this.fetchSnapshot({ showLoading: false });
      }
      return true;
    } catch (err: unknown) {
      if (gen !== this.generation) return false;
      const message = err instanceof Error ? err.message : String(err);
      this.logger.warn("Failed to close connection:", id, message);
      await this.notificationProvider.notification(
        this.i18n.t("connections.notify.closeFailed"),
        message
      );
      return false;
    } finally {
      if (gen === this.generation) {
        this.setClosingId(id, false);
      }
    }
  }

  async closeConnections(ids: readonly string[]): Promise<number> {
    if (this.effectiveStatus !== "running") {
      return 0;
    }

    const closing = this.closingIds();
    const uniqueIds = [...new Set(ids.filter((id) => Boolean(id) && !closing.has(id)))];
    if (uniqueIds.length === 0) {
      return 0;
    }

    const gen = this.generation;
    const nextClosing = new Set(closing);
    for (const id of uniqueIds) {
      nextClosing.add(id);
    }
    this.closingIds.set(nextClosing);

    try {
      const results = await Promise.allSettled(
        uniqueIds.map((id) => invoke<void>("close_connection", { id }).then(() => id))
      );
      if (gen !== this.generation) return 0;

      const closedIds = new Set<string>();
      let firstError: string | null = null;
      for (const res of results) {
        if (res.status === "fulfilled") {
          closedIds.add(res.value);
        } else if (!firstError) {
          firstError = res.reason instanceof Error ? res.reason.message : String(res.reason);
        }
      }

      if (closedIds.size > 0) {
        const now = Date.now();
        const newlyClosed: ConnectionRecord[] = [];
        for (const id of closedIds) {
          const existing = this.prevActiveById.get(id);
          if (existing) {
            this.prevActiveById.delete(id);
            newlyClosed.push(this.markClosed(existing, now));
          }
        }
        this.activeConnections.set(
          this.activeConnections().filter((item) => !closedIds.has(item.id))
        );
        if (newlyClosed.length > 0) {
          this.prependClosed(newlyClosed);
        }

        if (!this.paused() && this.activeConsumers > 0) {
          void this.fetchSnapshot({ showLoading: false });
        }
      }

      if (firstError && closedIds.size === 0) {
        this.logger.warn("Failed to close grouped connections:", firstError);
        await this.notificationProvider.notification(
          this.i18n.t("connections.notify.closeFailed"),
          firstError
        );
      }

      return closedIds.size;
    } finally {
      if (gen === this.generation) {
        const restored = new Set(this.closingIds());
        for (const id of uniqueIds) {
          restored.delete(id);
        }
        this.closingIds.set(restored);
      }
    }
  }

  async closeAllConnections(): Promise<void> {
    if (this.effectiveStatus !== "running" || this.closingAll()) {
      return;
    }

    const gen = this.generation;
    this.closingAll.set(true);
    try {
      await invoke<void>("close_all_connections");
      if (gen !== this.generation) return;

      const now = Date.now();
      const previouslyActive = this.activeConnections();
      if (previouslyActive.length > 0) {
        this.prependClosed(previouslyActive.map((item) => this.markClosed(item, now)));
      }
      this.prevActiveById.clear();
      this.activeConnections.set([]);
      this.downloadSpeed.set(0);
      this.uploadSpeed.set(0);

      if (!this.paused() && this.activeConsumers > 0) {
        void this.fetchSnapshot({ showLoading: false });
      }
    } catch (err: unknown) {
      if (gen !== this.generation) return;
      const message = err instanceof Error ? err.message : String(err);
      this.logger.warn("Failed to close all connections:", message);
      await this.notificationProvider.notification(
        this.i18n.t("connections.notify.closeAllFailed"),
        message
      );
    } finally {
      if (gen === this.generation) {
        this.closingAll.set(false);
      }
    }
  }

  private resetTrackingState(nextState: ConnectionsViewState): void {
    this.generation++;
    this.clearPollTimer();
    this.fetchInFlight = false;
    this.lastSnapshotTimeMs = null;
    this.lastDownloadTotal = 0;
    this.lastUploadTotal = 0;
    this.prevActiveById.clear();

    this.activeConnections.set([]);
    this.closedConnections.set([]);
    this.downloadTotal.set(0);
    this.uploadTotal.set(0);
    this.downloadSpeed.set(0);
    this.uploadSpeed.set(0);
    this.memory.set(0);
    this.speedHistory.set([]);
    this.paused.set(false);
    this.loading.set(false);
    this.error.set(null);
    this.closingIds.set(new Set());
    this.closingAll.set(false);
    this.connectionState.set(nextState);
  }

  private clearPollTimer(): void {
    if (this.pollTimer !== null) {
      clearTimeout(this.pollTimer);
      this.pollTimer = null;
    }
  }

  private scheduleNextPoll(gen: number): void {
    this.clearPollTimer();
    if (
      gen !== this.generation ||
      this.activeConsumers === 0 ||
      this.effectiveStatus !== "running" ||
      this.paused()
    ) {
      return;
    }
    this.pollTimer = setTimeout(() => {
      this.pollTimer = null;
      void this.fetchSnapshot({ showLoading: false });
    }, POLL_INTERVAL_MS);
  }

  private async fetchSnapshot(options: {
    retryOnStartup?: boolean;
    showLoading?: boolean;
    force?: boolean;
  }): Promise<void> {
    if (this.effectiveStatus !== "running") {
      this.resetTrackingState("stopped");
      return;
    }
    if (this.fetchInFlight && !options.force) {
      return;
    }

    const gen = this.generation;
    const retryOnStartup = options.retryOnStartup ?? false;
    const maxAttempts = retryOnStartup ? STARTUP_RETRY_DELAYS_MS.length + 1 : 1;

    this.clearPollTimer();
    this.fetchInFlight = true;
    if (options.showLoading) {
      this.loading.set(true);
    }
    if (this.connectionState() === "stopped" || this.connectionState() === "connecting") {
      this.connectionState.set("connecting");
    }

    let lastError = "";
    try {
      for (let attempt = 0; attempt < maxAttempts; attempt++) {
        if (gen !== this.generation || this.effectiveStatus !== "running") {
          return;
        }
        if (attempt > 0) {
          await sleep(STARTUP_RETRY_DELAYS_MS[attempt - 1]);
          if (gen !== this.generation || this.effectiveStatus !== "running") {
            return;
          }
        }

        try {
          const snapshot = await invoke<ConnectionsSnapshotDto>("get_connections");
          if (gen !== this.generation) {
            return;
          }
          this.applySnapshot(snapshot);
          this.connectionState.set("ready");
          this.error.set(null);
          this.scheduleNextPoll(gen);
          return;
        } catch (err: unknown) {
          lastError = err instanceof Error ? err.message : String(err);
        }
      }

      if (gen !== this.generation) {
        return;
      }
      this.error.set(lastError);
      if (this.connectionState() !== "ready") {
        this.connectionState.set("error");
      } else {
        // Keep polling on transient errors if previously ready.
        this.scheduleNextPoll(gen);
      }
      this.logger.warn("Failed to fetch connections from Clash API:", lastError);
    } finally {
      if (gen === this.generation) {
        this.fetchInFlight = false;
        this.loading.set(false);
      }
    }
  }

  private applySnapshot(snapshot: ConnectionsSnapshotDto): void {
    const now = Date.now();
    this.nowMs.set(now);

    const elapsedSec =
      this.lastSnapshotTimeMs !== null ? Math.max(0.1, (now - this.lastSnapshotTimeMs) / 1000) : 0;

    const dlTotal = snapshot.downloadTotal ?? 0;
    const ulTotal = snapshot.uploadTotal ?? 0;
    const memory = snapshot.memory ?? 0;
    const countersReset =
      this.lastSnapshotTimeMs !== null &&
      (dlTotal < this.lastDownloadTotal || ulTotal < this.lastUploadTotal);

    let nextDownloadSpeed = 0;
    let nextUploadSpeed = 0;

    if (countersReset) {
      this.prevActiveById.clear();
      this.closedConnections.set([]);
      this.speedHistory.set([]);
    } else if (elapsedSec > 0) {
      nextDownloadSpeed = Math.max(0, Math.round((dlTotal - this.lastDownloadTotal) / elapsedSec));
      nextUploadSpeed = Math.max(0, Math.round((ulTotal - this.lastUploadTotal) / elapsedSec));
    }

    this.downloadSpeed.set(nextDownloadSpeed);
    this.uploadSpeed.set(nextUploadSpeed);
    this.memory.set(memory);

    if (elapsedSec > 0 && !countersReset) {
      const history = this.speedHistory();
      const nextHistory =
        history.length >= MAX_SPEED_HISTORY
          ? [...history.slice(history.length - MAX_SPEED_HISTORY + 1), { download: nextDownloadSpeed, upload: nextUploadSpeed, timestamp: now }]
          : [...history, { download: nextDownloadSpeed, upload: nextUploadSpeed, timestamp: now }];
      this.speedHistory.set(nextHistory);
    }

    this.downloadTotal.set(dlTotal);
    this.uploadTotal.set(ulTotal);
    this.lastDownloadTotal = dlTotal;
    this.lastUploadTotal = ulTotal;
    this.lastSnapshotTimeMs = now;

    const incoming = Array.isArray(snapshot.connections) ? snapshot.connections : [];
    const nextActiveMap = new Map<string, ConnectionRecord>();
    const nextActiveList: ConnectionRecord[] = [];

    for (const dto of incoming) {
      if (!dto?.id) continue;
      const prev = this.prevActiveById.get(dto.id);
      const record = buildConnectionRecord(dto, prev, elapsedSec);
      nextActiveMap.set(dto.id, record);
      nextActiveList.push(record);
    }

    if (!countersReset && this.prevActiveById.size > 0) {
      const newlyClosed: ConnectionRecord[] = [];
      for (const [id, prevRecord] of this.prevActiveById.entries()) {
        if (!nextActiveMap.has(id)) {
          newlyClosed.push(this.markClosed(prevRecord, now));
        }
      }
      if (newlyClosed.length > 0) {
        this.prependClosed(newlyClosed);
      }
    }

    this.prevActiveById = nextActiveMap;
    this.activeConnections.set(nextActiveList);
  }

  private markClosed(record: ConnectionRecord, closedAtMs: number): ConnectionRecord {
    return {
      ...record,
      active: false,
      uploadSpeed: 0,
      downloadSpeed: 0,
      closedAtMs
    };
  }

  private prependClosed(items: ConnectionRecord[]): void {
    if (items.length === 0) return;
    const merged = [...items, ...this.closedConnections()];
    const seen = new Set<string>();
    const deduped: ConnectionRecord[] = [];
    for (const item of merged) {
      if (seen.has(item.id)) continue;
      seen.add(item.id);
      deduped.push(item);
      if (deduped.length >= MAX_CLOSED_CONNECTIONS) break;
    }
    this.closedConnections.set(deduped);
  }

  private setClosingId(id: string, closing: boolean): void {
    const next = new Set(this.closingIds());
    if (closing) {
      next.add(id);
    } else {
      next.delete(id);
    }
    this.closingIds.set(next);
  }
}
