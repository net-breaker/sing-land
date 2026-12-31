import { Injectable, OnDestroy, isDevMode } from "@angular/core";

export const SCROLLBAR_HIDE_DELAY_MS = 850;
export const SCROLLBAR_FADE_IN_MS = 120;
export const SCROLLBAR_FADE_OUT_MS = 500;

const SCROLLBAR_HIT_ZONE_PX = 14;
const OPACITY_EPSILON = 0.001;
const VITE_ERROR_OVERLAY_TAG = "vite-error-overlay";
const OVERLAY_SCROLLBAR_STYLE_ATTR = "data-singland-scrollbar";

// Mirror shared/styles/scrollbar.less with dark-surface tokens for Vite's dark error overlay Shadow DOM.
const VITE_ERROR_OVERLAY_SCROLLBAR_CSS = `
:host {
  color-scheme: dark;
  --scroll-thumb-rgb: 255, 255, 255;
  --scroll-thumb-alpha: 0.20;
  --scroll-thumb-hover-alpha: 0.34;
}

* {
  --sb-opacity: 0;
}

.backdrop {
  overflow-y: auto;
}

pre,
pre.frame {
  overflow-x: auto;
  scrollbar-width: auto;
}

*::-webkit-scrollbar,
pre::-webkit-scrollbar,
pre.frame::-webkit-scrollbar {
  display: block;
  width: 9px;
  height: 9px;
}

*::-webkit-scrollbar-track,
pre::-webkit-scrollbar-track,
pre.frame::-webkit-scrollbar-track {
  background: transparent;
}

*::-webkit-scrollbar-corner,
pre::-webkit-scrollbar-corner,
pre.frame::-webkit-scrollbar-corner {
  background: transparent;
}

*::-webkit-scrollbar-thumb,
pre::-webkit-scrollbar-thumb,
pre.frame::-webkit-scrollbar-thumb {
  border: 2.5px solid transparent;
  border-radius: 999px;
  background: transparent;
  background-color: rgba(
    var(--scroll-thumb-rgb, 255, 255, 255),
    calc(var(--scroll-thumb-alpha, 0.20) * var(--sb-opacity, 0))
  );
  background-clip: content-box;
}

*::-webkit-scrollbar-thumb:hover,
pre::-webkit-scrollbar-thumb:hover,
pre.frame::-webkit-scrollbar-thumb:hover {
  background-color: rgba(
    var(--scroll-thumb-rgb, 255, 255, 255),
    calc(var(--scroll-thumb-hover-alpha, 0.34) * var(--sb-opacity, 0))
  );
  background-clip: content-box;
}

@supports not selector(::-webkit-scrollbar) {
  *,
  pre,
  pre.frame {
    scrollbar-width: thin;
    scrollbar-color: rgba(
        var(--scroll-thumb-rgb, 255, 255, 255),
        calc(var(--scroll-thumb-alpha, 0.20) * var(--sb-opacity, 0))
      )
      transparent;
  }
}
`;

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
  private readonly observedShadowRoots = new Set<ShadowRoot>();
  private overlayObserver: MutationObserver | null = null;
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

    if (isDevMode()) {
      this.initViteErrorOverlayObserver();
    }
  }

  destroy(): void {
    if (!this.initialized) return;
    this.initialized = false;

    this.overlayObserver?.disconnect();
    this.overlayObserver = null;
    for (const root of this.observedShadowRoots) {
      root.removeEventListener("scroll", this.onScroll, true);
      root.querySelector(`style[${OVERLAY_SCROLLBAR_STYLE_ATTR}]`)?.remove();
    }
    this.observedShadowRoots.clear();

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

    const hit = this.findElementAtScrollbar(event, event.clientX, event.clientY);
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

    const hit = this.findElementAtScrollbar(event, event.clientX, event.clientY);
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

  private initViteErrorOverlayObserver(): void {
    if (!document.body) return;

    document.querySelectorAll(VITE_ERROR_OVERLAY_TAG).forEach((el) => {
      if (el instanceof HTMLElement) {
        this.attachErrorOverlay(el);
      }
    });

    if (typeof MutationObserver === "undefined") return;

    this.overlayObserver = new MutationObserver((mutations) => {
      for (const mutation of mutations) {
        mutation.addedNodes.forEach((node) => {
          if (node instanceof HTMLElement && node.tagName.toLowerCase() === VITE_ERROR_OVERLAY_TAG) {
            this.attachErrorOverlay(node);
          }
        });
        mutation.removedNodes.forEach((node) => {
          if (node instanceof HTMLElement && node.tagName.toLowerCase() === VITE_ERROR_OVERLAY_TAG) {
            this.detachErrorOverlay(node);
          }
        });
      }
    });

    this.overlayObserver.observe(document.body, { childList: true });
  }

  private attachErrorOverlay(overlay: HTMLElement): void {
    const root = overlay.shadowRoot;
    if (!root || this.observedShadowRoots.has(root)) return;

    if (!root.querySelector(`style[${OVERLAY_SCROLLBAR_STYLE_ATTR}]`)) {
      const style = document.createElement("style");
      style.setAttribute(OVERLAY_SCROLLBAR_STYLE_ATTR, "");
      const existingNonce = root.querySelector("style")?.nonce;
      if (existingNonce) {
        style.nonce = existingNonce;
      }
      style.textContent = VITE_ERROR_OVERLAY_SCROLLBAR_CSS;
      root.appendChild(style);
    }

    root.addEventListener("scroll", this.onScroll, { capture: true, passive: true });
    this.observedShadowRoots.add(root);
  }

  private detachErrorOverlay(overlay: HTMLElement): void {
    const root = overlay.shadowRoot;
    if (!root || !this.observedShadowRoots.has(root)) return;

    root.removeEventListener("scroll", this.onScroll, true);
    this.observedShadowRoots.delete(root);

    for (const [el, state] of this.states) {
      if (!el.isConnected || el.getRootNode() === root) {
        this.cleanupElement(el, state);
      }
    }
  }

  private findElementAtScrollbar(
    event: Event,
    clientX: number,
    clientY: number
  ): HTMLElement | null {
    const path = typeof event.composedPath === "function" ? event.composedPath() : [];
    if (path.length > 0) {
      for (const entry of path) {
        if (entry instanceof HTMLElement && this.isPointOverScrollbar(entry, clientX, clientY)) {
          return entry;
        }
      }
      return null;
    }

    let node: Node | null = event.target instanceof Node ? event.target : null;
    while (node) {
      if (node instanceof HTMLElement && this.isPointOverScrollbar(node, clientX, clientY)) {
        return node;
      }
      if (node.parentElement) {
        node = node.parentElement;
      } else if (node.parentNode instanceof ShadowRoot) {
        node = node.parentNode.host;
      } else {
        node = null;
      }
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
