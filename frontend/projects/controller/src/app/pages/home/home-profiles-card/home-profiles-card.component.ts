import {
  ChangeDetectionStrategy,
  Component,
  ElementRef,
  computed,
  effect,
  inject,
  output,
  signal,
  viewChild
} from "@angular/core";
import { toSignal } from "@angular/core/rxjs-interop";
import { invoke } from "@tauri-apps/api/core";
import { I18nService } from "src/app/core/i18n/i18n.service";
import { TranslatePipe } from "src/app/core/i18n/translate.pipe";
import { NotificationProvider } from "src/app/core/provider/notification.provider";
import { Profile, ProfilesService } from "src/app/core/service/profiles.service";
import { DurationTimePipe } from "src/app/pipe/duration-time.pipe";
import { UiIconComponent } from "src/app/shared/ui/ui-icon.component";
import { UiModalComponent } from "src/app/shared/ui/ui-modal.component";
import {
  SubscriptionModalComponent,
  SubscriptionModalResult
} from "src/app/shared/subscription-modal/subscription-modal.component";
import { formatTrafficBytes } from "src/app/shared/utils/traffic-format.util";
import { UiTooltipDirective } from "@singland/shared";

@Component({
  selector: "app-home-profiles-card",
  imports: [
    DurationTimePipe,
    UiIconComponent,
    UiModalComponent,
    SubscriptionModalComponent,
    UiTooltipDirective,
    TranslatePipe
  ],
  templateUrl: "./home-profiles-card.component.html",
  styleUrls: ["./home-profiles-card.component.less"],
  changeDetection: ChangeDetectionStrategy.OnPush
})
export class HomeProfilesCardComponent {
  private readonly profilesService = inject(ProfilesService);
  private readonly notificationProvider = inject(NotificationProvider);
  private readonly i18n = inject(I18nService);
  private readonly renameInput = viewChild<ElementRef<HTMLInputElement>>("renameInput");

  readonly addProfile = output<void>();

  readonly profiles = toSignal(this.profilesService.profiles$, {
    initialValue: this.profilesService.getProfiles()
  });
  readonly selectedProfile = toSignal(this.profilesService.profileSelectedChanged$, {
    initialValue: this.profilesService.selectedProfile
  });

  readonly selectingId = signal<string | null>(null);
  readonly importingFiles = this.profilesService.importingFiles;
  readonly importingRemote = this.profilesService.importingRemote;
  readonly hasUpdatingSubscriptions = this.profilesService.hasUpdatingSubscriptions;

  readonly renameTarget = signal<Profile | null>(null);
  readonly renameValue = signal("");
  readonly renameTouched = signal(false);

  readonly renameError = computed<string | null>(() => {
    const target = this.renameTarget();
    if (!target) return null;
    const trimmed = this.renameValue().trim();
    if (!trimmed) return this.i18n.t("profiles.form.errorNameRequired");
    if (this.profilesService.existsName(trimmed, target.id)) {
      return this.i18n.t("profiles.form.errorNameExists");
    }
    return null;
  });

  readonly showRenameError = computed<boolean>(
    () => this.renameTouched() && this.renameError() !== null
  );

  readonly deleteTarget = signal<Profile | null>(null);
  readonly deleting = signal(false);

  readonly subscriptionModalOpen = signal(false);
  readonly subscriptionModalMode = signal<"create" | "edit">("create");
  readonly subscriptionEditTarget = signal<Profile | null>(null);
  readonly subscriptionSubmitting = signal(false);
  readonly subscriptionError = signal<string | null>(null);

  constructor() {
    effect(() => {
      const target = this.renameTarget();
      const input = this.renameInput()?.nativeElement;
      if (target && input) {
        requestAnimationFrame(() => {
          if (this.renameTarget()?.id === target.id) {
            input.focus();
            input.select();
          }
        });
      }
    });
  }

  isSelected(profile: Profile): boolean {
    return this.selectedProfile()?.id === profile.id;
  }

  profileTimestamp(profile: Profile): number {
    return profile.lastUpdatedAt ?? profile.updateTimestamp ?? profile.createTimestamp;
  }

  isUpdating(profile: Profile): boolean {
    return this.profilesService.isUpdating(profile.id);
  }

  subscriptionDomain(profile: Profile): string {
    const raw = profile.url?.trim();
    if (!raw) return "";
    try {
      return new URL(raw).hostname;
    } catch {
      return "";
    }
  }

  formatTrafficUsage(profile: Profile): string | null {
    const info = profile.subscriptionUserinfo;
    if (!info) return null;
    const used = (info.upload ?? 0) + (info.download ?? 0);
    if (info.total && info.total > 0) {
      return `${formatTrafficBytes(used)} / ${formatTrafficBytes(info.total)}`;
    }
    if (used > 0) {
      return formatTrafficBytes(used);
    }
    return null;
  }

  formatExpireDate(profile: Profile): string | null {
    const expire = profile.subscriptionUserinfo?.expire;
    if (!expire || expire <= 0) return null;
    const ms = expire < 1e12 ? expire * 1000 : expire;
    const date = new Date(ms);
    if (Number.isNaN(date.getTime())) return null;
    return date.toISOString().slice(0, 10);
  }

