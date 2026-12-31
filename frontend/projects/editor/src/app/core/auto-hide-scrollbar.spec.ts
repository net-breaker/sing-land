import {
  AutoHideScrollbarService,
  SCROLLBAR_FADE_IN_MS,
  SCROLLBAR_FADE_OUT_MS,
  SCROLLBAR_HIDE_DELAY_MS
} from "@singland/shared";

function createScrollableBox(): HTMLDivElement {
  const box = document.createElement("div");
  box.style.overflowY = "auto";
  Object.defineProperty(box, "scrollHeight", { value: 600, configurable: true });
  Object.defineProperty(box, "clientHeight", { value: 200, configurable: true });
  Object.defineProperty(box, "offsetWidth", { value: 209, configurable: true });
  Object.defineProperty(box, "clientWidth", { value: 200, configurable: true });
  Object.defineProperty(box, "scrollWidth", { value: 200, configurable: true });
  Object.defineProperty(box, "offsetHeight", { value: 200, configurable: true });
  box.getBoundingClientRect = () =>
    ({
      left: 0,
      top: 0,
      right: 209,
      bottom: 200,
      width: 209,
      height: 200,
      x: 0,
      y: 0,
      toJSON: () => ({})
    }) as DOMRect;
  document.body.appendChild(box);
  return box;
}

