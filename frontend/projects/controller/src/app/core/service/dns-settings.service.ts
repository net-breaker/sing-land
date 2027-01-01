import { Injectable, inject, signal } from "@angular/core";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { I18nService } from "../i18n/i18n.service";
import { getLogger } from "../infrastructure/logger.infrastructure";
import { NotificationProvider } from "../provider/notification.provider";
import { ProfilesService } from "./profiles.service";
import { SingboxService } from "./singbox.service";

export type FakeipMode = "profile" | "enabled" | "disabled";

export const FAKEIP_MODES: readonly FakeipMode[] = ["profile", "enabled", "disabled"];

export interface DnsUpstreamPreset {
  readonly label: string;
  readonly value: string;
}

export const REMOTE_DNS_PRESETS: readonly DnsUpstreamPreset[] = [
  { label: "Cloudflare DoH", value: "https://1.1.1.1/dns-query" },
  { label: "Google DoH", value: "https://dns.google/dns-query" },
  { label: "Quad9 DoH", value: "https://dns.quad9.net/dns-query" },
  { label: "Cloudflare DoT", value: "tls://1.1.1.1:853" },
  { label: "Google DoT", value: "tls://8.8.8.8:853" }
];

export const DIRECT_DNS_PRESETS: readonly DnsUpstreamPreset[] = [
  { label: "AliDNS DoH", value: "https://dns.alidns.com/dns-query" },
  { label: "DNSPod DoH", value: "https://doh.pub/dns-query" },
  { label: "AliDNS DoT", value: "tls://223.5.5.5:853" }
];

export interface DnsSettings {
  disableIpv6: boolean;
  disableCache: boolean;
  fakeipMode: FakeipMode;
  customUpstreamEnabled: boolean;
  remoteServer: string;
  directServer: string;
}

export interface SaveDnsSettingsResult {
  settings: DnsSettings;
  coreRestartRequired: boolean;
}

export interface DnsServerSummary {
  tag: string;
  serverType: string;
  address: string;
  detour: string;
  role: string;
  overridden: boolean;
}

export interface FakeipStatus {
  enabled: boolean;
  serverTag: string;
  inet4Range: string;
  inet6Range: string;
  storeFakeip: boolean;
  canFlush: boolean;
}

export interface CacheFileStatus {
  enabled: boolean;
  path: string;
  exists: boolean;
  sizeBytes: number;
  modifiedMs: number | null;
  directExists: boolean;
  directSizeBytes: number;
  serviceExists: boolean;
  serviceSizeBytes: number;
  storeRdrc: boolean;
}

export interface DnsOverview {
  hasProfile: boolean;
  singboxStatus: string;
  activeBackend: string;
  effectiveStrategy: string;
  disableCache: boolean;
  finalServer: string;
  defaultDomainResolver: string;
  servers: DnsServerSummary[];
  fakeip: FakeipStatus;
  cacheFile: CacheFileStatus;
}

export interface ClearCacheResult {
  removedBytes: number;
  removedFiles: number;
  restarted: boolean;
}

export const DEFAULT_DNS_SETTINGS: DnsSettings = {
  disableIpv6: false,
  disableCache: false,
  fakeipMode: "profile",
  customUpstreamEnabled: false,
  remoteServer: "",
  directServer: ""
};

export const EMPTY_DNS_OVERVIEW: DnsOverview = {
  hasProfile: false,
  singboxStatus: "stopped",
  activeBackend: "none",
  effectiveStrategy: "",
  disableCache: false,
  finalServer: "",
  defaultDomainResolver: "",
  servers: [],
  fakeip: {
    enabled: false,
    serverTag: "",
    inet4Range: "",
    inet6Range: "",
    storeFakeip: false,
    canFlush: false
  },
  cacheFile: {
    enabled: false,
    path: "cache.db",
    exists: false,
    sizeBytes: 0,
    modifiedMs: null,
    directExists: false,
    directSizeBytes: 0,
    serviceExists: false,
    serviceSizeBytes: 0,
    storeRdrc: false
  }
};

