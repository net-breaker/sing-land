import {
  ChangeDetectionStrategy,
  Component,
  OnDestroy,
  computed,
  effect,
  input,
  output,
  signal
} from "@angular/core";
import { TranslatePipe } from "src/app/core/i18n/translate.pipe";
import { LanAddressDto } from "src/app/core/service/developer-tools.service";
import { UiIconComponent } from "src/app/shared/ui/ui-icon.component";
import { UiModalComponent } from "src/app/shared/ui/ui-modal.component";

@Component({
  selector: "app-lan-share-modal",
  standalone: true,
  imports: [TranslatePipe, UiIconComponent, UiModalComponent],
  templateUrl: "./lan-share-modal.component.html",
  styleUrls: ["./lan-share-modal.component.less"],
  changeDetection: ChangeDetectionStrategy.OnPush
})
export class LanShareModalComponent implements OnDestroy {
  readonly open = input<boolean>(false);
  readonly port = input<number>(7890);
  readonly coreRunning = input<boolean>(false);
  readonly addresses = input<LanAddressDto[]>([]);
  readonly loading = input<boolean>(false);

  readonly closed = output<void>();
  readonly refreshRequested = output<void>();

  readonly selectedIp = signal<string>("");
  readonly copiedField = signal<string | null>(null);

  private copyResetTimer?: ReturnType<typeof setTimeout>;

  readonly activeAddress = computed<LanAddressDto | null>(() => {
    const list = this.addresses();
    if (list.length === 0) return null;
    const chosen = this.selectedIp();
    return list.find((item) => item.ip === chosen) ?? list[0];
  });

  readonly activeIp = computed<string>(() => this.activeAddress()?.ip ?? "");

  readonly httpProxyUrl = computed<string>(() => {
    const ip = this.activeIp();
    return ip ? `http://${ip}:${this.port()}` : "";
  });

  readonly socksProxyUrl = computed<string>(() => {
    const ip = this.activeIp();
    return ip ? `socks5://${ip}:${this.port()}` : "";
  });

  constructor() {
    effect(() => {
      const list = this.addresses();
      const current = this.selectedIp();
      if (list.length === 0) {
        this.selectedIp.set("");
      } else if (!list.some((item) => item.ip === current)) {
        this.selectedIp.set(list[0].ip);
      }
    });
  }

  ngOnDestroy(): void {
    if (this.copyResetTimer) {
      clearTimeout(this.copyResetTimer);
    }
  }

  onSelectAddress(ip: string): void {
    this.selectedIp.set(ip);
  }

  async copyValue(field: string, value: string): Promise<void> {
    if (!value) return;
    try {
      await navigator.clipboard.writeText(value);
      this.copiedField.set(field);
      if (this.copyResetTimer) clearTimeout(this.copyResetTimer);
      this.copyResetTimer = setTimeout(() => {
        this.copiedField.set(null);
        this.copyResetTimer = undefined;
      }, 1600);
    } catch {
      // Clipboard may be unavailable when unfocused
    }
  }

  onClose(): void {
    this.closed.emit();
  }
}
