import { ChangeDetectionStrategy, Component, DestroyRef, computed, inject, signal } from "@angular/core";
import { takeUntilDestroyed, toSignal } from "@angular/core/rxjs-interop";
import { Router, RouterLink, RouterLinkActive, RouterOutlet } from "@angular/router";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { I18nService } from "./core/i18n/i18n.service";
import { formatError, isPrivilegeRequiredError } from "./core/utils/error.util";
import { TranslatePipe } from "./core/i18n/translate.pipe";
import { SingboxStatus } from "./core/infrastructure/singbox.infrastructure";
import { ConfigManager } from "./core/manager/config.manager";
import { NotificationProvider } from "./core/provider/notification.provider";
import { NodesService } from "./core/service/nodes.service";
import { ProfilesService, SubscriptionFormat } from "./core/service/profiles.service";
import { SingboxService } from "./core/service/singbox.service";
import { UpdaterService } from "./core/service/updater.service";
import { UiIconComponent } from "./shared/ui/ui-icon.component";
import { UiTooltipDirective } from "@singland/shared";
import { UpdateModalComponent } from "./shared/update-modal/update-modal.component";
import {
  SubscriptionModalComponent,
  SubscriptionModalResult
} from "./shared/subscription-modal/subscription-modal.component";

interface DeepLinkImportPayload {
  url: string;
  name?: string | null;
  rawUri: string;
  preferredFormat?: SubscriptionFormat | null;
}

@Component({
  selector: "app-root",
  imports: [
    RouterLink,
    RouterLinkActive,
    RouterOutlet,
    UiIconComponent,
    UiTooltipDirective,
    UpdateModalComponent,
    SubscriptionModalComponent,
    TranslatePipe
  ],
  templateUrl: "./app.component.html",
  styleUrls: ["./app.component.less"],
  changeDetection: ChangeDetectionStrategy.OnPush
})
export class AppComponent {
  private readonly destroyRef = inject(DestroyRef);
  private readonly router = inject(Router);
  private readonly singboxService = inject(SingboxService);
  private readonly profilesService = inject(ProfilesService);
  private readonly notificationProvider = inject(NotificationProvider);
  private readonly i18n = inject(I18nService);
  readonly updaterService = inject(UpdaterService);

  readonly platform: string;
  readonly version: string;
  readonly status = signal<SingboxStatus>("stopped");
  readonly maximized = signal(false);
  readonly draggingFile = signal(false);

  private readonly deepLinkQueue = signal<DeepLinkImportPayload[]>([]);
  readonly currentDeepLink = computed<DeepLinkImportPayload | null>(
    () => this.deepLinkQueue()[0] ?? null
  );
  readonly deepLinkSubmitting = signal(false);
  readonly deepLinkError = signal<string | null>(null);

  private readonly toggling = signal(false);
  private readonly restarting = signal(false);
  private readonly pendingTarget = signal<boolean | null>(null);
  private readonly profiles = toSignal(this.profilesService.profiles$, {
    initialValue: this.profilesService.getProfiles()
  });
  private readonly selectedProfileEvent = toSignal(this.profilesService.profileSelectedChanged$, {
    initialValue: this.profilesService.selectedProfile
  });

  readonly selectedProfile = computed(() => {
    const selected = this.selectedProfileEvent();
    if (!selected) return undefined;
    return this.profiles().find((profile) => profile.id === selected.id) ?? selected;
  });

  readonly singboxBusy = computed(() => {
    const s = this.status();
    return (
      this.toggling() ||
      this.restarting() ||
      s === "starting" ||
      s === "installing" ||
      s === "restarting" ||
      s === "stopping"
    );
  });

  readonly canRestart = computed(() => this.status() === "running" && !this.singboxBusy());

  readonly statusTone = computed<"good" | "info" | "muted">(() => {
    if (this.singboxBusy()) return "info";
    return this.status() === "running" ? "good" : "muted";
  });

