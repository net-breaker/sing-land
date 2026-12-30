import { ChangeDetectionStrategy, Component } from "@angular/core";
import { openUrl } from "@tauri-apps/plugin-opener";
import { TranslationKey } from "src/app/core/i18n/i18n.types";
import { TranslatePipe } from "src/app/core/i18n/translate.pipe";
import { ConfigManager } from "src/app/core/manager/config.manager";
import { UiIconComponent } from "src/app/shared/ui/ui-icon.component";

interface OpenSourceCredit {
  name: string;
  descriptionKey: TranslationKey;
  url: string;
}

@Component({
  selector: "app-about",
  imports: [UiIconComponent, TranslatePipe],
  templateUrl: "./about.component.html",
  styleUrls: ["./about.component.less"],
  changeDetection: ChangeDetectionStrategy.OnPush
})
export class AboutComponent {
  readonly version: string;
  readonly platform: string;
  readonly arch: string;

  readonly credits: OpenSourceCredit[] = [
    { name: "sing-box", descriptionKey: "about.credits.singbox", url: "https://github.com/SagerNet/sing-box/" },
    { name: "Tauri", descriptionKey: "about.credits.tauri", url: "https://github.com/tauri-apps/tauri/" },
    { name: "Angular", descriptionKey: "about.credits.angular", url: "https://github.com/angular/angular/" },
    { name: "Monaco Editor", descriptionKey: "about.credits.monaco", url: "https://github.com/microsoft/monaco-editor/" },
    { name: "Wireit", descriptionKey: "about.credits.wireit", url: "https://github.com/google/wireit/" }
  ];

  constructor(configManager: ConfigManager) {
    this.version = configManager.version;
    this.platform = configManager.platform;
    this.arch = configManager.arch;
  }

  openExternalLink(url: string): void {
    openUrl(url).catch(() => {
      window.open(url, "_blank", "noopener,noreferrer");
    });
  }
}
