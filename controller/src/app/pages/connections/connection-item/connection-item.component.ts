import { ChangeDetectionStrategy, Component, input, output } from "@angular/core";
import { TranslatePipe } from "src/app/core/i18n/translate.pipe";
import { ConnectionRecord } from "src/app/core/service/connections.service";
import { UiIconComponent } from "src/app/shared/ui/ui-icon.component";
import { UiTooltipDirective } from "src/app/shared/ui/ui-tooltip.directive";
import {
  formatConnectionElapsed,
  formatTrafficBytes,
  formatTrafficSpeed,
  getNetworkTone
} from "../connection-format.util";

@Component({
  selector: "app-connection-item",
  standalone: true,
  imports: [UiIconComponent, UiTooltipDirective, TranslatePipe],
  templateUrl: "./connection-item.component.html",
  styleUrls: ["./connection-item.component.less"],
  changeDetection: ChangeDetectionStrategy.OnPush
})
export class ConnectionItemComponent {
  readonly connection = input.required<ConnectionRecord>();
  readonly nowMs = input.required<number>();
  readonly closing = input<boolean>(false);

  readonly inspect = output<ConnectionRecord>();
  readonly closeOne = output<ConnectionRecord>();

  readonly formatBytes = formatTrafficBytes;
  readonly formatSpeed = formatTrafficSpeed;
  readonly networkTone = getNetworkTone;

  elapsed(): string {
    return formatConnectionElapsed(this.connection(), this.nowMs());
  }

  onInspect(): void {
    this.inspect.emit(this.connection());
  }

  onClose(event: MouseEvent): void {
    event.stopPropagation();
    this.closeOne.emit(this.connection());
  }
}