  readonly statusLabel = computed<string>(() => {
    const s = this.status();
    if (this.restarting() || s === "restarting") {
      return this.i18n.t("home.status.restarting");
    }
    if (s === "starting" || s === "installing") {
      return this.i18n.t("home.status.starting");
    }
    if (s === "stopping") {
      return this.i18n.t("home.status.stopping");
    }
    if (this.toggling()) {
      return this.i18n.t(this.pendingTarget() ? "home.status.starting" : "home.status.stopping");
    }
    if (s === "running") {
      return this.i18n.t("home.status.running");
    }
    return this.i18n.t("home.status.stopped");
  });

  readonly switchChecked = computed(() => {
    const pending = this.pendingTarget();
    if (pending !== null) {
      return pending;
    }
    const s = this.status();
    return (
      this.restarting() ||
      s === "running" ||
      s === "starting" ||
      s === "installing" ||
      s === "restarting"
    );
  });

  readonly switchDisabled = computed(() => {
    return this.singboxBusy() || (!this.switchChecked() && !this.selectedProfile());
  });

  readonly switchTooltip = computed(() => {
    if (!this.switchChecked() && !this.selectedProfile()) {
      return this.i18n.t("nav.singboxNoProfile");
    }
    return this.i18n.t(this.switchChecked() ? "nav.singboxStop" : "nav.singboxStart");
  });

  constructor(configManager: ConfigManager, _nodesService: NodesService) {
    this.platform = configManager.platform;
    this.version = configManager.version;
    this.status.set(this.singboxService.currentStatus);

    this.singboxService.singboxStatusChanged$
      .pipe(takeUntilDestroyed())
      .subscribe({
        next: (status) => {
          this.status.set(status);
        }
      });

    void this.initWindowState();
    void this.initDeepLinks();
    void this.initExternalNavigation();
    void this.initDragDrop();
  }

  private async initExternalNavigation(): Promise<void> {
    try {
      const unlisten = await listen<string>("app://navigate", (event) => {
        if (typeof event.payload === "string" && event.payload.startsWith("/")) {
          void this.router.navigateByUrl(event.payload);
        }
      });
      this.destroyRef.onDestroy(() => {
        unlisten();
      });
    } catch {
      // Ignore outside Tauri runtime
    }
  }

  private async initDragDrop(): Promise<void> {
    try {
      const unlisten = await getCurrentWebview().onDragDropEvent((event) => {
        if (event.payload.type === "enter" || event.payload.type === "over") {
          this.draggingFile.set(true);
        } else if (event.payload.type === "drop") {
          this.draggingFile.set(false);
          const droppedPaths = [...event.payload.paths];
          if (droppedPaths.length > 0) {
            setTimeout(() => {
              void this.profilesService.addProfileFiles(droppedPaths);
            }, 0);
          }
        } else {
          this.draggingFile.set(false);
        }
      });
      this.destroyRef.onDestroy(() => {
        unlisten();
      });
    } catch {
      // Ignore outside Tauri webview
    }
  }

  async onRestartSingbox(): Promise<void> {
    if (!this.canRestart()) return;
    this.restarting.set(true);
    try {
      await this.singboxService.restart();
    } catch (err: unknown) {
      const message = formatError(err);
      if (!isPrivilegeRequiredError(err)) {
        await this.notificationProvider.notification(
          this.i18n.t("nav.singboxRestartFailed"),
          message
        );
      }
    } finally {
      this.restarting.set(false);
    }
  }

