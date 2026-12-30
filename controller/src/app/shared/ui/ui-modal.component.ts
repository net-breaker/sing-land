import { ChangeDetectionStrategy, Component, HostListener, input, output } from "@angular/core";
import { UiIconComponent } from "./ui-icon.component";

@Component({
  selector: "app-modal",
  standalone: true,
  imports: [UiIconComponent],
  templateUrl: "./ui-modal.component.html",
  styleUrls: ["./ui-modal.component.less"],
  changeDetection: ChangeDetectionStrategy.OnPush
})
export class UiModalComponent {
  readonly open = input<boolean>(false);
  readonly title = input<string>("");
  readonly subtitle = input<string>("");
  readonly okText = input<string>("Confirm");
  readonly cancelText = input<string>("Cancel");
  readonly okLoading = input<boolean>(false);
  readonly okDanger = input<boolean>(false);
  readonly width = input<string>("440px");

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
