import { describe, expect, it } from "vitest";
import {
  formatAcceleratorTokens,
  formatBypassTextarea,
  keyboardEventToAccelerator,
  parseBypassTextarea
} from "./shortcut-input.util";

describe("shortcut-input.util", () => {
  it("converts valid keyboard events into Tauri accelerators", () => {
    expect(
      keyboardEventToAccelerator(
        { code: "KeyP", ctrlKey: true, altKey: true, shiftKey: false, metaKey: false },
        "win32"
      )
    ).toEqual({ accelerator: "Control+Alt+P" });

    expect(
      keyboardEventToAccelerator(
        { code: "KeyT", ctrlKey: false, altKey: false, shiftKey: true, metaKey: true },
        "darwin"
      )
    ).toEqual({ accelerator: "Command+Shift+T" });

    expect(
      keyboardEventToAccelerator(
        { code: "F8", ctrlKey: true, altKey: false, shiftKey: false, metaKey: false },
        "linux"
      )
    ).toEqual({ accelerator: "Control+F8" });
  });

  it("rejects modifier-only, Escape, and unmodified keys", () => {
    expect(
      keyboardEventToAccelerator(
        { code: "ControlLeft", ctrlKey: true, altKey: false, shiftKey: false, metaKey: false },
        "win32"
      )
    ).toBeNull();

    expect(
      keyboardEventToAccelerator(
        { code: "Escape", ctrlKey: true, altKey: false, shiftKey: false, metaKey: false },
        "win32"
      )
    ).toBeNull();

    expect(
      keyboardEventToAccelerator(
        { code: "KeyA", ctrlKey: false, altKey: false, shiftKey: false, metaKey: false },
        "win32"
      )
    ).toBeNull();
  });

  it("formats platform-specific display tokens", () => {
    expect(formatAcceleratorTokens("Control+Alt+P", "win32")).toEqual(["Ctrl", "Alt", "P"]);
    expect(formatAcceleratorTokens("Command+Shift+M", "darwin")).toEqual(["⌘", "⇧", "M"]);
    expect(formatAcceleratorTokens(null, "win32")).toEqual([]);
  });

  it("parses and deduplicates custom bypass entries", () => {
    expect(
      parseBypassTextarea("*.corp.internal\n100.64.*, gitlab.example.com; *.CORP.internal\n\n")
    ).toEqual(["*.corp.internal", "100.64.*", "gitlab.example.com"]);
    expect(formatBypassTextarea(["*.corp.internal", "100.64.*"])).toBe(
      "*.corp.internal\n100.64.*"
    );
  });
});
