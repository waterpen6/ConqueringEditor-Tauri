import type {
  ViewportArea,
  ViewportPatch,
  ViewportPoint,
  ViewportRect
} from "../services/viewport-patch";

export type ViewportTaxIncomeField = "tax" | "industry";

export interface ViewportTaxIncomeOverride {
  readonly tax: number | null;
  readonly industry: number | null;
}

export interface ResolvedViewportTaxIncome {
  readonly tax: number;
  readonly industry: number;
  readonly position: ViewportPoint;
  readonly fingerprint: string;
}

export interface ViewportTaxIncomeLayout {
  readonly areaId: number;
  readonly panel: ViewportRect;
  readonly tax: ViewportRect;
  readonly industry: ViewportRect;
  readonly taxValue: ViewportRect;
  readonly industryValue: ViewportRect;
  readonly worldScale: number;
  readonly screenScale: number;
  readonly visible: boolean;
}

export interface ViewportTaxIncomeMetrics {
  readonly worldScale: number;
  readonly screenScale: number;
  readonly visible: boolean;
}

export interface ViewportTaxIncomeHit {
  readonly areaId: number;
  readonly field: ViewportTaxIncomeField | null;
}

export const VIEWPORT_TAX_INCOME_PANEL_WIDTH = 136;
export const VIEWPORT_TAX_INCOME_ROW_HEIGHT = 32;
export const VIEWPORT_TAX_INCOME_PANEL_HEIGHT = VIEWPORT_TAX_INCOME_ROW_HEIGHT * 2;
export const VIEWPORT_TAX_INCOME_VALUE_COLUMN_WIDTH = 80;
export const VIEWPORT_TAX_INCOME_FONT_SIZE = 17;
export const VIEWPORT_TAX_INCOME_MIN_SCREEN_SCALE = 0.5;
export const VIEWPORT_TAX_INCOME_BOUNDARY_INSET = 2;
const PANEL_WIDTH = VIEWPORT_TAX_INCOME_PANEL_WIDTH;
const ROW_HEIGHT = VIEWPORT_TAX_INCOME_ROW_HEIGHT;
const PANEL_HEIGHT = VIEWPORT_TAX_INCOME_PANEL_HEIGHT;
const VALUE_COLUMN_WIDTH = VIEWPORT_TAX_INCOME_VALUE_COLUMN_WIDTH;
const LABEL_OFFSET_Y = 0;

export function resolveViewportTaxIncome(
  area: ViewportArea,
  override?: ViewportTaxIncomeOverride
): ResolvedViewportTaxIncome {
  const tax = normalizedIncome(override?.tax, area.tax);
  const industry = normalizedIncome(override?.industry, area.industry);
  const position = economyAnchor(area);
  return {
    tax,
    industry,
    position,
    fingerprint: `${area.id}:${tax}:${industry}:${position.x}:${position.y}`
  };
}






export function viewportTaxIncomeLayouts(
  patch: ViewportPatch,
  viewport: { width: number; height: number },
  view: { centerX: number; centerY: number; zoom: number },
  activeAreaId: number | null
): ViewportTaxIncomeLayout[] {
  if (
    !Number.isFinite(view.zoom)
    || view.zoom <= 0
    || viewport.width <= 0
    || viewport.height <= 0
  ) return [];
  const candidates: ViewportTaxIncomeLayout[] = [];
  for (const area of patch.areas.values()) {
    const metrics = viewportTaxIncomeMetrics(area, view.zoom);
    if (metrics.worldScale <= 0 || metrics.screenScale <= 0) continue;
    const anchor = economyAnchor(area);
    const screenX = viewport.width / 2 + (anchor.x - view.centerX) * view.zoom;
    const screenY = viewport.height / 2
      + (anchor.y - view.centerY) * view.zoom
      + LABEL_OFFSET_Y;
    const panelWidth = PANEL_WIDTH * metrics.screenScale;
    const panelHeight = PANEL_HEIGHT * metrics.screenScale;
    const rowHeight = ROW_HEIGHT * metrics.screenScale;
    if (
      screenX < -panelWidth
      || screenX > viewport.width + panelWidth
      || screenY < -panelHeight
      || screenY > viewport.height + panelHeight
    ) continue;
    const panel = {
      x: screenX - panelWidth / 2,
      y: screenY - panelHeight / 2,
      width: panelWidth,
      height: panelHeight
    };
    const tax = {
      x: panel.x,
      y: panel.y,
      width: panelWidth,
      height: rowHeight
    };
    const industry = {
      x: panel.x,
      y: panel.y + rowHeight,
      width: panelWidth,
      height: rowHeight
    };
    candidates.push({
      areaId: area.id,
      panel,
      tax,
      industry,
      taxValue: valueRect(tax, metrics.screenScale),
      industryValue: valueRect(industry, metrics.screenScale),
      worldScale: metrics.worldScale,
      screenScale: metrics.screenScale,
      visible: metrics.visible
    });
  }
  candidates.sort((left, right) => {
    if (left.areaId === activeAreaId) return 1;
    if (right.areaId === activeAreaId) return -1;
    return left.areaId - right.areaId;
  });
  return candidates;
}

