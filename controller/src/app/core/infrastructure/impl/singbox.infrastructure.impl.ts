import { NgZone } from "@angular/core";
import { invoke } from "@tauri-apps/api/core";
import { listen, UnlistenFn } from "@tauri-apps/api/event";
import { BehaviorSubject } from "rxjs";
import { NotificationProvider } from "../../provider/notification.provider";
import { getLogger } from "../logger.infrastructure";
import { Log, SingboxInfrastructure, SingboxStatus } from "../singbox.infrastructure";

const logger = getLogger("SingboxInfrastructure");

export class SingboxInfrastructureImpl implements SingboxInfrastructure {
  private singboxStatusChangedBehaviorSubject = new BehaviorSubject<SingboxStatus>("stopped");
  singboxStatusChanged$ = this.singboxStatusChangedBehaviorSubject.asObservable();

  private singboxLogsBehaviorSubject = new BehaviorSubject<Log | null>(null);
  singboxLogs$ = this.singboxLogsBehaviorSubject.asObservable();

  currentStatus: SingboxStatus = "stopped";
  private unlistenFns: UnlistenFn[] = [];

  constructor(private notificationProvider: NotificationProvider, private ngZone: NgZone) {}

  async init(): Promise<void> {
    const initialStatus = await invoke<SingboxStatus>("get_singbox_status");
    this.currentStatus = initialStatus;
    this.singboxStatusChangedBehaviorSubject.next(initialStatus);

    const unlistenStatus = await listen<SingboxStatus>("singbox://status", (event) => {
      this.ngZone.run(() => {
        this.currentStatus = event.payload;
        this.singboxStatusChangedBehaviorSubject.next(event.payload);
      });
    });

    const unlistenLog = await listen<Log>("singbox://log", (event) => {
      this.ngZone.run(() => {
        const log = event.payload;
        this.singboxLogsBehaviorSubject.next(log);
        if (log.level === "FATAL") {
          this.notificationProvider.notification("Error", log.message);
        }
      });
    });

    this.unlistenFns.push(unlistenStatus, unlistenLog);
  }

  async startSingbox(profilePath: string): Promise<void> {
    try {
      await invoke<void>("start_singbox", { profilePath });
    } catch (e) {
      logger.error("Start singbox failed:", e);
      throw e;
    }
  }

  async restartSingbox(profilePath: string): Promise<void> {
    try {
      await invoke<void>("restart_singbox", { profilePath });
    } catch (e) {
      logger.error("Restart singbox failed:", e);
      throw e;
    }
  }

  async stopSingbox(): Promise<void> {
    if (this.currentStatus !== "running" && this.currentStatus !== "starting") return;
    await invoke<void>("stop_singbox");
  }
}
