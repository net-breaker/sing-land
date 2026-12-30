import { ChangeDetectionStrategy, Component, computed, inject, input, output, signal } from "@angular/core";
import { toSignal } from "@angular/core/rxjs-interop";
import { firstValueFrom, timer } from "rxjs";
import { I18nService } from "src/app/core/i18n/i18n.service";
import { TranslatePipe } from "src/app/core/i18n/translate.pipe";
import { NotificationProvider } from "src/app/core/provider/notification.provider";
import { FileProfile, Profile, ProfilesService, RemoteProfile } from "src/app/core/service/profiles.service";
import { DurationTimePipe } from "src/app/pipe/duration-time.pipe";
import { UiIconComponent, UiIconName } from "src/app/shared/ui/ui-icon.component";

@Component({
  selector: "app-profiles-item",
  imports: [DurationTimePipe, UiIconComponent, TranslatePipe],
  templateUrl: "./profiles-item.component.html",
  styleUrls: ["./profiles-item.component.less"],
  changeDetection: ChangeDetectionStrategy.OnPush
})
export class ProfilesItemComponent {
  private readonly profilesService = inject(ProfilesService);
  private readonly notificationProvider = inject(NotificationProvider);
  private readonly i18n = inject(I18nService);

  readonly profile = input<Profile>();
  readonly openMenu = output<MouseEvent>();

  private readonly selectedProfile = toSignal(this.profilesService.profileSelectedChanged$);
  private readonly syncStatus = toSignal(this.profilesService.profileSyncStatus$);
  private readonly selecting = signal(false);

  readonly selected = computed<boolean>(() => {
    const selected = this.selectedProfile();
    const current = this.profile();
    return selected !== undefined && current !== undefined && selected.id === current.id;
  });

  readonly loadding = computed<boolean>(() => {
    if (this.selecting()) return true;
    const status = this.syncStatus();
    const current = this.profile();
    return status !== undefined && current !== undefined && status.profileId === current.id && status.status === "synchronizing";
  });

  readonly fileProfile = computed<FileProfile | undefined>(() => {
    const current = this.profile();
    return current?.type === "file" ? (current as FileProfile) : undefined;
  });

  readonly remoteProfile = computed<RemoteProfile | undefined>(() => {
    const current = this.profile();
    return current?.type === "remote" ? (current as RemoteProfile) : undefined;
  });

  readonly typeLabel = computed<string>(() => {
    const file = this.fileProfile();
    if (file) {
      return file.subscribeUrl === undefined
        ? this.i18n.t("profiles.item.typeLocalFile")
        : this.i18n.t("profiles.item.typeRemoteFile");
    }
    if (this.remoteProfile()) {
      return this.i18n.t("profiles.item.typeRemoteConnection");
    }
    return this.i18n.t("common.unknown");
  });

  readonly iconName = computed<UiIconName>(() => {
    const file = this.fileProfile();
    if (file) {
      return file.subscribeUrl === undefined ? "file" : "globe";
    }
    return "server";
  });

  readonly timestamp = computed<number>(() => {
    const current = this.profile();
    if (!current) return 0;
    return current.updateTimestamp ? current.updateTimestamp : current.createTimestamp;
  });

  onMenuTrigger(event: MouseEvent): void {
    event.stopPropagation();
    this.openMenu.emit(event);
  }

  async selectProfile(): Promise<void> {
    const current = this.profile();
    if (!current || this.selected() || this.loadding()) return;
    try {
      this.selecting.set(true);
      // for ui animation
      await firstValueFrom(timer(1000));
      await this.profilesService.selectProfile(current.id);
    } catch (e: any) {
      this.notificationProvider.notification(this.i18n.t("profiles.notify.changeFailed"), e?.message ?? String(e));
    } finally {
      this.selecting.set(false);
    }
  }
}
