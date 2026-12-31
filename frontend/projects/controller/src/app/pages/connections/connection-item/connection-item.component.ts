import { ChangeDetectionStrategy, Component, computed, input, output } from "@angular/core";
import { TranslatePipe } from "src/app/core/i18n/translate.pipe";
import {
  AppMetadataDto,
  resolveAppDisplayName,
  resolveAppIconDataUrl
} from "src/app/core/service/app-metadata.service";
import { ConnectionRecord } from "src/app/core/service/connections.service";
import { UiIconComponent } from "src/app/shared/ui/ui-icon.component";
import { UiTooltipDirective } from "@singland/shared";
import {
  formatConnectionElapsed,
  formatTrafficBytes,
  formatTrafficSpeed,
  getNetworkTone
} from "../connection-format.util";
import { extractConnectionQuickTargets } from "../connection-quick-rule.util";

export interface ConnectionQuickMenuEvent {
  connection: ConnectionRecord;
  x: number;
  y: number;
}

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
  readonly quickRuleDisabled = input<boolean>(false);
  readonly appMetadata = input<ReadonlyMap<string, AppMetadataDto>>(new Map());

  readonly inspect = output<ConnectionRecord>();
  readonly closeOne = output<ConnectionRecord>();
  readonly quickRuleMenu = output<ConnectionQuickMenuEvent>();

  readonly formatBytes = formatTrafficBytes;
  readonly formatSpeed = formatTrafficSpeed;
  readonly networkTone = getNetworkTone;

  readonly hasQuickRuleTargets = computed<boolean>(() => {
    const targets = extractConnectionQuickTargets(this.connection());
    return Boolean(targets.defaultHostTarget || targets.defaultProcessTarget);
  });

  readonly processDisplayName = computed<string>(() => {
    const conn = this.connection();
    if (!conn.processName) return "";
    return (
      resolveAppDisplayName(conn.metadata.processPath, conn.processName, this.appMetadata()) ||
      conn.processName
    );
  });

  readonly processIconUrl = computed<string | null>(() => {
    const conn = this.connection();
    if (!conn.metadata.processPath) return null;
    return resolveAppIconDataUrl(conn.metadata.processPath, this.appMetadata());
  });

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

  onQuickRuleButtonClick(event: MouseEvent): void {
    event.stopPropagation();
    if (!this.hasQuickRuleTargets() || this.quickRuleDisabled()) return;
    const btn = event.currentTarget as HTMLElement | null;
    if (btn) {
      const rect = btn.getBoundingClientRect();
      this.quickRuleMenu.emit({
        connection: this.connection(),
        x: rect.right - 248,
        y: rect.bottom + 6
      });
    } else {
      this.quickRuleMenu.emit({
        connection: this.connection(),
        x: event.clientX,
        y: event.clientY
      });
    }
  }

  onContextMenu(event: MouseEvent): void {
    if (!this.hasQuickRuleTargets() || this.quickRuleDisabled()) return;
    event.preventDefault();
    event.stopPropagation();
    this.quickRuleMenu.emit({
      connection: this.connection(),
      x: event.clientX,
      y: event.clientY
    });
  }
}
