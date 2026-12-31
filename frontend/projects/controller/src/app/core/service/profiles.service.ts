import { Injectable, OnDestroy, computed, signal } from "@angular/core";
import { invoke } from "@tauri-apps/api/core";
import { listen, UnlistenFn } from "@tauri-apps/api/event";
import { BehaviorSubject, Subject, Subscription, interval, timer } from "rxjs";
import { I18nService } from "../i18n/i18n.service";
import { getLogger } from "../infrastructure/logger.infrastructure";
import { ConfigManager } from "../manager/config.manager";
import { SettingManager } from "../manager/setting.manager";
import { NotificationProvider } from "../provider/notification.provider";

export type SubscriptionFormat = "auto" | "singbox" | "clash";
export type ProfileSourceFormat = "singbox" | "clash";

export interface SubscriptionUserinfo {
  upload?: number;
  download?: number;
  total?: number;
  expire?: number;
}

export interface ConversionStats {
  convertedProxies: number;
  skippedProxies: number;
  convertedGroups: number;
  convertedRules: number;
  skippedRules: number;
  generatedRuleSets: number;
}

export interface ImportProfileFileResult {
  path: string;
  detectedFormat: ProfileSourceFormat;
  warnings: string[];
  stats?: ConversionStats | null;
}

export interface RemoteProfileFetchResult {
  path: string;
  suggestedName?: string | null;
  updateIntervalHours?: number | null;
  userinfo?: SubscriptionUserinfo | null;
  updatedAt: number;
  detectedFormat: ProfileSourceFormat;
  warnings: string[];
}

export interface AddRemoteProfileInput {
  url: string;
  name?: string;
  format?: SubscriptionFormat;
  autoUpdate: boolean;
  updateIntervalHours: number;
}

export interface EditRemoteProfileInput {
  name: string;
  url: string;
  autoUpdate: boolean;
  updateIntervalHours: number;
}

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
  type: "file" | "remote";
  path: string;
  url?: string;
  subscriptionFormat?: SubscriptionFormat;
  sourceFormat?: ProfileSourceFormat;
  lastConversionWarnings?: string[];
  autoUpdate?: boolean;
  updateIntervalHours?: number;
  lastUpdatedAt?: number;
  lastUpdateError?: string | null;
  subscriptionUserinfo?: SubscriptionUserinfo;
  createTimestamp: number;
  updateTimestamp?: number;
}

