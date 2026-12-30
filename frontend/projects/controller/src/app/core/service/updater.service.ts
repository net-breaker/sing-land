import { Injectable, computed, inject, signal } from "@angular/core";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { openUrl } from "@tauri-apps/plugin-opener";
import { I18nService } from "../i18n/i18n.service";
import { getLogger } from "../infrastructure/logger.infrastructure";
import { ConfigManager } from "../manager/config.manager";
import { NotificationProvider } from "../provider/notification.provider";

export type UpdaterStatus =
  | "idle"
  | "checking"
  | "upToDate"
  | "available"
  | "downloading"
  | "ready"
  | "installing"
  | "error";

export interface AvailableUpdate {
  version: string;
  notes: string | null;
  pubDate: string | null;
  releaseUrl: string;
  canInAppInstall: boolean;
}

export interface UpdaterState {
  status: UpdaterStatus;
  currentVersion: string;
  available: AvailableUpdate | null;
  downloadedBytes: number;
  totalBytes: number | null;
  lastCheckedAt: number | null;
  error: string | null;
  isManual: boolean;
}

export interface UpdaterProgress {
  downloadedBytes: number;
  totalBytes: number | null;
}

export interface UpdaterSettings {
  autoCheck: boolean;
  autoDownload: boolean;
  includePrerelease: boolean;
  skippedVersion: string | null;
}

export const DEFAULT_UPDATER_SETTINGS: UpdaterSettings = {
  autoCheck: true,
  autoDownload: false,
  includePrerelease: false,
  skippedVersion: null
};

const GITHUB_RELEASES_URL = "https://github.com/net-breaker/sing-land/releases";

@Injectable({
  providedIn: "root"
})
export class UpdaterService {
  private readonly logger = getLogger("UpdaterService");
  private readonly configManager = inject(ConfigManager);
  private readonly notification = inject(NotificationProvider);
  private readonly i18n = inject(I18nService);

  readonly state = signal<UpdaterState>({
    status: "idle",
    currentVersion: this.configManager.version,
    available: null,
    downloadedBytes: 0,
    totalBytes: null,
    lastCheckedAt: null,
    error: null,
    isManual: false
  });

  readonly settings = signal<UpdaterSettings>({ ...DEFAULT_UPDATER_SETTINGS });
  readonly updatingSettings = signal(false);
  readonly savedFeedback = signal(false);
  readonly settingsError = signal<string | null>(null);
  readonly modalOpen = signal(false);

  readonly isChecking = computed(() => this.state().status === "checking");
  readonly isDownloading = computed(() => this.state().status === "downloading");
  readonly isInstalling = computed(() => this.state().status === "installing");
  readonly isReadyToInstall = computed(() => this.state().status === "ready");
  readonly isBusy = computed(
    () => this.isChecking() || this.isDownloading() || this.isInstalling()
  );

  readonly hasAvailableUpdate = computed(() => {
    const s = this.state();
    return (
      s.available !== null &&
      (s.status === "available" ||
        s.status === "downloading" ||
        s.status === "ready" ||
        s.status === "installing")
    );
  });

  readonly progressPercent = computed<number | null>(() => {
    const s = this.state();
    if (s.status === "ready" || s.status === "installing") {
      return 100;
    }
    if (!s.totalBytes || s.totalBytes <= 0) {
      return null;
    }
    return Math.min(100, Math.max(0, Math.round((s.downloadedBytes / s.totalBytes) * 100)));
  });

  private notifiedVersions = new Set<string>();
  private notifiedReadyVersions = new Set<string>();
  private savedTimer?: ReturnType<typeof setTimeout>;

  constructor() {
    void this.loadState();
    void this.loadSettings();
    void this.bindEvents();
  }

  async loadState(): Promise<UpdaterState> {
    try {
      const current = await invoke<UpdaterState>("get_updater_state");
      this.state.set(current);
      return current;
    } catch (err) {
      this.logger.error("Failed to load updater state:", err);
      return this.state();
    }
  }

  async loadSettings(): Promise<UpdaterSettings> {
    try {
      const current = await invoke<UpdaterSettings>("get_updater_settings");
      this.settings.set(current);
      return current;
    } catch (err) {
      this.logger.error("Failed to load updater settings:", err);
      return this.settings();
    }
  }

