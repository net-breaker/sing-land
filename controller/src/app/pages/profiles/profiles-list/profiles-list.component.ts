import { ChangeDetectionStrategy, Component, computed, inject, output, signal } from "@angular/core";
import { toSignal } from "@angular/core/rxjs-interop";
import { invoke } from "@tauri-apps/api/core";
import { I18nService } from "src/app/core/i18n/i18n.service";
import { TranslatePipe } from "src/app/core/i18n/translate.pipe";
import { NotificationProvider } from "src/app/core/provider/notification.provider";
import { FileProfile, Profile, ProfilesService } from "src/app/core/service/profiles.service";
import { ContextMenuItem, UiContextMenuComponent } from "src/app/shared/ui/ui-context-menu.component";
import { UiIconComponent } from "src/app/shared/ui/ui-icon.component";
import { UiModalComponent } from "src/app/shared/ui/ui-modal.component";
import { ProfilesAddProvider } from "../profiles-add/profiles-add.provider";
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

  readonly addLocal = output<void>();
  readonly addRemote = output<void>();

  readonly profiles;
  readonly contextProfile = signal<Profile | null>(null);
  readonly menuOpen = signal(false);
  readonly menuPos = signal({ x: 0, y: 0 });

  readonly deleteTarget = signal<Profile | null>(null);
  readonly deleting = signal(false);

  readonly menuItems = computed<ContextMenuItem[]>(() => {
    const profile = this.contextProfile();
    if (!profile) return [];

    const items: ContextMenuItem[] = [{ key: "edit", label: this.i18n.t("profiles.menu.edit"), icon: "edit" }];
    if (profile.type === "file") {
      const file = profile as FileProfile;
      items.push({ key: "coder", label: this.i18n.t("profiles.menu.openInEditor"), icon: "code" });
      if (file.subscribeUrl) {
        items.push({ key: "sync", label: this.i18n.t("profiles.menu.sync"), icon: "sync" });
      }
    }
    items.push({ key: "delete", label: this.i18n.t("profiles.menu.delete"), icon: "trash", danger: true, dividerBefore: true });
    return items;
  });

  constructor(
    private notificationProvider: NotificationProvider,
    private profilesService: ProfilesService,
    private profilesAddProvider: ProfilesAddProvider
  ) {
    this.profiles = toSignal(profilesService.profiles$, { initialValue: [] });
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
      case "edit":
        this.profilesAddProvider.editProfile(profile);
        break;
      case "coder": {
        const file = profile as FileProfile;
        invoke<void>("open_editor", { filePath: file.path }).catch((err) => {
          this.notificationProvider.notification(this.i18n.t("profiles.notify.openEditorFailed"), err?.message ?? String(err));
        });
        break;
      }
      case "sync":
        this.profilesService
          .syncProfileByName(profile.name)
          .then(() => {
            this.notificationProvider.notification(
              this.i18n.t("profiles.notify.syncSuccessTitle"),
              this.i18n.t("profiles.notify.syncSuccessBody")
            );
          })
          .catch((err) => {
            this.notificationProvider.notification(this.i18n.t("profiles.notify.syncFailed"), err?.message ?? String(err));
          });
        break;
      case "delete":
        this.deleteTarget.set(profile);
        break;
    }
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
      await this.profilesService.deleteProfileByName(target.name);
      this.deleteTarget.set(null);
    } catch (err: any) {
      this.notificationProvider.notification(this.i18n.t("profiles.notify.deleteFailed"), err?.message ?? String(err));
    } finally {
      this.deleting.set(false);
    }
  }
}