function normalizeFakeipMode(value: unknown): FakeipMode {
  if (typeof value === "string") {
    const lower = value.trim().toLowerCase();
    if (lower === "profile" || lower === "enabled" || lower === "disabled") {
      return lower;
    }
  }
  return DEFAULT_DNS_SETTINGS.fakeipMode;
}

export function cloneDnsSettings(source: DnsSettings): DnsSettings {
  return {
    disableIpv6: Boolean(source.disableIpv6),
    disableCache: Boolean(source.disableCache),
    fakeipMode: normalizeFakeipMode(source.fakeipMode),
    customUpstreamEnabled: Boolean(source.customUpstreamEnabled),
    remoteServer: (source.remoteServer ?? "").trim(),
    directServer: (source.directServer ?? "").trim()
  };
}

export function areDnsSettingsEqual(a: DnsSettings, b: DnsSettings): boolean {
  return (
    a.disableIpv6 === b.disableIpv6 &&
    a.disableCache === b.disableCache &&
    a.fakeipMode === b.fakeipMode &&
    a.customUpstreamEnabled === b.customUpstreamEnabled &&
    a.remoteServer.trim() === b.remoteServer.trim() &&
    a.directServer.trim() === b.directServer.trim()
  );
}

/**
 * Validates a user-entered DNS upstream URL against sing-box 1.14 supported schemes:
 * `https://`, `h3://`, `tls://`, `quic://`, `udp://`, `tcp://`.
 */
export function isValidDnsUpstreamUrl(raw: string): boolean {
  const trimmed = raw.trim();
  if (!trimmed || /\s/.test(trimmed)) {
    return false;
  }

  const lower = trimmed.toLowerCase();
  let urlToParse: string;
  let supportsPath = false;

  if (lower.startsWith("https://")) {
    urlToParse = trimmed;
    supportsPath = true;
  } else if (lower.startsWith("h3://")) {
    urlToParse = `https://${trimmed.slice(5)}`;
    supportsPath = true;
  } else if (lower.startsWith("tls://")) {
    urlToParse = `https://${trimmed.slice(6)}`;
  } else if (lower.startsWith("quic://")) {
    urlToParse = `https://${trimmed.slice(7)}`;
  } else if (lower.startsWith("tcp://")) {
    urlToParse = `http://${trimmed.slice(6)}`;
  } else if (lower.startsWith("udp://")) {
    urlToParse = `http://${trimmed.slice(6)}`;
  } else {
    return false;
  }

  try {
    const parsed = new URL(urlToParse);
    if (parsed.username || parsed.password) {
      return false;
    }
    if (!parsed.hostname) {
      return false;
    }
    if (!supportsPath && parsed.pathname && parsed.pathname !== "/") {
      return false;
    }
    return true;
  } catch {
    return false;
  }
}

export function isDnsSettingsValid(settings: DnsSettings): boolean {
  if (!settings.customUpstreamEnabled) {
    return true;
  }
  const remote = settings.remoteServer.trim();
  const direct = settings.directServer.trim();
  if (!remote && !direct) {
    return false;
  }
  if (remote && !isValidDnsUpstreamUrl(remote)) {
    return false;
  }
  if (direct && !isValidDnsUpstreamUrl(direct)) {
    return false;
  }
  return true;
}

@Injectable({
  providedIn: "root"
})
export class DnsSettingsService {
  private readonly logger = getLogger("DnsSettingsService");
  private readonly profilesService = inject(ProfilesService);
  private readonly singboxService = inject(SingboxService);
  private readonly notification = inject(NotificationProvider);
  private readonly i18n = inject(I18nService);

