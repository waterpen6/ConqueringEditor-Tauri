import type { ViewportArea, ViewportPoint } from "../services/viewport-patch";
import { placeContainedBuildingGrid } from './flag-placement';

export type ViewportOverlayAnchor = "army" | "construction" | "installation";
export type ViewportOverlayShape = "circle" | "square" | "diamond" | "ring";
export type ViewportOverlayTone = "crimson" | "brass" | "steel";
export type ViewportOverlaySymbol = "alliance" | "peace" | "pin" | "war";

export interface ViewportOverlayMarker {
  id: string;
  areaId?: number;
  anchor?: ViewportOverlayAnchor;
  position?: ViewportPoint;
  shape: ViewportOverlayShape;
  tone: ViewportOverlayTone;
  label: string;
  text?: string;
  symbol?: ViewportOverlaySymbol;
  offsetX?: number;
  offsetY?: number;
  imageUrl?: string;
  imageSource?: HTMLImageElement;
  width?: number;
  height?: number;
  rotation?: number;
  opacity?: number;
  selected?: boolean;
  scaleWithWorld?: boolean;
  buildingLevel?: number;
  interiorGrid?: { readonly index: number; readonly count: number };
}

export interface ViewportOverlayAreaFill {
  areaId: number;
  rgba: number;
}

export interface ViewportOverlayBoundaryEdge {
  id: string;
  leftAreaId: number;
  rightAreaId: number;
  tone: ViewportOverlayTone;
  label: string;
}

export interface ViewportOverlayLayer {
  id: string;
  order: number;
  markers: readonly ViewportOverlayMarker[];
  areaFills?: readonly ViewportOverlayAreaFill[];
  boundaryEdges?: readonly ViewportOverlayBoundaryEdge[];
}

export interface ResolvedViewportOverlayMarker extends ViewportOverlayMarker {
  key: string;
  layerOrder: number;
  position: ViewportPoint;
}

export interface ResolvedViewportOverlays {
  markers: readonly ResolvedViewportOverlayMarker[];
  invalidCount: number;
  limitedCount: number;
}

export interface ViewportOverlayBounds {
  readonly left: number;
  readonly top: number;
  readonly right: number;
  readonly bottom: number;
}

interface IndexedViewportOverlayMarker {
  marker: ViewportOverlayMarker;
  key: string;
  layerOrder: number;
  sequence: number;
}

export interface IndexedViewportOverlayBoundaryEdge extends ViewportOverlayBoundaryEdge {
  key: string;
  layerOrder: number;
}

const ID_PATTERN = /^[A-Za-z0-9][A-Za-z0-9_.-]*$/;
const ANCHORS = new Set<ViewportOverlayAnchor>(["army", "construction", "installation"]);
const SHAPES = new Set<ViewportOverlayShape>(["circle", "square", "diamond", "ring"]);
const TONES = new Set<ViewportOverlayTone>(["crimson", "brass", "steel"]);
const SYMBOLS = new Set<ViewportOverlaySymbol>(["alliance", "peace", "pin", "war"]);
const MAX_OFFSET = 512;
const MAX_AREA_FILLS = 100_000;

export class ViewportOverlayIndex {
  readonly invalidCount: number;
  readonly invalidAreaFillCount: number;
  readonly invalidBoundaryEdgeCount: number;
  readonly boundaryEdges: readonly IndexedViewportOverlayBoundaryEdge[];

  private readonly markersByArea = new Map<number, IndexedViewportOverlayMarker[]>();
  private readonly absoluteMarkers: IndexedViewportOverlayMarker[] = [];
  private readonly areaFills = new Map<number, number>();