function deriveNameFromUrl(rawUrl: string): string {
  try {
    const parsed = new URL(rawUrl);
    const segments = parsed.pathname.split("/").filter(Boolean);
    if (segments.length > 0) {
      const last = decodeURIComponent(segments[segments.length - 1]);
      const stripped = stripFileExtension(last);
      if (stripped) return stripped;
    }
    if (parsed.hostname) return parsed.hostname;
  } catch {
    // fallback below
  }
  return "subscription";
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
  private unlistenExternalSelected?: UnlistenFn;
  private externalAlreadyRestartedId: string | null = null;
  private refreshSub?: Subscription;
  private autoUpdateSub?: Subscription;

  readonly updatingIds = signal<ReadonlySet<string>>(new Set());
  private readonly importingFilesCount = signal(0);
  private readonly importingRemoteCount = signal(0);

  readonly importingFiles = computed(() => this.importingFilesCount() > 0);
  readonly importingRemote = computed(() => this.importingRemoteCount() > 0);
  readonly hasUpdatingSubscriptions = computed(() => this.updatingIds().size > 0);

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
    this.autoUpdateSub?.unsubscribe();
    this.autoUpdateSub = undefined;
    this.unlistenFileChanged?.();
    this.unlistenFileChanged = undefined;
    this.unlistenExternalSelected?.();
    this.unlistenExternalSelected = undefined;
  }

  async init(): Promise<void> {
    if (this.initialized) return;
    this.initialized = true;

    this.profilesBehaviorSubject.next(this.getProfiles());
    this.profileSelectedChangedBehaviorSubject.next(this.selectedProfile);

    await this.hotReloadFileProfileWhenChanged();
    await this.listenExternalProfileSelected();
    if (this.destroyed) return;
    this.refreshSub = interval(60000).subscribe(() => {
      // repeat every 1 minute
      this.profilesBehaviorSubject.next(this.getProfiles());
    });
    this.autoUpdateSub = timer(10000, 5 * 60 * 1000).subscribe(() => {
      void this.checkDueRemoteProfiles();
    });
  }

  isUpdating(id: string): boolean {
    return this.updatingIds().has(id);
  }

  private setUpdating(id: string, active: boolean): void {
    const next = new Set(this.updatingIds());
    if (active) {
      next.add(id);
    } else {
      next.delete(id);
    }
    this.updatingIds.set(next);
  }

  private async checkDueRemoteProfiles(): Promise<void> {
    if (this.destroyed) return;
    const now = Date.now();
    const due = this.getProfiles().filter((profile) => {
      if (profile.type !== "remote" || !profile.autoUpdate || !profile.url) return false;
      if (this.isUpdating(profile.id)) return false;
      const intervalMs = Math.max(1, profile.updateIntervalHours ?? 24) * 3600 * 1000;
      const last = profile.lastUpdatedAt ?? profile.createTimestamp;
      return now - last >= intervalMs;
    });

    for (const profile of due) {
      if (this.destroyed) return;
      try {
        await this.updateRemoteProfile(profile.id);
      } catch (err: unknown) {
        const message = err instanceof Error ? err.message : String(err);
        this.logger.warn("Auto update remote profile failed", profile.name, message);
      }
    }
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
      } catch (err: unknown) {
        const message = err instanceof Error ? err.message : String(err);
        this.logger.error("Profile hot reload failed", message);
        this.notificationProvider.notification(this.i18n.t("profiles.notify.hotReloadFailed"), message);
      }
    });
    if (this.destroyed) {
      unlisten();
      return;
    }
    this.unlistenFileChanged = unlisten;
  }

  private async listenExternalProfileSelected(): Promise<void> {
    try {
      const unlisten = await listen<{ id: string; alreadyRestarted: boolean }>(
        "profiles://external-selected",
        (event) => {
          const payload = event.payload;
          if (!payload?.id) return;
          const profile = this.getProfiles().find((p) => p.id === payload.id);
          if (!profile) return;
          if (payload.alreadyRestarted) {
            this.externalAlreadyRestartedId = profile.id;
          }
          this.profileSelectedChangedBehaviorSubject.next(profile);
        }
      );
      if (this.destroyed) {
        unlisten();
        return;
      }
      this.unlistenExternalSelected = unlisten;
    } catch {
      // Ignore outside Tauri runtime
    }
  }

  consumeExternalAlreadyRestarted(profileId: string): boolean {
    if (this.externalAlreadyRestartedId === profileId) {
      this.externalAlreadyRestartedId = null;
      return true;
    }
    return false;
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
    } catch (err: unknown) {
      const message = (err instanceof Error ? err.message : String(err)).split("\n")[0];
      throw new Error(message, { cause: err });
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
    if (filePaths.length === 0) return;
    this.importingFilesCount.update((c) => c + 1);
    try {
      for (const filePath of filePaths) {
        try {
          const isFile = await invoke<boolean>("is_file", { path: filePath });
          if (!isFile) continue;

          const result = await invoke<ImportProfileFileResult>("import_profile_file", {
            srcPath: filePath
          });
          const name = this.buildUniqueProfileName(getBaseName(filePath));
          const profile: Profile = {
            id: crypto.randomUUID().replace(/-/g, ""),
            type: "file",
            createTimestamp: Date.now(),
            name,
            path: result.path,
            sourceFormat: result.detectedFormat,
            lastConversionWarnings:
              result.warnings.length > 0 ? result.warnings.slice(0, 50) : undefined
          };
          this.addProfile(profile);

          if (result.detectedFormat === "clash") {
            const body =
              result.warnings.length > 0
                ? this.i18n.t("profiles.notify.clashConvertedWithWarnings", {
                    name,
                    count: result.warnings.length
                  })
                : this.i18n.t("profiles.notify.clashConvertedBody", { name });
            void this.notificationProvider.notification(
              this.i18n.t("profiles.notify.clashConvertedTitle"),
              body
            );
          }
        } catch (err: unknown) {
          this.notificationProvider.notification(
            this.i18n.t("profiles.notify.addProfileFailed"),
            err instanceof Error ? err.message : String(err)
          );
        }
      }
    } finally {
      this.importingFilesCount.update((c) => Math.max(0, c - 1));
    }
  }

  addProfile(profile: Profile): void {
    const profiles = this.getProfiles();
    profiles.push({ ...profile, order: profiles.length });
    this.settingManager.set("profile.all", profiles);
    this.profilesBehaviorSubject.next(profiles);
  }

  async addRemoteProfile(input: AddRemoteProfileInput): Promise<Profile> {
    const trimmedUrl = input.url.trim();
    const requestedFormat: SubscriptionFormat = input.format ?? "auto";
    this.importingRemoteCount.update((c) => c + 1);
    try {
      const result = await invoke<RemoteProfileFetchResult>("fetch_remote_profile", {
        url: trimmedUrl,
        existingPath: null,
        format: requestedFormat
      });

      const rawName =
        input.name?.trim() ||
        result.suggestedName?.trim() ||
        deriveNameFromUrl(trimmedUrl);
      const intervalHours = Math.min(
        720,
        Math.max(1, Math.round(input.updateIntervalHours || result.updateIntervalHours || 24))
      );

      const profile: Profile = {
        id: crypto.randomUUID().replace(/-/g, ""),
        type: "remote",
        name: this.buildUniqueProfileName(rawName),
        path: result.path,
        url: trimmedUrl,
        subscriptionFormat: requestedFormat,
        sourceFormat: result.detectedFormat,
        lastConversionWarnings:
          result.warnings.length > 0 ? result.warnings.slice(0, 50) : undefined,
        autoUpdate: input.autoUpdate,
        updateIntervalHours: intervalHours,
        lastUpdatedAt: result.updatedAt,
        lastUpdateError: null,
        subscriptionUserinfo: result.userinfo ?? undefined,
        createTimestamp: result.updatedAt,
        updateTimestamp: result.updatedAt
      };

      this.addProfile(profile);
      return profile;
    } finally {
      this.importingRemoteCount.update((c) => Math.max(0, c - 1));
    }
  }

  async updateRemoteProfile(id: string): Promise<Profile> {
    const profile = this.getProfiles().find((p) => p.id === id);
    if (!profile) {
      throw new Error(this.i18n.t("profiles.error.profileNotFound"));
    }
    if (profile.type !== "remote" || !profile.url) {
      throw new Error(this.i18n.t("profiles.subscription.errorInvalidUrl"));
    }
    if (this.isUpdating(id)) {
      return profile;
    }

    this.setUpdating(id, true);
    try {
      const requestedFormat: SubscriptionFormat = profile.subscriptionFormat ?? "auto";
      const result = await invoke<RemoteProfileFetchResult>("fetch_remote_profile", {
        url: profile.url,
        existingPath: profile.path,
        format: requestedFormat
      });
      const current = this.getProfiles().find((p) => p.id === id) ?? profile;
      const updated: Profile = {
        ...current,
        path: result.path,
        sourceFormat: result.detectedFormat,
        lastConversionWarnings:
          result.warnings.length > 0 ? result.warnings.slice(0, 50) : undefined,
        lastUpdatedAt: result.updatedAt,
        updateTimestamp: result.updatedAt,
        lastUpdateError: null,
        subscriptionUserinfo: result.userinfo ?? current.subscriptionUserinfo
      };
      this.updateProfile(updated);
      return updated;
    } catch (err: unknown) {
      const message = err instanceof Error ? err.message : String(err);
      const current = this.getProfiles().find((p) => p.id === id);
      if (current) {
        this.updateProfile({
          ...current,
          lastUpdateError: message
        });
      }
      throw new Error(message, { cause: err });
    } finally {
      this.setUpdating(id, false);
    }
  }

  editRemoteProfileSettings(id: string, patch: EditRemoteProfileInput): void {
    const profiles = this.getProfiles();
    const index = profiles.findIndex((p) => p.id === id);
    if (index === -1) return;
    const trimmedName = patch.name.trim();
    const trimmedUrl = patch.url.trim();
    if (!trimmedName || !trimmedUrl) return;
    const intervalHours = Math.min(720, Math.max(1, Math.round(patch.updateIntervalHours || 24)));
    profiles[index] = {
      ...profiles[index],
      name: trimmedName,
      url: trimmedUrl,
      autoUpdate: patch.autoUpdate,
      updateIntervalHours: intervalHours,
      updateTimestamp: Date.now()
    };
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

  moveProfile(profileId: string, targetIndex: number): boolean {
    const profiles = this.getProfiles();
    if (profiles.length <= 1) return false;
    const fromIndex = profiles.findIndex((profile) => profile.id === profileId);
    if (fromIndex === -1) return false;

    const clampedTarget = Math.max(0, Math.min(profiles.length - 1, Math.trunc(targetIndex)));
    if (fromIndex === clampedTarget) return false;

    const [moved] = profiles.splice(fromIndex, 1);
    profiles.splice(clampedTarget, 0, moved);

    const normalized = profiles.map((item, idx) => ({ ...item, order: idx }));
    this.settingManager.set("profile.all", normalized);
    this.profilesBehaviorSubject.next(normalized);
    return true;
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
    const normalized = profiles.map((item, idx) => ({ ...item, order: idx }));
    this.settingManager.set("profile.all", normalized);
    const savedSelections = this.settingManager.get<Record<string, Record<string, string>>>("profile.selectedNodes");
    if (savedSelections && profile.id in savedSelections) {
      const nextSelections = { ...savedSelections };
      delete nextSelections[profile.id];
      this.settingManager.set("profile.selectedNodes", nextSelections);
    }
    this.profilesBehaviorSubject.next(normalized);
    if (this.selectedProfile === undefined) {
      this.logger.info("The selected profile has been deleted, will shutdown sing-box process");
      this.profileSelectedChangedBehaviorSubject.next(undefined);
    }
  }
}