  openAddSubscription(): void {
    this.subscriptionEditTarget.set(null);
    this.subscriptionModalMode.set("create");
    this.subscriptionError.set(null);
    this.subscriptionModalOpen.set(true);
  }

  onOpenEditSubscription(event: MouseEvent, profile: Profile): void {
    event.stopPropagation();
    this.subscriptionEditTarget.set(profile);
    this.subscriptionModalMode.set("edit");
    this.subscriptionError.set(null);
    this.subscriptionModalOpen.set(true);
  }

  cancelSubscriptionModal(): void {
    if (!this.subscriptionSubmitting()) {
      this.subscriptionModalOpen.set(false);
      this.subscriptionError.set(null);
    }
  }

  async onSubscriptionSubmitted(result: SubscriptionModalResult): Promise<void> {
    if (this.subscriptionModalMode() === "edit") {
      const target = this.subscriptionEditTarget();
      if (!target) return;
      this.profilesService.editRemoteProfileSettings(target.id, {
        name: result.name,
        url: result.url,
        autoUpdate: result.autoUpdate,
        updateIntervalHours: result.updateIntervalHours
      });
      this.subscriptionModalOpen.set(false);
      return;
    }

    this.subscriptionSubmitting.set(true);
    this.subscriptionError.set(null);
    try {
      const created = await this.profilesService.addRemoteProfile({
        url: result.url,
        name: result.name || undefined,
        autoUpdate: result.autoUpdate,
        updateIntervalHours: result.updateIntervalHours
      });
      this.subscriptionModalOpen.set(false);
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
      this.subscriptionError.set(err instanceof Error ? err.message : String(err));
    } finally {
      this.subscriptionSubmitting.set(false);
    }
  }

  async onRefreshSubscription(event: MouseEvent, profile: Profile): Promise<void> {
    event.stopPropagation();
    if (this.isUpdating(profile)) return;
    try {
      const updated = await this.profilesService.updateRemoteProfile(profile.id);
      const warningsCount = updated.lastConversionWarnings?.length ?? 0;
      const body =
        updated.sourceFormat === "clash" && warningsCount > 0
          ? this.i18n.t("profiles.notify.clashConvertedWithWarnings", {
              name: updated.name,
              count: warningsCount
            })
          : updated.name;
      await this.notificationProvider.notification(
        this.i18n.t("profiles.subscription.updateSuccessTitle"),
        body
      );
    } catch (err: unknown) {
      const message = err instanceof Error ? err.message : String(err);
      await this.notificationProvider.notification(
        this.i18n.t("profiles.subscription.updateFailedTitle"),
        message
      );
    }
  }

  async selectProfile(profile: Profile): Promise<void> {
    if (this.isSelected(profile) || this.selectingId() !== null) {
      return;
    }
    this.selectingId.set(profile.id);
    try {
      await this.profilesService.selectProfile(profile.id);
    } catch (err: unknown) {
      const message = err instanceof Error ? err.message : String(err);
      await this.notificationProvider.notification(
        this.i18n.t("profiles.notify.changeFailed"),
        message
      );
    } finally {
      this.selectingId.set(null);
    }
  }

  onOpenInEditor(event: MouseEvent, profile: Profile): void {
    event.stopPropagation();
    invoke<void>("open_editor", { filePath: profile.path }).catch((err: unknown) => {
      const message = err instanceof Error ? err.message : String(err);
      void this.notificationProvider.notification(
        this.i18n.t("profiles.notify.openEditorFailed"),
        message
      );
    });
  }

  onOpenRename(event: MouseEvent, profile: Profile): void {
    event.stopPropagation();
    this.renameTarget.set(profile);
    this.renameValue.set(profile.name);
    this.renameTouched.set(false);
  }

  onOpenDelete(event: MouseEvent, profile: Profile): void {
    event.stopPropagation();
    this.deleteTarget.set(profile);
  }

  onRenameInput(event: Event): void {
    const target = event.target as HTMLInputElement;
    this.renameValue.set(target.value);
    this.renameTouched.set(true);
  }

  onRenameSubmit(event: Event): void {
    event.preventDefault();
    this.confirmRename();
  }

  cancelRename(): void {
    this.renameTarget.set(null);
  }

  confirmRename(): void {
    const target = this.renameTarget();
    if (!target) return;
    this.renameTouched.set(true);
    if (this.renameError() !== null) return;
    this.profilesService.renameProfile(target.id, this.renameValue());
    this.renameTarget.set(null);
  }

  cancelDelete(): void {
    if (!this.deleting()) {
      this.deleteTarget.set(null);
    }
  }

  async confirmDelete(): Promise<void> {
    const target = this.deleteTarget();
    if (!target) return;
    this.deleting.set(true);
    try {
      await this.profilesService.deleteProfileById(target.id);
      this.deleteTarget.set(null);
    } catch (err: unknown) {
      const message = err instanceof Error ? err.message : String(err);
      await this.notificationProvider.notification(
        this.i18n.t("profiles.notify.deleteFailed"),
        message
      );
    } finally {
      this.deleting.set(false);
    }
  }
}
