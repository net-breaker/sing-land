import { ChangeDetectionStrategy, Component, inject } from "@angular/core";
import { openUrl } from "@tauri-apps/plugin-opener";
import { TranslationKey } from "src/app/core/i18n/i18n.types";
import { TranslatePipe } from "src/app/core/i18n/translate.pipe";
import { ConfigManager } from "src/app/core/manager/config.manager";
import { UpdaterService } from "src/app/core/service/updater.service";
import { DurationTimePipe } from "src/app/pipe/duration-time.pipe";
import { UiIconComponent } from "src/app/shared/ui/ui-icon.component";

interface OpenSourceCredit {
  name: string;
  descriptionKey: TranslationKey;
  url: string;
}

@Component({
  selector: "app-about",
  imports: [UiIconComponent, TranslatePipe, DurationTimePipe],
  templateUrl: "./about.component.html",
  styleUrls: ["./about.component.less"],
  changeDetection: ChangeDetectionStrategy.OnPush
})
export class AboutComponent {
  readonly updater = inject(UpdaterService);
  readonly version: string;
  readonly platform: string;
  readonly arch: string;

  readonly credits: OpenSourceCredit[] = [
    { name: "sing-box", descriptionKey: "about.credits.singbox", url: "https://github.com/SagerNet/sing-box" },
    { name: "sing-geoip", descriptionKey: "about.credits.singGeoip", url: "https://github.com/SagerNet/sing-geoip" },
    { name: "Tauri", descriptionKey: "about.credits.tauri", url: "https://github.com/tauri-apps/tauri" },
    { name: "Angular", descriptionKey: "about.credits.angular", url: "https://github.com/angular/angular" },
    { name: "Monaco Editor", descriptionKey: "about.credits.monaco", url: "https://github.com/microsoft/monaco-editor" }
  ];

  constructor(configManager: ConfigManager) {
    this.version = configManager.version;
    this.platform = configManager.platform;
    this.arch = configManager.arch;
  }

  onCheckUpdates(): void {
    if (this.updater.hasAvailableUpdate()) {
      this.updater.openModal();
      return;
    }
    void this.updater.checkForUpdates(true);
  }

  openExternalLink(url: string): void {
    openUrl(url).catch(() => {
      window.open(url, "_blank", "noopener,noreferrer");
    });
  }
}
