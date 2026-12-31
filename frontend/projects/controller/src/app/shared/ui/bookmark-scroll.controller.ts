import { signal } from "@angular/core";

export interface SectionPosition {
  id: string;
  offsetFromTop: number;
}

export interface ActiveSectionOptions {
  thresholdPx?: number;
  atBottom?: boolean;
}

const DEFAULT_THRESHOLD_PX = 44;
const DEFAULT_SCROLL_OFFSET_PX = 4;
const SCROLL_SPY_LOCK_MS = 650;
const HIGHLIGHT_DURATION_MS = 950;
const BOTTOM_TOLERANCE_PX = 4;

export function resolveActiveSectionId(
  current: string | null,
  visibleIds: readonly string[]
): string | null {
  if (visibleIds.length === 0) return null;
  if (current !== null && visibleIds.includes(current)) {
    return current;
  }
  return visibleIds[0];
}

export function findActiveSectionFromPositions(
  sections: readonly SectionPosition[],
  options: ActiveSectionOptions = {}
): string | null {
  if (sections.length === 0) return null;
  if (options.atBottom) {
    return sections[sections.length - 1].id;
  }
  const threshold = options.thresholdPx ?? DEFAULT_THRESHOLD_PX;
  let activeId = sections[0].id;
  for (const section of sections) {
    if (section.offsetFromTop <= threshold) {
      activeId = section.id;
    }
  }
  return activeId;
}

export class BookmarkScrollController {
  readonly activeId = signal<string | null>(null);
  readonly highlightedId = signal<string | null>(null);

  private highlightTimer?: ReturnType<typeof setTimeout>;
  private unlockTimer?: ReturnType<typeof setTimeout>;
  private scrollRafId?: number;
  private lockScrollSpy = false;

  resolveActive(visibleIds: readonly string[]): string | null {
    return resolveActiveSectionId(this.activeId(), visibleIds);
  }

  setActive(id: string | null): void {
    this.activeId.set(id);
  }

  jumpTo(pane: HTMLElement | undefined | null, id: string, offsetPx = DEFAULT_SCROLL_OFFSET_PX): void {
    this.activeId.set(id);
    this.lockForProgrammaticScroll();
    this.flashHighlight(id);

    requestAnimationFrame(() => {
      if (!pane) return;
      const target = this.findSectionElement(pane, id);
      if (!target) return;

      const paneRect = pane.getBoundingClientRect();
      const targetRect = target.getBoundingClientRect();
      const targetTop = Math.max(0, pane.scrollTop + (targetRect.top - paneRect.top) - offsetPx);
      pane.scrollTo({ top: targetTop, behavior: "smooth" });
    });
  }

  onManualInteract(): void {
    if (this.lockScrollSpy) {
      this.lockScrollSpy = false;
      if (this.unlockTimer) {
        clearTimeout(this.unlockTimer);
        this.unlockTimer = undefined;
      }
    }
  }

  onScroll(pane: HTMLElement | undefined | null, visibleIds: readonly string[]): void {
    if (this.lockScrollSpy) return;
    if (this.scrollRafId !== undefined) return;
    this.scrollRafId = requestAnimationFrame(() => {
      this.scrollRafId = undefined;
      this.syncFromScroll(pane, visibleIds);
    });
  }

  syncFromScroll(pane: HTMLElement | undefined | null, visibleIds: readonly string[]): void {
    if (!pane || visibleIds.length === 0) return;

    const visibleSet = new Set(visibleIds);
    const elements = Array.from(pane.querySelectorAll<HTMLElement>("[data-bookmark-id]")).filter(
      (el) => {
        const id = el.dataset["bookmarkId"];
        return id !== undefined && visibleSet.has(id);
      }
    );
    if (elements.length === 0) return;

    const paneTop = pane.getBoundingClientRect().top;
    const positions: SectionPosition[] = elements.map((el) => ({
      id: el.dataset["bookmarkId"]!,
      offsetFromTop: el.getBoundingClientRect().top - paneTop
    }));

    const maxScrollTop = pane.scrollHeight - pane.clientHeight;
    const atBottom = maxScrollTop > BOTTOM_TOLERANCE_PX && pane.scrollTop >= maxScrollTop - BOTTOM_TOLERANCE_PX;

    const nextId = findActiveSectionFromPositions(positions, { atBottom });
    if (nextId !== null && this.activeId() !== nextId) {
      this.activeId.set(nextId);
    }
  }

  destroy(): void {
    if (this.highlightTimer) {
      clearTimeout(this.highlightTimer);
      this.highlightTimer = undefined;
    }
    if (this.unlockTimer) {
      clearTimeout(this.unlockTimer);
      this.unlockTimer = undefined;
    }
    if (this.scrollRafId !== undefined) {
      cancelAnimationFrame(this.scrollRafId);
      this.scrollRafId = undefined;
    }
    this.lockScrollSpy = false;
  }

  private findSectionElement(pane: HTMLElement, id: string): HTMLElement | undefined {
    const sections = pane.querySelectorAll<HTMLElement>("[data-bookmark-id]");
    for (let i = 0; i < sections.length; i++) {
      if (sections[i].dataset["bookmarkId"] === id) {
        return sections[i];
      }
    }
    return undefined;
  }

  private lockForProgrammaticScroll(): void {
    this.lockScrollSpy = true;
    if (this.unlockTimer) {
      clearTimeout(this.unlockTimer);
    }
    this.unlockTimer = setTimeout(() => {
      this.lockScrollSpy = false;
      this.unlockTimer = undefined;
    }, SCROLL_SPY_LOCK_MS);
  }

  private flashHighlight(id: string): void {
    this.highlightedId.set(id);
    if (this.highlightTimer) {
      clearTimeout(this.highlightTimer);
    }
    this.highlightTimer = setTimeout(() => {
      if (this.highlightedId() === id) {
        this.highlightedId.set(null);
      }
      this.highlightTimer = undefined;
    }, HIGHLIGHT_DURATION_MS);
  }
}