  readonly settings = signal<DnsSettings>(cloneDnsSettings(DEFAULT_DNS_SETTINGS));
  readonly overview = signal<DnsOverview>(EMPTY_DNS_OVERVIEW);
  readonly loaded = signal(false);
  readonly loadingOverview = signal(false);
  readonly applying = signal(false);
  readonly flushingFakeip = signal(false);
  readonly clearingCache = signal(false);
  readonly savedFeedback = signal(false);
  readonly actionFeedback = signal<string | null>(null);
  readonly errorMessage = signal<string | null>(null);

  private pendingSettings: DnsSettings | null = null;
  private flushPromise: Promise<void> | null = null;
  private debounceTimer?: ReturnType<typeof setTimeout>;
  private savedTimer?: ReturnType<typeof setTimeout>;
  private actionFeedbackTimer?: ReturnType<typeof setTimeout>;

  constructor() {
    void this.load();
    void this.listenSettingsChanged();

    this.singboxService.singboxStatusChanged$.subscribe((status) => {
      if (status === "running" || status === "stopped") {
        void this.refreshOverview();
      }
    });

    this.profilesService.profileSelectedChanged$.subscribe(() => {
      void this.refreshOverview();
    });

    this.profilesService.profileHotReloaded$.subscribe(() => {
      void this.refreshOverview();
    });
  }

  async load(): Promise<DnsSettings> {
    try {
      const current = await invoke<DnsSettings>("get_dns_settings");
      const normalized = cloneDnsSettings(current);
      this.settings.set(normalized);
      this.loaded.set(true);
      return normalized;
    } catch (err) {
      this.logger.error("Failed to load DNS settings:", err);
      return this.settings();
    }
  }

  async refreshOverview(): Promise<DnsOverview> {
    this.loadingOverview.set(true);
    try {
      const profilePath = this.profilesService.selectedProfile?.path ?? null;
      const snapshot = await invoke<DnsOverview>("get_dns_overview", { profilePath });
      this.overview.set(snapshot);
      return snapshot;
    } catch (err) {
      this.logger.error("Failed to load DNS overview:", err);
      return this.overview();
    } finally {
      this.loadingOverview.set(false);
    }
  }

  scheduleApply(next: DnsSettings, debounceMs = 400): void {
    this.pendingSettings = cloneDnsSettings(next);
    this.clearFeedback();
    this.clearDebounceTimer();

    if (debounceMs <= 0) {
      void this.flushPending();
      return;
    }

    this.debounceTimer = setTimeout(() => {
      this.debounceTimer = undefined;
      void this.flushPending();
    }, debounceMs);
  }

  cancelPending(): void {
    this.clearDebounceTimer();
    this.pendingSettings = null;
  }

  async flushPending(): Promise<void> {
    this.clearDebounceTimer();
    if (this.flushPromise) {
      await this.flushPromise;
      if (this.pendingSettings === null) {
        return;
      }
    }
    if (this.pendingSettings === null) {
      return;
    }

    const promise = this.runFlushLoop();
    this.flushPromise = promise;
    try {
      await promise;
    } finally {
      if (this.flushPromise === promise) {
        this.flushPromise = null;
      }
    }
  }

  async flushFakeipCache(): Promise<boolean> {
    if (this.flushingFakeip() || this.clearingCache()) {
      return false;
    }

    this.flushingFakeip.set(true);
    this.errorMessage.set(null);
    try {
      await invoke("flush_fakeip_cache");
      this.showActionFeedback(this.i18n.t("settings.dns.feedback.fakeipFlushed"));
      void this.refreshOverview();
      return true;
    } catch (err) {
      const message = err instanceof Error ? err.message : String(err);
      this.logger.error("Failed to flush FakeIP cache:", message);
      this.errorMessage.set(message);
      await this.notification.notification(
        this.i18n.t("settings.dns.notify.flushFakeipFailedTitle"),
        message
      );
      return false;
    } finally {
      this.flushingFakeip.set(false);
    }
  }

