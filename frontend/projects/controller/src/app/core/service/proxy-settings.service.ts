import { Injectable, computed, inject, signal } from "@angular/core";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { formatError, isPrivilegeRequiredError } from "../utils/error.util";
import { I18nService } from "../i18n/i18n.service";
import { getLogger } from "../infrastructure/logger.infrastructure";
import { NotificationProvider } from "../provider/notification.provider";
import { ProfilesService } from "./profiles.service";
import { SingboxService } from "./singbox.service";

export type ProxyMode = "rule" | "global" | "direct";
export type TunStack = "mixed" | "system" | "gvisor";

export const PROXY_MODES: readonly ProxyMode[] = ["rule", "global", "direct"];

export interface TunSettings {
  enabled: boolean;
  stack: TunStack;
  strictRoute: boolean;
  mtu: number;
}

export interface ProxySettings {
  mode: ProxyMode;
  port: number;
  allowLan: boolean;
  systemProxy: boolean;
  systemProxyBypass: string[];
  tun: TunSettings;
}

interface SaveProxySettingsResult {
  settings: ProxySettings;
  coreRestartRequired: boolean;
}

export const DEFAULT_PROXY_SETTINGS: ProxySettings = {
  mode: "rule",
  port: 7890,
  allowLan: false,
  systemProxy: false,
  systemProxyBypass: [],
  tun: {
    enabled: false,
    stack: "mixed",
    strictRoute: true,
    mtu: 9000
  }
};

function normalizeProxyMode(value: unknown): ProxyMode {
  if (typeof value === "string") {
    const lower = value.trim().toLowerCase();
    if (lower === "rule" || lower === "global" || lower === "direct") {
      return lower;
    }
  }
  return DEFAULT_PROXY_SETTINGS.mode;
}

function normalizeBypassList(value: unknown): string[] {
  if (!Array.isArray(value)) {
    return [];
  }
  return value.filter((item): item is string => typeof item === "string");
}

export function cloneProxySettings(source: ProxySettings): ProxySettings {
  return {
    mode: normalizeProxyMode(source.mode),
    port: source.port,
    allowLan: source.allowLan,
    systemProxy: source.systemProxy,
    systemProxyBypass: normalizeBypassList(source.systemProxyBypass),
    tun: {
      enabled: source.tun.enabled,
      stack: source.tun.stack,
      strictRoute: source.tun.strictRoute,
      mtu: source.tun.mtu
    }
  };
}

export function areProxySettingsEqual(a: ProxySettings, b: ProxySettings): boolean {
  const bypassA = a.systemProxyBypass ?? [];
  const bypassB = b.systemProxyBypass ?? [];
  if (bypassA.length !== bypassB.length) {
    return false;
  }
  for (let i = 0; i < bypassA.length; i++) {
    if (bypassA[i] !== bypassB[i]) {
      return false;
    }
  }
  return (
    a.mode === b.mode &&
    a.port === b.port &&
    a.allowLan === b.allowLan &&
    a.systemProxy === b.systemProxy &&
    a.tun.enabled === b.tun.enabled &&
    a.tun.stack === b.tun.stack &&
    a.tun.strictRoute === b.tun.strictRoute &&
    a.tun.mtu === b.tun.mtu
  );
}

@Injectable({
  providedIn: "root"
})
export class ProxySettingsService {
  private readonly logger = getLogger("ProxySettingsService");
  private readonly profilesService = inject(ProfilesService);
  private readonly singboxService = inject(SingboxService);
  private readonly notification = inject(NotificationProvider);
  private readonly i18n = inject(I18nService);

  readonly settings = signal<ProxySettings>(cloneProxySettings(DEFAULT_PROXY_SETTINGS));
  readonly mode = computed<ProxyMode>(() => this.settings().mode);
  readonly systemProxy = computed<boolean>(() => this.settings().systemProxy);
  readonly tunEnabled = computed<boolean>(() => this.settings().tun.enabled);
  readonly loaded = signal(false);
  readonly applying = signal(false);
  readonly switchingMode = signal(false);
  readonly togglingSystemProxy = signal(false);
  readonly savedFeedback = signal(false);
  readonly errorMessage = signal<string | null>(null);

  private pendingSettings: ProxySettings | null = null;
  private flushPromise: Promise<void> | null = null;
  private debounceTimer?: ReturnType<typeof setTimeout>;
  private savedTimer?: ReturnType<typeof setTimeout>;

  constructor() {
    void this.load();
    void this.listenSettingsChanged();
  }

  async load(): Promise<ProxySettings> {
    try {
      const current = await invoke<ProxySettings>("get_proxy_settings");
      const normalized = cloneProxySettings(current);
      this.settings.set(normalized);
      this.loaded.set(true);
      return normalized;
    } catch (err) {
      this.logger.error("Failed to load proxy settings:", err);
      return this.settings();
    }
  }