export function hitViewportTaxIncome(
  layouts: readonly ViewportTaxIncomeLayout[],
  point: ViewportPoint
): ViewportTaxIncomeHit | null {
  let bestRow: { hit: ViewportTaxIncomeHit; score: number; order: number } | null = null;
  let bestPanel: { hit: ViewportTaxIncomeHit; score: number; order: number } | null = null;
  for (let index = layouts.length - 1; index >= 0; index -= 1) {
    const layout = layouts[index]!;
    if (!layout.visible) continue;
    if (contains(layout.tax, point)) {
      bestRow = nearerHit(
        bestRow,
        { areaId: layout.areaId, field: "tax" },
        distanceScore(layout.tax, point),
        index
      );
    }
    if (contains(layout.industry, point)) {
      bestRow = nearerHit(
        bestRow,
        { areaId: layout.areaId, field: "industry" },
        distanceScore(layout.industry, point),
        index
      );
    }
    if (contains(layout.panel, point)) {
      bestPanel = nearerHit(
        bestPanel,
        { areaId: layout.areaId, field: null },
        distanceScore(layout.panel, point),
        index
      );
    }
  }
  return bestRow?.hit ?? bestPanel?.hit ?? null;
}

export function viewportTaxIncomeEditorRect(
  layout: ViewportTaxIncomeLayout,
  field: ViewportTaxIncomeField
): ViewportRect {
  const target = field === "tax" ? layout.taxValue : layout.industryValue;
  const verticalInset = Math.min(1, target.height / 4);
  return {
    x: target.x,
    y: target.y + verticalInset,
    width: Math.max(1, target.width),
    height: Math.max(1, target.height - verticalInset * 2)
  };
}

export function viewportTaxIncomeMetrics(
  area: ViewportArea,
  zoom: number
): ViewportTaxIncomeMetrics {
  
  
  const bounds = area.bounds;
  if (
    !Number.isFinite(zoom)
    || zoom <= 0
    || !Number.isFinite(bounds.x)
    || !Number.isFinite(bounds.y)
    || !Number.isFinite(bounds.width)
    || !Number.isFinite(bounds.height)
    || bounds.width <= 0
    || bounds.height <= 0
  ) {
    return { worldScale: 0, screenScale: 0, visible: false };
  }

  const inset = Math.min(
    VIEWPORT_TAX_INCOME_BOUNDARY_INSET,
    bounds.width / 4,
    bounds.height / 4
  );
  const availableWidth = Math.max(0, bounds.width - inset * 2);
  const availableHeight = Math.max(0, bounds.height - inset * 2);
  const fitScale = Math.min(
    availableWidth / PANEL_WIDTH,
    availableHeight / PANEL_HEIGHT
  );
  if (!Number.isFinite(fitScale) || fitScale <= 0) {
    return { worldScale: 0, screenScale: 0, visible: false };
  }

  const worldScale = Math.min(1 / zoom, fitScale);
  const screenScale = Math.min(1, Math.max(0, worldScale * zoom));
  return {
    worldScale,
    screenScale,
    visible: screenScale >= VIEWPORT_TAX_INCOME_MIN_SCREEN_SCALE
  };
}

function normalizedIncome(value: number | null | undefined, fallback: number): number {
  return Number.isFinite(value) ? Number(value) : Number.isFinite(fallback) ? fallback : 0;
}

function economyAnchor(area: ViewportArea): ViewportPoint {
  const { x, y, width, height } = area.bounds;
  if (
    Number.isFinite(x)
    && Number.isFinite(y)
    && Number.isFinite(width)
    && Number.isFinite(height)
  ) {
    return { x: x + width / 2, y: y + height / 2 };
  }
  return area.anchors.construction;
}

function valueRect(row: ViewportRect, screenScale: number): ViewportRect {
  const width = VALUE_COLUMN_WIDTH * screenScale;
  return {
    x: row.x + row.width - width,
    y: row.y,
    width,
    height: row.height
  };
}

function contains(rect: ViewportRect, point: ViewportPoint): boolean {
  return point.x >= rect.x
    && point.y >= rect.y
    && point.x <= rect.x + rect.width
    && point.y <= rect.y + rect.height;
}

function distanceScore(rect: ViewportRect, point: ViewportPoint): number {
  const centerX = rect.x + rect.width / 2;
  const centerY = rect.y + rect.height / 2;
  const halfWidth = Math.max(1, rect.width / 2);
  const halfHeight = Math.max(1, rect.height / 2);
  const dx = (point.x - centerX) / halfWidth;
  const dy = (point.y - centerY) / halfHeight;
  return dx * dx + dy * dy;
}

function nearerHit(
  current: { hit: ViewportTaxIncomeHit; score: number; order: number } | null,
  hit: ViewportTaxIncomeHit,
  score: number,
  order: number
): { hit: ViewportTaxIncomeHit; score: number; order: number } {
  if (
    current
    && (current.score < score - 0.0001
      || (Math.abs(current.score - score) <= 0.0001 && current.order >= order))
  ) return current;
  return { hit, score, order };
}