  async clearCacheDb(): Promise<ClearCacheResult | null> {
    if (this.clearingCache()) {
      return null;
    }

    this.clearingCache.set(true);
    this.errorMessage.set(null);
    try {
      const profilePath = this.profilesService.selectedProfile?.path ?? null;
      const result = await invoke<ClearCacheResult>("clear_cache_db", { profilePath });
      const msgKey = result.restarted
        ? "settings.dns.feedback.cacheClearedRestarted"
        : "settings.dns.feedback.cacheCleared";
      this.showActionFeedback(this.i18n.t(msgKey));
      await this.refreshOverview();
      return result;
    } catch (err) {
      const message = err instanceof Error ? err.message : String(err);
      this.logger.error("Failed to clear cache.db:", message);
      this.errorMessage.set(message);
      await this.notification.notification(
        this.i18n.t("settings.dns.notify.clearCacheFailedTitle"),
        message
      );
      return null;
    } finally {
      this.clearingCache.set(false);
    }
  }

  clearFeedback(): void {
    this.errorMessage.set(null);
    if (this.savedFeedback()) {
      this.savedFeedback.set(false);
      this.clearSavedTimer();
    }
  }

  private async listenSettingsChanged(): Promise<void> {
    try {
      await listen<DnsSettings>("dns://settings-changed", (event) => {
        if (event.payload) {
          this.settings.set(cloneDnsSettings(event.payload));
          this.loaded.set(true);
          void this.refreshOverview();
        }
      });
      await listen("custom-hosts://updated", () => {
        void this.refreshOverview();
      });
    } catch {
      // Ignore outside Tauri runtime
    }
  }

  private async runFlushLoop(): Promise<void> {
    this.applying.set(true);
    let anyApplied = false;
    let lastError: string | null = null;

    try {
      while (this.pendingSettings !== null) {
        const target = this.pendingSettings;
        this.pendingSettings = null;

        if (areDnsSettingsEqual(target, this.settings())) {
          continue;
        }

        lastError = null;
        try {
          const result = await invoke<SaveDnsSettingsResult>("save_dns_settings", {
            dnsSettings: target
          });
          this.settings.set(cloneDnsSettings(result.settings));
          this.loaded.set(true);
          anyApplied = true;

          if (result.coreRestartRequired && this.profilesService.selectedProfile) {
            try {
              await this.singboxService.reloadActiveProfile();
            } catch (reloadErr) {
              const message = reloadErr instanceof Error ? reloadErr.message : String(reloadErr);
              this.logger.error("Failed to apply DNS settings to active profile:", message);
              lastError = message;
              await this.notification.notification(
                this.i18n.t("settings.notify.applyFailedTitle"),
                message
              );
            }
          }

          await this.refreshOverview();
        } catch (err) {
          const message = err instanceof Error ? err.message : String(err);
          this.logger.error("Failed to save DNS settings:", message);
          lastError = message;
          await this.notification.notification(
            this.i18n.t("settings.notify.saveFailedTitle"),
            message
          );
        }
      }
    } finally {
      this.applying.set(false);
    }

    if (lastError) {
      this.errorMessage.set(lastError);
    } else if (anyApplied) {
      this.showSavedFeedback();
    }
  }

  private showSavedFeedback(): void {
    this.savedFeedback.set(true);
    this.clearSavedTimer();
    this.savedTimer = setTimeout(() => {
      this.savedFeedback.set(false);
      this.savedTimer = undefined;
    }, 2200);
  }

  private showActionFeedback(message: string): void {
    this.actionFeedback.set(message);
    if (this.actionFeedbackTimer !== undefined) {
      clearTimeout(this.actionFeedbackTimer);
    }
    this.actionFeedbackTimer = setTimeout(() => {
      this.actionFeedback.set(null);
      this.actionFeedbackTimer = undefined;
    }, 3200);
  }

  private clearDebounceTimer(): void {
    if (this.debounceTimer !== undefined) {
      clearTimeout(this.debounceTimer);
      this.debounceTimer = undefined;
    }
  }

  private clearSavedTimer(): void {
    if (this.savedTimer !== undefined) {
      clearTimeout(this.savedTimer);
      this.savedTimer = undefined;
    }
  }
}
