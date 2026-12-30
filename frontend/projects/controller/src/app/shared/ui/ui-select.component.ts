import {
  ApplicationRef,
  ChangeDetectionStrategy,
  Component,
  ComponentRef,
  DestroyRef,
  ElementRef,
  EnvironmentInjector,
  HostListener,
  ViewChild,
  afterNextRender,
  computed,
  createComponent,
  effect,
  inject,
  input,
  output,
  signal
} from "@angular/core";
import { UiIconComponent } from "./ui-icon.component";

export interface SelectOption<T extends string = string> {
  value: T;
  label: string;
  hint?: string;
  disabled?: boolean;
}

export type SelectVariant = "field" | "toolbar";

interface PanelPosition {
  left: number;
  top: number;
  width: number;
  maxHeight: number;
  placement: "bottom" | "top";
}

const VIEWPORT_MARGIN = 10;
const TRIGGER_GAP = 6;
const MAX_MENU_HEIGHT = 280;
const MIN_MENU_WIDTH = 148;

@Component({
  selector: "app-select-panel",
  standalone: true,
  imports: [UiIconComponent],
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    <div class="select-dismiss-layer" (pointerdown)="onBackdropPointerDown($event)">
      <div
        #listbox
        class="aether-select-menu"
        [class.open-up]="position().placement === 'top'"
        role="listbox"
        [style.left.px]="position().left"
        [style.top.px]="position().top"
        [style.min-width.px]="position().width"
        [style.max-height.px]="position().maxHeight"
        (pointerdown)="$event.stopPropagation()"
      >
        @for (opt of options(); track opt.value; let idx = $index) {
          <button
            type="button"
            class="select-option"
            role="option"
            [attr.data-option-index]="idx"
            [attr.aria-selected]="opt.value === selectedValue()"
            [class.is-selected]="opt.value === selectedValue()"
            [class.is-highlighted]="idx === highlightedIndex()"
            [disabled]="opt.disabled"
            (pointerenter)="onOptionHover(idx, opt)"
            (click)="onOptionClick(opt)"
          >
            <span class="select-option-text">
              <span class="select-option-label">{{ opt.label }}</span>
              @if (opt.hint) {
                <span class="select-option-hint">{{ opt.hint }}</span>
              }
            </span>
            @if (opt.value === selectedValue()) {
              <app-icon class="select-option-check" name="check" [size]="14" />
            }
          </button>
        }
      </div>
    </div>
  `,
  styles: [
    `
      .select-dismiss-layer {
        position: fixed;
        inset: 0;
        z-index: 2100;
      }

      .aether-select-menu {
        position: fixed;
        max-width: calc(100vw - 20px);
        overflow-y: auto;
        overflow-x: hidden;
        padding: 5px;
        border-radius: var(--radius-menu);
        background: var(--menu-bg);
        color: var(--text);
        box-shadow: var(--menu-shadow);
        backdrop-filter: blur(20px);
        -webkit-backdrop-filter: blur(20px);
        transform-origin: top center;
        animation: aether-select-drop 0.14s cubic-bezier(0.2, 0.8, 0.2, 1);
      }

      .aether-select-menu.open-up {
        transform-origin: bottom center;
        animation-name: aether-select-rise;
      }

      .select-option {
        width: 100%;
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: 10px;
        min-height: 32px;
        padding: 5px 10px;
        border: 0;
        border-radius: 9px;
        background: transparent;
        color: var(--text);
        font-family: inherit;
        font-size: 13px;
        font-weight: 500;
        line-height: 1.35;
        text-align: left;
        cursor: pointer;
        outline: none;
        transition: background-color 0.11s ease, color 0.11s ease;
      }

      .select-option.is-highlighted:not(:disabled),
      .select-option:hover:not(:disabled) {
        background: var(--fill-on);
      }

      .select-option.is-selected {
        background: var(--accent-soft);
        color: var(--accent-text);
        font-weight: 600;
      }

      .select-option.is-selected.is-highlighted:not(:disabled),
      .select-option.is-selected:hover:not(:disabled) {
        background: var(--accent-soft-hover);
      }

      .select-option:disabled {
        opacity: 0.45;
        cursor: default;
      }

      .select-option-text {
        display: flex;
        align-items: baseline;
        gap: 6px;
        min-width: 0;
        flex: 1;
      }

      .select-option-label {
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
      }

      .select-option-hint {
        flex: none;
        font-family: var(--font-mono);
        font-size: 11px;
        font-weight: 500;
        color: var(--muted);
        opacity: 0.85;
      }

      .select-option.is-selected .select-option-hint {
        color: var(--accent-text);
        opacity: 0.78;
      }

      .select-option-check {
        flex: none;
        color: var(--accent-text);
      }

      @keyframes aether-select-drop {
        from {
          opacity: 0;
          transform: translateY(-4px) scale(0.98);
        }
        to {
          opacity: 1;
          transform: translateY(0) scale(1);
        }
      }

      @keyframes aether-select-rise {
        from {
          opacity: 0;
          transform: translateY(4px) scale(0.98);
        }
        to {
          opacity: 1;
          transform: translateY(0) scale(1);
        }
      }
    `
  ]
})
export class UiSelectPanelComponent {
  @ViewChild("listbox") listboxRef?: ElementRef<HTMLDivElement>;

  readonly options = signal<readonly SelectOption[]>([]);
  readonly selectedValue = signal<string>("");
  readonly highlightedIndex = signal<number>(-1);
  readonly position = signal<PanelPosition>({
    left: 0,
    top: 0,
    width: MIN_MENU_WIDTH,
    maxHeight: MAX_MENU_HEIGHT,
    placement: "bottom"
  });

  onSelect?: (value: string) => void;
  onDismiss?: (restoreFocus: boolean) => void;

  constructor() {
    afterNextRender(() => {
      this.scrollHighlightedIntoView("center");
    });
  }

  onBackdropPointerDown(event: PointerEvent): void {
    event.preventDefault();
    this.onDismiss?.(false);
  }

  onOptionHover(index: number, option: SelectOption): void {
    if (option.disabled) return;
    this.highlightedIndex.set(index);
  }

  onOptionClick(option: SelectOption): void {
    if (option.disabled) return;
    this.onSelect?.(option.value);
  }

  containsTarget(target: EventTarget | null): boolean {
    if (!(target instanceof Node)) return false;
    return this.listboxRef?.nativeElement.contains(target) ?? false;
  }

  scrollHighlightedIntoView(block: ScrollLogicalPosition = "nearest"): void {
    const idx = this.highlightedIndex();
    const list = this.listboxRef?.nativeElement;
    if (!list || idx < 0) return;
    const item = list.querySelector<HTMLElement>(`[data-option-index="${idx}"]`);
    item?.scrollIntoView({ block });
  }
}

@Component({
  selector: "app-select",
  standalone: true,
  imports: [UiIconComponent],
  templateUrl: "./ui-select.component.html",
  styleUrls: ["./ui-select.component.less"],
  changeDetection: ChangeDetectionStrategy.OnPush
})
export class UiSelectComponent {
  private readonly appRef = inject(ApplicationRef);
  private readonly envInjector = inject(EnvironmentInjector);
  private readonly destroyRef = inject(DestroyRef);

  @ViewChild("trigger", { static: true })
  private readonly triggerRef!: ElementRef<HTMLButtonElement>;

  readonly options = input.required<readonly SelectOption[]>();
  readonly value = input<string>("");
  readonly placeholder = input<string>("");
  readonly disabled = input<boolean>(false);
  readonly invalid = input<boolean>(false);
  readonly variant = input<SelectVariant>("field");
  readonly triggerId = input<string | null>(null);
  readonly ariaLabel = input<string | null>(null);

  readonly valueChange = output<string>();

  readonly open = signal(false);

  readonly selectedOption = computed<SelectOption | undefined>(() => {
    const current = this.value();
    return this.options().find((opt) => opt.value === current);
  });

  readonly displayLabel = computed<string>(() => {
    return this.selectedOption()?.label ?? this.placeholder();
  });

  readonly displayHint = computed<string>(() => {
    return this.selectedOption()?.hint ?? "";
  });

  private panelRef: ComponentRef<UiSelectPanelComponent> | null = null;
  private readonly onWindowScroll = (event: Event): void => {
    if (!this.panelRef) return;
    if (this.panelRef.instance.containsTarget(event.target)) {
      return;
    }
    this.closePanel(false);
  };
  private readonly onWindowResizeOrBlur = (): void => {
    this.closePanel(false);
  };
  private readonly onGlobalKeydown = (event: KeyboardEvent): void => {
    if (!this.open() || !this.panelRef) return;

    switch (event.key) {
      case "Escape":
        event.preventDefault();
        event.stopPropagation();
        this.closePanel(true);
        break;
      case "Tab":
        this.closePanel(false);
        break;
      case "ArrowDown":
        event.preventDefault();
        this.moveHighlight(1);
        break;
      case "ArrowUp":
        event.preventDefault();
        this.moveHighlight(-1);
        break;
      case "Home":
        event.preventDefault();
        this.highlightEdge("first");
        break;
      case "End":
        event.preventDefault();
        this.highlightEdge("last");
        break;
      case "Enter":
      case " ": {
        event.preventDefault();
        const opts = this.options();
        const idx = this.panelRef.instance.highlightedIndex();
        const chosen = opts[idx];
        if (chosen && !chosen.disabled) {
          this.selectValue(chosen.value);
        }
        break;
      }
    }
  };

  constructor() {
    effect(() => {
      const opts = this.options();
      const val = this.value();
      const isDisabled = this.disabled();

      if (isDisabled && this.open()) {
        this.closePanel(false);
        return;
      }

      if (this.panelRef) {
        this.panelRef.instance.options.set(opts);
        this.panelRef.instance.selectedValue.set(val);
        this.updatePanelPosition();
      }
    });

    this.destroyRef.onDestroy(() => {
      this.closePanel(false);
    });
  }

  onTriggerClick(): void {
    if (this.disabled()) return;
    if (this.open()) {
      this.closePanel(false);
    } else {
      this.openPanel();
    }
  }

  @HostListener("keydown", ["$event"])
  onHostKeydown(event: KeyboardEvent): void {
    if (this.disabled() || this.open()) return;
    if (event.key === "ArrowDown" || event.key === "ArrowUp" || event.key === "Enter" || event.key === " ") {
      event.preventDefault();
      this.openPanel();
    }
  }

  private openPanel(): void {
    if (this.open() || typeof document === "undefined") return;
    const opts = this.options();
    if (opts.length === 0) return;

    const panelRef = createComponent(UiSelectPanelComponent, {
      environmentInjector: this.envInjector
    });
    const inst = panelRef.instance;
    inst.options.set(opts);
    inst.selectedValue.set(this.value());

    const currentIdx = opts.findIndex((o) => o.value === this.value() && !o.disabled);
    const firstEnabledIdx = opts.findIndex((o) => !o.disabled);
    inst.highlightedIndex.set(currentIdx >= 0 ? currentIdx : firstEnabledIdx);

    inst.onSelect = (val: string) => this.selectValue(val);
    inst.onDismiss = (restoreFocus: boolean) => this.closePanel(restoreFocus);

    this.panelRef = panelRef;
    this.updatePanelPosition();

    this.appRef.attachView(panelRef.hostView);
    document.body.appendChild(panelRef.location.nativeElement);
    panelRef.changeDetectorRef.detectChanges();

    // Refine position after actual rendered menu width/height is known
    requestAnimationFrame(() => {
      if (this.panelRef === panelRef) {
        this.updatePanelPosition();
      }
    });

    window.addEventListener("scroll", this.onWindowScroll, true);
    window.addEventListener("resize", this.onWindowResizeOrBlur);
    window.addEventListener("blur", this.onWindowResizeOrBlur);
    document.addEventListener("keydown", this.onGlobalKeydown, true);

    this.open.set(true);
  }

  private closePanel(restoreFocus: boolean): void {
    window.removeEventListener("scroll", this.onWindowScroll, true);
    window.removeEventListener("resize", this.onWindowResizeOrBlur);
    window.removeEventListener("blur", this.onWindowResizeOrBlur);
    document.removeEventListener("keydown", this.onGlobalKeydown, true);

    if (this.panelRef) {
      const ref = this.panelRef;
      this.panelRef = null;
      this.appRef.detachView(ref.hostView);
      ref.destroy();
    }

    if (this.open()) {
      this.open.set(false);
    }

    if (restoreFocus) {
      this.triggerRef.nativeElement.focus();
    }
  }

  private selectValue(nextValue: string): void {
    const changed = nextValue !== this.value();
    this.closePanel(true);
    if (changed) {
      this.valueChange.emit(nextValue);
    }
  }

  private moveHighlight(delta: 1 | -1): void {
    if (!this.panelRef) return;
    const opts = this.options();
    if (opts.length === 0) return;

    let idx = this.panelRef.instance.highlightedIndex();
    for (let step = 0; step < opts.length; step++) {
      idx = (idx + delta + opts.length) % opts.length;
      if (!opts[idx].disabled) {
        this.panelRef.instance.highlightedIndex.set(idx);
        this.panelRef.instance.scrollHighlightedIntoView("nearest");
        return;
      }
    }
  }

  private highlightEdge(edge: "first" | "last"): void {
    if (!this.panelRef) return;
    const opts = this.options();
    const indices =
      edge === "first"
        ? opts.map((_, i) => i)
        : opts.map((_, i) => opts.length - 1 - i);
    for (const i of indices) {
      if (!opts[i].disabled) {
        this.panelRef.instance.highlightedIndex.set(i);
        this.panelRef.instance.scrollHighlightedIntoView("nearest");
        return;
      }
    }
  }

  private updatePanelPosition(): void {
    if (!this.panelRef || typeof window === "undefined") return;
    const rect = this.triggerRef.nativeElement.getBoundingClientRect();
    const vw = window.innerWidth;
    const vh = window.innerHeight;

    const menuEl = this.panelRef.instance.listboxRef?.nativeElement;
    const estimatedHeight = Math.min(MAX_MENU_HEIGHT, this.options().length * 34 + 12);
    const measuredHeight = menuEl ? Math.min(MAX_MENU_HEIGHT, menuEl.scrollHeight + 2) : estimatedHeight;
    const width = Math.min(
      Math.max(rect.width, MIN_MENU_WIDTH),
      Math.max(MIN_MENU_WIDTH, vw - VIEWPORT_MARGIN * 2)
    );
    const renderedWidth = menuEl ? Math.max(width, menuEl.offsetWidth) : width;

    const spaceBelow = vh - rect.bottom - VIEWPORT_MARGIN - TRIGGER_GAP;
    const spaceAbove = rect.top - VIEWPORT_MARGIN - TRIGGER_GAP;
    const openUp = spaceBelow < Math.min(measuredHeight, 160) && spaceAbove > spaceBelow;

    const placement: "bottom" | "top" = openUp ? "top" : "bottom";
    const availableHeight = Math.max(110, openUp ? spaceAbove : spaceBelow);
    const maxHeight = Math.min(MAX_MENU_HEIGHT, availableHeight);
    const actualHeight = Math.min(measuredHeight, maxHeight);

    const maxLeft = Math.max(VIEWPORT_MARGIN, vw - renderedWidth - VIEWPORT_MARGIN);
    const left = Math.min(Math.max(rect.left, VIEWPORT_MARGIN), maxLeft);
    const top = openUp
      ? Math.max(VIEWPORT_MARGIN, rect.top - TRIGGER_GAP - actualHeight)
      : Math.min(rect.bottom + TRIGGER_GAP, Math.max(VIEWPORT_MARGIN, vh - actualHeight - VIEWPORT_MARGIN));

    this.panelRef.instance.position.set({
      left: Math.round(left),
      top: Math.round(top),
      width: Math.round(width),
      maxHeight: Math.round(maxHeight),
      placement
    });
  }
}
