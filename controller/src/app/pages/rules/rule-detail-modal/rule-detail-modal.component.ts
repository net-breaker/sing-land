import { ChangeDetectionStrategy, Component, DestroyRef, inject, input, output, signal } from "@angular/core";
import { TranslatePipe } from "src/app/core/i18n/translate.pipe";
import { ActiveRuleItem } from "src/app/core/service/rules.service";
import { UiIconComponent } from "src/app/shared/ui/ui-icon.component";
import { UiModalComponent } from "src/app/shared/ui/ui-modal.component";

@Component({
  selector: "app-rule-detail-modal",
  standalone: true,
  imports: [UiModalComponent, UiIconComponent, TranslatePipe],
  templateUrl: "./rule-detail-modal.component.html",
  styleUrls: ["./rule-detail-modal.component.less"],
  changeDetection: ChangeDetectionStrategy.OnPush
})
export class RuleDetailModalComponent {
  private readonly destroyRef = inject(DestroyRef);

  readonly rule = input<ActiveRuleItem | null>(null);
  readonly dismissed = output<void>();

  readonly copiedField = signal<string | null>(null);
  private copyTimer: ReturnType<typeof setTimeout> | null = null;

  constructor() {
    this.destroyRef.onDestroy(() => {
      if (this.copyTimer) {
        clearTimeout(this.copyTimer);
      }
    });
  }

  onCancel(): void {
    this.dismissed.emit();
  }

  async copyText(field: string, value: string): Promise<void> {
    if (!value) return;
    try {
      await navigator.clipboard.writeText(value);
      this.copiedField.set(field);
      if (this.copyTimer) clearTimeout(this.copyTimer);
      this.copyTimer = setTimeout(() => {
        this.copiedField.set(null);
        this.copyTimer = null;
      }, 1500);
    } catch {
      // Clipboard write may fail if document is unfocused.
    }
  }
}
