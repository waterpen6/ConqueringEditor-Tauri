export interface ViewportBounds {
  readonly left: number;
  readonly top: number;
  readonly right: number;
  readonly bottom: number;
}

const VIRTUALIZATION_OVERSCAN_SCREEN_PX = 320;
const VIRTUALIZATION_REFRESH_SCREEN_PX = 96;

export function createViewportVirtualizationWindow(
  visible: ViewportBounds | null,
  mapWidth: number,
  mapHeight: number,
  zoom: number
): ViewportBounds | null {
  if (!visible || !validExtent(mapWidth, mapHeight) || !validZoom(zoom)) return null;
  return expandAndClamp(
    visible,
    VIRTUALIZATION_OVERSCAN_SCREEN_PX / zoom,
    mapWidth,
    mapHeight
  );
}

export function viewportVirtualizationNeedsRefresh(
  current: ViewportBounds | null,
  visible: ViewportBounds | null,
  mapWidth: number,
  mapHeight: number,
  zoom: number
): boolean {
  if (!visible) return current !== null;
  if (!current || !validExtent(mapWidth, mapHeight) || !validZoom(zoom)) return true;
  const trigger = expandAndClamp(
    visible,
    VIRTUALIZATION_REFRESH_SCREEN_PX / zoom,
    mapWidth,
    mapHeight
  );
  return !boundsCover(current, trigger);
}

function expandAndClamp(
  bounds: ViewportBounds,
  padding: number,
  mapWidth: number,
  mapHeight: number
): ViewportBounds {
  return {
    left: Math.max(0, bounds.left - padding),
    top: Math.max(0, bounds.top - padding),
    right: Math.min(mapWidth, bounds.right + padding),
    bottom: Math.min(mapHeight, bounds.bottom + padding)
  };
}

function boundsCover(outer: ViewportBounds, inner: ViewportBounds): boolean {
  return outer.left <= inner.left
    && outer.top <= inner.top
    && outer.right >= inner.right
    && outer.bottom >= inner.bottom;
}

function validExtent(width: number, height: number): boolean {
  return Number.isFinite(width) && width > 0 && Number.isFinite(height) && height > 0;
}

function validZoom(zoom: number): boolean {
  return Number.isFinite(zoom) && zoom > 0;
}