  async saveSettings(patch: Partial<UpdaterSettings>): Promise<UpdaterSettings> {
    if (this.updatingSettings()) {
      return this.settings();
    }

    const next: UpdaterSettings = {
      ...this.settings(),
      ...patch
    };
    if (!next.autoCheck) {
      next.autoDownload = false;
    }

    this.updatingSettings.set(true);
    this.clearFeedback();
    try {
      const saved = await invoke<UpdaterSettings>("save_updater_settings", {
        updaterSettings: next
      });
      this.settings.set(saved);
      this.showSavedFeedback();
      return saved;
    } catch (err) {
      const message = err instanceof Error ? err.message : String(err);
      this.logger.error("Failed to save updater settings:", message);
      this.settingsError.set(message);
      await this.notification.notification(
        this.i18n.t("settings.notify.updaterFailedTitle"),
        message
      );
      return this.settings();
    } finally {
      this.updatingSettings.set(false);
    }
  }

  async checkForUpdates(manual = true): Promise<UpdaterState> {
    try {
      const next = await invoke<UpdaterState>("check_for_updates", { manual });
      this.state.set(next);
      if (manual && (next.status === "available" || next.status === "ready")) {
        this.modalOpen.set(true);
      }
      return next;
    } catch (err) {
      const message = err instanceof Error ? err.message : String(err);
      this.logger.error("Failed to check for updates:", message);
      return this.state();
    }
  }

  async downloadUpdate(): Promise<void> {
    try {
      const next = await invoke<UpdaterState>("download_update");
      this.state.set(next);
    } catch (err) {
      const message = err instanceof Error ? err.message : String(err);
      this.logger.error("Failed to download update:", message);
    }
  }

  async installAndRestart(): Promise<void> {
    try {
      await invoke<void>("install_update_and_restart");
    } catch (err) {
      const message = err instanceof Error ? err.message : String(err);
      this.logger.error("Failed to install update:", message);
    }
  }

  async skipCurrentVersion(): Promise<void> {
    const version = this.state().available?.version;
    if (!version) {
      this.modalOpen.set(false);
      return;
    }

    try {
      const saved = await invoke<UpdaterSettings>("skip_update_version", { version });
      this.settings.set(saved);
      this.modalOpen.set(false);
    } catch (err) {
      const message = err instanceof Error ? err.message : String(err);
      this.logger.error("Failed to skip version:", message);
    }
  }

  openModal(): void {
    this.modalOpen.set(true);
  }

  closeModal(): void {
    if (!this.isInstalling()) {
      this.modalOpen.set(false);
    }
  }

  openReleasePage(): void {
    const url = this.state().available?.releaseUrl || GITHUB_RELEASES_URL;
    openUrl(url).catch(() => {
      window.open(url, "_blank", "noopener,noreferrer");
    });
  }

  clearFeedback(): void {
    this.settingsError.set(null);
    if (this.savedFeedback()) {
      this.savedFeedback.set(false);
      this.clearSavedTimer();
    }
  }

  private async bindEvents(): Promise<void> {
    try {
      await listen<UpdaterState>("updater://state", (event) => {
        const next = event.payload;
        if (!next) return;
        this.state.set(next);
        this.handleStateSideEffects(next);
      });

      await listen<UpdaterProgress>("updater://progress", (event) => {
        const progress = event.payload;
        if (!progress) return;
        this.state.update((current) => ({
          ...current,
          downloadedBytes: progress.downloadedBytes,
          totalBytes: progress.totalBytes ?? current.totalBytes
        }));
      });

      await listen<UpdaterSettings>("updater://settings-changed", (event) => {
        if (event.payload) {
          this.settings.set(event.payload);
        }
      });

      await listen<void>("updater://open-modal", () => {
        this.modalOpen.set(true);
      });
    } catch {
      // Ignore outside Tauri runtime
    }
  }

  private handleStateSideEffects(next: UpdaterState): void {
    const version = next.available?.version;
    if (!version) return;

    if (next.status === "available" && !next.isManual && !this.notifiedVersions.has(version)) {
      this.notifiedVersions.add(version);
      void this.notification.notification(
        this.i18n.t("updater.notify.availableTitle"),
        this.i18n.t("updater.notify.availableBody", { version })
      );
    } else if (
      next.status === "ready" &&
      !this.modalOpen() &&
      !this.notifiedReadyVersions.has(version)
    ) {
      this.notifiedReadyVersions.add(version);
      void this.notification.notification(
        this.i18n.t("updater.notify.readyTitle"),
        this.i18n.t("updater.notify.readyBody", { version })
      );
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

  private clearSavedTimer(): void {
    if (this.savedTimer !== undefined) {
      clearTimeout(this.savedTimer);
      this.savedTimer = undefined;
    }
  }
}