  async onToggleSingbox(event: Event): Promise<void> {
    const input = event.target as HTMLInputElement;
    const targetOn = input.checked;
    if (this.singboxBusy()) {
      input.checked = this.switchChecked();
      return;
    }

    this.pendingTarget.set(targetOn);
    this.toggling.set(true);
    try {
      if (targetOn) {
        await this.singboxService.start();
      } else {
        await this.singboxService.stop();
      }
    } catch (err: unknown) {
      const message = formatError(err);
      if (message === "NO_PROFILE_SELECTED") {
        await this.notificationProvider.notification(
          this.i18n.t("nav.singboxStartFailed"),
          this.i18n.t("nav.singboxNoProfile")
        );
      } else if (!isPrivilegeRequiredError(err)) {
        await this.notificationProvider.notification(
          this.i18n.t(targetOn ? "nav.singboxStartFailed" : "nav.singboxStopFailed"),
          message
        );
      }
    } finally {
      this.pendingTarget.set(null);
      this.toggling.set(false);
      input.checked = this.switchChecked();
    }
  }

  async minimizeWindow(): Promise<void> {
    try {
      await getCurrentWindow().minimize();
    } catch {
      // Ignore outside Tauri runtime
    }
  }

  async toggleMaximizeWindow(): Promise<void> {
    try {
      const win = getCurrentWindow();
      await win.toggleMaximize();
      this.maximized.set(await win.isMaximized());
    } catch {
      // Ignore outside Tauri runtime
    }
  }

  async closeWindow(): Promise<void> {
    try {
      await getCurrentWindow().close();
    } catch {
      // Ignore outside Tauri runtime
    }
  }

  private async initDeepLinks(): Promise<void> {
    try {
      const unlisten = await listen<DeepLinkImportPayload>(
        "deep-link://import-subscription",
        (event) => {
          this.enqueueDeepLink(event.payload);
        }
      );
      this.destroyRef.onDestroy(() => {
        unlisten();
      });

      const pending = await invoke<DeepLinkImportPayload[]>("take_pending_deep_links");
      for (const item of pending) {
        this.enqueueDeepLink(item);
      }
    } catch {
      // Ignore outside Tauri runtime
    }
  }

  private enqueueDeepLink(payload: DeepLinkImportPayload): void {
    if (!payload?.url) return;
    this.deepLinkQueue.update((queue) => [...queue, payload]);
  }

  onDeepLinkCancelled(): void {
    if (this.deepLinkSubmitting()) return;
    this.deepLinkError.set(null);
    this.deepLinkQueue.update((queue) => queue.slice(1));
  }

  async onDeepLinkSubmitted(result: SubscriptionModalResult): Promise<void> {
    this.deepLinkSubmitting.set(true);
    this.deepLinkError.set(null);
    try {
      const preferredFormat = this.currentDeepLink()?.preferredFormat ?? "auto";
      const created = await this.profilesService.addRemoteProfile({
        url: result.url,
        name: result.name || undefined,
        format: preferredFormat,
        autoUpdate: result.autoUpdate,
        updateIntervalHours: result.updateIntervalHours
      });
      this.deepLinkQueue.update((queue) => queue.slice(1));
      const warningsCount = created.lastConversionWarnings?.length ?? 0;
      const body =
        created.sourceFormat === "clash" && warningsCount > 0
          ? this.i18n.t("profiles.notify.clashConvertedWithWarnings", {
              name: created.name,
              count: warningsCount
            })
          : created.name;
      await this.notificationProvider.notification(
        this.i18n.t("profiles.subscription.importSuccessTitle"),
        body
      );
    } catch (err: unknown) {
      this.deepLinkError.set(err instanceof Error ? err.message : String(err));
    } finally {
      this.deepLinkSubmitting.set(false);
    }
  }

  private async initWindowState(): Promise<void> {
    try {
      const win = getCurrentWindow();
      this.maximized.set(await win.isMaximized());
      const unlisten = await win.onResized(async () => {
        try {
          this.maximized.set(await win.isMaximized());
        } catch {
          // Ignore resize query errors during teardown
        }
      });
      this.destroyRef.onDestroy(() => {
        unlisten();
      });
    } catch {
      // Ignore outside Tauri runtime
    }
  }
}
