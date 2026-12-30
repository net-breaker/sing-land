import { ChangeDetectionStrategy, Component, computed, inject, input, signal } from "@angular/core";
import { toSignal } from "@angular/core/rxjs-interop";
import { firstValueFrom, timer } from "rxjs";
import { NotificationProvider } from "src/app/core/provider/notification.provider";
import { FileProfile, Profile, ProfilesService, RemoteProfile } from "src/app/core/service/profiles.service";
import { DurationTimePipe } from "src/app/pipe/duration-time.pipe";

@Component({
  selector: "app-profiles-item",
  imports: [DurationTimePipe],
  templateUrl: "./profiles-item.component.html",
  styleUrls: ["./profiles-item.component.less"],
  changeDetection: ChangeDetectionStrategy.OnPush
})
export class ProfilesItemComponent {
  private readonly profilesService = inject(ProfilesService);
  private readonly notificationProvider = inject(NotificationProvider);

  readonly profile = input<Profile>();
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

  readonly type = computed<string>(() => {
    const file = this.fileProfile();
    if (file) {
      return file.subscribeUrl === undefined ? "local file" : "remote file";
    }
    if (this.remoteProfile()) {
      return "remote connection";
    }
    return "unknown";
  });

  async selectProfile(): Promise<void> {
    const current = this.profile();
    if (!current || this.selected() || this.loadding()) return;
    try {
      this.selecting.set(true);
      // for ui animation
      await firstValueFrom(timer(1000));
      await this.profilesService.selectProfile(current.id);
    } catch (e: any) {
      this.notificationProvider.notification("Change profile failed", e?.message ?? String(e));
    } finally {
      this.selecting.set(false);
    }
  }
}
