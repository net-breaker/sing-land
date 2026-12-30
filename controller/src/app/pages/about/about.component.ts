import { ChangeDetectionStrategy, Component } from "@angular/core";
import { openUrl } from "@tauri-apps/plugin-opener";

@Component({
  selector: "app-about",
  templateUrl: "./about.component.html",
  styleUrls: ["./about.component.less"],
  changeDetection: ChangeDetectionStrategy.OnPush
})
export class AboutComponent {
  openExternalLink(url: string) {
    openUrl(url);
  }
}
