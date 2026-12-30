import { ChangeDetectionStrategy, Component, ElementRef, computed, effect, inject, output, signal, viewChild } from "@angular/core";
import { toSignal } from "@angular/core/rxjs-interop";
import { invoke } from "@tauri-apps/api/core";
import { I18nService } from "src/app/core/i18n/i18n.service";
import { TranslatePipe } from "src/app/core/i18n/translate.pipe";
import { NotificationProvider } from "src/app/core/provider/notification.provider";
import { Profile, ProfilesService } from "src/app/core/service/profiles.service";
import { ContextMenuItem, UiContextMenuComponent } from "src/app/shared/ui/ui-context-menu.component";
import { UiIconComponent } from "src/app/shared/ui/ui-icon.component";
import { UiModalComponent } from "src/app/shared/ui/ui-modal.component";
import { ProfilesItemComponent } from "../profiles-item/profiles-item.component";

@Component({
  selector: "app-profiles-list",
  imports: [ProfilesItemComponent, UiContextMenuComponent, UiModalComponent, UiIconComponent, TranslatePipe],
  templateUrl: "./profiles-list.component.html",
  styleUrls: ["./profiles-list.component.less"],
  changeDetection: ChangeDetectionStrategy.OnPush
})
export class ProfilesListComponent {
  private readonly i18n = inject(I18nService);
  private readonly renameInput = viewChild<ElementRef<HTMLInputElement>>("renameInput");

  readonly addProfile = output<void>();

  readonly profiles;
  readonly contextProfile = signal<Profile | null>(null);
  readonly menuOpen = signal(false);
  readonly menuPos = signal({ x: 0, y: 0 });

  readonly renameTarget = signal<Profile | null>(null);
  readonly renameValue = signal("");
  readonly renameTouched = signal(false);

  readonly renameError = computed<string | null>(() => {
    const target = this.renameTarget();
    if (!target) return null;
    const trimmed = this.renameValue().trim();
    if (!trimmed) return this.i18n.t("profiles.form.errorNameRequired");
    if (this.profilesService.existsName(trimmed, target.id)) return this.i18n.t("profiles.form.errorNameExists");
    return null;
  });

  readonly showRenameError = computed<boolean>(() => this.renameTouched() && this.renameError() !== null);

  readonly deleteTarget = signal<Profile | null>(null);
  readonly deleting = signal(false);

  readonly menuItems = computed<ContextMenuItem[]>(() => {
    const profile = this.contextProfile();
    if (!profile) return [];

    return [
      { key: "rename", label: this.i18n.t("profiles.menu.rename"), icon: "edit" },
      { key: "coder", label: this.i18n.t("profiles.menu.openInEditor"), icon: "code" },
      { key: "delete", label: this.i18n.t("profiles.menu.delete"), icon: "trash", danger: true, dividerBefore: true }
    ];
  });

  constructor(
    private notificationProvider: NotificationProvider,
    private profilesService: ProfilesService
  ) {
    this.profiles = toSignal(profilesService.profiles$, { initialValue: [] });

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

  openContextMenu(event: MouseEvent, profile: Profile): void {
    event.preventDefault();
    event.stopPropagation();
    this.contextProfile.set(profile);
    if (event.type === "click" || (event.clientX === 0 && event.clientY === 0)) {
      const el = event.target as HTMLElement | null;
      const anchor = (el?.closest?.("button") ?? event.currentTarget ?? el) as HTMLElement | null;
      const rect = anchor?.getBoundingClientRect();
      if (rect && rect.width > 0) {
        this.menuPos.set({ x: Math.round(rect.right - 176), y: Math.round(rect.bottom + 6) });
      } else {
        this.menuPos.set({ x: event.clientX, y: event.clientY });
      }
    } else {
      this.menuPos.set({ x: event.clientX, y: event.clientY });
    }
    this.menuOpen.set(true);
  }

  closeContextMenu(): void {
    this.menuOpen.set(false);
  }

  contextMenuClick(operator: string): void {
    const profile = this.contextProfile();
    if (!profile) return;

    switch (operator) {
      case "rename":
        this.openRenameModal(profile);
        break;
      case "coder":
        invoke<void>("open_editor", { filePath: profile.path }).catch((err) => {
          this.notificationProvider.notification(this.i18n.t("profiles.notify.openEditorFailed"), err?.message ?? String(err));
        });
        break;
      case "delete":
        this.deleteTarget.set(profile);
        break;
    }
  }

  openRenameModal(profile: Profile): void {
    this.renameTarget.set(profile);
    this.renameValue.set(profile.name);
    this.renameTouched.set(false);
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
    } catch (err: any) {
      this.notificationProvider.notification(this.i18n.t("profiles.notify.deleteFailed"), err?.message ?? String(err));
    } finally {
      this.deleting.set(false);
    }
  }
}
