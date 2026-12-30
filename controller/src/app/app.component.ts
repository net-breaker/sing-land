import { ChangeDetectionStrategy, Component, inject, signal } from "@angular/core";
import { takeUntilDestroyed } from "@angular/core/rxjs-interop";
import { RouterLink, RouterLinkActive, RouterOutlet } from "@angular/router";
import { debounceTime } from "rxjs";
import { I18nService } from "./core/i18n/i18n.service";
import { Locale } from "./core/i18n/i18n.types";
import { TranslatePipe } from "./core/i18n/translate.pipe";
import { ConfigManager } from "./core/manager/config.manager";
import { SingboxService } from "./core/service/singbox.service";
import { UiIconComponent } from "./shared/ui/ui-icon.component";

@Component({
  selector: "app-root",
  imports: [RouterLink, RouterLinkActive, RouterOutlet, UiIconComponent, TranslatePipe],
  templateUrl: "./app.component.html",
  styleUrls: ["./app.component.less"],
  changeDetection: ChangeDetectionStrategy.OnPush
})
export class AppComponent {
  readonly i18n = inject(I18nService);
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

  setLocale(locale: Locale): void {
    this.i18n.setLocale(locale);
  }
}
