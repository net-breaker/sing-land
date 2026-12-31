import { Injectable, OnDestroy } from "@angular/core";

export const SCROLLBAR_HIDE_DELAY_MS = 850;
export const SCROLLBAR_FADE_IN_MS = 120;
export const SCROLLBAR_FADE_OUT_MS = 500;

const SCROLLBAR_HIT_ZONE_PX = 14;
const OPACITY_EPSILON = 0.001;

interface ScrollbarTrackState {
  opacity: number;
  targetOpacity: number;
  animStartOpacity: number;
  animStartTime: number;
  animDuration: number;
  hideTimer: ReturnType<typeof setTimeout> | null;
  pointerHoveringBar: boolean;
  pointerDraggingBar: boolean;
}

function easeOutCubic(t: number): number {
  const inv = 1 - t;
  return 1 - inv * inv * inv;
}

function isScrollableOverflow(value: string): boolean {
  return value === "auto" || value === "scroll" || value === "overlay";
}

@Injectable({ providedIn: "root" })
export class AutoHideScrollbarService implements OnDestroy {
  private readonly states = new Map<HTMLElement, ScrollbarTrackState>();
  private initialized = false;
  private rafId: number | null = null;
  private hoveredElement: HTMLElement | null = null;
  private draggingElement: HTMLElement | null = null;

  ngOnDestroy(): void {
    this.destroy();
  }

  init(): void {
    if (this.initialized || typeof document === "undefined" || typeof window === "undefined") {
      return;
    }
    this.initialized = true;

    document.addEventListener("scroll", this.onScroll, { capture: true, passive: true });
    document.addEventListener("pointermove", this.onPointerMove, { passive: true });
    document.addEventListener("pointerdown", this.onPointerDown, { capture: true, passive: true });
    window.addEventListener("pointerup", this.onPointerUp, { passive: true });
    window.addEventListener("pointercancel", this.onPointerUp, { passive: true });
    window.addEventListener("mouseup", this.onPointerUp, { passive: true });
    document.addEventListener("pointerleave", this.onDocumentLeave, { passive: true });
    window.addEventListener("blur", this.onWindowBlur, { passive: true });
  }

  destroy(): void {
    if (!this.initialized) return;
    this.initialized = false;

    if (typeof document !== "undefined") {
      document.removeEventListener("scroll", this.onScroll, true);
      document.removeEventListener("pointermove", this.onPointerMove);
      document.removeEventListener("pointerdown", this.onPointerDown, true);
      document.removeEventListener("pointerleave", this.onDocumentLeave);
    }
    if (typeof window !== "undefined") {
      window.removeEventListener("pointerup", this.onPointerUp);
      window.removeEventListener("pointercancel", this.onPointerUp);
      window.removeEventListener("mouseup", this.onPointerUp);
      window.removeEventListener("blur", this.onWindowBlur);
      if (this.rafId !== null) {
        window.cancelAnimationFrame(this.rafId);
        this.rafId = null;
      }
    }

    for (const [el, state] of this.states) {
      if (state.hideTimer !== null) {
        clearTimeout(state.hideTimer);
      }
      el.style.removeProperty("--sb-opacity");
    }
    this.states.clear();
    this.hoveredElement = null;
    this.draggingElement = null;
  }

  private readonly onScroll = (event: Event): void => {
    const el = this.resolveScrollElement(event.target);
    if (!el) return;

    const state = this.getOrCreateState(el);
    this.fadeTo(el, state, 1, SCROLLBAR_FADE_IN_MS);
    this.scheduleHide(el, state);
  };

  private readonly onPointerMove = (event: PointerEvent): void => {
    if (event.pointerType === "touch") return;

    // Native scrollbar drags may finish without delivering pointerup to document;
    // release drag state as soon as the primary button is no longer held.
    if (this.draggingElement && (event.buttons & 1) === 0) {
      this.releaseDrag();
    }

    const hit = this.findElementAtScrollbar(event.target, event.clientX, event.clientY);
    if (hit === this.hoveredElement) return;

    const prev = this.hoveredElement;
    this.hoveredElement = hit;

    if (prev) {
      const prevState = this.states.get(prev);
      if (prevState) {
        prevState.pointerHoveringBar = false;
        this.scheduleHide(prev, prevState);
      }
    }

    if (hit) {
      const hitState = this.getOrCreateState(hit);
      hitState.pointerHoveringBar = true;
      this.clearHideTimer(hitState);
      this.fadeTo(hit, hitState, 1, SCROLLBAR_FADE_IN_MS);
    }
  };