  constructor(layers: readonly ViewportOverlayLayer[]) {
    const keys = new Set<string>();
    let invalidCount = 0;
    let invalidAreaFillCount = 0;
    let invalidBoundaryEdgeCount = 0;
    let acceptedAreaFillCount = 0;
    let sequence = 0;
    const boundaryEdges: IndexedViewportOverlayBoundaryEdge[] = [];
    const boundaryPairs = new Set<string>();
    const orderedLayers = [...layers].sort(
      (left, right) => left.order - right.order || left.id.localeCompare(right.id)
    );
    for (const layer of orderedLayers) {
      if (!validId(layer.id) || !Number.isFinite(layer.order)) {
        invalidCount += layer.markers.length;
        invalidAreaFillCount += layer.areaFills?.length ?? 0;
        invalidBoundaryEdgeCount += layer.boundaryEdges?.length ?? 0;
        continue;
      }
      for (const source of layer.markers) {
        const key = `${layer.id}:${source.id}`;
        if (!validMarker(source) || keys.has(key)) {
          invalidCount += 1;
          continue;
        }
        keys.add(key);
        const marker = Object.freeze({ ...source });
        const entry = { marker, key, layerOrder: layer.order, sequence: sequence++ };
        if (marker.position) {
          this.absoluteMarkers.push(entry);
        } else {
          const areaId = marker.areaId!;
          const entries = this.markersByArea.get(areaId) ?? [];
          entries.push(entry);
          this.markersByArea.set(areaId, entries);
        }
      }
      const layerAreaIds = new Set<number>();
      for (const source of layer.areaFills ?? []) {
        if (
          !validAreaFill(source)
          || layerAreaIds.has(source.areaId)
          || acceptedAreaFillCount >= MAX_AREA_FILLS
        ) {
          invalidAreaFillCount += 1;
          continue;
        }
        layerAreaIds.add(source.areaId);
        acceptedAreaFillCount += 1;
        this.areaFills.set(source.areaId, source.rgba);
      }
      for (const source of layer.boundaryEdges ?? []) {
        const key = `${layer.id}:${source.id}`;
        const pair = boundaryPairKey(source.leftAreaId, source.rightAreaId);
        if (!validBoundaryEdge(source) || keys.has(key) || boundaryPairs.has(pair)) {
          invalidBoundaryEdgeCount += 1;
          continue;
        }
        keys.add(key);
        boundaryPairs.add(pair);
        boundaryEdges.push(Object.freeze({ ...source, key, layerOrder: layer.order }));
      }
    }
    this.invalidCount = invalidCount;
    this.invalidAreaFillCount = invalidAreaFillCount;
    this.invalidBoundaryEdgeCount = invalidBoundaryEdgeCount;
    this.boundaryEdges = Object.freeze(boundaryEdges);
  }

  areaFill(areaId: number): number | undefined {
    return this.areaFills.get(areaId);
  }

  resolve(
    areas: ReadonlyMap<number, ViewportArea>,
    maximum: number,
    bounds?: ViewportOverlayBounds,
    buildingPositions?: ReadonlyMap<string, ViewportPoint & { readonly scale?: number; readonly scaleX?: number; readonly scaleY?: number }>
  ): ResolvedViewportOverlays {
    if (!Number.isSafeInteger(maximum) || maximum < 0) {
      throw new Error("视口叠加 marker 上限必须是非负安全整数。");
    }
    const candidates = [
      ...this.absoluteMarkers.map((entry) => ({ area: null, entry })),
      ...[...areas.values()]
        .flatMap((area) =>
          (this.markersByArea.get(area.id) ?? []).map((entry) => ({ area, entry }))
        )
    ]
      .sort((left, right) => left.entry.sequence - right.entry.sequence);
    const markers: ResolvedViewportOverlayMarker[] = [];
    let matchedCount = 0;
    for (const { area, entry } of candidates) {
      const marker = entry.marker;
      const anchor = area && marker.anchor ? area.anchors[marker.anchor] : marker.position!;
      const preferred = { x: anchor.x + (marker.offsetX ?? 0), y: anchor.y + (marker.offsetY ?? 0) };
      const fixed = buildingPositions?.get(marker.id);
      const contained = !fixed && area && marker.interiorGrid ? placeContainedBuildingGrid(area.flagRegions ?? [], preferred,
        marker.width!, marker.height!, marker.interiorGrid.index, marker.interiorGrid.count) : null;
      const resolved: ResolvedViewportOverlayMarker = {
        ...marker,
        key: entry.key,
        layerOrder: entry.layerOrder,
        position: fixed ?? contained?.position ?? preferred,
        ...(fixed ? { width: marker.width! * (fixed.scaleX ?? fixed.scale ?? 1), height: marker.height! * (fixed.scaleY ?? fixed.scale ?? 1) }
          : contained ? { width: contained.width, height: contained.height } : {})
      };
      if (bounds && !pointWithinBounds(resolved.position, bounds)) continue;
      matchedCount += 1;
      if (markers.length < maximum) markers.push(resolved);
    }
    return {
      markers,
      invalidCount: this.invalidCount,
      limitedCount: Math.max(0, matchedCount - maximum)
    };
  }
}

export function resolveViewportOverlayMarkers(
  areas: ReadonlyMap<number, ViewportArea>,
  layers: readonly ViewportOverlayLayer[],
  maximum: number
): ResolvedViewportOverlays {
  return new ViewportOverlayIndex(layers).resolve(areas, maximum);
}

export function viewportOverlayFingerprint(marker: ResolvedViewportOverlayMarker): string {
  return [
    marker.key,
    marker.areaId ?? "",
    marker.anchor ?? "",
    marker.shape,
    marker.tone,
    marker.label,
    marker.text ?? "",
    marker.symbol ?? "",
    marker.position.x,
    marker.position.y,
    marker.layerOrder,
    marker.imageUrl ?? "",
    marker.width ?? "",
    marker.height ?? "",
    marker.rotation ?? "",
    marker.opacity ?? "",
    marker.selected ? 1 : 0,
    marker.scaleWithWorld ? 1 : 0,
    marker.buildingLevel ?? ''
  ].join("|");
}

