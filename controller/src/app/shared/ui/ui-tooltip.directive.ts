import {
  DestroyRef,
  Directive,
  ElementRef,
  HostListener,
  Injectable,
  effect,
  inject,
  input
} from "@angular/core";

export type TooltipPlacement = "top" | "bottom" | "left" | "right";

const SHOW_DELAY_MS = 380;
const WARM_SHOW_DELAY_MS = 80;
const FOCUS_SHOW_DELAY_MS = 150;
const WARM_WINDOW_MS = 240;
const VIEWPORT_MARGIN = 8;
const TRIGGER_GAP = 7;

@Injectable({ providedIn: "root" })
export class UiTooltipService {
  private el: HTMLDivElement | null = null;
  private activeHost: HTMLElement | null = null;
  private pendingHost: HTMLElement | null = null;
  private showTimer: ReturnType<typeof setTimeout> | null = null;
  private hideTimer: ReturnType<typeof setTimeout> | null = null;
  private lastHiddenAt = 0;
  private listenersAttached = false;

  private readonly onGlobalDismiss = (): void => {
    this.hide(true);
  };

  private readonly onGlobalKeydown = (event: KeyboardEvent): void => {
    if (event.key === "Escape") {
      this.hide(true);
    }
  };

  scheduleShow(
    host: HTMLElement,
    text: string,
    placement: TooltipPlacement,
    delayMs?: number
  ): void {
    const trimmed = text.trim();
    if (!trimmed) {
      if (this.activeHost === host) {
        this.hide(true);
      }
      return;
    }

    this.clearTimers();
    this.pendingHost = host;

    const isWarm =
      (this.el?.classList.contains("is-visible") ?? false) ||
      Date.now() - this.lastHiddenAt < WARM_WINDOW_MS;
    const wait = delayMs ?? (isWarm ? WARM_SHOW_DELAY_MS : SHOW_DELAY_MS);

    this.showTimer = setTimeout(() => {
      this.showTimer = null;
      this.pendingHost = null;
      this.showNow(host, trimmed, placement);
    }, wait);
  }

  updateIfActive(host: HTMLElement, text: string, placement: TooltipPlacement): void {
    if (this.activeHost !== host) return;
    const trimmed = text.trim();
    if (!trimmed) {
      this.hide(true);
      return;
    }
    this.showNow(host, trimmed, placement);
  }

  hideForHost(host: HTMLElement, immediate = false): void {
    if (this.pendingHost === host) {
      if (this.showTimer !== null) {
        clearTimeout(this.showTimer);
        this.showTimer = null;
      }
      this.pendingHost = null;
    }
    if (this.activeHost !== host) return;
    this.hide(immediate);
  }

  hide(immediate = false): void {
    this.clearTimers();
    this.pendingHost = null;
    if (!this.el) {
      this.activeHost = null;
      return;
    }

    const wasVisible = this.el.classList.contains("is-visible");
    if (wasVisible) {
      this.lastHiddenAt = Date.now();
    }
    this.activeHost = null;

    if (immediate) {
      this.el.classList.remove("is-visible");
      this.el.style.display = "none";
      return;
    }

    this.el.classList.remove("is-visible");
    this.hideTimer = setTimeout(() => {
      this.hideTimer = null;
      if (this.el && !this.el.classList.contains("is-visible")) {
        this.el.style.display = "none";
      }
    }, 150);
  }

  private showNow(host: HTMLElement, text: string, placement: TooltipPlacement): void {
    if (typeof document === "undefined" || !host.isConnected) return;
    const rect = host.getBoundingClientRect();
    if (rect.width === 0 && rect.height === 0) return;

    const tip = this.ensureElement();
    this.ensureGlobalListeners();
    this.activeHost = host;

    tip.textContent = text;
    tip.style.display = "block";
    tip.style.left = "0px";
    tip.style.top = "0px";

    const tipWidth = tip.offsetWidth;
    const tipHeight = tip.offsetHeight;
    const vw = window.innerWidth;
    const vh = window.innerHeight;

    const resolved = this.resolvePlacement(rect, tipWidth, tipHeight, vw, vh, placement);
    const { left, top } = this.computeCoords(rect, tipWidth, tipHeight, vw, vh, resolved);

    tip.dataset["placement"] = resolved;
    tip.style.left = `${Math.round(left)}px`;
    tip.style.top = `${Math.round(top)}px`;

    // Trigger transition cleanly when becoming visible
    if (!tip.classList.contains("is-visible")) {
      void tip.offsetWidth;
      tip.classList.add("is-visible");
    }
  }

  private resolvePlacement(
    rect: DOMRect,
    tipW: number,
    tipH: number,
    vw: number,
    vh: number,
    preferred: TooltipPlacement
  ): TooltipPlacement {
    const spaceTop = rect.top - VIEWPORT_MARGIN;
    const spaceBottom = vh - rect.bottom - VIEWPORT_MARGIN;
    const spaceLeft = rect.left - VIEWPORT_MARGIN;
    const spaceRight = vw - rect.right - VIEWPORT_MARGIN;
    const needV = tipH + TRIGGER_GAP;
    const needH = tipW + TRIGGER_GAP;

    if (preferred === "top") {
      if (spaceTop >= needV) return "top";
      if (spaceBottom >= needV) return "bottom";
      return spaceTop >= spaceBottom ? "top" : "bottom";
    }
    if (preferred === "bottom") {
      if (spaceBottom >= needV) return "bottom";
      if (spaceTop >= needV) return "top";
      return spaceBottom >= spaceTop ? "bottom" : "top";
    }
    if (preferred === "left") {
      if (spaceLeft >= needH) return "left";
      if (spaceRight >= needH) return "right";
      return spaceLeft >= spaceRight ? "left" : "right";
    }
    if (spaceRight >= needH) return "right";
    if (spaceLeft >= needH) return "left";
    return spaceRight >= spaceLeft ? "right" : "left";
  }

