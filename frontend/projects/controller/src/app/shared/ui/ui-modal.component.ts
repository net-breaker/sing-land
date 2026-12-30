import { ChangeDetectionStrategy, Component, HostListener, computed, inject, input, output } from "@angular/core";
import { I18nService } from "src/app/core/i18n/i18n.service";
import { TranslatePipe } from "src/app/core/i18n/translate.pipe";
import { UiIconComponent } from "./ui-icon.component";

@Component({
  selector: "app-modal",
  standalone: true,
  imports: [UiIconComponent, TranslatePipe],
  templateUrl: "./ui-modal.component.html",
  styleUrls: ["./ui-modal.component.less"],
  changeDetection: ChangeDetectionStrategy.OnPush
})
export class UiModalComponent {
  private readonly i18n = inject(I18nService);

  readonly open = input<boolean>(false);
  readonly title = input<string>("");
  readonly subtitle = input<string>("");
  readonly okText = input<string | undefined>(undefined);
  readonly cancelText = input<string | undefined>(undefined);
  readonly okLoading = input<boolean>(false);
  readonly okDanger = input<boolean>(false);
  readonly showCancel = input<boolean>(true);
  readonly showConfirm = input<boolean>(true);
  readonly width = input<string>("440px");

  readonly resolvedOkText = computed(() => this.okText() ?? this.i18n.t("common.confirm"));
  readonly resolvedCancelText = computed(() => this.cancelText() ?? this.i18n.t("common.cancel"));

  readonly confirmed = output<void>();
  readonly cancelled = output<void>();

  @HostListener("document:keydown.escape")
  onEscape(): void {
    if (this.open() && !this.okLoading()) {
      this.cancelled.emit();
    }
  }

  onBackdropClick(): void {
    if (!this.okLoading()) {
      this.cancelled.emit();
    }
  }

  onCancel(): void {
    if (!this.okLoading()) {
      this.cancelled.emit();
    }
  }

  onConfirm(): void {
    if (!this.okLoading()) {
      this.confirmed.emit();
    }
  }
}