function validMarker(marker: ViewportOverlayMarker): boolean {
  const anchored = marker.position === undefined
    && Number.isSafeInteger(marker.areaId)
    && marker.areaId !== undefined
    && marker.areaId >= 0
    && marker.anchor !== undefined
    && ANCHORS.has(marker.anchor);
  const absolute = marker.areaId === undefined
    && marker.anchor === undefined
    && validPoint(marker.position)
    && marker.offsetX === undefined
    && marker.offsetY === undefined;
  return (
    validId(marker.id) &&
    (anchored || absolute) &&
    SHAPES.has(marker.shape) &&
    TONES.has(marker.tone) &&
    Boolean(marker.label.trim()) &&
    marker.label.length <= 200 &&
    (marker.text === undefined || marker.text.length <= 4) &&
    (marker.symbol === undefined || SYMBOLS.has(marker.symbol)) &&
    validOffset(marker.offsetX) &&
    validOffset(marker.offsetY) &&
    (marker.buildingLevel === undefined || Number.isInteger(marker.buildingLevel) && marker.buildingLevel >= 1 && marker.buildingLevel <= 20) &&
    (marker.interiorGrid === undefined || anchored && marker.imageUrl !== undefined && marker.rotation === 0
      && Number.isInteger(marker.interiorGrid.index) && Number.isInteger(marker.interiorGrid.count)
      && marker.interiorGrid.count >= 1 && marker.interiorGrid.count <= 64 && marker.interiorGrid.index >= 0 && marker.interiorGrid.index < marker.interiorGrid.count) &&
    validImageMarker(marker)
  );
}

function validImageMarker(marker: ViewportOverlayMarker): boolean {
  if (marker.imageUrl === undefined) {
    return marker.width === undefined
      && marker.height === undefined
      && marker.rotation === undefined
      && marker.opacity === undefined
      && marker.selected === undefined
      && marker.scaleWithWorld === undefined
      && marker.imageSource === undefined;
  }
  return marker.imageUrl.startsWith("blob:")
    && marker.imageUrl.length <= 2048
    && Number.isFinite(marker.width)
    && Number.isFinite(marker.height)
    && marker.width !== undefined
    && marker.height !== undefined
    && marker.width >= 1
    && marker.width <= 4096
    && marker.height >= 1
    && marker.height <= 4096
    && Number.isFinite(marker.rotation)
    && Math.abs(marker.rotation ?? 0) <= Math.PI * 200
    && Number.isFinite(marker.opacity)
    && (marker.opacity ?? 0) >= 0
    && (marker.opacity ?? 0) <= 1
    && marker.scaleWithWorld === true
    && marker.imageSource instanceof HTMLImageElement
    && marker.imageSource.complete
    && marker.imageSource.naturalWidth > 0
    && marker.imageSource.naturalHeight > 0;
}

function validPoint(value: ViewportPoint | undefined): value is ViewportPoint {
  return value !== undefined
    && Number.isFinite(value.x)
    && Number.isFinite(value.y);
}

function validAreaFill(fill: ViewportOverlayAreaFill): boolean {
  return Number.isSafeInteger(fill.areaId)
    && fill.areaId >= 0
    && Number.isSafeInteger(fill.rgba)
    && fill.rgba >= 0
    && fill.rgba <= 0xffff_ffff;
}

function validBoundaryEdge(edge: ViewportOverlayBoundaryEdge): boolean {
  return validId(edge.id)
    && Number.isSafeInteger(edge.leftAreaId)
    && edge.leftAreaId >= 0
    && Number.isSafeInteger(edge.rightAreaId)
    && edge.rightAreaId >= 0
    && edge.leftAreaId !== edge.rightAreaId
    && TONES.has(edge.tone)
    && Boolean(edge.label.trim())
    && edge.label.length <= 200;
}

function boundaryPairKey(left: number, right: number): string {
  return left < right ? `${left}:${right}` : `${right}:${left}`;
}

function validId(value: string): boolean {
  return value.length <= 128 && ID_PATTERN.test(value);
}

function validOffset(value: number | undefined): boolean {
  return value === undefined || (Number.isFinite(value) && Math.abs(value) <= MAX_OFFSET);
}

function pointWithinBounds(point: ViewportPoint, bounds: ViewportOverlayBounds): boolean {
  return point.x >= bounds.left
    && point.x <= bounds.right
    && point.y >= bounds.top
    && point.y <= bounds.bottom;
}
