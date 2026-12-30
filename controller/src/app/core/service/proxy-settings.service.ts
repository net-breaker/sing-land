import { Injectable, inject, signal } from "@angular/core";
import { invoke } from "@tauri-apps/api/core";
import { I18nService } from "../i18n/i18n.service";
import { getLogger } from "../infrastructure/logger.infrastructure";
import { NotificationProvider } from "../provider/notification.provider";
import { ProfilesService } from "./profiles.service";
import { SingboxService } from "./singbox.service";

export type TunStack = "mixed" | "system" | "gvisor";

export interface TunSettings {
  enabled: boolean;
  stack: TunStack;
  strictRoute: boolean;
  mtu: number;
}

export interface ProxySettings {
  port: number;
  allowLan: boolean;
  systemProxy: boolean;
  tun: TunSettings;
}

interface SaveProxySettingsResult {
  settings: ProxySettings;
  coreRestartRequired: boolean;
}

export const DEFAULT_PROXY_SETTINGS: ProxySettings = {
  port: 7890,
  allowLan: false,
  systemProxy: false,
  tun: {
    enabled: false,
    stack: "mixed",
    strictRoute: true,
    mtu: 9000
  }
};

export function cloneProxySettings(source: ProxySettings): ProxySettings {
  return {
    port: source.port,
    allowLan: source.allowLan,
    systemProxy: source.systemProxy,
    tun: {
      enabled: source.tun.enabled,
      stack: source.tun.stack,
      strictRoute: source.tun.strictRoute,
      mtu: source.tun.mtu
    }
  };
}

export function areProxySettingsEqual(a: ProxySettings, b: ProxySettings): boolean {
  return (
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
  readonly loaded = signal(false);
  readonly applying = signal(false);
  readonly savedFeedback = signal(false);
  readonly errorMessage = signal<string | null>(null);

  private pendingSettings: ProxySettings | null = null;
  private debounceTimer?: ReturnType<typeof setTimeout>;
  private savedTimer?: ReturnType<typeof setTimeout>;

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
    if (this.applying() || this.pendingSettings === null) {
      return;
    }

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
              const message = reloadErr instanceof Error ? reloadErr.message : String(reloadErr);
              this.logger.error("Failed to apply proxy settings to active profile:", message);
              if (message.startsWith("PRIVILEGE_REQUIRED:")) {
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
