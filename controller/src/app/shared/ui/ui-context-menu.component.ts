import { ChangeDetectionStrategy, Component, computed, HostListener, input, output } from "@angular/core";
import { UiIconComponent, UiIconName } from "./ui-icon.component";

export interface ContextMenuItem {
  key: string;
  label: string;
  icon: UiIconName;
  danger?: boolean;
  dividerBefore?: boolean;
}

@Component({
  selector: "app-context-menu",
  standalone: true,
  imports: [UiIconComponent],
  templateUrl: "./ui-context-menu.component.html",
  styleUrls: ["./ui-context-menu.component.less"],
  changeDetection: ChangeDetectionStrategy.OnPush
})
export class UiContextMenuComponent {
  readonly open = input<boolean>(false);
  readonly x = input<number>(0);
  readonly y = input<number>(0);
  readonly items = input<ContextMenuItem[]>([]);

  readonly selected = output<string>();
  readonly closed = output<void>();

  readonly clampedPosition = computed(() => {
    const menuWidth = 188;
    const itemCount = this.items().length;
    const menuHeight = Math.max(44, itemCount * 36 + 18);
    const pad = 10;
    const vw = typeof window !== "undefined" ? window.innerWidth : 1000;
    const vh = typeof window !== "undefined" ? window.innerHeight : 650;
    const left = Math.min(Math.max(this.x(), pad), Math.max(pad, vw - menuWidth - pad));
    const top = Math.min(Math.max(this.y(), pad), Math.max(pad, vh - menuHeight - pad));
    return { left, top };
  });

  @HostListener("document:keydown.escape")
  @HostListener("window:blur")
  @HostListener("window:resize")
  onDismiss(): void {
    if (this.open()) {
      this.closed.emit();
    }
  }

  onSelect(key: string): void {
    this.selected.emit(key);
    this.closed.emit();
  }
}
