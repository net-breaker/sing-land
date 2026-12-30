import { Injectable, OnDestroy } from "@angular/core";
import { invoke } from "@tauri-apps/api/core";
import { listen, UnlistenFn } from "@tauri-apps/api/event";
import { BehaviorSubject, Subject, Subscription, interval } from "rxjs";
import { I18nService } from "../i18n/i18n.service";
import { getLogger } from "../infrastructure/logger.infrastructure";
import { ConfigManager } from "../manager/config.manager";
import { SettingManager } from "../manager/setting.manager";
import { NotificationProvider } from "../provider/notification.provider";

export interface Profile {
  /**
   * unique
   */
  id: string;
  order?: number;
  /**
   * unique
   */
  name: string;
  type: "file";
  path: string;
  createTimestamp: number;
  updateTimestamp?: number;
}

function getBaseName(filePath: string): string {
  const normalized = filePath.replace(/\\/g, "/");
  const idx = normalized.lastIndexOf("/");
  return idx >= 0 ? normalized.slice(idx + 1) : normalized;
}

function stripFileExtension(fileName: string): string {
  const trimmed = fileName.trim();
  const dotIndex = trimmed.lastIndexOf(".");
  return dotIndex > 0 ? trimmed.slice(0, dotIndex).trim() : trimmed;
}

@Injectable({
  providedIn: "root"
})
export class ProfilesService implements OnDestroy {
  private logger = getLogger("ProfilesService");

  private profilesBehaviorSubject = new BehaviorSubject<Profile[]>([]);
  profiles$ = this.profilesBehaviorSubject.asObservable();

  private profileSelectedChangedBehaviorSubject = new BehaviorSubject<Profile | undefined>(undefined);
  profileSelectedChanged$ = this.profileSelectedChangedBehaviorSubject.asObservable();

  private profileHotReloadedSubject = new Subject<Profile>();
  profileHotReloaded$ = this.profileHotReloadedSubject.asObservable();

  private initialized = false;
  private destroyed = false;
  private unlistenFileChanged?: UnlistenFn;
  private refreshSub?: Subscription;

  constructor(
    private notificationProvider: NotificationProvider,
    private settingManager: SettingManager,
    private configManager: ConfigManager,
    private i18n: I18nService
  ) {}

  ngOnDestroy(): void {
    this.destroyed = true;
    this.refreshSub?.unsubscribe();
    this.refreshSub = undefined;
    this.unlistenFileChanged?.();
    this.unlistenFileChanged = undefined;
  }

  async init(): Promise<void> {
    if (this.initialized) return;
    this.initialized = true;

    this.profilesBehaviorSubject.next(this.getProfiles());
    this.profileSelectedChangedBehaviorSubject.next(this.selectedProfile);

    await this.hotReloadFileProfileWhenChanged();
    if (this.destroyed) return;
    this.refreshSub = interval(60000).subscribe(() => {
      // repeat every 1 minute
      this.profilesBehaviorSubject.next(this.getProfiles());
    });
  }

  private async hotReloadFileProfileWhenChanged(): Promise<void> {
    const unlisten = await listen<string>("profiles://file-changed", async (event) => {
      try {
        const selected = this.selectedProfile;
        if (!selected) return;
        if (getBaseName(selected.path) !== getBaseName(event.payload)) return;
        this.logger.info("Profile file changed, will reload");
        await this.verifyProfile(selected);
        this.profileHotReloadedSubject.next(selected);
      } catch (err: any) {
        this.logger.error("Profile hot reload failed", err?.message ?? String(err));
        this.notificationProvider.notification(this.i18n.t("profiles.notify.hotReloadFailed"), err?.message ?? String(err));
      }
    });
    if (this.destroyed) {
      unlisten();
      return;
    }
    this.unlistenFileChanged = unlisten;
  }

  get profilesDirectory(): string {
    return this.configManager.profilesDirectory;
  }

  get selectedProfile(): Profile | undefined {
    const id = this.settingManager.get("profile.selected");
    return this.getProfiles().find((profile) => profile.id === id);
  }

  async selectProfile(id: string): Promise<void> {
    const profile = this.getProfiles().find((p) => p.id === id);
    if (profile === undefined) throw new Error(this.i18n.t("profiles.error.profileNotFound"));
    await this.verifyProfile(profile);
    this.settingManager.set("profile.selected", id);
    this.profileSelectedChangedBehaviorSubject.next(profile);
  }

