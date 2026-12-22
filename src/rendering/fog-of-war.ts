import type { ViewportPatch } from "../services/viewport-patch";
import type {
  CanonicalFogOfWarOverride,
  CanonicalScenario,
  ScenarioAreaEnableState
} from "../types/contracts";

export interface FogOfWarScene {
  readonly scenario?: CanonicalScenario | null;
  readonly areaEnableState?: ScenarioAreaEnableState | null;
  readonly adjacency?: Readonly<Record<string, readonly number[]>> | null;
  readonly fogOfWar?: CanonicalFogOfWarOverride | null;
  readonly viewerCountryId?: string | null;
}

export interface FogOfWarRenderState {
  readonly color: number;
  readonly opacity: number;
  readonly visibleAreaIds: ReadonlySet<number>;
  readonly foggedAreaIds: ReadonlySet<number>;
}

export function buildFogOfWarRenderState(
  patch: ViewportPatch,
  scene: FogOfWarScene
): FogOfWarRenderState | null {
  const scenario = scene.scenario;
  const fog = scene.fogOfWar;
  if (!scenario || !fog?.enabled) return null;
  const countries = new Map(scenario.countries.map((country) => [country.id, country] as const));
  const viewer = countries.get(scene.viewerCountryId ?? "") ?? scenario.countries[0];
  if (!viewer) return null;

  const alliedCountryIds = new Set<string>([viewer.id]);
  const viewerAlliance = normalizedAlliance(viewer.alliance);
  if (isSharedAlliance(viewerAlliance)) {
    for (const country of scenario.countries) {
      if (normalizedAlliance(country.alliance) === viewerAlliance) alliedCountryIds.add(country.id);
    }
  }

  const alliedAreaIds = new Set<number>();
  for (const area of Object.values(scenario.areas)) {
    if (
      alliedCountryIds.has(area.countryId)
      && scene.areaEnableState?.enabledAreas[area.id] !== false
    ) {
      alliedAreaIds.add(area.id);
    }
  }
  const adjacency = resolveAdjacency(patch, scene.adjacency, scenario.worldWrap);
  const visibleAreaIds = new Set(alliedAreaIds);
  for (const areaId of alliedAreaIds) {
    for (const adjacentId of adjacency.get(areaId) ?? []) visibleAreaIds.add(adjacentId);
  }

  const foggedAreaIds = new Set<number>();
  for (const areaId of patch.areas.keys()) {
    if (
      scene.areaEnableState?.enabledAreas[areaId] !== false
      && !visibleAreaIds.has(areaId)
    ) {
      foggedAreaIds.add(areaId);
    }
  }
  return {
    color: hexColor(fog.color),
    opacity: Math.max(0, Math.min(0.78, fog.opacityPercent / 100)),
    visibleAreaIds,
    foggedAreaIds
  };
}

function resolveAdjacency(
  patch: ViewportPatch,
  source: Readonly<Record<string, readonly number[]>> | null | undefined,
  wrapX: boolean
): ReadonlyMap<number, ReadonlySet<number>> {
  if (!source || Object.keys(source).length === 0) return buildPatchAdjacency(patch, wrapX);
  const adjacency = new Map<number, Set<number>>();
  const connect = (left: number, right: number): void => {
    if (left === right) return;
    const leftSet = adjacency.get(left) ?? new Set<number>();
    const rightSet = adjacency.get(right) ?? new Set<number>();
    leftSet.add(right);
    rightSet.add(left);
    adjacency.set(left, leftSet);
    adjacency.set(right, rightSet);
  };
  for (const [areaId, neighbors] of Object.entries(source)) {
    const left = Number.parseInt(areaId, 10);
    if (!Number.isInteger(left)) continue;
    for (const right of neighbors) connect(left, right);
  }
  return adjacency;
}

function buildPatchAdjacency(
  patch: ViewportPatch,
  wrapX: boolean
): ReadonlyMap<number, ReadonlySet<number>> {
  const chunks = new Map(patch.chunks.map(chunk => [`${chunk.chunkX}:${chunk.chunkY}`, chunk]));
  const adjacency = new Map<number, Set<number>>();
  const connect = (left: number, right: number): void => {
    if (left < 0 || right < 0 || left === right) return;
    const leftSet = adjacency.get(left) ?? new Set<number>();
    const rightSet = adjacency.get(right) ?? new Set<number>();
    leftSet.add(right);
    rightSet.add(left);
    adjacency.set(left, leftSet);
    adjacency.set(right, rightSet);
  };
  for (const chunk of patch.chunks) {
    const atRightEdge = chunk.worldX + chunk.worldWidth === patch.mapWidth;
    const right = chunks.get(`${atRightEdge && wrapX ? 0 : chunk.chunkX + 1}:${chunk.chunkY}`);
    const below = chunks.get(`${chunk.chunkX}:${chunk.chunkY + 1}`);
    for (let y = 0; y < chunk.cellHeight; y += 1) {
      for (let x = 0; x < chunk.cellWidth; x += 1) {
        const index = y * chunk.cellWidth + x;
        const id = chunk.areaIds[index]!;
        if (x + 1 < chunk.cellWidth) connect(id, chunk.areaIds[index + 1]!);
        else if (right) connect(id, right.areaIds[y * right.cellWidth] ?? -1);
        if (y + 1 < chunk.cellHeight) connect(id, chunk.areaIds[index + chunk.cellWidth]!);
        else if (below) connect(id, below.areaIds[x] ?? -1);
      }
    }
  }
  return adjacency;
}

function normalizedAlliance(value: string): string {
  return value.trim().toLocaleLowerCase("en-US");
}

function isSharedAlliance(value: string): boolean {
  return Boolean(value) && value !== "n" && value !== "d";
}

function hexColor(value: string): number {
  return /^#[0-9a-f]{6}$/i.test(value) ? Number.parseInt(value.slice(1), 16) : 0xb8b09c;
}
