import { ChangeDetectionStrategy, Component, signal } from "@angular/core";
import { takeUntilDestroyed } from "@angular/core/rxjs-interop";
import { RouterLink, RouterOutlet } from "@angular/router";
import { NzIconModule } from "ng-zorro-antd/icon";
import { NzLayoutModule } from "ng-zorro-antd/layout";
import { NzMenuModule } from "ng-zorro-antd/menu";
import { debounceTime } from "rxjs";
import { ConfigManager } from "./core/manager/config.manager";
import { SingboxService } from "./core/service/singbox.service";

@Component({
  selector: "app-root",
  imports: [RouterLink, RouterOutlet, NzLayoutModule, NzMenuModule, NzIconModule],
  templateUrl: "./app.component.html",
  styleUrls: ["./app.component.less"],
  changeDetection: ChangeDetectionStrategy.OnPush
})
export class AppComponent {
  readonly platform: string;
  readonly version: string;
  readonly status = signal<"running" | "stopped">("stopped");

  constructor(configManager: ConfigManager, singboxService: SingboxService) {
    this.platform = configManager.platform;
    this.version = configManager.version;

    singboxService.singboxStatusChanged$
      .pipe(
        // selected unmatched local profile
        // cause the animation transitions to look unnatural
        debounceTime(300),
        takeUntilDestroyed()
      )
      .subscribe({
        next: (status) => {
          switch (status) {
            case "connected":
            case "running":
              this.status.set("running");
              break;
            default:
              this.status.set("stopped");
              break;
          }
        }
      });
  }
}