  async verifyProfile(profile: Profile): Promise<void> {
    const exists = await invoke<boolean>("file_exists", { path: profile.path });
    if (!exists) {
      throw new Error(this.i18n.t("profiles.error.fileNotFound"));
    }
    const content = await invoke<string>("read_text_file", { path: profile.path });
    try {
      JSON.parse(content);
    } catch (err: any) {
      const message = (err?.message ?? String(err)).split("\n")[0];
      throw new Error(message);
    }
  }

  existsName(name: string, excludeId?: string): boolean {
    return this.getProfiles().some((profile) => profile.name === name && profile.id !== excludeId);
  }

  private buildUniqueProfileName(rawName: string): string {
    const baseName = stripFileExtension(rawName) || "profile";
    if (!this.existsName(baseName)) {
      return baseName;
    }

    let index = 1;
    while (true) {
      const candidate = `${baseName} (${index})`;
      if (!this.existsName(candidate)) {
        return candidate;
      }
      index += 1;
    }
  }

  getProfiles(): Profile[] {
    return this.settingManager.get<Profile[]>("profile.all", [])!.filter((profile) => typeof profile.path === "string");
  }

  getProfileByName(name: string): Profile | undefined {
    return this.getProfiles().find((profile) => profile.name === name);
  }

  async addProfileFiles(filePaths: string[]): Promise<void> {
    for (const filePath of filePaths) {
      try {
        const isFile = await invoke<boolean>("is_file", { path: filePath });
        if (!isFile) continue;

        const targetPath = await invoke<string>("copy_profile_file", { srcPath: filePath });
        const profile: Profile = {
          id: crypto.randomUUID().replace(/-/g, ""),
          type: "file",
          createTimestamp: Date.now(),
          name: this.buildUniqueProfileName(getBaseName(filePath)),
          path: targetPath
        };
        this.addProfile(profile);
      } catch (err: any) {
        this.notificationProvider.notification(
          this.i18n.t("profiles.notify.addProfileFailed"),
          err?.message ?? String(err)
        );
      }
    }
  }

  addProfile(profile: Profile): void {
    const profiles = this.getProfiles();
    profiles.push(profile);
    this.settingManager.set("profile.all", profiles);
    this.profilesBehaviorSubject.next(profiles);
  }

  renameProfile(id: string, name: string): void {
    const trimmedName = name.trim();
    if (!trimmedName) return;
    const profiles = this.getProfiles();
    const index = profiles.findIndex((p) => p.id === id);
    if (index === -1) return;
    if (profiles[index].name === trimmedName) return;
    profiles[index] = {
      ...profiles[index],
      name: trimmedName,
      updateTimestamp: Date.now()
    };
    this.settingManager.set("profile.all", profiles);
    this.profilesBehaviorSubject.next(profiles);
  }

  updateProfile(profile: Profile): void {
    const profiles = this.getProfiles();
    const index = profiles.findIndex((p) => p.id === profile.id);
    if (index === -1) return;
    profiles[index] = profile;
    this.settingManager.set("profile.all", profiles);
    this.profilesBehaviorSubject.next(profiles);
  }

  deleteProfileById(id: string): Promise<void> {
    const index = this.getProfiles().findIndex((profile) => profile.id === id);
    return this.deleteProfileByIndex(index);
  }

  deleteProfileByName(name: string): Promise<void> {
    const index = this.getProfiles().findIndex((profile) => profile.name === name);
    return this.deleteProfileByIndex(index);
  }

  private async deleteProfileByIndex(index: number): Promise<void> {
    if (index === -1) return;
    const profiles = this.getProfiles();
    const profile = profiles[index];
    if (profile === undefined) return;
    await invoke<void>("delete_file", { path: profile.path });
    profiles.splice(index, 1);
    this.settingManager.set("profile.all", profiles);
    const savedSelections = this.settingManager.get<Record<string, Record<string, string>>>("profile.selectedNodes");
    if (savedSelections && profile.id in savedSelections) {
      const nextSelections = { ...savedSelections };
      delete nextSelections[profile.id];
      this.settingManager.set("profile.selectedNodes", nextSelections);
    }
    this.profilesBehaviorSubject.next(profiles);
    if (this.selectedProfile === undefined) {
      this.logger.info("The selected profile has been deleted, will shutdown sing-box process");
      this.profileSelectedChangedBehaviorSubject.next(undefined);
    }
  }
}