  private readonly onPointerDown = (event: PointerEvent): void => {
    if (event.pointerType === "touch" || event.button !== 0) return;

    const hit = this.findElementAtScrollbar(event.target, event.clientX, event.clientY);
    if (!hit) return;

    this.draggingElement = hit;
    this.hoveredElement = hit;
    const state = this.getOrCreateState(hit);
    state.pointerHoveringBar = true;
    state.pointerDraggingBar = true;
    this.clearHideTimer(state);
    this.fadeTo(hit, state, 1, SCROLLBAR_FADE_IN_MS);
  };

  private readonly onPointerUp = (): void => {
    this.releaseDrag();
  };

  private readonly onDocumentLeave = (): void => {
    if (this.hoveredElement) {
      const prev = this.hoveredElement;
      this.hoveredElement = null;
      const state = this.states.get(prev);
      if (state) {
        state.pointerHoveringBar = false;
        this.scheduleHide(prev, state);
      }
    }
  };

  private readonly onWindowBlur = (): void => {
    this.releaseDrag();
    this.onDocumentLeave();
  };

  private releaseDrag(): void {
    const el = this.draggingElement;
    if (!el) return;
    this.draggingElement = null;

    const state = this.states.get(el);
    if (!state) return;
    state.pointerDraggingBar = false;
    this.scheduleHide(el, state);
  }

  private resolveScrollElement(target: EventTarget | null): HTMLElement | null {
    if (target === document) {
      const scrolling = document.scrollingElement ?? document.documentElement;
      return scrolling instanceof HTMLElement ? scrolling : null;
    }
    return target instanceof HTMLElement ? target : null;
  }

  private getOrCreateState(el: HTMLElement): ScrollbarTrackState {
    let state = this.states.get(el);
    if (!state) {
      state = {
        opacity: 0,
        targetOpacity: 0,
        animStartOpacity: 0,
        animStartTime: 0,
        animDuration: 0,
        hideTimer: null,
        pointerHoveringBar: false,
        pointerDraggingBar: false
      };
      this.states.set(el, state);
    }
    return state;
  }

  private clearHideTimer(state: ScrollbarTrackState): void {
    if (state.hideTimer !== null) {
      clearTimeout(state.hideTimer);
      state.hideTimer = null;
    }
  }

  private scheduleHide(el: HTMLElement, state: ScrollbarTrackState): void {
    this.clearHideTimer(state);
    if (state.pointerHoveringBar || state.pointerDraggingBar) {
      return;
    }
    state.hideTimer = setTimeout(() => {
      state.hideTimer = null;
      if (!el.isConnected) {
        this.cleanupElement(el, state);
        return;
      }
      if (state.pointerHoveringBar || state.pointerDraggingBar) {
        return;
      }
      this.fadeTo(el, state, 0, SCROLLBAR_FADE_OUT_MS);
    }, SCROLLBAR_HIDE_DELAY_MS);
  }

  private fadeTo(
    el: HTMLElement,
    state: ScrollbarTrackState,
    target: number,
    durationMs: number
  ): void {
    if (Math.abs(state.targetOpacity - target) <= OPACITY_EPSILON) {
      return;
    }

    const effectiveDuration = this.prefersReducedMotion() ? 0 : durationMs;

    if (effectiveDuration <= 0) {
      state.opacity = target;
      state.targetOpacity = target;
      state.animDuration = 0;
      this.applyOpacity(el, state);
      return;
    }

    // Scale duration proportionally when reversing mid-transition for consistent speed
    const distance = Math.abs(target - state.opacity);
    state.animStartOpacity = state.opacity;
    state.targetOpacity = target;
    state.animStartTime = this.now();
    state.animDuration = Math.max(16, effectiveDuration * distance);

    this.ensureAnimationLoop();
  }

  private ensureAnimationLoop(): void {
    if (this.rafId !== null || typeof window === "undefined") return;
    this.rafId = window.requestAnimationFrame(this.stepAnimations);
  }

