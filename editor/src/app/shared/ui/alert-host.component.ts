import {
  ChangeDetectionStrategy,
  Component,
  ElementRef,
  HostListener,
  OnDestroy,
  effect,
  inject,
  viewChild
} from "@angular/core";
import { AlertService, DialogButtonVariant } from "../../core/alert.service";
import { I18nService } from "../../core/i18n.service";

@Component({
  selector: "app-alert-host",
  standalone: true,
  templateUrl: "./alert-host.component.html",
  styleUrls: ["./alert-host.component.less"],
  changeDetection: ChangeDetectionStrategy.OnPush
})
export class AlertHostComponent implements OnDestroy {
  readonly alertService = inject(AlertService);
  readonly i18n = inject(I18nService);

  private readonly dialogSheet = viewChild<ElementRef<HTMLElement>>("dialogSheet");
  private previouslyFocused: HTMLElement | null = null;
  private focusTimer?: ReturnType<typeof setTimeout>;
  private lastDialogId: number | null = null;

  constructor() {
    effect(() => {
      const dialog = this.alertService.activeDialog();
      if (this.focusTimer !== undefined) {
        clearTimeout(this.focusTimer);
        this.focusTimer = undefined;
      }

      if (dialog) {
        if (this.lastDialogId === null && typeof document !== "undefined") {
          const active = document.activeElement;
          this.previouslyFocused = active instanceof HTMLElement ? active : null;
        }
        this.lastDialogId = dialog.id;
        this.focusTimer = setTimeout(() => {
          this.focusTimer = undefined;
          const sheet = this.dialogSheet()?.nativeElement;
          if (!sheet) return;
          const target = sheet.querySelector<HTMLElement>("[data-autofocus='true']") ?? sheet;
          target.focus();
        }, 0);
      } else if (this.lastDialogId !== null) {
        this.lastDialogId = null;
        const prev = this.previouslyFocused;
        this.previouslyFocused = null;
        if (prev?.isConnected) {
          prev.focus();
        }
      }
    });
  }

  @HostListener("document:keydown", ["$event"])
  onDocumentKeydown(event: KeyboardEvent): void {
    if (!this.alertService.activeDialog()) return;

    if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      this.alertService.dismissDialog();
      return;
    }

    if (event.key === "Tab") {
      const sheet = this.dialogSheet()?.nativeElement;
      if (!sheet) return;
      const focusables = Array.from(
        sheet.querySelectorAll<HTMLElement>(
          "button:not([disabled]), [href], input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex='-1'])"
        )
      );
      if (focusables.length === 0) {
        event.preventDefault();
        sheet.focus();
        return;
      }
      const first = focusables[0];
      const last = focusables[focusables.length - 1];
      const active = document.activeElement as HTMLElement | null;
      if (event.shiftKey) {
        if (!active || active === first || !sheet.contains(active)) {
          event.preventDefault();
          last.focus();
        }
      } else if (!active || active === last || !sheet.contains(active)) {
        event.preventDefault();
        first.focus();
      }
    }
  }

  buttonVariantClass(variant: DialogButtonVariant): string {
    switch (variant) {
      case "primary":
        return "btn btn-primary";
      case "danger":
        return "btn btn-danger";
      case "danger-soft":
        return "btn btn-danger-soft";
      default:
        return "btn";
    }
  }

  ngOnDestroy(): void {
    if (this.focusTimer !== undefined) {
      clearTimeout(this.focusTimer);
      this.focusTimer = undefined;
    }
  }
}
