import { ChangeDetectionStrategy, Component, inject, signal } from "@angular/core";
import { takeUntilDestroyed } from "@angular/core/rxjs-interop";
import { save } from "@tauri-apps/plugin-dialog";
import { timer } from "rxjs";
import { I18nService } from "src/app/core/i18n/i18n.service";
import { TranslatePipe } from "src/app/core/i18n/translate.pipe";
import { Log } from "src/app/core/infrastructure/singbox.infrastructure";
import { NotificationProvider } from "src/app/core/provider/notification.provider";
import { buildExportFileName, LogMonitorService } from "src/app/core/service/monitor-log.service";
import { formatError } from "src/app/core/utils/error.util";
import { UiIconComponent } from "src/app/shared/ui/ui-icon.component";

@Component({
  selector: "app-logs",
  imports: [UiIconComponent, TranslatePipe],
  templateUrl: "./logs.component.html",
  styleUrls: ["./logs.component.less"],
  changeDetection: ChangeDetectionStrategy.OnPush
})
export class LogsComponent {
  private readonly i18n = inject(I18nService);
  private readonly notificationProvider = inject(NotificationProvider);

  readonly levels = ["ALL", "INFO", "WARN", "ERROR", "DEBUG", "TRACE", "FATAL"] as const;
  readonly level = signal("ALL");
  readonly viewLogs = signal<Log[]>([]);
  readonly totalCount = signal(0);
  readonly exporting = signal(false);

  private allLogs: Log[] = [];
  private dirty = false;

  constructor(private logMonitorService: LogMonitorService) {
    this.logMonitorService.logs$.pipe(takeUntilDestroyed()).subscribe((logs) => {
      this.allLogs = logs;
      this.totalCount.set(logs.length);
      this.dirty = true;
    });

    timer(0, 300)
      .pipe(takeUntilDestroyed())
      .subscribe(() => {
        if (this.dirty) {
          this.dirty = false;
          this.refreshViewLogs();
        }
      });
  }

  onLevelChange(nextLevel: string): void {
    this.level.set(nextLevel);
    this.dirty = false;
    this.refreshViewLogs();
  }

  clear(): void {
    this.logMonitorService.clearLogs();
  }

  async exportLogs(): Promise<void> {
    if (this.exporting()) return;
    if (this.dirty) {
      this.dirty = false;
      this.refreshViewLogs();
    }
    const logsSnapshot = [...this.viewLogs()];
    if (logsSnapshot.length === 0) return;

    this.exporting.set(true);
    try {
      const targetPath = await save({
        title: this.i18n.t("logs.exportDialogTitle"),
        defaultPath: buildExportFileName(this.level()),
        filters: [{ name: this.i18n.t("logs.exportFilterName"), extensions: ["log", "txt"] }]
      });
      if (!targetPath) return;

      await this.logMonitorService.exportLogs(logsSnapshot, targetPath);
      await this.notificationProvider.notification(
        this.i18n.t("logs.notify.exportSuccessTitle"),
        this.i18n.t("logs.notify.exportSuccessBody", { path: targetPath })
      );
    } catch (err: unknown) {
      await this.notificationProvider.notification(
        this.i18n.t("logs.notify.exportFailed"),
        formatError(err)
      );
    } finally {
      this.exporting.set(false);
    }
  }

  levelLabel(level: string): string {
    return level === "ALL" ? this.i18n.t("logs.levelAll") : level;
  }

  levelTone(level: string): string {
    switch (level?.toUpperCase()) {
      case "INFO":
        return "info";
      case "WARN":
        return "warn";
      case "ERROR":
      case "FATAL":
        return "bad";
      default:
        return "muted";
    }
  }

  private refreshViewLogs(): void {
    const currentLevel = this.level();
    const filtered =
      currentLevel === "ALL" ? [...this.allLogs] : this.allLogs.filter((log) => log.level === currentLevel);
    this.viewLogs.set(filtered);
  }
}
