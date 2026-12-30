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
import { UiTooltipDirective } from "src/app/shared/ui/ui-tooltip.directive";

@Component({
  selector: "app-home-profiles-card",
  imports: [DurationTimePipe, UiIconComponent, UiModalComponent, UiTooltipDirective, TranslatePipe],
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
    return profile.updateTimestamp ? profile.updateTimestamp : profile.createTimestamp;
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
