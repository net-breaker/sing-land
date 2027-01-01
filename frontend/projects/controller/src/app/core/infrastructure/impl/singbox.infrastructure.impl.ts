import { invoke } from "@tauri-apps/api/core";
import { listen, UnlistenFn } from "@tauri-apps/api/event";
import { BehaviorSubject } from "rxjs";
import { I18nService } from "../../i18n/i18n.service";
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

  constructor(
    private notificationProvider: NotificationProvider,
    private i18n: I18nService
  ) {}

  async init(): Promise<void> {
    let receivedLiveStatus = false;

    const [initialStatus, unlistenStatus, unlistenLog, unlistenPrivilege] = await Promise.all([
      invoke<SingboxStatus>("get_singbox_status"),
      listen<SingboxStatus>("singbox://status", (event) => {
        receivedLiveStatus = true;
        this.currentStatus = event.payload;
        this.singboxStatusChangedBehaviorSubject.next(event.payload);
      }),
      listen<Log>("singbox://log", (event) => {
        const log = event.payload;
        this.singboxLogsBehaviorSubject.next(log);
        if (log.level === "FATAL") {
          this.notificationProvider.notification(this.i18n.t("common.error"), log.message);
        }
      }),
      listen<{ required: boolean; reasons: string[] }>("singbox://privilege-required", () => {
        this.notificationProvider.notification(
          this.i18n.t("profiles.notify.privilegeRequiredTitle"),
          this.i18n.t("profiles.notify.privilegeRequiredBody")
        );
      })
    ]);

    if (!receivedLiveStatus) {
      this.currentStatus = initialStatus;
      this.singboxStatusChangedBehaviorSubject.next(initialStatus);
    }

    this.unlistenFns.push(unlistenStatus, unlistenLog, unlistenPrivilege);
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
    if (
      this.currentStatus !== "running" &&
      this.currentStatus !== "starting" &&
      this.currentStatus !== "restarting"
    ) {
      return;
    }
    await invoke<void>("stop_singbox");
  }
}
