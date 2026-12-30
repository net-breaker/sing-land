import { ChangeDetectionStrategy, Component, DestroyRef, inject, input, output, signal } from "@angular/core";
import { TranslatePipe } from "src/app/core/i18n/translate.pipe";
import { ConnectionRecord } from "src/app/core/service/connections.service";
import { UiIconComponent } from "src/app/shared/ui/ui-icon.component";
import { UiModalComponent } from "src/app/shared/ui/ui-modal.component";
import {
  formatConnectionElapsed,
  formatConnectionStartTime,
  formatTrafficBytes,
  formatTrafficSpeed,
  getNetworkTone
} from "../connection-format.util";

@Component({
  selector: "app-connection-detail-modal",
  standalone: true,
  imports: [UiIconComponent, UiModalComponent, TranslatePipe],
  templateUrl: "./connection-detail-modal.component.html",
  styleUrls: ["./connection-detail-modal.component.less"],
  changeDetection: ChangeDetectionStrategy.OnPush
})
export class ConnectionDetailModalComponent {
  private readonly destroyRef = inject(DestroyRef);

  readonly connection = input<ConnectionRecord | null>(null);
  readonly nowMs = input.required<number>();
  readonly closing = input<boolean>(false);

  readonly dismissed = output<void>();
  readonly closeRequested = output<ConnectionRecord>();

  readonly copiedField = signal<string | null>(null);
  private copyResetTimer: ReturnType<typeof setTimeout> | null = null;

  readonly formatBytes = formatTrafficBytes;
  readonly formatSpeed = formatTrafficSpeed;
  readonly formatStartTime = formatConnectionStartTime;
  readonly networkTone = getNetworkTone;

  constructor() {
    this.destroyRef.onDestroy(() => {
      if (this.copyResetTimer !== null) {
        clearTimeout(this.copyResetTimer);
      }
    });
  }

  elapsed(conn: ConnectionRecord): string {
    return formatConnectionElapsed(conn, this.nowMs());
  }

  onCancel(): void {
    this.copiedField.set(null);
    this.dismissed.emit();
  }

  onConfirm(): void {
    const conn = this.connection();
    if (!conn || !conn.active) {
      this.onCancel();
      return;
    }
    this.closeRequested.emit(conn);
  }

  async copyText(field: string, value: string): Promise<void> {
    if (!value) return;
    try {
      await navigator.clipboard.writeText(value);
      this.copiedField.set(field);
      if (this.copyResetTimer !== null) {
        clearTimeout(this.copyResetTimer);
      }
      this.copyResetTimer = setTimeout(() => {
        this.copiedField.set(null);
      }, 1500);
    } catch {
      // Clipboard write may fail if document lacks focus
    }
  }
}
