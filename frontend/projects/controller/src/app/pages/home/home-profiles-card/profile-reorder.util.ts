export interface ProfileRowGeometry {
  id: string;
  top: number;
  height: number;
  midY: number;
}

/**
 * Computes the destination slot index for a dragged row based on its vertical offset.
 * Moving downward triggers a swap once the dragged row's bottom edge crosses a sibling's midpoint;
 * moving upward triggers a swap once its top edge crosses a sibling's midpoint.
 * This ensures natural half-row responsiveness and guarantees first/last slots are reachable even
 * when `dragOffsetY` is clamped to the list's vertical bounds.
 */
export function computeTargetIndex(
  rows: readonly ProfileRowGeometry[],
  fromIndex: number,
  dragOffsetY: number
): number {
  if (rows.length <= 1 || fromIndex < 0 || fromIndex >= rows.length) {
    return fromIndex;
  }

  const origin = rows[fromIndex];
  let target = fromIndex;

  if (dragOffsetY > 0) {
    const draggedBottom = origin.top + origin.height + dragOffsetY;
    for (let i = fromIndex + 1; i < rows.length; i += 1) {
      if (draggedBottom > rows[i].midY) {
        target = i;
      } else {
        break;
      }
    }
  } else if (dragOffsetY < 0) {
    const draggedTop = origin.top + dragOffsetY;
    for (let i = fromIndex - 1; i >= 0; i -= 1) {
      if (draggedTop < rows[i].midY) {
        target = i;
      } else {
        break;
      }
    }
  }

  return target;
}

/**
 * Computes the vertical translation (in px) applied to a non-dragged sibling row so it opens up
 * the destination slot for the dragged row.
 */
export function computeRowShiftY(
  index: number,
  fromIndex: number,
  targetIndex: number,
  draggedStride: number
): number {
  if (draggedStride <= 0 || fromIndex === targetIndex || index === fromIndex) {
    return 0;
  }
  if (targetIndex > fromIndex && index > fromIndex && index <= targetIndex) {
    return -draggedStride;
  }
  if (targetIndex < fromIndex && index >= targetIndex && index < fromIndex) {
    return draggedStride;
  }
  return 0;
}

/**
 * Clamps the vertical offset of the dragged row so it stays within the list's vertical bounds.
 */
export function clampDragOffsetY(
  rawOffsetY: number,
  fromIndex: number,
  rows: readonly ProfileRowGeometry[]
): number {
  if (rows.length === 0 || fromIndex < 0 || fromIndex >= rows.length) {
    return 0;
  }
  const first = rows[0];
  const last = rows[rows.length - 1];
  const current = rows[fromIndex];
  const minOffset = first.top - current.top;
  const maxOffset = last.top + last.height - (current.top + current.height);
  return Math.min(Math.max(rawOffsetY, minOffset), maxOffset);
}

/**
 * Computes the vertical stride (height + inter-row gap) used to displace sibling rows.
 */
export function computeDraggedStride(
  rows: readonly ProfileRowGeometry[],
  fromIndex: number
): number {
  if (rows.length === 0 || fromIndex < 0 || fromIndex >= rows.length) {
    return 0;
  }
  let gap = 0;
  if (rows.length > 1) {
    gap = Math.max(0, rows[1].top - (rows[0].top + rows[0].height));
  }
  return rows[fromIndex].height + gap;
}
