import { Injectable, inject } from "@angular/core";
import { delay } from "rxjs";
import { getLogger } from "../infrastructure/logger.infrastructure";
import { SingboxStatus } from "../infrastructure/singbox.infrastructure";
import { SingboxManager } from "../manager/singbox.manager";
import { Profile, ProfilesService } from "./profiles.service";

@Injectable({
  providedIn: "root"
})
export class SingboxService {
  private logger = getLogger("SingboxService");

  private readonly profilesService = inject(ProfilesService);
  private readonly singboxManager = inject(SingboxManager);

  singboxStatusChanged$ = this.singboxManager.singboxStatusChanged$;
  singboxLogs$ = this.singboxManager.singboxLogs$;

  constructor() {
    this.profilesService.profileSelectedChanged$.subscribe((profile) => {
      if (profile === undefined) {
        void this.singboxManager.stopSingbox();
      } else {
        this.logger.info("profile selected changed: ", profile.id);
        void this.changeProfile(profile).catch((err) => {
          this.logger.error("Failed to start sing-box for selected profile:", err);
        });
      }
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
    await this.profilesService.verifyProfile(selected);
    await this.singboxManager.startSingbox(selected.path);
  }

  async stop(): Promise<void> {
    await this.singboxManager.stopSingbox();
  }

  async reloadActiveProfile(): Promise<void> {
    if (!this.isActive()) return;
    const selected = this.profilesService.selectedProfile;
    if (!selected) return;
    await this.singboxManager.startSingbox(selected.path);
  }

  private isActive(): boolean {
    const status = this.singboxManager.currentStatus;
    return status === "running" || status === "starting";
  }

  private async changeProfile(profile: Profile): Promise<void> {
    await this.singboxManager.startSingbox(profile.path);
  }
}
