import { ChangeDetectionStrategy, Component, inject, signal } from "@angular/core";
import { takeUntilDestroyed } from "@angular/core/rxjs-interop";
import { ReactiveFormsModule, UntypedFormBuilder, UntypedFormControl, UntypedFormGroup, Validators } from "@angular/forms";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { Observable, Observer, timer } from "rxjs";
import { I18nService } from "src/app/core/i18n/i18n.service";
import { TranslatePipe } from "src/app/core/i18n/translate.pipe";
import { NotificationProvider } from "src/app/core/provider/notification.provider";
import {
  FileProfile,
  Profile,
  ProfilesService,
  RemoteProfile,
  SubscribeAuthorization,
  SubscribeBasicAuthorization,
  SubscribeBearerAuthorization
} from "src/app/core/service/profiles.service";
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
  urlRegex = "^((https|http)?:\\/\\/)[^\\s]+";

  readonly isLocalFileModalVisible = signal(false);
  readonly isLocalFileModalOKLoadding = signal(false);
  localFileProfileForm!: UntypedFormGroup;
  addLocalFileQueue: string[] = []; // path

  readonly isRemoteFileModalVisible = signal(false);
  readonly isRemoteFileModalOKLoadding = signal(false);
  readonly remoteAuthorization = signal<string>("none");
  remoteFileProfileForm!: UntypedFormGroup;

  readonly isRemoteConnectionModalVisible = signal(false);
  readonly isRemoteConnectionModalOKLoadding = signal(false);
  remoteConnectionProfileForm!: UntypedFormGroup;

  readonly isEditing = signal(false);
  editingProfile: Profile | undefined;

  constructor(
    private fb: UntypedFormBuilder,
    private notificationProvider: NotificationProvider,
    private profilesService: ProfilesService,
    private profilesAddProvider: ProfilesAddProvider
  ) {
    this.localFileProfileForm = this.fb.group({
      name: [null, [Validators.required], [this.nameExistedRequired]],
      path: [null, [Validators.required]]
    });

    this.remoteFileProfileForm = this.fb.group({
      name: [null, [Validators.required], [this.nameExistedRequired]],
      url: [
        null,
        [
          Validators.required,
          (control: UntypedFormControl): { [s: string]: boolean } => {
            if (!control.value) return { required: true };
            if (!control.value.match(this.urlRegex)) return { confirm: true, error: false };
            return {};
          }
        ]
      ],
      authorization: ["none", [Validators.required]],
      token: [null],
      username: [null],
      password: [null]
    });

    this.remoteFileProfileForm.controls["authorization"].valueChanges
      .pipe(takeUntilDestroyed())
      .subscribe((value: string | null) => {
        this.remoteAuthorization.set(value ?? "none");
      });

    this.remoteConnectionProfileForm = this.fb.group({
      name: [null, [Validators.required], [this.nameExistedRequired]],
      schema: ["http://"],
      host: [null, [Validators.required]],
      port: [null, [Validators.required, Validators.min(1), Validators.max(65535)]],
      authorization: [null, [Validators.required]]
    });

    this.profilesAddProvider.profilesEditObservable
      .pipe(takeUntilDestroyed())
      .subscribe((profile: Profile | undefined) => {
        if (profile === undefined) return;
        this.editingProfile = profile;
        this.showEditProfileModal();
      });

    this.profilesAddProvider.localProfilesAdd$
      .pipe(takeUntilDestroyed())
      .subscribe(async (filePaths: string[] | undefined) => {
        if (filePaths === undefined || filePaths.length === 0) return;
        await this.pushLocalFileToAddQueue(filePaths);
        this.fetchFromLocalFileQueueThenShowModal();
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

  async selectLocalFiles(): Promise<void> {
    const selected = await open({
      multiple: true,
      filters: [{ name: "JSON", extensions: ["json"] }]
    });
    if (!selected) return;
    const paths = Array.isArray(selected) ? selected : [selected];
    await this.pushLocalFileToAddQueue(paths);
    this.fetchFromLocalFileQueueThenShowModal();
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

  async pushLocalFileToAddQueue(filePaths: string[]): Promise<void> {
    for (const filePath of filePaths) {
      const isFile = await invoke<boolean>("is_file", { path: filePath });
      if (isFile) this.addLocalFileQueue.push(filePath);
    }
  }

  fetchFromLocalFileQueueThenShowModal(): void {
    this.isEditing.set(false);
    if (this.addLocalFileQueue.length > 0) {
      const profilePath = this.addLocalFileQueue.shift()!;
      const fileName = getBaseName(profilePath);
      this.localFileProfileForm.reset();
      this.localFileProfileForm.patchValue({
        name: fileName,
        path: profilePath
      });
      this.localFileProfileForm.controls["path"].enable();
      this.isLocalFileModalVisible.set(true);
    }
  }

  cancelLocalFileProfile(): void {
    this.isLocalFileModalVisible.set(false);
    timer(300).subscribe(() => {
      this.fetchFromLocalFileQueueThenShowModal();
    });
  }

  async submitLocalFileProfile(): Promise<void> {
    for (const i in this.localFileProfileForm.controls) {
      this.localFileProfileForm.controls[i].markAsDirty();
      this.localFileProfileForm.controls[i].markAsTouched();
      this.localFileProfileForm.controls[i].updateValueAndValidity();
    }
    if (!this.localFileProfileForm.valid) return;
    this.isLocalFileModalOKLoadding.set(true);

    // check file exists
    const profilePath = this.isEditing() ? (this.editingProfile! as FileProfile).path : this.localFileProfileForm.value.path;
    const exists = await invoke<boolean>("file_exists", { path: profilePath });
    if (!exists) {
      this.notificationProvider.notification(
        this.i18n.t("profiles.notify.fileNotExistsTitle"),
        this.i18n.t("profiles.notify.fileNotExistsBody", { path: this.localFileProfileForm.value.path })
      );
      this.isLocalFileModalOKLoadding.set(false);
      return;
    }

    try {
      if (!this.isEditing()) await this.addLocalFileProfile();
      else this.updateLocalFileProfile();
    } catch (err: any) {
      this.notificationProvider.notification(this.i18n.t("profiles.notify.addProfileFailed"), err?.message ?? String(err));
    } finally {
      this.isLocalFileModalOKLoadding.set(false);
    }
  }

  async addLocalFileProfile(): Promise<void> {
    const targetPath = await invoke<string>("copy_profile_file", {
      srcPath: this.localFileProfileForm.value.path
    });
    const profile: FileProfile = {
      id: crypto.randomUUID().replace(this.uuidJoiner, ""),
      type: "file",
      createTimestamp: new Date().getTime(),
      name: this.localFileProfileForm.value.name.trim(),
      path: targetPath
    };
    this.profilesService.addProfile(profile);
    this.isLocalFileModalVisible.set(false);
    timer(300).subscribe(() => {
      this.fetchFromLocalFileQueueThenShowModal();
    });
  }

  showAddRemoteFileProfileModal(): void {
    this.isEditing.set(false);
    this.remoteFileProfileForm.reset();
    this.remoteFileProfileForm.controls["authorization"].setValue("none");
    this.remoteAuthorization.set("none");
    this.isRemoteFileModalVisible.set(true);
  }

  async submitRemoteFileProfile(): Promise<void> {
    for (const i in this.remoteFileProfileForm.controls) {
      this.remoteFileProfileForm.controls[i].markAsDirty();
      this.remoteFileProfileForm.controls[i].markAsTouched();
      this.remoteFileProfileForm.controls[i].updateValueAndValidity();
    }
    if (!this.remoteFileProfileForm.valid) return;
    this.isRemoteFileModalOKLoadding.set(true);
    try {
      if (!this.isEditing()) await this.addRemoteFileProfile();
      else await this.updateRemoteFileProfile();
    } catch (e: any) {
      const title = this.isEditing()
        ? this.i18n.t("profiles.notify.updateRemoteFailed")
        : this.i18n.t("profiles.notify.addRemoteFailed");
      this.notificationProvider.notification(title, e?.message ?? String(e));
    } finally {
      this.isRemoteFileModalOKLoadding.set(false);
    }
  }

  async addRemoteFileProfile(): Promise<void> {
    const subscribeUrl = this.remoteFileProfileForm.value.url;
    const authorizationType = this.remoteFileProfileForm.value.authorization;
    const token = this.remoteFileProfileForm.value.token;
    const username = this.remoteFileProfileForm.value.username;
    const password = this.remoteFileProfileForm.value.password;

    let authorization: SubscribeAuthorization | undefined;
    switch (authorizationType) {
      case "basic":
        authorization = {
          type: "basic",
          username: username,
          password: password
        } as SubscribeBasicAuthorization;
        break;
      case "bearer":
        authorization = {
          type: "bearer",
          token: token
        } as SubscribeBearerAuthorization;
        break;
      default:
        authorization = undefined;
    }

    const filePath = await this.profilesService.saveProfileFromRemote(subscribeUrl, authorization);
    const profile: FileProfile = {
      id: crypto.randomUUID().replace(this.uuidJoiner, ""),
      type: "file",
      createTimestamp: new Date().getTime(),
      name: this.remoteFileProfileForm.value.name.trim(),
      path: filePath,
      subscribeUrl: subscribeUrl,
      subscribeAuthorization: authorization
    };
    this.profilesService.addProfile(profile);
    this.isRemoteFileModalVisible.set(false);
  }

  showAddRemoteConnectionProfileModal(): void {
    this.isEditing.set(false);
    this.remoteConnectionProfileForm.reset();
    this.remoteConnectionProfileForm.patchValue({ schema: "http://" });
    this.isRemoteConnectionModalVisible.set(true);
  }

  async submitRemoteConnectionProfile(): Promise<void> {
    for (const i in this.remoteConnectionProfileForm.controls) {
      this.remoteConnectionProfileForm.controls[i].markAsDirty();
      this.remoteConnectionProfileForm.controls[i].markAsTouched();
      this.remoteConnectionProfileForm.controls[i].updateValueAndValidity();
    }
    if (!this.remoteConnectionProfileForm.valid) return;
    this.isRemoteConnectionModalOKLoadding.set(true);
    try {
      if (!this.isEditing()) await this.addRemoteConnectionProfile();
      else await this.updateRemoteConnectionProfile();
    } catch (e: any) {
      const title = this.isEditing()
        ? this.i18n.t("profiles.notify.updateConnectionFailed")
        : this.i18n.t("profiles.notify.addConnectionFailed");
      this.notificationProvider.notification(title, e?.message ?? String(e));
    } finally {
      this.isRemoteConnectionModalOKLoadding.set(false);
    }
  }

  async addRemoteConnectionProfile(): Promise<void> {
    const version = await this.profilesService.testRemoteConnection(
      this.remoteConnectionProfileForm.value.schema,
      this.remoteConnectionProfileForm.value.host,
      this.remoteConnectionProfileForm.value.port,
      this.remoteConnectionProfileForm.value.authorization
    );
    const profile: RemoteProfile = {
      id: crypto.randomUUID().replace(this.uuidJoiner, ""),
      type: "remote",
      createTimestamp: new Date().getTime(),
      name: this.remoteConnectionProfileForm.value.name.trim(),
      schema: this.remoteConnectionProfileForm.value.schema,
      host: this.remoteConnectionProfileForm.value.host,
      port: Number(this.remoteConnectionProfileForm.value.port),
      authorization: this.remoteConnectionProfileForm.value.authorization,
      version: version
    };
    this.profilesService.addProfile(profile);
    this.isRemoteConnectionModalVisible.set(false);
  }

  showEditProfileModal(): void {
    this.isEditing.set(true);
    if (this.editingProfile!.type === "file") {
      const fileProfile = this.editingProfile as FileProfile;
      if (fileProfile.subscribeUrl === undefined) {
        this.localFileProfileForm.reset();
        this.localFileProfileForm.patchValue({
          name: fileProfile.name,
          path: fileProfile.path
        });
        this.localFileProfileForm.controls["path"].disable();
        this.isLocalFileModalVisible.set(true);
      } else {
        const authType = fileProfile.subscribeAuthorization?.type ?? "none";
        const basic = authType === "basic" ? (fileProfile.subscribeAuthorization as SubscribeBasicAuthorization) : undefined;
        const bearer = authType === "bearer" ? (fileProfile.subscribeAuthorization as SubscribeBearerAuthorization) : undefined;
        this.remoteFileProfileForm.reset();
        this.remoteFileProfileForm.patchValue({
          name: fileProfile.name,
          url: fileProfile.subscribeUrl,
          authorization: authType,
          username: basic?.username ?? null,
          password: basic?.password ?? null,
          token: bearer?.token ?? null
        });
        this.remoteAuthorization.set(authType);
        this.isRemoteFileModalVisible.set(true);
      }
    } else {
      const remoteProfile = this.editingProfile as RemoteProfile;
      this.remoteConnectionProfileForm.reset();
      this.remoteConnectionProfileForm.patchValue({
        name: remoteProfile.name,
        schema: remoteProfile.schema,
        host: remoteProfile.host,
        port: remoteProfile.port,
        authorization: remoteProfile.authorization
      });
      this.isRemoteConnectionModalVisible.set(true);
    }
  }

  updateLocalFileProfile(): void {
    const profile = this.editingProfile as FileProfile;
    profile.name = this.localFileProfileForm.value.name.trim();
    profile.updateTimestamp = new Date().getTime();
    this.profilesService.updateProfile(profile);
    this.isLocalFileModalVisible.set(false);
  }

  async updateRemoteFileProfile(): Promise<void> {
    const subscribeUrl = this.remoteFileProfileForm.value.url;
    const authorizationType = this.remoteFileProfileForm.value.authorization;
    const token = this.remoteFileProfileForm.value.token;
    const username = this.remoteFileProfileForm.value.username;
    const password = this.remoteFileProfileForm.value.password;

    let authorization: SubscribeAuthorization | undefined;
    switch (authorizationType) {
      case "basic":
        authorization = {
          type: "basic",
          username: username,
          password: password
        } as SubscribeBasicAuthorization;
        break;
      case "bearer":
        authorization = {
          type: "bearer",
          token: token
        } as SubscribeBearerAuthorization;
        break;
      default:
        authorization = undefined;
    }

    const filePath = await this.profilesService.saveProfileFromRemote(subscribeUrl, authorization);
    const profile: FileProfile = {
      id: this.editingProfile!.id,
      type: "file",
      createTimestamp: this.editingProfile!.createTimestamp,
      updateTimestamp: new Date().getTime(),
      name: this.remoteFileProfileForm.value.name.trim(),
      path: filePath,
      subscribeUrl: subscribeUrl,
      subscribeAuthorization: authorization
    };
    this.profilesService.updateProfile(profile);
    const fileProfile = this.editingProfile as FileProfile;
    await invoke<void>("delete_file", { path: fileProfile.path });
    this.isRemoteFileModalVisible.set(false);
  }

  async updateRemoteConnectionProfile(): Promise<void> {
    const version = await this.profilesService.testRemoteConnection(
      this.remoteConnectionProfileForm.value.schema,
      this.remoteConnectionProfileForm.value.host,
      this.remoteConnectionProfileForm.value.port,
      this.remoteConnectionProfileForm.value.authorization
    );
    const profile: RemoteProfile = {
      id: this.editingProfile!.id,
      type: "remote",
      createTimestamp: this.editingProfile!.createTimestamp,
      updateTimestamp: new Date().getTime(),
      name: this.remoteConnectionProfileForm.value.name.trim(),
      schema: this.remoteConnectionProfileForm.value.schema,
      host: this.remoteConnectionProfileForm.value.host,
      port: Number(this.remoteConnectionProfileForm.value.port),
      authorization: this.remoteConnectionProfileForm.value.authorization,
      version: version
    };
    this.profilesService.updateProfile(profile);
    this.isRemoteConnectionModalVisible.set(false);
  }
}
