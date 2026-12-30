import { BehaviorSubject } from "rxjs";
import { getLogger } from "../infrastructure/logger.infrastructure";
import { SingboxInfrastructure, SingboxStatus } from "../infrastructure/singbox.infrastructure";

export class SingboxManager {
  private logger = getLogger("SingboxManager");

  singboxStatusChanged$: SingboxInfrastructure["singboxStatusChanged$"];
  singboxLogs$: SingboxInfrastructure["singboxLogs$"];

  private singboxConfigChangedBehaviorSubject = new BehaviorSubject<undefined | true>(undefined);
  singboxConfigChanged$ = this.singboxConfigChangedBehaviorSubject.asObservable();

  constructor(private singboxInfrastructure: SingboxInfrastructure) {
    this.singboxStatusChanged$ = this.singboxInfrastructure.singboxStatusChanged$;
    this.singboxLogs$ = this.singboxInfrastructure.singboxLogs$;
  }

  get currentStatus(): SingboxStatus {
    return this.singboxInfrastructure.currentStatus;
  }

  async startSingbox(profilePath: string): Promise<void> {
    await this.stopSingbox();
    await this.singboxInfrastructure.restartSingbox(profilePath);
    this.resetSystemProxy();
    this.singboxConfigChangedBehaviorSubject.next(true);
  }

  async stopSingbox(): Promise<void> {
    const status = this.singboxInfrastructure.currentStatus;
    if (status === "running" || status === "starting") {
      await this.singboxInfrastructure.stopSingbox();
    }
  }

  private resetSystemProxy(): void {
    this.logger.warn("resetSystemProxy not implemented");
  }
}
