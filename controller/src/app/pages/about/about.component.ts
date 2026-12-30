import { ChangeDetectionStrategy, Component } from "@angular/core";
import { openUrl } from "@tauri-apps/plugin-opener";
import { ConfigManager } from "src/app/core/manager/config.manager";
import { UiIconComponent } from "src/app/shared/ui/ui-icon.component";

interface OpenSourceCredit {
  name: string;
  description: string;
  url: string;
}

@Component({
  selector: "app-about",
  imports: [UiIconComponent],
  templateUrl: "./about.component.html",
  styleUrls: ["./about.component.less"],
  changeDetection: ChangeDetectionStrategy.OnPush
})
export class AboutComponent {
  readonly version: string;
  readonly platform: string;
  readonly arch: string;

  readonly credits: OpenSourceCredit[] = [
    { name: "sing-box", description: "Universal proxy platform core", url: "https://github.com/SagerNet/sing-box/" },
    { name: "Tauri", description: "Lightweight native desktop runtime", url: "https://github.com/tauri-apps/tauri/" },
    { name: "Angular", description: "Frontend application framework", url: "https://github.com/angular/angular/" },
    { name: "Monaco Editor", description: "Built-in JSON configuration editor", url: "https://github.com/microsoft/monaco-editor/" },
    { name: "Wireit", description: "Task runner and build orchestration", url: "https://github.com/google/wireit/" }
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
