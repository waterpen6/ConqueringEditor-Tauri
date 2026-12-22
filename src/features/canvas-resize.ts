export type CanvasResizeHandle = "n" | "ne" | "e" | "se" | "s" | "sw" | "w" | "nw";

export interface CanvasRect {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface CanvasBounds {
  width: number;
  height: number;
}

export function resizeCanvasRect(
  source: CanvasRect,
  handle: CanvasResizeHandle,
  deltaX: number,
  deltaY: number,
  bounds: CanvasBounds,
  minimumSize = 16,
  contain = true
): CanvasRect {
  const dx = Math.round(deltaX);
  const dy = Math.round(deltaY);
  let left = source.x;
  let top = source.y;
  let right = source.x + source.width;
  let bottom = source.y + source.height;

  if (handle.includes("w")) left += dx;
  if (handle.includes("e")) right += dx;
  if (handle.includes("n")) top += dy;
  if (handle.includes("s")) bottom += dy;

  if (contain) {
    left = clamp(left, 0, right - minimumSize);
    top = clamp(top, 0, bottom - minimumSize);
    right = clamp(right, left + minimumSize, bounds.width);
    bottom = clamp(bottom, top + minimumSize, bounds.height);
  } else {
    if (right - left < minimumSize) {
      if (handle.includes("w")) left = right - minimumSize;
      else right = left + minimumSize;
    }
    if (bottom - top < minimumSize) {
      if (handle.includes("n")) top = bottom - minimumSize;
      else bottom = top + minimumSize;
    }
    left = clamp(left, -bounds.width, bounds.width * 2);
    top = clamp(top, -bounds.height, bounds.height * 2);
    right = clamp(right, left + minimumSize, bounds.width * 3);
    bottom = clamp(bottom, top + minimumSize, bounds.height * 3);
  }

  return {
    x: Math.round(left),
    y: Math.round(top),
    width: Math.round(right - left),
    height: Math.round(bottom - top)
  };
}

function clamp(value: number, minimum: number, maximum: number): number {
  return Math.min(maximum, Math.max(minimum, value));
}
