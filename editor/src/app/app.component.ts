import { ChangeDetectionStrategy, Component } from "@angular/core";
import { RouterOutlet } from "@angular/router";
import { AlertHostComponent } from "./shared/ui/alert-host.component";

@Component({
  selector: "app-root",
  imports: [RouterOutlet, AlertHostComponent],
  templateUrl: "./app.component.html",
  styleUrls: ["./app.component.less"],
  changeDetection: ChangeDetectionStrategy.OnPush
})
export class AppComponent {
  title = "editor";
}
