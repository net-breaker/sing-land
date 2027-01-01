import { Injectable, inject } from "@angular/core";
import { delay } from "rxjs";
import { getLogger } from "../infrastructure/logger.infrastructure";
import { SingboxStatus } from "../infrastructure/singbox.infrastructure";
import { SettingManager } from "../manager/setting.manager";
import { SingboxManager } from "../manager/singbox.manager";
import { Profile, ProfilesService } from "./profiles.service";

const SINGBOX_ENABLED_KEY = "singbox.enabled";

@Injectable({
  providedIn: "root"
})
export class SingboxService {
  private logger = getLogger("SingboxService");

  private readonly profilesService = inject(ProfilesService);
  private readonly singboxManager = inject(SingboxManager);
  private readonly settingManager = inject(SettingManager);

  singboxStatusChanged$ = this.singboxManager.singboxStatusChanged$;
  singboxLogs$ = this.singboxManager.singboxLogs$;

  private initialized = false;

  constructor() {
    this.profilesService.profileSelectedChanged$.subscribe((profile) => {
      const isInitial = !this.initialized;
      this.initialized = true;

      if (profile === undefined) {
        if (!isInitial) {
          this.setPersistedEnabled(false);
        }
        void this.singboxManager.stopSingbox();
        return;
      }

      if (isInitial) {
        if (!this.getPersistedEnabled()) {
          this.logger.info("Skip auto-starting sing-box on startup (remembered switch state is off)");
          return;
        }
        if (this.isActive()) {
          this.logger.info("Sing-box is already starting/running from backend auto-start:", profile.id);
          return;
        }
        this.logger.info("Auto-starting sing-box for selected profile:", profile.id);
        void this.changeProfile(profile).catch((err) => {
          this.logger.error("Failed to start sing-box for selected profile:", err);
        });
        return;
      }

      if (this.profilesService.consumeExternalAlreadyRestarted(profile.id)) {
        this.logger.info("Profile switched & restarted from backend:", profile.id);
        return;
      }

      if (!this.isActive()) {
        this.logger.info("Profile selected changed while sing-box is stopped:", profile.id);
        return;
      }

      this.logger.info("profile selected changed: ", profile.id);
      void this.changeProfile(profile).catch((err) => {
        this.logger.error("Failed to start sing-box for selected profile:", err);
      });
    });

    this.profilesService.profileHotReloaded$.subscribe((profile) => {
      if (!this.isActive()) return;
      this.logger.info("profile file hot reloaded: ", profile.id);
      void this.changeProfile(profile).catch((err) => {
        this.logger.error("Failed to hot reload sing-box profile:", err);
      });
    });
  }

  get currentStatus(): SingboxStatus {
    return this.singboxManager.currentStatus;
  }

  isRunning(): Promise<boolean> {
    return new Promise((resolve) => {
      let times = 2;
      const subscription = this.singboxStatusChanged$.pipe(delay(300)).subscribe({
        next: (status) => {
          if (status === "running") {
            subscription.unsubscribe();
            resolve(true);
          } else if (--times === 0) {
            subscription.unsubscribe();
            resolve(false);
          }
        }
      });
    });
  }

  async start(): Promise<void> {
    const selected = this.profilesService.selectedProfile;
    if (!selected) {
      throw new Error("NO_PROFILE_SELECTED");
    }
    await this.singboxManager.startSingbox(selected.path);
    this.setPersistedEnabled(true);
  }

  async stop(): Promise<void> {
    await this.singboxManager.stopSingbox();
    this.setPersistedEnabled(false);
  }

  async restart(): Promise<void> {
    const selected = this.profilesService.selectedProfile;
    if (!selected) {
      throw new Error("NO_PROFILE_SELECTED");
    }
    await this.singboxManager.startSingbox(selected.path);
    this.setPersistedEnabled(true);
  }

  async reloadActiveProfile(): Promise<void> {
    if (!this.isActive()) return;
    const selected = this.profilesService.selectedProfile;
    if (!selected) return;
    await this.singboxManager.startSingbox(selected.path);
  }

  private getPersistedEnabled(): boolean {
    return this.settingManager.get<boolean>(SINGBOX_ENABLED_KEY, false) === true;
  }

  private setPersistedEnabled(enabled: boolean): void {
    this.settingManager.set(SINGBOX_ENABLED_KEY, enabled);
  }

  private isActive(): boolean {
    const status = this.singboxManager.currentStatus;
    return (
      status === "running" ||
      status === "starting" ||
      status === "installing" ||
      status === "restarting"
    );
  }

  private async changeProfile(profile: Profile): Promise<void> {
    await this.singboxManager.startSingbox(profile.path);
  }
}
