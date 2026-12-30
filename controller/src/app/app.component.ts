import { ChangeDetectionStrategy, Component, DestroyRef, computed, inject, signal } from "@angular/core";
import { takeUntilDestroyed, toSignal } from "@angular/core/rxjs-interop";
import { RouterLink, RouterLinkActive, RouterOutlet } from "@angular/router";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { I18nService } from "./core/i18n/i18n.service";
import { TranslatePipe } from "./core/i18n/translate.pipe";
import { SingboxStatus } from "./core/infrastructure/singbox.infrastructure";
import { ConfigManager } from "./core/manager/config.manager";
import { NotificationProvider } from "./core/provider/notification.provider";
import { NodesService } from "./core/service/nodes.service";
import { ProfilesService } from "./core/service/profiles.service";
import { SingboxService } from "./core/service/singbox.service";
import { UpdaterService } from "./core/service/updater.service";
import { UiIconComponent } from "./shared/ui/ui-icon.component";
import { UiTooltipDirective } from "./shared/ui/ui-tooltip.directive";
import { UpdateModalComponent } from "./shared/update-modal/update-modal.component";

@Component({
  selector: "app-root",
  imports: [
    RouterLink,
    RouterLinkActive,
    RouterOutlet,
    UiIconComponent,
    UiTooltipDirective,
    UpdateModalComponent,
    TranslatePipe
  ],
  templateUrl: "./app.component.html",
  styleUrls: ["./app.component.less"],
  changeDetection: ChangeDetectionStrategy.OnPush
})
export class AppComponent {
  private readonly destroyRef = inject(DestroyRef);
  private readonly singboxService = inject(SingboxService);
  private readonly profilesService = inject(ProfilesService);
  private readonly notificationProvider = inject(NotificationProvider);
  private readonly i18n = inject(I18nService);
  readonly updaterService = inject(UpdaterService);

  readonly platform: string;
  readonly version: string;
  readonly status = signal<SingboxStatus>("stopped");
  readonly maximized = signal(false);

  private readonly toggling = signal(false);
  private readonly pendingTarget = signal<boolean | null>(null);
  private readonly selectedProfile = toSignal(this.profilesService.profileSelectedChanged$, {
    initialValue: this.profilesService.selectedProfile
  });

  readonly singboxBusy = computed(() => {
    const s = this.status();
    return this.toggling() || s === "starting" || s === "installing" || s === "stopping";
  });

  readonly switchChecked = computed(() => {
    const pending = this.pendingTarget();
    if (pending !== null) {
      return pending;
    }
    const s = this.status();
    return s === "running" || s === "starting" || s === "installing";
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
      const message = err instanceof Error ? err.message : String(err);
      if (message === "NO_PROFILE_SELECTED") {
        await this.notificationProvider.notification(
          this.i18n.t("nav.singboxStartFailed"),
          this.i18n.t("nav.singboxNoProfile")
        );
      } else if (!message.startsWith("PRIVILEGE_REQUIRED:")) {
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
