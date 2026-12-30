import { ChangeDetectionStrategy, Component, inject, signal } from "@angular/core";
import { takeUntilDestroyed } from "@angular/core/rxjs-interop";
import { timer } from "rxjs";
import { I18nService } from "src/app/core/i18n/i18n.service";
import { TranslatePipe } from "src/app/core/i18n/translate.pipe";
import { Log } from "src/app/core/infrastructure/singbox.infrastructure";
import { LogMonitorService } from "src/app/core/service/monitor-log.service";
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

  readonly levels = ["ALL", "INFO", "WARN", "ERROR", "DEBUG", "TRACE", "FATAL"] as const;
  readonly level = signal("ALL");
  readonly viewLogs = signal<Log[]>([]);
  readonly totalCount = signal(0);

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