  private readonly stepAnimations = (): void => {
    this.rafId = null;
    const now = this.now();
    let hasActiveAnimation = false;

    for (const [el, state] of this.states) {
      if (!el.isConnected) {
        this.cleanupElement(el, state);
        continue;
      }

      if (Math.abs(state.opacity - state.targetOpacity) <= OPACITY_EPSILON) {
        state.opacity = state.targetOpacity;
        this.applyOpacity(el, state);
        continue;
      }

      const elapsed = Math.max(0, now - state.animStartTime);
      const t = state.animDuration <= 0 ? 1 : Math.min(1, elapsed / state.animDuration);
      const eased = easeOutCubic(t);
      state.opacity =
        state.animStartOpacity + (state.targetOpacity - state.animStartOpacity) * eased;

      if (t >= 1) {
        state.opacity = state.targetOpacity;
      } else {
        hasActiveAnimation = true;
      }

      this.applyOpacity(el, state);
    }

    if (hasActiveAnimation) {
      this.ensureAnimationLoop();
    }
  };

  private applyOpacity(el: HTMLElement, state: ScrollbarTrackState): void {
    if (state.opacity <= OPACITY_EPSILON && state.targetOpacity === 0) {
      el.style.removeProperty("--sb-opacity");
      if (
        !state.pointerHoveringBar &&
        !state.pointerDraggingBar &&
        state.hideTimer === null
      ) {
        this.states.delete(el);
      }
      return;
    }

    el.style.setProperty("--sb-opacity", state.opacity.toFixed(3));
  }

  private cleanupElement(el: HTMLElement, state: ScrollbarTrackState): void {
    this.clearHideTimer(state);
    el.style.removeProperty("--sb-opacity");
    this.states.delete(el);
    if (this.hoveredElement === el) {
      this.hoveredElement = null;
    }
    if (this.draggingElement === el) {
      this.draggingElement = null;
    }
  }

  private findElementAtScrollbar(
    target: EventTarget | null,
    clientX: number,
    clientY: number
  ): HTMLElement | null {
    let node: Node | null = target instanceof Node ? target : null;
    while (node && node instanceof HTMLElement) {
      if (this.isPointOverScrollbar(node, clientX, clientY)) {
        return node;
      }
      node = node.parentElement;
    }
    return null;
  }

  private isPointOverScrollbar(el: HTMLElement, clientX: number, clientY: number): boolean {
    const hasVerticalOverflow = el.scrollHeight > el.clientHeight + 1;
    const hasHorizontalOverflow = el.scrollWidth > el.clientWidth + 1;
    if (!hasVerticalOverflow && !hasHorizontalOverflow) {
      return false;
    }

    const rect = el.getBoundingClientRect();
    if (
      clientX < rect.left ||
      clientX > rect.right ||
      clientY < rect.top ||
      clientY > rect.bottom
    ) {
      return false;
    }

    const vHitWidth = Math.max(SCROLLBAR_HIT_ZONE_PX, el.offsetWidth - el.clientWidth);
    const hHitHeight = Math.max(SCROLLBAR_HIT_ZONE_PX, el.offsetHeight - el.clientHeight);

    const nearRight = clientX >= rect.right - vHitWidth;
    const nearLeft = clientX <= rect.left + vHitWidth;
    const nearBottom = clientY >= rect.bottom - hHitHeight;

    if (!nearRight && !nearLeft && !nearBottom) {
      return false;
    }

    const style = window.getComputedStyle(el);

    if (hasVerticalOverflow && isScrollableOverflow(style.overflowY)) {
      const isRtl = style.direction === "rtl";
      if ((isRtl && nearLeft) || (!isRtl && nearRight)) {
        return true;
      }
    }

    if (hasHorizontalOverflow && isScrollableOverflow(style.overflowX) && nearBottom) {
      return true;
    }

    return false;
  }

  private prefersReducedMotion(): boolean {
    return (
      typeof window !== "undefined" &&
      typeof window.matchMedia === "function" &&
      window.matchMedia("(prefers-reduced-motion: reduce)").matches
    );
  }

  private now(): number {
    return typeof performance !== "undefined" ? performance.now() : Date.now();
  }
}
