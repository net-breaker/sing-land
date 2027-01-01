import {
  ChangeDetectionStrategy,
  Component,
  computed,
  effect,
  inject,
  input,
  output,
  signal
} from "@angular/core";
import { save } from "@tauri-apps/plugin-dialog";
import { I18nService } from "src/app/core/i18n/i18n.service";
import { TranslatePipe } from "src/app/core/i18n/translate.pipe";
import { NotificationProvider } from "src/app/core/provider/notification.provider";
import {
  EndpointsService,
  QrSvgPathDto,
  WireGuardEndpointConfig
} from "src/app/core/service/endpoints.service";
import { UiIconComponent } from "src/app/shared/ui/ui-icon.component";
import { UiModalComponent } from "src/app/shared/ui/ui-modal.component";

@Component({
  selector: "app-wg-export-modal",
  standalone: true,
  imports: [UiModalComponent, UiIconComponent, TranslatePipe],
  templateUrl: "./wg-export-modal.component.html",
  styleUrls: ["./wg-export-modal.component.less"],
  changeDetection: ChangeDetectionStrategy.OnPush
})
export class WgExportModalComponent {
  private readonly endpointsService = inject(EndpointsService);
  private readonly notificationProvider = inject(NotificationProvider);
  private readonly i18n = inject(I18nService);

  readonly open = input<boolean>(false);
  readonly tag = input<string>("");
  readonly config = input<WireGuardEndpointConfig | null>(null);

  readonly closed = output<void>();

  readonly loading = signal(false);
  readonly saving = signal(false);
  readonly confText = signal("");
  readonly qrSvg = signal<QrSvgPathDto | null>(null);
  readonly qrError = signal<string | null>(null);
  readonly formatError = signal<string | null>(null);
  readonly showPrivateKey = signal(false);
  readonly copied = signal(false);

  readonly previewText = computed(() => {
    const raw = this.confText();
    if (!raw || this.showPrivateKey()) {
      return raw;
    }
    return raw.replace(/^(PrivateKey\s*=\s*).+$/m, "$1••••••••••••••••••••••••••••••••••••••••••••");
  });

  private requestSeq = 0;

  constructor() {
    effect(() => {
      const isOpen = this.open();
      const tag = this.tag();
      const cfg = this.config();
      if (!isOpen || !cfg) {
        return;
      }
      this.showPrivateKey.set(false);
      this.copied.set(false);
      void this.prepareExport(tag, cfg);
    });
  }

  private async prepareExport(tag: string, cfg: WireGuardEndpointConfig): Promise<void> {
    const seq = ++this.requestSeq;
    this.loading.set(true);
    this.formatError.set(null);
    this.qrError.set(null);
    this.qrSvg.set(null);
    this.confText.set("");

    try {
      const text = await this.endpointsService.formatWireGuardConf(tag, cfg);
      if (seq !== this.requestSeq) return;
      this.confText.set(text);

      try {
        const svg = await this.endpointsService.generateQrSvgPath(text);
        if (seq !== this.requestSeq) return;
        this.qrSvg.set(svg);
      } catch (qrErr) {
        if (seq !== this.requestSeq) return;
        this.qrError.set(qrErr instanceof Error ? qrErr.message : String(qrErr));
      }
    } catch (err) {
      if (seq !== this.requestSeq) return;
      this.formatError.set(err instanceof Error ? err.message : String(err));
    } finally {
      if (seq === this.requestSeq) {
        this.loading.set(false);
      }
    }
  }

  togglePrivateKeyVisibility(): void {
    this.showPrivateKey.update((v) => !v);
  }

  async copyConfText(): Promise<void> {
    const text = this.confText();
    if (!text) return;
    try {
      await navigator.clipboard.writeText(text);
      this.copied.set(true);
      setTimeout(() => this.copied.set(false), 1800);
    } catch {
      // ignore clipboard error
    }
  }

  async saveConfFile(): Promise<void> {
    const text = this.confText();
    if (!text || this.saving()) return;
    this.saving.set(true);
    try {
      const safeName = (this.tag().trim() || "wireguard").replace(/[^a-zA-Z0-9_-]+/g, "-");
      const targetPath = await save({
        defaultPath: `${safeName}.conf`,
        filters: [{ name: "WireGuard Config", extensions: ["conf", "txt"] }]
      });
      if (!targetPath) return;

      await this.endpointsService.exportWireGuardConf(targetPath, text);
      this.notificationProvider.notification(
        this.i18n.t("endpoints.exportModal.notifySuccessTitle"),
        this.i18n.t("endpoints.exportModal.notifySuccessBody")
      );
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      this.notificationProvider.notification(
        this.i18n.t("endpoints.exportModal.notifyFailedTitle"),
        msg
      );
    } finally {
      this.saving.set(false);
    }
  }

  onClose(): void {
    this.closed.emit();
  }
}
