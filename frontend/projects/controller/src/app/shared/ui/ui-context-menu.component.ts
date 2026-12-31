import { ChangeDetectionStrategy, Component, computed, HostListener, input, output } from "@angular/core";
import { UiIconComponent, UiIconName } from "./ui-icon.component";

export type ContextMenuTone = "good" | "info" | "bad";

export interface ContextMenuItem {
  key: string;
  label: string;
  icon: UiIconName;
  sectionLabel?: string;
  badge?: string;
  tone?: ContextMenuTone;
  active?: boolean;
  disabled?: boolean;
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
  readonly menuWidth = input<number>(188);

  readonly selected = output<string>();
  readonly closed = output<void>();

  readonly clampedPosition = computed(() => {
    const items = this.items();
    const menuWidth = this.menuWidth();
    const sectionCount = items.filter((item) => Boolean(item.sectionLabel)).length;
    const dividerCount = items.filter((item) => Boolean(item.dividerBefore)).length;
    const menuHeight = Math.max(
      44,
      items.length * 34 + sectionCount * 24 + dividerCount * 9 + 18
    );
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

  onSelect(item: ContextMenuItem): void {
    if (item.disabled) return;
    this.selected.emit(item.key);
    this.closed.emit();
  }
}
