import { ChangeDetectionStrategy, Component, inject, signal } from "@angular/core";
import { takeUntilDestroyed } from "@angular/core/rxjs-interop";
import { ReactiveFormsModule, UntypedFormBuilder, UntypedFormControl, UntypedFormGroup, Validators } from "@angular/forms";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { Observable, Observer, timer } from "rxjs";
import { I18nService } from "src/app/core/i18n/i18n.service";
import { TranslatePipe } from "src/app/core/i18n/translate.pipe";
import { NotificationProvider } from "src/app/core/provider/notification.provider";
import { Profile, ProfilesService } from "src/app/core/service/profiles.service";
import { UiModalComponent } from "src/app/shared/ui/ui-modal.component";
import { ProfilesAddProvider } from "./profiles-add.provider";

function getBaseName(filePath: string): string {
  const normalized = filePath.replace(/\\/g, "/");
  const idx = normalized.lastIndexOf("/");
  return idx >= 0 ? normalized.slice(idx + 1) : normalized;
}

@Component({
  selector: "app-profiles-add",
  imports: [ReactiveFormsModule, UiModalComponent, TranslatePipe],
  templateUrl: "./profiles-add.component.html",
  styleUrls: ["./profiles-add.component.less"],
  changeDetection: ChangeDetectionStrategy.OnPush
})
export class ProfilesAddComponent {
  private readonly i18n = inject(I18nService);

  uuidJoiner = /-/g;

  readonly isFileModalVisible = signal(false);
  readonly isFileModalOKLoading = signal(false);
  fileProfileForm!: UntypedFormGroup;
  addFileQueue: string[] = []; // path

  readonly isEditing = signal(false);
  editingProfile: Profile | undefined;

  constructor(
    private fb: UntypedFormBuilder,
    private notificationProvider: NotificationProvider,
    private profilesService: ProfilesService,
    private profilesAddProvider: ProfilesAddProvider
  ) {
    this.fileProfileForm = this.fb.group({
      name: [null, [Validators.required], [this.nameExistedRequired]],
      path: [null, [Validators.required]]
    });

    this.profilesAddProvider.profilesEditObservable
      .pipe(takeUntilDestroyed())
      .subscribe((profile: Profile | undefined) => {
        if (profile === undefined) return;
        this.editingProfile = profile;
        this.showEditProfileModal();
      });

    this.profilesAddProvider.profilesAdd$
      .pipe(takeUntilDestroyed())
      .subscribe(async (filePaths: string[] | undefined) => {
        if (filePaths === undefined || filePaths.length === 0) return;
        await this.pushFilesToAddQueue(filePaths);
        this.fetchFromFileQueueThenShowModal();
      });
  }

  isFieldInvalid(form: UntypedFormGroup, controlName: string): boolean {
    const ctrl = form.controls[controlName];
    return !!ctrl && ctrl.invalid && (ctrl.dirty || ctrl.touched);
  }

  isFieldPending(form: UntypedFormGroup, controlName: string): boolean {
    const ctrl = form.controls[controlName];
    return !!ctrl && ctrl.pending;
  }

  getNameError(form: UntypedFormGroup): string {
    const ctrl = form.controls["name"];
    if (!ctrl) return "";
    if (ctrl.hasError("duplicated")) return this.i18n.t("profiles.form.errorNameExists");
    return this.i18n.t("profiles.form.errorNameRequired");
  }

  async selectFiles(): Promise<void> {
    const selected = await open({
      multiple: true,
      filters: [{ name: "JSON", extensions: ["json"] }]
    });
    if (!selected) return;
    const paths = Array.isArray(selected) ? selected : [selected];
    await this.pushFilesToAddQueue(paths);
    this.fetchFromFileQueueThenShowModal();
  }

  nameExistedRequired = (control: UntypedFormControl) =>
    new Observable((observer: Observer<any | null>) => {
      if (!control.value) {
        observer.next(null);
      } else {
        const name = control.value.trim();
        if (this.isEditing() && this.editingProfile!.name === name) {
          observer.next(null);
        } else if (this.profilesService.existsName(name)) {
          observer.next({ duplicated: true });
        } else {
          observer.next(null);
        }
      }
      observer.complete();
    });

  async pushFilesToAddQueue(filePaths: string[]): Promise<void> {
    for (const filePath of filePaths) {
      const isFile = await invoke<boolean>("is_file", { path: filePath });
      if (isFile) this.addFileQueue.push(filePath);
    }
  }

  fetchFromFileQueueThenShowModal(): void {
    this.isEditing.set(false);
    if (this.addFileQueue.length > 0) {
      const profilePath = this.addFileQueue.shift()!;
      const fileName = getBaseName(profilePath);
      this.fileProfileForm.reset();
      this.fileProfileForm.patchValue({
        name: fileName,
        path: profilePath
      });
      this.fileProfileForm.controls["path"].enable();
      this.isFileModalVisible.set(true);
    }
  }

  cancelFileProfile(): void {
    this.isFileModalVisible.set(false);
    timer(300).subscribe(() => {
      this.fetchFromFileQueueThenShowModal();
    });
  }

  async submitFileProfile(): Promise<void> {
    for (const i in this.fileProfileForm.controls) {
      this.fileProfileForm.controls[i].markAsDirty();
      this.fileProfileForm.controls[i].markAsTouched();
      this.fileProfileForm.controls[i].updateValueAndValidity();
    }
    if (!this.fileProfileForm.valid) return;
    this.isFileModalOKLoading.set(true);

    // check file exists
    const profilePath = this.isEditing() ? this.editingProfile!.path : this.fileProfileForm.value.path;
    const exists = await invoke<boolean>("file_exists", { path: profilePath });
    if (!exists) {
      this.notificationProvider.notification(
        this.i18n.t("profiles.notify.fileNotExistsTitle"),
        this.i18n.t("profiles.notify.fileNotExistsBody", { path: this.fileProfileForm.value.path })
      );
      this.isFileModalOKLoading.set(false);
      return;
    }

    try {
      if (!this.isEditing()) await this.addFileProfile();
      else this.updateFileProfile();
    } catch (err: any) {
      this.notificationProvider.notification(this.i18n.t("profiles.notify.addProfileFailed"), err?.message ?? String(err));
    } finally {
      this.isFileModalOKLoading.set(false);
    }
  }

  async addFileProfile(): Promise<void> {
    const targetPath = await invoke<string>("copy_profile_file", {
      srcPath: this.fileProfileForm.value.path
    });
    const profile: Profile = {
      id: crypto.randomUUID().replace(this.uuidJoiner, ""),
      type: "file",
      createTimestamp: new Date().getTime(),
      name: this.fileProfileForm.value.name.trim(),
      path: targetPath
    };
    this.profilesService.addProfile(profile);
    this.isFileModalVisible.set(false);
    timer(300).subscribe(() => {
      this.fetchFromFileQueueThenShowModal();
    });
  }

  showEditProfileModal(): void {
    this.isEditing.set(true);
    const profile = this.editingProfile!;
    this.fileProfileForm.reset();
    this.fileProfileForm.patchValue({
      name: profile.name,
      path: profile.path
    });
    this.fileProfileForm.controls["path"].disable();
    this.isFileModalVisible.set(true);
  }

  updateFileProfile(): void {
    const profile = this.editingProfile!;
    profile.name = this.fileProfileForm.value.name.trim();
    profile.updateTimestamp = new Date().getTime();
    this.profilesService.updateProfile(profile);
    this.isFileModalVisible.set(false);
  }
}
