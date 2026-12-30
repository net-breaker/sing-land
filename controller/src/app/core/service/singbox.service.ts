import { Injectable, inject } from "@angular/core";
import { delay } from "rxjs";
import { getLogger } from "../infrastructure/logger.infrastructure";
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
        this.singboxManager.stopSingbox();
      } else {
        this.logger.info("profile selected changed: ", profile.id);
        this.changeProfile(profile);
      }
    });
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

  async reloadActiveProfile(): Promise<void> {
    const selected = this.profilesService.selectedProfile;
    if (!selected) return;
    await this.singboxManager.startSingbox(selected.path);
  }

  private async changeProfile(profile: Profile): Promise<void> {
    await this.singboxManager.startSingbox(profile.path);
  }
}
