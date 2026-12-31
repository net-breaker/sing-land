import { describe, expect, it } from "vitest";
import {
  findActiveSectionFromPositions,
  resolveActiveSectionId
} from "./bookmark-scroll.controller";

describe("bookmark-scroll.controller", () => {
  describe("resolveActiveSectionId", () => {
    it("returns null when there are no visible sections", () => {
      expect(resolveActiveSectionId("general", [])).toBeNull();
    });

    it("keeps the current section when it is still visible", () => {
      expect(resolveActiveSectionId("tun", ["general", "tun", "dns"])).toBe("tun");
    });

    it("falls back to the first visible section when current is missing or null", () => {
      expect(resolveActiveSectionId(null, ["settings", "profiles"])).toBe("settings");
      expect(resolveActiveSectionId("overview", ["settings", "profiles"])).toBe("settings");
    });
  });

  describe("findActiveSectionFromPositions", () => {
    it("returns null for empty section list", () => {
      expect(findActiveSectionFromPositions([])).toBeNull();
    });

    it("selects the first section when all sections are below the threshold", () => {
      expect(
        findActiveSectionFromPositions([
          { id: "general", offsetFromTop: 120 },
          { id: "tun", offsetFromTop: 420 },
          { id: "dns", offsetFromTop: 800 }
        ])
      ).toBe("general");
    });

    it("selects the last section at or above the top threshold", () => {
      expect(
        findActiveSectionFromPositions([
          { id: "general", offsetFromTop: -320 },
          { id: "tun", offsetFromTop: 36 },
          { id: "dns", offsetFromTop: 390 }
        ])
      ).toBe("tun");
    });

    it("selects the last section when scrolled to the bottom", () => {
      expect(
        findActiveSectionFromPositions(
          [
            { id: "general", offsetFromTop: -400 },
            { id: "dns", offsetFromTop: 10 },
            { id: "updates", offsetFromTop: 260 }
          ],
          { atBottom: true }
        )
      ).toBe("updates");
    });
  });
});
