import { Injectable } from "@angular/core";
import { invoke } from "@tauri-apps/api/core";
import { listen, UnlistenFn } from "@tauri-apps/api/event";
import { BehaviorSubject, interval } from "rxjs";
import { I18nService } from "../i18n/i18n.service";
import { getLogger } from "../infrastructure/logger.infrastructure";
import { ConfigManager } from "../manager/config.manager";
import { SettingManager } from "../manager/setting.manager";
import { NotificationProvider } from "../provider/notification.provider";

export type ProfileType = "file" | "remote";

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
  type: ProfileType;
  createTimestamp: number;
  updateTimestamp?: number;
}

export interface FileProfile extends Profile {
  type: "file";
  path: string;
  subscribeUrl?: string;
  subscribeAuthorization?: SubscribeAuthorization;
}

export interface RemoteProfile extends Profile {
  type: "remote";
  schema: string;
  host: string;
  port: number;
  authorization: string;
  version: string;
}

export interface SubscribeAuthorization {
  type: "basic" | "bearer";
}

export interface SubscribeBasicAuthorization {
  type: "basic";
  username: string;
  password: string;
}

export interface SubscribeBearerAuthorization {
  type: "bearer";
  token: string;
}

export type syncProfileStatusType = "synchronizing" | "success" | "failed";

export interface SyncProfileStatus {
  profileId: string;
  status: syncProfileStatusType;
}

function getBaseName(filePath: string): string {
  const normalized = filePath.replace(/\\/g, "/");
  const idx = normalized.lastIndexOf("/");
  return idx >= 0 ? normalized.slice(idx + 1) : normalized;
}

@Injectable({
  providedIn: "root"
})
export class ProfilesService {
  private logger = getLogger("ProfilesService");

  private profilesBehaviorSubject = new BehaviorSubject<Profile[]>([]);
  profiles$ = this.profilesBehaviorSubject.asObservable();

  private profileSelectedChangedBehaviorSubject = new BehaviorSubject<Profile | undefined>(undefined);
  profileSelectedChanged$ = this.profileSelectedChangedBehaviorSubject.asObservable();

  private profileSyncStatusBehaviorSubject = new BehaviorSubject<SyncProfileStatus | undefined>(undefined);
  profileSyncStatus$ = this.profileSyncStatusBehaviorSubject.asObservable();

  private syncProfileFromRemoteTimeout = 10000;
  private initialized = false;
  private unlistenFileChanged?: UnlistenFn;

  constructor(
    private notificationProvider: NotificationProvider,
    private settingManager: SettingManager,
    private configManager: ConfigManager,
    private i18n: I18nService
  ) {}

  async init(): Promise<void> {
    if (this.initialized) return;
    this.initialized = true;

    this.syncProfileFromRemoteTimeout = this.configManager.get<number>("http-timeout.sync-profile-from-remote", 10000)!;
    this.profilesBehaviorSubject.next(this.getProfiles());
    this.profileSelectedChangedBehaviorSubject.next(this.selectedProfile);

    await this.hotReloadFileProfileWhenChanged();
    interval(60000).subscribe(() => {
      // repeat every 1 minute
      this.profilesBehaviorSubject.next(this.getProfiles());
    });
  }

  private async hotReloadFileProfileWhenChanged(): Promise<void> {
    this.unlistenFileChanged = await listen<string>("profiles://file-changed", async (event) => {
      try {
        if (this.selectedProfile?.type !== "file") return;
        const fileProfile = this.selectedProfile as FileProfile;
        if (getBaseName(fileProfile.path) !== getBaseName(event.payload)) return;
        this.logger.info("File profile changed, will reload");
        await this.selectProfile(fileProfile.id);
      } catch (err: any) {
        this.logger.error("File profile hot reload failed", err?.message ?? String(err));
        this.notificationProvider.notification(this.i18n.t("profiles.notify.hotReloadFailed"), err?.message ?? String(err));
      }
    });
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
    if (profile.type === "file") {
      const fileProfile = profile as FileProfile;
      const exists = await invoke<boolean>("file_exists", { path: fileProfile.path });
      if (!exists) {
        throw new Error(this.i18n.t("profiles.error.fileNotFound"));
      }
      const content = await invoke<string>("read_text_file", { path: fileProfile.path });
      try {
        JSON.parse(content);
      } catch (err: any) {
        const message = (err?.message ?? String(err)).split("\n")[0];
        throw new Error(message);
      }
    } else {
      const remoteProfile = profile as RemoteProfile;
      await this.testRemoteConnection(remoteProfile.schema, remoteProfile.host, remoteProfile.port, remoteProfile.authorization);
    }
  }

  existsName(name: string): boolean {
    return this.getProfiles().some((profile) => profile.name === name);
  }

  getProfiles(): Profile[] {
    return this.settingManager.get<Profile[]>("profile.all", [])!;
  }

  getProfileByName(name: string): Profile | undefined {
    return this.getProfiles().find((profile) => profile.name === name);
  }

  addProfile(profile: Profile): void {
    const profiles = this.getProfiles();
    profiles.push(profile);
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
    if (profile.type === "file") {
      const fileProfile = profile as FileProfile;
      await invoke<void>("delete_file", { path: fileProfile.path });
    }
    profiles.splice(index, 1);
    this.settingManager.set("profile.all", profiles);
    this.profilesBehaviorSubject.next(profiles);
    if (this.selectedProfile === undefined) {
      this.logger.info("The selected profile has been deleted, will shutdown sing-box process or disconnect remote sing-box");
      this.profileSelectedChangedBehaviorSubject.next(undefined);
    }
  }

  async saveProfileFromRemote(url: string, authorization?: SubscribeAuthorization): Promise<string> {
    return invoke<string>("fetch_remote_profile", {
      url,
      authorization: authorization ?? null,
      timeoutMs: this.syncProfileFromRemoteTimeout
    });
  }

  /**
   *
   * @param schema http or https
   * @param host
   * @param port
   * @param authorization token
   * @returns version
   */
  async testRemoteConnection(schema: string, host: string, port: number, authorization: string): Promise<string> {
    return invoke<string>("test_remote_connection", {
      schema,
      host,
      port: Number(port),
      authorization
    });
  }

  /**
   * sync file profile
   * @param name
   * @returns
   */
  async syncProfileByName(name: string): Promise<void> {
    const profiles = this.getProfiles();
    const index = profiles.findIndex((profile) => profile.name === name);
    if (index === -1) return;
    const profile = profiles[index] as FileProfile;
    if (profile.type !== "file") return;
    try {
      this.profileSyncStatusBehaviorSubject.next({ profileId: profile.id, status: "synchronizing" });
      const absolutePath = await this.saveProfileFromRemote(profile.subscribeUrl!, profile.subscribeAuthorization);
      await invoke<void>("delete_file", { path: profile.path });
      profile.path = absolutePath;
      profile.updateTimestamp = new Date().getTime();
      this.settingManager.set("profile.all", profiles);
      this.profilesBehaviorSubject.next(profiles);
      this.profileSyncStatusBehaviorSubject.next({ profileId: profile.id, status: "success" });
    } catch (err) {
      this.profileSyncStatusBehaviorSubject.next({ profileId: profile.id, status: "failed" });
      throw err;
    }
  }
}
