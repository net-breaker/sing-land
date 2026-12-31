import { ChangeDetectionStrategy, Component, computed, input, output } from "@angular/core";
import { TranslatePipe } from "src/app/core/i18n/translate.pipe";
import { ProxyNode } from "src/app/core/service/nodes.service";
import { UiIconComponent } from "src/app/shared/ui/ui-icon.component";
import { UiTooltipDirective } from "@singland/shared";

@Component({
  selector: "app-node-tile",
  imports: [UiIconComponent, UiTooltipDirective, TranslatePipe],
  templateUrl: "./node-tile.component.html",
  styleUrls: ["./node-tile.component.less"],
  changeDetection: ChangeDetectionStrategy.OnPush
})
export class NodeTileComponent {
  readonly node = input.required<ProxyNode>();
  readonly active = input(false);
  readonly selectable = input(false);
  readonly switching = input(false);
  readonly testing = input(false);
  readonly editable = input(false);

  readonly selectNode = output<void>();
  readonly testDelay = output<void>();
  readonly editConfig = output<void>();

  readonly delayTone = computed<"good" | "warn" | "bad" | "untested">(() => {
    const delay = this.node().delay;
    if (delay === undefined) return "untested";
    if (delay <= 0) return "bad";
    if (delay <= 250) return "good";
    if (delay <= 600) return "warn";
    return "bad";
  });

  onSelect(): void {
    if (!this.selectable() || this.active()) return;
    this.selectNode.emit();
  }

  onTestDelay(event: MouseEvent): void {
    event.stopPropagation();
    this.testDelay.emit();
  }

  onEditConfig(event: MouseEvent): void {
    event.stopPropagation();
    this.editConfig.emit();
  }
}
