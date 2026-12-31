import {
  ChangeDetectionStrategy,
  Component,
  DestroyRef,
  ElementRef,
  effect,
  inject,
  input,
  output,
  signal,
  viewChild
} from "@angular/core";
import { UiTooltipDirective } from "@singland/shared";

export interface BookmarkDockItem {
  id: string;
  label: string;
  subtitle?: string;
  badge?: string | number | null;
  dot?: boolean;
  muted?: boolean;
  disabled?: boolean;
  tooltip?: string;
}

const CLOSE_DELAY_MS = 180;

@Component({
  selector: "app-bookmark-dock",
  standalone: true,
  imports: [UiTooltipDirective],
  templateUrl: "./ui-bookmark-dock.component.html",
  styleUrls: ["./ui-bookmark-dock.component.less"],
  changeDetection: ChangeDetectionStrategy.OnPush
})
export class UiBookmarkDockComponent {
  private readonly destroyRef = inject(DestroyRef);
  private readonly navListRef = viewChild<ElementRef<HTMLElement>>("navList");

  readonly items = input.required<readonly BookmarkDockItem[]>();
  readonly activeId = input<string | null>(null);
  readonly ariaLabel = input<string>("");

  readonly selectItem = output<string>();

  readonly isOpen = signal(false);

  private closeTimer?: ReturnType<typeof setTimeout>;

  constructor() {
    effect(() => {
      const open = this.isOpen();
      const active = this.activeId();
      if (open && active !== null) {
        requestAnimationFrame(() => this.scrollActiveIntoView(active));
      }
    });

    this.destroyRef.onDestroy(() => {
      if (this.closeTimer) {
        clearTimeout(this.closeTimer);
        this.closeTimer = undefined;
      }
    });
  }

  open(): void {
    if (this.closeTimer) {
      clearTimeout(this.closeTimer);
      this.closeTimer = undefined;
    }
    if (!this.isOpen()) {
      this.isOpen.set(true);
    }
  }

  scheduleClose(): void {
    if (this.closeTimer) {
      clearTimeout(this.closeTimer);
    }
    this.closeTimer = setTimeout(() => {
      this.closeTimer = undefined;
      this.isOpen.set(false);
    }, CLOSE_DELAY_MS);
  }

  onFocusOut(event: FocusEvent): void {
    const currentTarget = event.currentTarget as HTMLElement | null;
    const related = event.relatedTarget as Node | null;
    if (currentTarget && related && currentTarget.contains(related)) return;
    this.scheduleClose();
  }

  onItemClick(item: BookmarkDockItem): void {
    if (item.disabled) return;
    this.selectItem.emit(item.id);
  }

  private scrollActiveIntoView(id: string): void {
    const navList = this.navListRef()?.nativeElement;
    if (!navList) return;
    const navIdx = this.items().findIndex((item) => item.id === id);
    if (navIdx < 0) return;
    const btn = navList.querySelector<HTMLElement>(`[data-nav-index="${navIdx}"]`);
    btn?.scrollIntoView({ block: "nearest" });
  }
}