  private computeCoords(
    rect: DOMRect,
    tipW: number,
    tipH: number,
    vw: number,
    vh: number,
    placement: TooltipPlacement
  ): { left: number; top: number } {
    const maxLeft = Math.max(VIEWPORT_MARGIN, vw - tipW - VIEWPORT_MARGIN);
    const maxTop = Math.max(VIEWPORT_MARGIN, vh - tipH - VIEWPORT_MARGIN);
    const clamp = (val: number, min: number, max: number) => Math.min(Math.max(val, min), max);

    if (placement === "top") {
      return {
        left: clamp(rect.left + rect.width / 2 - tipW / 2, VIEWPORT_MARGIN, maxLeft),
        top: clamp(rect.top - TRIGGER_GAP - tipH, VIEWPORT_MARGIN, maxTop)
      };
    }
    if (placement === "bottom") {
      return {
        left: clamp(rect.left + rect.width / 2 - tipW / 2, VIEWPORT_MARGIN, maxLeft),
        top: clamp(rect.bottom + TRIGGER_GAP, VIEWPORT_MARGIN, maxTop)
      };
    }
    if (placement === "left") {
      return {
        left: clamp(rect.left - TRIGGER_GAP - tipW, VIEWPORT_MARGIN, maxLeft),
        top: clamp(rect.top + rect.height / 2 - tipH / 2, VIEWPORT_MARGIN, maxTop)
      };
    }
    return {
      left: clamp(rect.right + TRIGGER_GAP, VIEWPORT_MARGIN, maxLeft),
      top: clamp(rect.top + rect.height / 2 - tipH / 2, VIEWPORT_MARGIN, maxTop)
    };
  }

  private ensureElement(): HTMLDivElement {
    if (this.el && this.el.isConnected) return this.el;
    const tip = document.createElement("div");
    tip.className = "aether-tooltip";
    tip.setAttribute("role", "tooltip");
    tip.style.display = "none";
    document.body.appendChild(tip);
    this.el = tip;
    return tip;
  }

  private ensureGlobalListeners(): void {
    if (this.listenersAttached || typeof window === "undefined") return;
    this.listenersAttached = true;
    window.addEventListener("scroll", this.onGlobalDismiss, true);
    window.addEventListener("resize", this.onGlobalDismiss);
    window.addEventListener("blur", this.onGlobalDismiss);
    document.addEventListener("keydown", this.onGlobalKeydown, true);
  }

  private clearTimers(): void {
    if (this.showTimer !== null) {
      clearTimeout(this.showTimer);
      this.showTimer = null;
    }
    if (this.hideTimer !== null) {
      clearTimeout(this.hideTimer);
      this.hideTimer = null;
    }
  }
}

@Directive({
  selector: "[appTooltip]",
  standalone: true
})
export class UiTooltipDirective {
  private readonly hostRef = inject<ElementRef<HTMLElement>>(ElementRef);
  private readonly tooltipService = inject(UiTooltipService);
  private readonly destroyRef = inject(DestroyRef);

  readonly appTooltip = input<string | null | undefined>("");
  readonly appTooltipPlacement = input<TooltipPlacement>("top");
  readonly appTooltipWhenTruncated = input<boolean>(false);

  constructor() {
    effect(() => {
      const text = this.appTooltip() ?? "";
      const placement = this.appTooltipPlacement();
      this.tooltipService.updateIfActive(this.hostRef.nativeElement, text, placement);
    });

    this.destroyRef.onDestroy(() => {
      this.tooltipService.hideForHost(this.hostRef.nativeElement, true);
    });
  }

  @HostListener("pointerenter", ["$event"])
  onPointerEnter(event: PointerEvent): void {
    if (event.pointerType === "touch") return;
    this.trySchedule();
  }

  @HostListener("pointerleave")
  onPointerLeave(): void {
    this.tooltipService.hideForHost(this.hostRef.nativeElement);
  }

  @HostListener("pointerdown")
  @HostListener("click")
  onPointerAction(): void {
    this.tooltipService.hideForHost(this.hostRef.nativeElement, true);
  }

  @HostListener("focusin")
  onFocusIn(): void {
    const host = this.hostRef.nativeElement;
    if (typeof host.matches === "function" && host.matches(":focus-visible")) {
      this.trySchedule(FOCUS_SHOW_DELAY_MS);
    }
  }

  @HostListener("focusout")
  onFocusOut(): void {
    this.tooltipService.hideForHost(this.hostRef.nativeElement);
  }

  private trySchedule(delayMs?: number): void {
    const text = (this.appTooltip() ?? "").trim();
    if (!text) return;

    const host = this.hostRef.nativeElement;
    if (this.appTooltipWhenTruncated() && !this.isTruncated(host)) {
      return;
    }

    this.tooltipService.scheduleShow(host, text, this.appTooltipPlacement(), delayMs);
  }

  private isTruncated(el: HTMLElement): boolean {
    return el.scrollWidth - el.clientWidth > 1 || el.scrollHeight - el.clientHeight > 1;
  }
}
