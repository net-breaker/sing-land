import { Injectable, inject, signal } from "@angular/core";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { I18nService } from "../i18n/i18n.service";
import { getLogger } from "../infrastructure/logger.infrastructure";
import { NotificationProvider } from "../provider/notification.provider";

@Injectable({
  providedIn: "root"
})
export class AutostartService {
  private readonly logger = getLogger("AutostartService");
  private readonly notification = inject(NotificationProvider);
  private readonly i18n = inject(I18nService);

  readonly enabled = signal(false);
  readonly loaded = signal(false);
  readonly updating = signal(false);
  readonly savedFeedback = signal(false);
  readonly errorMessage = signal<string | null>(null);

  private savedTimer?: ReturnType<typeof setTimeout>;

  constructor() {
    void this.load();
    void this.listenAutostartChanged();
  }

  async load(): Promise<boolean> {
    try {
      const state = await invoke<boolean>("get_autostart");
      this.enabled.set(Boolean(state));
      this.loaded.set(true);
      return Boolean(state);
    } catch (err) {
      this.logger.error("Failed to load autostart setting:", err);
      return this.enabled();
    }
  }

  async setEnabled(next: boolean): Promise<boolean> {
    if (this.updating()) {
      return this.enabled();
    }

    this.updating.set(true);
    this.clearFeedback();
    try {
      const applied = await invoke<boolean>("set_autostart", { enabled: next });
      const normalized = Boolean(applied);
      this.enabled.set(normalized);
      this.loaded.set(true);
      this.showSavedFeedback();
      return normalized;
    } catch (err) {
      const message = err instanceof Error ? err.message : String(err);
      this.logger.error("Failed to update autostart setting:", message);
      this.errorMessage.set(message);
      await this.notification.notification(
        this.i18n.t("settings.notify.autostartFailedTitle"),
        message
      );
      return this.enabled();
    } finally {
      this.updating.set(false);
    }
  }

  clearFeedback(): void {
    this.errorMessage.set(null);
    if (this.savedFeedback()) {
      this.savedFeedback.set(false);
      this.clearSavedTimer();
    }
  }

  private async listenAutostartChanged(): Promise<void> {
    try {
      await listen<boolean>("app://autostart-changed", (event) => {
        if (typeof event.payload === "boolean") {
          this.enabled.set(event.payload);
          this.loaded.set(true);
        }
      });
    } catch {
      // Ignore outside Tauri runtime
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