  async setMode(mode: ProxyMode, options?: { showFeedback?: boolean }): Promise<void> {
    if (this.switchingMode() || this.settings().mode === mode) {
      return;
    }

    this.switchingMode.set(true);
    try {
      const updated = await invoke<ProxySettings>("set_proxy_mode", { mode });
      const normalized = cloneProxySettings(updated);
      this.settings.set(normalized);
      this.loaded.set(true);
      if (this.pendingSettings) {
        this.pendingSettings = {
          ...this.pendingSettings,
          mode: normalized.mode
        };
      }
      if (options?.showFeedback) {
        this.errorMessage.set(null);
        this.showSavedFeedback();
      }
    } catch (err) {
      const message = err instanceof Error ? err.message : String(err);
      this.logger.error("Failed to switch proxy mode:", mode, message);
      await this.notification.notification(
        this.i18n.t("nodes.notify.modeSwitchFailed"),
        message
      );
    } finally {
      this.switchingMode.set(false);
    }
  }

  async setSystemProxy(
    enabled: boolean,
    options?: { showFeedback?: boolean }
  ): Promise<boolean> {
    if (this.togglingSystemProxy()) {
      return this.settings().systemProxy;
    }
    if (this.settings().systemProxy === enabled) {
      return enabled;
    }

    this.togglingSystemProxy.set(true);
    try {
      const updated = await invoke<ProxySettings>("set_system_proxy", { enabled });
      const normalized = cloneProxySettings(updated);
      this.settings.set(normalized);
      this.loaded.set(true);
      if (this.pendingSettings) {
        this.pendingSettings = {
          ...this.pendingSettings,
          systemProxy: normalized.systemProxy
        };
      }
      if (options?.showFeedback) {
        this.errorMessage.set(null);
        this.showSavedFeedback();
      }
      return normalized.systemProxy;
    } catch (err) {
      const message = err instanceof Error ? err.message : String(err);
      this.logger.error("Failed to toggle system proxy:", enabled, message);
      await this.notification.notification(
        this.i18n.t("settings.notify.systemProxyFailedTitle"),
        message
      );
      return this.settings().systemProxy;
    } finally {
      this.togglingSystemProxy.set(false);
    }
  }

  async setTunEnabled(enabled: boolean): Promise<boolean> {
    const base = this.pendingSettings ?? this.settings();
    if (base.tun.enabled === enabled && this.pendingSettings === null) {
      return enabled;
    }

    const next = cloneProxySettings(base);
    next.tun.enabled = enabled;
    this.scheduleApply(next, 0);
    await this.flushPending();
    return this.settings().tun.enabled;
  }

  private async listenSettingsChanged(): Promise<void> {
    try {
      await listen<ProxySettings>("proxy://settings-changed", (event) => {
        if (event.payload) {
          this.settings.set(cloneProxySettings(event.payload));
          this.loaded.set(true);
        }
      });
    } catch {
      // Ignore outside Tauri runtime
    }
  }

  scheduleApply(next: ProxySettings, debounceMs = 400): void {
    this.pendingSettings = cloneProxySettings(next);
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

  private async runFlushLoop(): Promise<void> {
    this.applying.set(true);
    let anyApplied = false;
    let lastError: string | null = null;

    try {
      while (this.pendingSettings !== null) {
        const target = this.pendingSettings;
        this.pendingSettings = null;

        if (areProxySettingsEqual(target, this.settings())) {
          continue;
        }

        lastError = null;
        try {
          const result = await invoke<SaveProxySettingsResult>("save_proxy_settings", {
            proxySettings: target
          });
          this.settings.set(cloneProxySettings(result.settings));
          this.loaded.set(true);
          anyApplied = true;

          if (result.coreRestartRequired && this.profilesService.selectedProfile) {
            try {
              await this.singboxService.reloadActiveProfile();
            } catch (reloadErr) {
              const message = formatError(reloadErr);
              this.logger.error("Failed to apply proxy settings to active profile:", message);
              if (isPrivilegeRequiredError(reloadErr)) {
                lastError = this.i18n.t("profiles.notify.privilegeRequiredBody");
              } else {
                lastError = message;
                await this.notification.notification(
                  this.i18n.t("settings.notify.applyFailedTitle"),
                  message
                );
              }
            }
          }
        } catch (err) {
          const message = err instanceof Error ? err.message : String(err);
          this.logger.error("Failed to save proxy settings:", message);
          lastError = message;
          await this.notification.notification(this.i18n.t("settings.notify.saveFailedTitle"), message);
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

  clearFeedback(): void {
    this.errorMessage.set(null);
    if (this.savedFeedback()) {
      this.savedFeedback.set(false);
      this.clearSavedTimer();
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
