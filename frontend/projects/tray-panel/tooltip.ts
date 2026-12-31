export type TooltipPlacement = "top" | "bottom" | "left" | "right";

const SHOW_DELAY_MS = 380;
const WARM_SHOW_DELAY_MS = 80;
const FOCUS_SHOW_DELAY_MS = 150;
const WARM_WINDOW_MS = 240;
const VIEWPORT_MARGIN = 8;
const TRIGGER_GAP = 7;

/**
 * Lightweight port of Singland's `UiTooltipService` (`aether-tooltip`) so
 * tooltips inside the tray quick panel match the main controller window.
 */
export class AetherTooltipController {
  private el: HTMLDivElement | null = null;
  private activeHost: HTMLElement | null = null;
  private pendingHost: HTMLElement | null = null;
  private showTimer: number | null = null;
  private hideTimer: number | null = null;
  private lastHiddenAt = 0;

  attach(container: HTMLElement): void {
    container.addEventListener("pointerover", (event) => {
      if (event.pointerType === "touch") return;
      const host = this.findTooltipHost(event.target);
      if (host === this.activeHost || host === this.pendingHost) return;
      if (!host) {
        this.hide();
        return;
      }
      this.trySchedule(host);
    });

    container.addEventListener("pointerout", (event) => {
      const leaving = this.findTooltipHost(event.target);
      if (!leaving) return;
      const next = this.findTooltipHost(event.relatedTarget);
      if (next === leaving) return;
      this.hideForHost(leaving);
    });

    container.addEventListener("pointerdown", () => this.hide(true), true);
    container.addEventListener("click", () => this.hide(true), true);

    container.addEventListener("focusin", (event) => {
      const host = this.findTooltipHost(event.target);
      if (host && typeof host.matches === "function" && host.matches(":focus-visible")) {
        this.trySchedule(host, FOCUS_SHOW_DELAY_MS);
      }
    });

    container.addEventListener("focusout", (event) => {
      const host = this.findTooltipHost(event.target);
      if (host) {
        this.hideForHost(host);
      }
    });

    window.addEventListener("scroll", () => this.hide(true), true);
    window.addEventListener("resize", () => this.hide(true));
    window.addEventListener("blur", () => this.hide(true));
    document.addEventListener(
      "keydown",
      (event) => {
        if (event.key === "Escape") {
          this.hide(true);
        }
      },
      true
    );
  }

  hide(immediate = false): void {
    this.clearTimers();
    this.pendingHost = null;
    if (!this.el) {
      this.activeHost = null;
      return;
    }
    if (this.el.classList.contains("is-visible")) {
      this.lastHiddenAt = Date.now();
    }
    this.activeHost = null;

    if (immediate) {
      this.el.classList.remove("is-visible");
      this.el.style.display = "none";
      return;
    }

    this.el.classList.remove("is-visible");
    this.hideTimer = window.setTimeout(() => {
      this.hideTimer = null;
      if (this.el && !this.el.classList.contains("is-visible")) {
        this.el.style.display = "none";
      }
    }, 150);
  }

  private findTooltipHost(target: EventTarget | null): HTMLElement | null {
    if (!(target instanceof Element)) return null;
    return target.closest<HTMLElement>("[data-tooltip]");
  }

  private hideForHost(host: HTMLElement): void {
    if (this.pendingHost === host) {
      if (this.showTimer !== null) {
        window.clearTimeout(this.showTimer);
        this.showTimer = null;
      }
      this.pendingHost = null;
    }
    if (this.activeHost === host) {
      this.hide();
    }
  }

  private trySchedule(host: HTMLElement, delayMs?: number): void {
    const text = (host.dataset.tooltip ?? "").trim();
    if (!text) return;

    if (host.dataset.tooltipTruncated === "true" && !this.isTruncated(host)) {
      return;
    }

    const placement = this.parsePlacement(host.dataset.tooltipPlacement);
    this.clearTimers();
    this.pendingHost = host;

    const isWarm =
      (this.el?.classList.contains("is-visible") ?? false) ||
      Date.now() - this.lastHiddenAt < WARM_WINDOW_MS;
    const wait = delayMs ?? (isWarm ? WARM_SHOW_DELAY_MS : SHOW_DELAY_MS);

    this.showTimer = window.setTimeout(() => {
      this.showTimer = null;
      this.pendingHost = null;
      this.showNow(host, text, placement);
    }, wait);
  }

  private isTruncated(el: HTMLElement): boolean {
    const textTarget = el.querySelector<HTMLElement>("[data-truncate-target]") ?? el;
    return (
      textTarget.scrollWidth - textTarget.clientWidth > 1 ||
      textTarget.scrollHeight - textTarget.clientHeight > 1
    );
  }

  private parsePlacement(raw?: string): TooltipPlacement {
    if (raw === "bottom" || raw === "left" || raw === "right") return raw;
    return "top";
  }

  private showNow(host: HTMLElement, text: string, placement: TooltipPlacement): void {
    if (!host.isConnected) return;
    const rect = host.getBoundingClientRect();
    if (rect.width === 0 && rect.height === 0) return;

    const tip = this.ensureElement();
    this.activeHost = host;

    tip.textContent = text;
    tip.style.display = "block";
    tip.style.left = "0px";
    tip.style.top = "0px";

    const tipW = tip.offsetWidth;
    const tipH = tip.offsetHeight;
    const vw = window.innerWidth;
    const vh = window.innerHeight;

    const resolved = this.resolvePlacement(rect, tipW, tipH, vw, vh, placement);
    const { left, top } = this.computeCoords(rect, tipW, tipH, vw, vh, resolved);

    tip.dataset.placement = resolved;
    tip.style.left = `${Math.round(left)}px`;
    tip.style.top = `${Math.round(top)}px`;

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

  private clearTimers(): void {
    if (this.showTimer !== null) {
      window.clearTimeout(this.showTimer);
      this.showTimer = null;
    }
    if (this.hideTimer !== null) {
      window.clearTimeout(this.hideTimer);
      this.hideTimer = null;
    }
  }
}
