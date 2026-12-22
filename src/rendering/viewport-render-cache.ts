import type { ViewportLabel } from "../services/viewport-patch";

export function boundaryTextureCacheKey(
  areaTextureKey: string,
  rightChunkVersion: number | undefined,
  bottomChunkVersion: number | undefined
): string {
  return `${areaTextureKey}:boundary:${rightChunkVersion ?? "missing"}:${bottomChunkVersion ?? "missing"}`;
}

export function viewportLabelFingerprint(label: ViewportLabel): string {
  return JSON.stringify([
    label.text,
    label.fontFamily,
    label.position.x,
    label.position.y,
    label.fontSize,
    label.rgba,
    label.strokeRgba,
    label.strokeWidth,
    label.rotation,
    label.scaleX,
    label.scaleY,
    label.skewX,
    label.skewY,
    label.bend,
    label.opacity,
    label.align,
    label.boundaryPlacement,
    label.visible
  ]);
}
