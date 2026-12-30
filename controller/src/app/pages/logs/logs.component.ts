import { ChangeDetectionStrategy, Component, signal } from "@angular/core";
import { takeUntilDestroyed } from "@angular/core/rxjs-interop";
import { FormsModule } from "@angular/forms";
import { NzEmptyModule } from "ng-zorro-antd/empty";
import { NzIconModule } from "ng-zorro-antd/icon";
import { NzListModule } from "ng-zorro-antd/list";
import { NzRadioModule } from "ng-zorro-antd/radio";
import { timer } from "rxjs";
import { Log } from "src/app/core/infrastructure/singbox.infrastructure";
import { LogMonitorService } from "src/app/core/service/monitor-log.service";

@Component({
  selector: "app-logs",
  imports: [FormsModule, NzEmptyModule, NzIconModule, NzListModule, NzRadioModule],
  templateUrl: "./logs.component.html",
  styleUrls: ["./logs.component.less"],
  changeDetection: ChangeDetectionStrategy.OnPush
})
export class LogsComponent {
  readonly level = signal("ALL");
  readonly viewLogs = signal<Log[]>([]);

  private allLogs: Log[] = [];
  private dirty = false;

  constructor(private logMonitorService: LogMonitorService) {
    this.logMonitorService.logs$.pipe(takeUntilDestroyed()).subscribe((logs) => {
      this.allLogs = logs;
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

  private refreshViewLogs(): void {
    const currentLevel = this.level();
    const filtered =
      currentLevel === "ALL" ? [...this.allLogs] : this.allLogs.filter((log) => log.level === currentLevel);
    this.viewLogs.set(filtered);
  }
}
