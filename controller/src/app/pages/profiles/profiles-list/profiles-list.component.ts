import { AsyncPipe } from "@angular/common";
import { ChangeDetectionStrategy, Component, signal } from "@angular/core";
import { invoke } from "@tauri-apps/api/core";
import { NzContextMenuService, NzDropdownMenuComponent, NzDropdownModule } from "ng-zorro-antd/dropdown";
import { NzGridModule } from "ng-zorro-antd/grid";
import { NzMenuModule } from "ng-zorro-antd/menu";
import { NzModalModule, NzModalService } from "ng-zorro-antd/modal";
import { Observable } from "rxjs";
import { NotificationProvider } from "src/app/core/provider/notification.provider";
import { FileProfile, Profile, ProfilesService, RemoteProfile } from "src/app/core/service/profiles.service";
import { ProfilesAddProvider } from "../profiles-add/profiles-add.provider";
import { ProfilesItemComponent } from "../profiles-item/profiles-item.component";

@Component({
  selector: "app-profiles-list",
  imports: [AsyncPipe, NzGridModule, NzDropdownModule, NzMenuModule, NzModalModule, ProfilesItemComponent],
  templateUrl: "./profiles-list.component.html",
  styleUrls: ["./profiles-list.component.less"],
  changeDetection: ChangeDetectionStrategy.OnPush
})
export class ProfilesListComponent {
  readonly profilesObservable: Observable<Profile[]>;

  readonly contextFileProfile = signal<FileProfile | null>(null);
  readonly contextRemoteProfile = signal<RemoteProfile | null>(null);

  constructor(
    private modal: NzModalService,
    private nzContextMenuService: NzContextMenuService,
    private notificationProvider: NotificationProvider,
    private profilesService: ProfilesService,
    private profilesAddProvider: ProfilesAddProvider
  ) {
    this.profilesObservable = profilesService.profiles$;
  }

  contextMenu($event: MouseEvent, menu: NzDropdownMenuComponent, profile: Profile): void {
    this.contextFileProfile.set(profile.type === "file" ? (profile as FileProfile) : null);
    this.contextRemoteProfile.set(profile.type === "remote" ? (profile as RemoteProfile) : null);
    this.nzContextMenuService.create($event, menu);
  }

  contextMenuClick(operator: string): void {
    const profile = (this.contextFileProfile() || this.contextRemoteProfile())!;
    switch (operator) {
      case "edit":
        this.profilesAddProvider.editProfile(profile);
        break;
      case "coder": {
        const file = profile as FileProfile;
        invoke<void>("open_editor", { filePath: file.path }).catch((err) => {
          this.notificationProvider.notification("Open editor failed", err?.message ?? String(err));
        });
        break;
      }
      case "sync":
        this.profilesService
          .syncProfileByName(profile.name)
          .then(() => {
            this.notificationProvider.notification("Sync profile success", "success");
          })
          .catch((err) => {
            this.notificationProvider.notification("Sync profile failed", err?.message ?? String(err));
          });
        break;
      case "delete":
        this.modal.confirm({
          nzTitle: "Are you sure delete this profile?",
          nzContent: profile.name,
          nzOkText: "Yes",
          nzOkType: "primary",
          nzOkDanger: true,
          nzOnOk: async () => await this.profilesService.deleteProfileByName(profile.name),
          nzCancelText: "No"
        });
        break;
    }
  }
}
