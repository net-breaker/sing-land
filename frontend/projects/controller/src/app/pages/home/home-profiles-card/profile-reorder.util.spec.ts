import {
  ProfileRowGeometry,
  clampDragOffsetY,
  computeDraggedStride,
  computeRowShiftY,
  computeTargetIndex
} from "./profile-reorder.util";

function makeRows(heights: number[], gap = 3): ProfileRowGeometry[] {
  let top = 100;
  return heights.map((height, idx) => {
    const row: ProfileRowGeometry = {
      id: `p-${idx}`,
      top,
      height,
      midY: top + height / 2
    };
    top += height + gap;
    return row;
  });
}

describe("profile-reorder.util", () => {
  const rows = makeRows([50, 50, 50, 50], 3);
  // Tops: 100, 153, 206, 259
  // MidYs: 125, 178, 231, 284

  describe("computeTargetIndex", () => {
    it("keeps original index when dragged leading edge does not cross adjacent midpoint", () => {
      // Row 1: top=153, bottom=203; Row 0 midY=125; Row 2 midY=231
      expect(computeTargetIndex(rows, 1, 0)).toBe(1);
      expect(computeTargetIndex(rows, 1, 28)).toBe(1); // bottom = 231 (not > 231)
      expect(computeTargetIndex(rows, 1, -28)).toBe(1); // top = 125 (not < 125)
    });

    it("moves down across one or multiple rows including the last slot when clamped", () => {
      // Row 0: top=100, bottom=150; midYs: 125, 178, 231, 284
      expect(computeTargetIndex(rows, 0, 29)).toBe(1);
      expect(computeTargetIndex(rows, 0, 82)).toBe(2);
      const clampedBottom = clampDragOffsetY(500, 0, rows); // 159
      expect(computeTargetIndex(rows, 0, clampedBottom)).toBe(3);
      expect(computeRowShiftY(3, 0, 3, computeDraggedStride(rows, 0))).toBe(-53);
    });

    it("moves up across one or multiple rows including the first slot when clamped", () => {
      // Row 3: top=259, bottom=309; midYs: 125, 178, 231, 284
      expect(computeTargetIndex(rows, 3, -29)).toBe(2);
      expect(computeTargetIndex(rows, 3, -82)).toBe(1);
      const clampedTop = clampDragOffsetY(-500, 3, rows); // -159
      expect(computeTargetIndex(rows, 3, clampedTop)).toBe(0);
      expect(computeRowShiftY(0, 3, 0, computeDraggedStride(rows, 3))).toBe(53);
    });

    it("supports swapping in a 2-item list under clamped bounds", () => {
      const twoRows = makeRows([50, 50], 3);
      const downClamped = clampDragOffsetY(200, 0, twoRows);
      expect(computeTargetIndex(twoRows, 0, downClamped)).toBe(1);
      const upClamped = clampDragOffsetY(-200, 1, twoRows);
      expect(computeTargetIndex(twoRows, 1, upClamped)).toBe(0);
    });

    it("handles single row or out-of-range index safely", () => {
      expect(computeTargetIndex([rows[0]], 0, 100)).toBe(0);
      expect(computeTargetIndex(rows, -1, 100)).toBe(-1);
    });
  });

  describe("computeRowShiftY", () => {
    it("shifts rows upward when dragging downward", () => {
      expect(computeRowShiftY(0, 0, 2, 53)).toBe(0);
      expect(computeRowShiftY(1, 0, 2, 53)).toBe(-53);
      expect(computeRowShiftY(2, 0, 2, 53)).toBe(-53);
      expect(computeRowShiftY(3, 0, 2, 53)).toBe(0);
    });

    it("shifts rows downward when dragging upward", () => {
      expect(computeRowShiftY(0, 3, 1, 53)).toBe(0);
      expect(computeRowShiftY(1, 3, 1, 53)).toBe(53);
      expect(computeRowShiftY(2, 3, 1, 53)).toBe(53);
      expect(computeRowShiftY(3, 3, 1, 53)).toBe(0);
    });

    it("returns 0 when target equals source", () => {
      expect(computeRowShiftY(1, 2, 2, 53)).toBe(0);
    });
  });

  describe("clampDragOffsetY", () => {
    it("clamps offset strictly within list vertical bounds", () => {
      expect(clampDragOffsetY(-500, 0, rows)).toBe(0);
      expect(clampDragOffsetY(500, 0, rows)).toBe(159);
      expect(clampDragOffsetY(-500, 3, rows)).toBe(-159);
      expect(clampDragOffsetY(500, 3, rows)).toBe(0);
      expect(clampDragOffsetY(40, 1, rows)).toBe(40);
    });
  });

  describe("computeDraggedStride", () => {
    it("returns height plus inter-row gap", () => {
      expect(computeDraggedStride(rows, 0)).toBe(53);
      expect(computeDraggedStride([rows[0]], 0)).toBe(50);
    });
  });
});