describe("AutoHideScrollbarService", () => {
  let service: AutoHideScrollbarService;
  let box: HTMLDivElement;

  beforeEach(() => {
    vi.useFakeTimers();
    service = new AutoHideScrollbarService();
    service.init();
    box = createScrollableBox();
  });

  afterEach(() => {
    service.destroy();
    box.remove();
    vi.useRealTimers();
    vi.restoreAllMocks();
  });

  it("fades in on scroll, holds briefly after stopping, and gradually fades out to hidden", () => {
    box.dispatchEvent(new Event("scroll"));

    // Fade in smoothly
    vi.advanceTimersByTime(SCROLLBAR_FADE_IN_MS + 32);
    expect(Number(box.style.getPropertyValue("--sb-opacity"))).toBeCloseTo(1, 2);

    // Still visible just before the idle delay expires
    vi.advanceTimersByTime(SCROLLBAR_HIDE_DELAY_MS - SCROLLBAR_FADE_IN_MS - 100);
    expect(Number(box.style.getPropertyValue("--sb-opacity"))).toBeCloseTo(1, 2);

    // Mid-fade-out: should be strictly between 0 and 1
    vi.advanceTimersByTime(100 + Math.round(SCROLLBAR_FADE_OUT_MS / 3));
    const midOpacity = Number(box.style.getPropertyValue("--sb-opacity"));
    expect(midOpacity).toBeGreaterThan(0);
    expect(midOpacity).toBeLessThan(1);

    // After fade-out completes, inline custom property is removed
    vi.advanceTimersByTime(SCROLLBAR_FADE_OUT_MS + 50);
    expect(box.style.getPropertyValue("--sb-opacity")).toBe("");
  });

  it("resets the hide delay when scrolling continues and reverses fade-out smoothly", () => {
    box.dispatchEvent(new Event("scroll"));
    vi.advanceTimersByTime(SCROLLBAR_FADE_IN_MS + 32);
    expect(Number(box.style.getPropertyValue("--sb-opacity"))).toBeCloseTo(1, 2);

    // Wait into fade-out
    vi.advanceTimersByTime(SCROLLBAR_HIDE_DELAY_MS + Math.round(SCROLLBAR_FADE_OUT_MS / 2));
    const fadingOpacity = Number(box.style.getPropertyValue("--sb-opacity"));
    expect(fadingOpacity).toBeGreaterThan(0);
    expect(fadingOpacity).toBeLessThan(1);

    // Scroll again mid-fade -> smoothly returns to 1
    box.dispatchEvent(new Event("scroll"));
    vi.advanceTimersByTime(SCROLLBAR_FADE_IN_MS + 32);
    expect(Number(box.style.getPropertyValue("--sb-opacity"))).toBeCloseTo(1, 2);
  });

  it("keeps the scrollbar visible while hovering over the scrollbar track and hides after leaving", () => {
    const enterBar = new PointerEvent("pointermove", {
      bubbles: true,
      clientX: 204,
      clientY: 80,
      pointerType: "mouse"
    });
    box.dispatchEvent(enterBar);

    vi.advanceTimersByTime(SCROLLBAR_FADE_IN_MS + 32);
    expect(Number(box.style.getPropertyValue("--sb-opacity"))).toBeCloseTo(1, 2);

    // Even well past the hide delay, hovering the scrollbar keeps it visible
    vi.advanceTimersByTime(SCROLLBAR_HIDE_DELAY_MS * 3);
    expect(Number(box.style.getPropertyValue("--sb-opacity"))).toBeCloseTo(1, 2);

    // Move pointer into the content area (away from scrollbar edge)
    const leaveBar = new PointerEvent("pointermove", {
      bubbles: true,
      clientX: 50,
      clientY: 80,
      pointerType: "mouse"
    });
    box.dispatchEvent(leaveBar);

    vi.advanceTimersByTime(SCROLLBAR_HIDE_DELAY_MS + SCROLLBAR_FADE_OUT_MS + 50);
    expect(box.style.getPropertyValue("--sb-opacity")).toBe("");
  });

  it("keeps the scrollbar visible while dragging and hides after pointerup", () => {
    const downOnBar = new PointerEvent("pointerdown", {
      bubbles: true,
      button: 0,
      buttons: 1,
      clientX: 205,
      clientY: 100,
      pointerType: "mouse"
    });
    box.dispatchEvent(downOnBar);

    vi.advanceTimersByTime(SCROLLBAR_FADE_IN_MS + 32);
    expect(Number(box.style.getPropertyValue("--sb-opacity"))).toBeCloseTo(1, 2);

    // Move away while still holding primary button (dragging)
    const dragOutside = new PointerEvent("pointermove", {
      bubbles: true,
      buttons: 1,
      clientX: 40,
      clientY: 120,
      pointerType: "mouse"
    });
    box.dispatchEvent(dragOutside);

    vi.advanceTimersByTime(SCROLLBAR_HIDE_DELAY_MS * 2);
    expect(Number(box.style.getPropertyValue("--sb-opacity"))).toBeCloseTo(1, 2);

    // Release button
    window.dispatchEvent(new PointerEvent("pointerup", { pointerType: "mouse" }));
    vi.advanceTimersByTime(SCROLLBAR_HIDE_DELAY_MS + SCROLLBAR_FADE_OUT_MS + 50);
    expect(box.style.getPropertyValue("--sb-opacity")).toBe("");
  });

  it("snaps opacity immediately when prefers-reduced-motion is enabled", () => {
    vi.spyOn(window, "matchMedia").mockImplementation(
      (query: string) =>
        ({
          matches: query === "(prefers-reduced-motion: reduce)",
          media: query,
          onchange: null,
          addListener: () => {},
          removeListener: () => {},
          addEventListener: () => {},
          removeEventListener: () => {},
          dispatchEvent: () => false
        }) as MediaQueryList
    );

    box.dispatchEvent(new Event("scroll"));
    expect(Number(box.style.getPropertyValue("--sb-opacity"))).toBe(1);

    vi.advanceTimersByTime(SCROLLBAR_HIDE_DELAY_MS + 10);
    expect(box.style.getPropertyValue("--sb-opacity")).toBe("");
  });

  it("cleans up state when a scrolling element is detached from the DOM", () => {
    box.dispatchEvent(new Event("scroll"));
    vi.advanceTimersByTime(SCROLLBAR_FADE_IN_MS + 32);
    expect(Number(box.style.getPropertyValue("--sb-opacity"))).toBeCloseTo(1, 2);

    box.remove();
    vi.advanceTimersByTime(SCROLLBAR_HIDE_DELAY_MS + 50);
    expect(box.style.getPropertyValue("--sb-opacity")).toBe("");
  });

  it("styles and auto-hides scrollbars inside vite-error-overlay Shadow DOM", async () => {
    const overlay = document.createElement("vite-error-overlay");
    const shadow = overlay.attachShadow({ mode: "open" });

    const backdrop = document.createElement("div");
    backdrop.className = "backdrop";
    backdrop.style.overflowY = "auto";
    Object.defineProperty(backdrop, "scrollHeight", { value: 900, configurable: true });
    Object.defineProperty(backdrop, "clientHeight", { value: 300, configurable: true });
    Object.defineProperty(backdrop, "offsetWidth", { value: 409, configurable: true });
    Object.defineProperty(backdrop, "clientWidth", { value: 400, configurable: true });
    Object.defineProperty(backdrop, "scrollWidth", { value: 400, configurable: true });
    Object.defineProperty(backdrop, "offsetHeight", { value: 300, configurable: true });
    backdrop.getBoundingClientRect = () =>
      ({
        left: 0,
        top: 0,
        right: 409,
        bottom: 300,
        width: 409,
        height: 300,
        x: 0,
        y: 0,
        toJSON: () => ({})
      }) as DOMRect;

    const viteStyle = document.createElement("style");
    viteStyle.textContent = ".backdrop { overflow-y: scroll; } pre.frame { scrollbar-width: thin; }";
    shadow.append(backdrop, viteStyle);

    document.body.appendChild(overlay);
    // Flush MutationObserver microtask
    await Promise.resolve();

    const injectedStyle = shadow.querySelector("style[data-singland-scrollbar]");
    expect(injectedStyle).not.toBeNull();
    expect(injectedStyle?.textContent).toContain("pre.frame::-webkit-scrollbar-thumb");
    expect(injectedStyle?.textContent).toContain("scrollbar-width: auto");

    // Scrolling inside the shadow root fades the scrollbar in and then out
    backdrop.dispatchEvent(new Event("scroll"));
    vi.advanceTimersByTime(SCROLLBAR_FADE_IN_MS + 32);
    expect(Number(backdrop.style.getPropertyValue("--sb-opacity"))).toBeCloseTo(1, 2);

    vi.advanceTimersByTime(SCROLLBAR_HIDE_DELAY_MS + SCROLLBAR_FADE_OUT_MS + 50);
    expect(backdrop.style.getPropertyValue("--sb-opacity")).toBe("");

    // Hovering over the scrollbar track inside Shadow DOM reveals and holds it
    const hoverBar = new PointerEvent("pointermove", {
      bubbles: true,
      composed: true,
      clientX: 405,
      clientY: 120,
      pointerType: "mouse"
    });
    backdrop.dispatchEvent(hoverBar);
    vi.advanceTimersByTime(SCROLLBAR_FADE_IN_MS + 32);
    expect(Number(backdrop.style.getPropertyValue("--sb-opacity"))).toBeCloseTo(1, 2);

    // Removing the overlay cleans up state cleanly
    overlay.remove();
    await Promise.resolve();
    expect(backdrop.style.getPropertyValue("--sb-opacity")).toBe("");
  });
});
