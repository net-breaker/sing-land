import { ChangeDetectionStrategy, Component, DestroyRef, computed, inject, signal } from "@angular/core";
import { takeUntilDestroyed } from "@angular/core/rxjs-interop";
import { save } from "@tauri-apps/plugin-dialog";
import { UiTooltipDirective } from "@singland/shared";
import { timer } from "rxjs";
import { I18nService } from "src/app/core/i18n/i18n.service";
import { TranslatePipe } from "src/app/core/i18n/translate.pipe";
import { Log } from "src/app/core/infrastructure/singbox.infrastructure";
import { NotificationProvider } from "src/app/core/provider/notification.provider";
import { buildExportFileName, LogMonitorService } from "src/app/core/service/monitor-log.service";
import { formatError } from "src/app/core/utils/error.util";
import { UiIconComponent } from "src/app/shared/ui/ui-icon.component";
import { SelectOption, UiSelectComponent } from "src/app/shared/ui/ui-select.component";

@Component({
  selector: "app-logs",
  imports: [UiIconComponent, UiSelectComponent, UiTooltipDirective, TranslatePipe],
  templateUrl: "./logs.component.html",
  styleUrls: ["./logs.component.less"],
  changeDetection: ChangeDetectionStrategy.OnPush
})
export class LogsComponent {
  private readonly destroyRef = inject(DestroyRef);
  private readonly i18n = inject(I18nService);
  private readonly notificationProvider = inject(NotificationProvider);

  readonly levels = ["ALL", "INFO", "WARN", "ERROR", "DEBUG", "TRACE", "FATAL"] as const;
  readonly level = signal("ALL");
  readonly searchQuery = signal("");
  readonly paused = signal(false);
  readonly viewLogs = signal<Log[]>([]);
  readonly totalCount = signal(0);
  readonly exporting = signal(false);
  readonly copiedIndex = signal<number | null>(null);

  private allLogs: Log[] = [];
  private pausedSnapshot: Log[] | null = null;
  private dirty = false;
  private copyTimer: ReturnType<typeof setTimeout> | null = null;

  readonly levelSelectOptions = computed<SelectOption[]>(() =>
    this.levels.map((item) => ({
      value: item,
      label: item === "ALL" ? this.i18n.t("logs.levelAllOption") : item
    }))
  );

  readonly hasActiveFilter = computed<boolean>(
    () => this.level() !== "ALL" || this.searchQuery().trim().length > 0
  );

  constructor(private logMonitorService: LogMonitorService) {
    this.logMonitorService.logs$.pipe(takeUntilDestroyed()).subscribe((logs) => {
      this.allLogs = logs;
      this.totalCount.set(logs.length);
      if (!this.paused()) {
        this.dirty = true;
      }
    });

    timer(0, 300)
      .pipe(takeUntilDestroyed())
      .subscribe(() => {
        if (this.dirty && !this.paused()) {
          this.dirty = false;
          this.refreshViewLogs();
        }
      });

    this.destroyRef.onDestroy(() => {
      if (this.copyTimer !== null) {
        clearTimeout(this.copyTimer);
      }
    });
  }

  togglePause(): void {
    const next = !this.paused();
    this.paused.set(next);
    if (next) {
      this.pausedSnapshot = [...this.allLogs];
    } else {
      this.pausedSnapshot = null;
      this.dirty = false;
      this.refreshViewLogs();
    }
  }

  onLevelChange(nextLevel: string): void {
    this.level.set(nextLevel);
    this.dirty = false;
    this.refreshViewLogs();
  }

  onSearchInput(event: Event): void {
    const target = event.target as HTMLInputElement | null;
    if (!target) return;
    this.searchQuery.set(target.value);
    this.dirty = false;
    this.refreshViewLogs();
  }

  clearSearch(): void {
    this.searchQuery.set("");
    this.dirty = false;
    this.refreshViewLogs();
  }

  clearFilters(): void {
    this.level.set("ALL");
    this.searchQuery.set("");
    this.dirty = false;
    this.refreshViewLogs();
  }

  clear(): void {
    this.pausedSnapshot = this.paused() ? [] : null;
    this.logMonitorService.clearLogs();
    if (this.paused()) {
      this.refreshViewLogs();
    }
  }

  async copyLog(log: Log, index: number): Promise<void> {
    const line = `[${log.time}] [${log.level}] ${log.message}`;
    try {
      await navigator.clipboard.writeText(line);
      this.copiedIndex.set(index);
      if (this.copyTimer !== null) {
        clearTimeout(this.copyTimer);
      }
      this.copyTimer = setTimeout(() => {
        this.copiedIndex.set(null);
        this.copyTimer = null;
      }, 1500);
    } catch {
      // Clipboard may be unavailable when unfocused
    }
  }

  async exportLogs(): Promise<void> {
    if (this.exporting()) return;
    if (this.dirty && !this.paused()) {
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
    const source = this.paused() && this.pausedSnapshot !== null ? this.pausedSnapshot : this.allLogs;
    const currentLevel = this.level();
    const query = this.searchQuery().trim().toLowerCase();

    let filtered =
      currentLevel === "ALL" ? [...source] : source.filter((log) => log.level === currentLevel);
    if (query) {
      filtered = filtered.filter(
        (log) =>
          log.message.toLowerCase().includes(query) ||
          log.level.toLowerCase().includes(query) ||
          log.time.toLowerCase().includes(query)
      );
    }
    this.viewLogs.set(filtered);
  }
}
