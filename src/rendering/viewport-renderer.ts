import { passageAreaRgba } from "../features/maps/area-passage";
import { renderPassageArrows } from "./passage-arrows";
import { Application, Assets, Container, Graphics, loadTextures, Rectangle, Sprite, Text, Texture } from "pixi.js";
import fogOfWarOverlayUrl from "../assets/fog-of-war-overlay.png";
import type { LocalizableMessage } from "../i18n/contracts";
import { imageContentBounds } from './image-content-bounds';
import {
  packedRgbaToCss,
  packedRgbaToHex,
  type ViewportArea,
  type ViewportChunk,
  type ViewportLabel,
  type ViewportPatch
} from "../services/viewport-patch";
import { areaTextureCacheKey, ChunkTextureCache } from "./chunk-texture-cache";
import {
  buildGameSceneRenderPlan,
  type GameObjectArmyHitTarget,
  type GameSceneRenderPlan,
  type GameSpriteCommand,
  type GameTextCommand,
  type ViewportGameScene
} from "./game-scene-render-plan";
import { AreaIdPaletteLayer } from "./area-id-palette-layer";
import {
  SCENARIO_CLOSED_AREA_RGBA,
  SCENARIO_CLOSED_SEA_AREA_RGBA,
  SCENARIO_TRANSPARENT_AREA_RGBA
} from "./scenario-visuals";
import {
  MAP_BACKGROUND_DETAIL_PREFETCH_SCALE,
  mapFocusPlanAtScale,
  MapVisualTextureStore,
  countryVisualAtlasFingerprint,
  type PreparedMapVisualResources,
  type PrepareMapVisualResourcesRequest
} from "./map-visual-texture-store";
import type {
  CanonicalCountryVisualAtlas,
  MapVisualManifest,
  MapVisualBackgroundTile
} from "../types/contracts";
import { boundaryTextureCacheKey, viewportLabelFingerprint } from "./viewport-render-cache";
import {
  ViewportOverlayIndex,
  viewportOverlayFingerprint,
  type ResolvedViewportOverlayMarker,
  type ViewportOverlayLayer,
  type ViewportOverlaySymbol,
  type ViewportOverlayTone
} from "./viewport-overlays";
import {
  createViewportVirtualizationWindow,
  viewportVirtualizationNeedsRefresh,
  type ViewportBounds
} from "./viewport-virtualization";
import {
  resolveViewportTaxIncome,
  VIEWPORT_TAX_INCOME_BOUNDARY_INSET,
  VIEWPORT_TAX_INCOME_FONT_SIZE,
  VIEWPORT_TAX_INCOME_PANEL_HEIGHT,
  VIEWPORT_TAX_INCOME_PANEL_WIDTH,
  VIEWPORT_TAX_INCOME_ROW_HEIGHT,
  viewportTaxIncomeMetrics,
  type ResolvedViewportTaxIncome,
  type ViewportTaxIncomeOverride
} from "./viewport-tax-income";


loadTextures.config!.preferWorkers = false;
loadTextures.config!.preferCreateImageBitmap = false;

const BOUNDARY_COLOR = "rgba(245, 245, 247, 0.38)";
const ACCENT_COLOR = 0x13b8c8;
const AREA_HIGHLIGHT_COLOR = 0x55b8e8;
const SELECTION_ALPHA = 0.42;
const SELECTION_PULSE_MIN_ALPHA = 0.16;
const SELECTION_PULSE_MAX_ALPHA = 0.62;
const SELECTION_PULSE_PERIOD_MS = 1_000;
const MEMORY_CONSTRAINED = isMemoryConstrainedDevice();
const MAX_RENDERED_LABELS = MEMORY_CONSTRAINED ? 600 : 1_200;
const MAX_RENDERED_OVERLAY_MARKERS = MEMORY_CONSTRAINED ? 800 : 1_500;
const MAX_CACHED_BOUNDARY_TEXTURES = MEMORY_CONSTRAINED ? 12 : 24;
const MAX_CACHED_BOUNDARY_TEXTURE_BYTES = (MEMORY_CONSTRAINED ? 8 : 16) * 1024 * 1024;
const MAX_BENT_LABEL_TEXTURE_DIMENSION = 4_096;
const MAX_BENT_LABEL_TEXTURE_PIXELS = 4_194_304;
const MAX_BENT_LABEL_TEXTURE_BYTES = (MEMORY_CONSTRAINED ? 6 : 12) * 1024 * 1024;
const BENT_LABEL_RASTER_SCALE = 1.25;
const MAX_CACHED_GAME_OBJECT_FRAMES = MEMORY_CONSTRAINED ? 384 : 768;
const MAX_RENDERED_GAME_OBJECT_TEXTS = MEMORY_CONSTRAINED ? 2_000 : 4_000;
const MIN_GAME_OBJECT_TEXT_SCREEN_HEIGHT = 5;

type LabelDisplay = Text | Sprite;
type LabelRenderMode =
  | "straight"
  | "bent"
  | "bent-fallback-budget"
  | "bent-fallback-capability";

interface LabelRenderEntry {
  fingerprint: string;
  display: LabelDisplay;
  bounds: WorldBounds;
  texture?: Texture;
  textureBytes: number;
  requiredTextureBytes: number | null;
  mode: LabelRenderMode;
}

interface BentLabelGlyph {
  text: string;
  x: number;
  y: number;
  rotation: number;
}

interface BentLabelRasterPlan {
  glyphs: readonly BentLabelGlyph[];
  minX: number;
  minY: number;
  pixelWidth: number;
  pixelHeight: number;
  rasterScale: number;
  textureBytes: number;
}

interface OverlayRenderEntry {
  fingerprint: string;
  container: Container;
  position: { x: number; y: number };
  scaleWithWorld: boolean;
}

interface TaxIncomeRenderEntry {
  fingerprint: string;
  container: Container;
  position: { x: number; y: number };
}

interface WorldBounds {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

interface SpatialDisplayEntry {
  display: Sprite | Text;
  bounds: WorldBounds;
}

interface GameSpriteDisplayEntry extends SpatialDisplayEntry {
  command: GameSpriteCommand;
  readonly display: Sprite;
  readonly frameKey: string;
}

interface GameTextDisplayEntry extends SpatialDisplayEntry {
  command: GameTextCommand;
  readonly display: Text;
}

interface GameSceneRenderState {
  readonly plan: GameSceneRenderPlan;
  readonly atlasesByDescriptor: ReadonlyMap<string, CanonicalCountryVisualAtlas>;
  readonly texturesByDescriptor: ReadonlyMap<string, Texture>;
  readonly spritesByDescriptor: ReadonlyMap<
    string,
    ReadonlyMap<string, CanonicalCountryVisualAtlas["sprites"][number]>
  >;
}

interface ViewCoverage {
  patch: ViewportPatch;
  visuals: PreparedMapVisualResources;
  viewportWidth: number;
  viewportHeight: number;
  centerX: number;
  centerY: number;
  zoom: number;
  clip: WorldBounds | null;
  nativeBackgroundVisible: boolean;
  continuous: boolean;
  sharp: boolean;
}

export interface ViewportRenderOptions {
  cacheNamespace: string;
  revision: number;
  dataRevision: number;
  geometryRevision?: number;
  visualRevision: number;
  zoom: number;
  viewportClip: { left: number; top: number; right: number; bottom: number };
  resourceClip: { left: number; top: number; right: number; bottom: number };
  prefetchBackgroundDetail?: boolean;
  performanceTextureBudgetBytes?: number;
  backgroundDetailClip?: { left: number; top: number; right: number; bottom: number };
  backgroundDetailScale?: number;
  showBoundaries: boolean;
  showAnchors: boolean;
  showLabels: boolean;
  overlays: readonly ViewportOverlayLayer[];
  gameScene?: ViewportGameScene | null;
  showTaxIncome?: boolean;
  taxIncomeOverrides?: Readonly<Record<string, ViewportTaxIncomeOverride>>;
}

export interface ViewportRenderResult {
  warnings: LocalizableMessage[];
}

function sceneAtlases(
  scene: ViewportGameScene | null | undefined
): CanonicalCountryVisualAtlas[] {
  return [scene?.objectAtlas, scene?.flagAtlas].filter((atlas): atlas is CanonicalCountryVisualAtlas => Boolean(atlas));
}

import { sameRenderData } from './render-data-equality';

function sameAreaProperties(left: ViewportArea, right: ViewportArea): boolean {
  return left.id === right.id && left.name === right.name && left.rgba === right.rgba
    && left.terrain === right.terrain && left.visualTerrain === right.visualTerrain
    && left.movementCost === right.movementCost && left.unitCapacity === right.unitCapacity
    && left.areaType === right.areaType && left.usesGlobalColor === right.usesGlobalColor
    && left.tax === right.tax && left.industry === right.industry && left.adjacencyCount === right.adjacencyCount
    && left.bounds.x === right.bounds.x && left.bounds.y === right.bounds.y
    && left.bounds.width === right.bounds.width && left.bounds.height === right.bounds.height
    && (["army", "construction", "installation"] as const).every(key =>
      left.anchors[key].x === right.anchors[key].x && left.anchors[key].y === right.anchors[key].y);
}

function sameObjectAreaProperties(left: ViewportGameScene, right: ViewportGameScene): boolean {
  const before = left.areaProperties;
  const after = right.areaProperties;
  if (before === after) return left.terrainOverrides === right.terrainOverrides;
  if (!before || !after || Object.keys(before).length !== Object.keys(after).length) return false;
  return left.terrainOverrides === right.terrainOverrides && Object.keys(after).every(key => {
    const id = Number(key);
    return before[id]?.terrain === after[id]?.terrain && before[id]?.areaType === after[id]?.areaType;
  });
}

export class ViewportRenderer {
  private readonly root = new Container();
  private readonly backgroundRoot = new Container();
  private readonly backgroundMask = new Graphics();
  private readonly backgroundLayer = new Container();
  private readonly backgroundDetailLayer = new Container();
  private readonly closedAreaLayer = new Container();
  private readonly seaAreaLayer = new Container();
  private readonly areaLayer = new Container();
  private readonly passageLayer = new Container();
  private readonly passageArrowLayer = new Container();
  private readonly passageIdPaletteLayer = new AreaIdPaletteLayer();
  private passageMeshPatch: ViewportPatch | null = null;
  private passageMeshVisuals: PreparedMapVisualResources | null = null;
  private readonly labelsBelowLayer = new Container();
  private readonly boundaryLayer = new Container();
  private readonly gameObjectLayer = new Container();
  private readonly fogLayer = new Container();
  private readonly anchorLayer = new Container();
  private readonly labelsAboveLayer = new Container();
  private readonly overlayBoundaryLayer = new Container();
  private readonly taxIncomeLayer = new Container();
  private readonly overlayLayer = new Container();
  private readonly boundaryTextureCache = new ChunkTextureCache<Texture>(
    {
      maxEntries: MAX_CACHED_BOUNDARY_TEXTURES,
      maxBytes: MAX_CACHED_BOUNDARY_TEXTURE_BYTES
    },
    (texture) => texture.destroy(true)
  );
  private readonly gameObjectFrameTextureCache = new ChunkTextureCache<Texture>(
    {
      maxEntries: MAX_CACHED_GAME_OBJECT_FRAMES,
      maxBytes: MAX_CACHED_GAME_OBJECT_FRAMES
    },
    (texture) => texture.destroy(false)
  );
  private readonly labelEntries = new Map<string, LabelRenderEntry>();
  private readonly overlayEntries = new Map<string, OverlayRenderEntry>();
  private readonly overlayImageTextures = new Map<string, Texture>();
  private readonly taxIncomeEntries = new Map<number, TaxIncomeRenderEntry>();
  private readonly gameSpriteEntries = new Map<string, GameSpriteDisplayEntry>();
  private readonly gameTextEntries = new Map<string, GameTextDisplayEntry>();
  private readonly preparedBackgroundTileKeys = new Set<string>();
  private readonly areaIdPaletteLayer = new AreaIdPaletteLayer();
  private readonly closedAreaIdPaletteLayer = new AreaIdPaletteLayer();
  private readonly seaAreaIdPaletteLayer = new AreaIdPaletteLayer();
  private readonly fogIdPaletteLayer = new AreaIdPaletteLayer();
  private fogTexture: Texture | null = null;
  private readonly previewAreaFills = new Map<number, { rgba: number; closed: boolean }>();
  private readonly visualTextureStore = new MapVisualTextureStore();
  private readonly activeMapFrameTextures: Texture[] = [];
  private readonly initializeTexture: (texture: Texture) => void;
  private preparedVisuals: PreparedMapVisualResources | null = null;
  private readonly chunkIndex = new Map<string, ViewportChunk>();
  private patch: ViewportPatch | null = null;
  private overlays: readonly ViewportOverlayLayer[] = [];
  private overlayIndex = new ViewportOverlayIndex([]);
  private overlayGeneration = 0;
  private renderOptions: ViewportRenderOptions | null = null;
  private retainedBackgroundApplied: MapVisualManifest["retainedBackground"] | null = null;
  private labelWarnings: LocalizableMessage[] = [];
  private overlayWarnings: LocalizableMessage[] = [];
  private selectedAreaId: number | null = null;
  private previewAreaId: number | null = null;
  private previewAreaAlpha = 0.55;
  private highlightedAreaIds: readonly number[] = [];
  private cacheScope: string | null = null;
  private viewZoom = 1;
  private renderResolution: number;
  private readonly maxTextureDimension: number;
  private textureUploadReleasePending = false;
  private viewCoverageCache: ViewCoverage | null = null;
  private virtualizationWindow: ViewportBounds | null = null;
  private gameSceneRenderState: GameSceneRenderState | null = null;
  private destroyed = false;

  constructor(application: Application) {
    this.renderResolution = Math.max(1, application.renderer.resolution);
    this.maxTextureDimension = rendererMaxTextureDimension(application);
    this.initializeTexture = (texture) =>
      application.renderer.texture.initSource(texture.source);
    this.backgroundRoot.addChild(this.backgroundLayer, this.backgroundDetailLayer);
    this.root.addChild(
      this.backgroundRoot,
      this.backgroundMask,
      this.closedAreaLayer,
      this.seaAreaLayer,
      this.areaLayer,
      this.passageLayer,
      this.labelsBelowLayer,
      this.boundaryLayer,
      this.gameObjectLayer,
      this.fogLayer,
      this.anchorLayer,
      this.labelsAboveLayer,
      this.overlayBoundaryLayer,
      this.passageArrowLayer,
      this.taxIncomeLayer,
      this.overlayLayer
    );
    this.gameObjectLayer.sortableChildren = true;
    this.overlayLayer.sortableChildren = true;
    this.root.visible = false;
    application.stage.addChild(this.root);
  }

  setPresentationActive(active: boolean): void {
    if (this.destroyed) return;
    this.root.visible = active;
  }

  updateTextureBudget(performanceBudgetBytes?: number): boolean {
    if (this.destroyed || !this.visualTextureStore.updateTextureBudget(performanceBudgetBytes)) return false;
    const visuals = this.preparedVisuals;
    if (!visuals || !this.patch || !this.renderOptions) return false;
    const clip = this.viewCoverageCache?.clip ?? this.renderOptions.viewportClip;
    return this.visualTextureStore.needsTextureBudgetRefresh(visuals)
      || (!this.preparedNativeBackgroundCovers(visuals, clip)
        && this.visualTextureStore.canPrefetchNativeBackground(visuals, clip, this.viewZoom, this.patch.gridSize));
  }

  async preparePatchVisuals(
    patch: ViewportPatch,
    options: ViewportRenderOptions,
    signal?: AbortSignal
  ): Promise<PreparedMapVisualResources> {
    const [prepared, fogTexture] = await Promise.all([
      this.visualTextureStore.prepare(this.visualResourceRequest(patch, options, signal)),
      options.gameScene?.fogOfWar?.enabled
        ? Assets.load<Texture>(fogOfWarOverlayUrl)
        : Promise.resolve(null)
    ]);
    if (fogTexture) {
      fogTexture.source.style.scaleMode = "linear";
      this.initializeTexture(fogTexture);
    }
    this.fogTexture = fogTexture;
    await this.visualTextureStore.primeMapTextureUploads(prepared, this.initializeTexture, signal);
    return prepared;
  }

  preloadPatchVisuals(
    map: Pick<ViewportPatch, "mapId" | "mapWidth" | "mapHeight" | "gridSize">,
    options: ViewportRenderOptions,
    signal?: AbortSignal
  ): Promise<void> {
    return this.visualTextureStore.preload(this.visualResourceRequest(map, options, signal));
  }

  private visualResourceRequest(
    patch: Pick<ViewportPatch, "mapId" | "mapWidth" | "mapHeight" | "gridSize"> & { areas?: ViewportPatch["areas"] },
    options: ViewportRenderOptions,
    signal?: AbortSignal
  ): PrepareMapVisualResourcesRequest {
    return {
        importId: options.cacheNamespace,
        mapId: patch.mapId,
        queryRevision: options.revision,
        dataRevision: options.dataRevision,
        geometryRevision: options.geometryRevision,
        visualRevision: options.visualRevision,
        mapWidth: patch.mapWidth,
        mapHeight: patch.mapHeight,
        gridSize: patch.gridSize,
        maxTextureDimension: this.maxTextureDimension,
        renderResolution: this.renderResolution,
        zoom: options.zoom,
        clip: options.resourceClip,
        viewportClip: options.viewportClip,
        prefetchBackgroundDetail: options.prefetchBackgroundDetail,
        performanceTextureBudgetBytes: options.performanceTextureBudgetBytes,
        backgroundDetailClip: options.backgroundDetailClip,
        backgroundDetailScale: options.backgroundDetailScale,
        atlases: sceneAtlases(options.gameScene),
        areas: options.gameScene ? patch.areas : undefined,
        initializeTexture: this.initializeTexture,
        signal
    };
  }

  discardPreparedVisuals(): void {
    if (this.destroyed) return;
    this.visualTextureStore.rollback();
  }

  releaseTextureUploadResources(): number {
    if (
      this.destroyed
      || !this.preparedVisuals
      || !this.textureUploadReleasePending
    ) return 0;
    const releasedBytes = this.visualTextureStore.releaseUploadResources(
      this.preparedVisuals,
      this.initializeTexture
    );
    this.textureUploadReleasePending = false;
    return releasedBytes;
  }

  renderPatch(
    patch: ViewportPatch,
    options: ViewportRenderOptions,
    preparedVisuals: PreparedMapVisualResources | null = this.preparedVisuals
  ): ViewportRenderResult {
    if (!preparedVisuals || preparedVisuals.manifest.mapId !== patch.mapId) {
      throw new Error("地图真实视觉资源尚未准备完成");
    }
    this.clearPatchLayers();
    this.updateOverlaySource(options.overlays);
    this.renderOptions = { ...options, overlays: options.overlays };
    const cacheScope = `${options.cacheNamespace}:${patch.mapId}`;
    if (cacheScope !== this.cacheScope) {
      this.boundaryTextureCache.clear();
      this.clearLabels();
      this.clearOverlayMarkers();
      this.clearTaxIncome();
      this.cacheScope = cacheScope;
    }
    this.patch = patch;
    this.preparedVisuals = preparedVisuals;
    this.virtualizationWindow = createViewportVirtualizationWindow(
      options.viewportClip,
      patch.mapWidth,
      patch.mapHeight,
      options.zoom
    );
    this.chunkIndex.clear();
    try {
      for (const chunk of patch.chunks) {
        this.chunkIndex.set(`${chunk.chunkX}:${chunk.chunkY}`, chunk);
      }
      this.renderBackground(patch, preparedVisuals);
      this.renderAreas(patch, preparedVisuals);
      const activeBoundaryTextureKeys = preparedVisuals.detailMode !== "palette"
        ? this.renderBoundaries(patch, options, this.virtualizationWindow)
        : new Set<string>();
      this.boundaryTextureCache.prune(activeBoundaryTextureKeys);
      this.renderGameObjects(patch, options, preparedVisuals);
      if (options.showAnchors && preparedVisuals.detailMode !== "palette") {
        this.renderAnchors(patch, this.virtualizationWindow);
      }
      this.labelWarnings = this.renderLabels(
        patch,
        options.showLabels && (preparedVisuals.detailMode !== "palette" || !!this.retainedBackgroundApplied),
        this.virtualizationWindow
      );
      this.overlayWarnings = this.renderOverlays(patch, this.virtualizationWindow);
      this.renderTaxIncome(
        patch,
        options.showTaxIncome === true,
        options.taxIncomeOverrides ?? {},
        this.virtualizationWindow,
        options.zoom
      );
      this.renderHighlights();
      this.renderSelection();
      this.visualTextureStore.commit(preparedVisuals);
      this.textureUploadReleasePending = true;
      return this.renderResult();
    } catch (error) {
      this.clearPatchLayers();
      this.clearLabels();
      this.clearOverlayMarkers();
      this.clearTaxIncome();
      this.boundaryTextureCache.clear();
      this.gameObjectFrameTextureCache.clear();
      this.chunkIndex.clear();
      this.patch = null;
      this.preparedVisuals = null;
      this.renderOptions = null;
      this.virtualizationWindow = null;
      this.cacheScope = null;
      this.overlays = [];
      this.overlayIndex = new ViewportOverlayIndex([]);
      this.overlayGeneration = 0;
      this.labelWarnings = [];
      this.overlayWarnings = [];
      this.visualTextureStore.rollback();
      throw error;
    }
  }

  refreshDisplayPatch(patch: ViewportPatch, options: ViewportRenderOptions): ViewportRenderResult {
    const visuals = this.preparedVisuals;
    if (!visuals || !this.renderOptions || !this.preparedGameAtlasesMatch(options.gameScene, visuals)) return this.renderResult();
    return this.refreshPropertyPatch(patch, { ...options,
      zoom: this.renderOptions.zoom, viewportClip: this.renderOptions.viewportClip,
      resourceClip: this.renderOptions.resourceClip }, visuals, false);
  }

  refreshPropertyPatch(
    patch: ViewportPatch,
    options: ViewportRenderOptions,
    preparedVisuals: PreparedMapVisualResources,
    commitResources = true
  ): ViewportRenderResult {
    const previous = this.patch;
    const previousOptions = this.renderOptions;
    const visuals = this.preparedVisuals;
    if (!previous || !previousOptions || !visuals
      || options.geometryRevision === undefined
      || options.geometryRevision !== previousOptions.geometryRevision
      || options.cacheNamespace !== previousOptions.cacheNamespace
      || options.visualRevision !== previousOptions.visualRevision
      || !sameBounds(options.resourceClip, previousOptions.resourceClip)
      || patch.mapId !== previous.mapId || patch.mapWidth !== previous.mapWidth || patch.mapHeight !== previous.mapHeight
      || patch.gridSize !== previous.gridSize || patch.chunks.length !== previous.chunks.length
      || patch.areas.size !== previous.areas.size
      || patch.chunks.some((chunk, index) => chunk.chunkX !== previous.chunks[index]!.chunkX
        || chunk.chunkY !== previous.chunks[index]!.chunkY)
      || visuals.cacheScope !== preparedVisuals.cacheScope
      || visuals.areaMaskCacheKey !== preparedVisuals.areaMaskCacheKey
      || visuals.areaTextureComposite?.assetKey !== preparedVisuals.areaTextureComposite?.assetKey
      || visuals.areaTextureOverview?.assetKey !== preparedVisuals.areaTextureOverview?.assetKey
      || visuals.backgroundComposite?.assetKey !== preparedVisuals.backgroundComposite?.assetKey
      || visuals.backgroundOverview?.assetKey !== preparedVisuals.backgroundOverview?.assetKey
      || !sameStringMap(visuals.atlasFingerprints, preparedVisuals.atlasFingerprints)) {
      return commitResources ? this.renderPatch(patch, options, preparedVisuals) : this.renderResult();
    }
    
    
    for (const [id, area] of patch.areas) {
      const old = previous.areas.get(id);
      if (!old) return commitResources ? this.renderPatch(patch, options, preparedVisuals) : this.renderResult();
      if (sameAreaProperties(old, area)) patch.areas.set(id, old);
    }
    this.patch = patch;
    this.renderOptions = { ...options };
    this.preparedVisuals = preparedVisuals;
    if (this.passageMeshPatch === previous && this.passageMeshVisuals === visuals) {
      this.passageMeshPatch = patch;
      this.passageMeshVisuals = preparedVisuals;
    }
    this.updateOverlaySource(options.overlays);
    this.updateAreaFills(patch);
    if (this.gameSceneRenderState) {
      this.gameSceneRenderState = { ...this.gameSceneRenderState,
        plan: buildGameSceneRenderPlan(patch, options.gameScene) };
      this.syncGameObjects(this.virtualizationWindow, this.viewZoom);
      this.renderFogOfWar(patch, preparedVisuals);
    } else this.renderGameObjects(patch, options, preparedVisuals);
    clearContainer(this.anchorLayer);
    if (options.showAnchors) this.renderAnchors(patch, this.virtualizationWindow);
    this.labelWarnings = this.renderLabels(patch, options.showLabels, this.virtualizationWindow);
    this.overlayWarnings = this.renderOverlays(patch, this.virtualizationWindow);
    this.renderTaxIncome(patch, options.showTaxIncome === true, options.taxIncomeOverrides ?? {}, this.virtualizationWindow);
    
    if (commitResources) {
      this.visualTextureStore.commit(preparedVisuals);
      this.textureUploadReleasePending = true;
    }
    return this.renderResult();
  }

  refreshPatchVisuals(
    patch: ViewportPatch,
    options: ViewportRenderOptions,
    preparedVisuals: PreparedMapVisualResources
  ): ViewportRenderResult {
    if (!this.canRefreshPatchVisuals(patch, options, preparedVisuals)) {
      return this.renderPatch(patch, options, preparedVisuals);
    }
    const previousOptions = this.renderOptions!;
    const previousVisuals = this.preparedVisuals!;
    const clipChanged = !sameBounds(previousOptions.resourceClip, options.resourceClip);
    const maskChanged = previousVisuals.areaMaskCacheKey !== preparedVisuals.areaMaskCacheKey
      || previousVisuals.areaMaskOverview?.cacheKey !== preparedVisuals.areaMaskOverview?.cacheKey;
    const previousDetailed = previousVisuals.detailMode !== "palette";
    const nextDetailed = preparedVisuals.detailMode !== "palette";
    const refreshBoundaries = previousDetailed !== nextDetailed
      || previousOptions.showBoundaries !== options.showBoundaries
      || textureScale(previousOptions.zoom) !== textureScale(options.zoom);
    const refreshAnchors = previousDetailed !== nextDetailed
      || previousOptions.showAnchors !== options.showAnchors;
    const refreshLabels = previousDetailed !== nextDetailed
      || previousOptions.showLabels !== options.showLabels;
    const hasPreparedBackground = preparedVisuals.backgroundOverview !== null
      || preparedVisuals.backgroundComposite !== null
      || (preparedVisuals.presentBackgroundTiles && preparedVisuals.backgroundTiles.length > 0);
    const retainPreviousBackground = !hasPreparedBackground
      && previousVisuals.backgroundOverview !== null
      || !hasPreparedBackground
        && previousVisuals.backgroundComposite !== null
      || !hasPreparedBackground
        && previousVisuals.presentBackgroundTiles
        && previousVisuals.backgroundTiles.length > 0;

    try {
      
      
      
      if (!retainPreviousBackground) this.clearBackgroundLayers();
      this.renderOptions = { ...options, overlays: options.overlays };
      this.preparedVisuals = preparedVisuals;
      if (!retainPreviousBackground) this.renderBackground(patch, preparedVisuals);
      if (clipChanged || maskChanged
        || previousVisuals.areaTextureComposite?.assetKey !== preparedVisuals.areaTextureComposite?.assetKey
        || previousVisuals.areaTextureOverview?.assetKey !== preparedVisuals.areaTextureOverview?.assetKey) {
        
        this.passageMeshPatch = null;
        this.renderAreas(patch, preparedVisuals);
        if (clipChanged || maskChanged) this.renderFogOfWar(patch, preparedVisuals);
      }

      if (refreshBoundaries) {
        clearContainer(this.boundaryLayer);
        const activeBoundaryTextureKeys = nextDetailed
          ? this.renderBoundaries(patch, options, this.virtualizationWindow)
          : new Set<string>();
        this.boundaryTextureCache.prune(activeBoundaryTextureKeys);
      }
      if (refreshAnchors) {
        clearContainer(this.anchorLayer);
        if (nextDetailed && options.showAnchors) {
          this.renderAnchors(patch, this.virtualizationWindow);
        }
      }
      if (refreshLabels) {
        this.labelWarnings = this.renderLabels(
          patch,
          (nextDetailed || !!this.retainedBackgroundApplied) && options.showLabels,
          this.virtualizationWindow
        );
      }
      this.renderTaxIncome(
        patch,
        options.showTaxIncome === true,
        options.taxIncomeOverrides ?? {},
        this.virtualizationWindow,
        options.zoom
      );
      this.visualTextureStore.commit(preparedVisuals);
      this.textureUploadReleasePending = true;
      return this.renderResult();
    } catch {
      return this.renderPatch(patch, options, preparedVisuals);
    }
  }

  setView(
    viewportWidth: number,
    viewportHeight: number,
    centerX: number,
    centerY: number,
    zoom: number
  ): ViewportRenderResult {
    const zoomChanged = this.viewZoom !== zoom;
    this.viewZoom = zoom;
    if (zoomChanged) {
      this.areaIdPaletteLayer.setView(zoom, this.renderResolution);
      this.passageIdPaletteLayer.setView(zoom, this.renderResolution);
      if (this.patch) renderPassageArrows(this.passageArrowLayer, this.patch, this.renderOptions?.gameScene?.passageDisplay, zoom, this.previewAreaId);
      this.closedAreaIdPaletteLayer.setView(zoom, this.renderResolution);
      this.seaAreaIdPaletteLayer.setView(zoom, this.renderResolution);
      this.fogIdPaletteLayer.setView(zoom, this.renderResolution);
    }
    this.root.scale.set(zoom);
    this.root.position.set(
      viewportWidth / 2 - centerX * zoom,
      viewportHeight / 2 - centerY * zoom
    );
    const coverage = this.viewCoverage(
      viewportWidth,
      viewportHeight,
      centerX,
      centerY,
      zoom
    );
    this.backgroundDetailLayer.visible = this.preparedBackgroundTileKeys.size > 0;
    const visibleClip = coverage?.clip ?? null;
    if (this.patch) {
      this.fogIdPaletteLayer.setEffectBounds(visibleClip ?? {
        left: 0,
        top: 0,
        right: this.patch.mapWidth,
        bottom: this.patch.mapHeight
      });
    }
    let virtualizationRefreshed = false;
    if (
      this.patch
      && viewportVirtualizationNeedsRefresh(
        this.virtualizationWindow,
        visibleClip,
        this.patch.mapWidth,
        this.patch.mapHeight,
        zoom
      )
    ) {
      this.virtualizationWindow = createViewportVirtualizationWindow(
        visibleClip,
        this.patch.mapWidth,
        this.patch.mapHeight,
        zoom
      );
      this.refreshVirtualizedLayers();
      virtualizationRefreshed = true;
    }
    if (zoomChanged && !virtualizationRefreshed) {
      this.syncGameObjects(this.virtualizationWindow, zoom, false);
      if (this.patch && this.renderOptions) {
        this.renderTaxIncome(
          this.patch,
          this.renderOptions.showTaxIncome === true,
          this.renderOptions.taxIncomeOverrides ?? {},
          this.virtualizationWindow
        );
      }
    }
    this.updateSpatialVisibility(visibleClip, zoom, zoomChanged);
    return this.renderResult();
  }

  setRenderResolution(resolution: number): void {
    const normalized = Math.max(1, resolution);
    if (Math.abs(this.renderResolution - normalized) < 0.000_001) return;
    this.renderResolution = normalized;
    this.areaIdPaletteLayer.setView(this.viewZoom, normalized);
    this.passageIdPaletteLayer.setView(this.viewZoom, normalized);
    this.closedAreaIdPaletteLayer.setView(this.viewZoom, normalized);
    this.seaAreaIdPaletteLayer.setView(this.viewZoom, normalized);
    this.fogIdPaletteLayer.setView(this.viewZoom, normalized);
    this.viewCoverageCache = null;
  }

  canPresentViewWithoutBlur(
    viewportWidth: number,
    viewportHeight: number,
    centerX: number,
    centerY: number,
    zoom: number
  ): boolean {
    return this.viewCoverage(
      viewportWidth,
      viewportHeight,
      centerX,
      centerY,
      zoom
    )?.sharp ?? false;
  }

  canPresentViewContinuously(
    viewportWidth: number,
    viewportHeight: number,
    centerX: number,
    centerY: number,
    zoom: number
  ): boolean {
    return this.viewCoverage(
      viewportWidth,
      viewportHeight,
      centerX,
      centerY,
      zoom
    )?.continuous ?? false;
  }

  needsBackgroundDetailPrefetch(
    viewportWidth: number,
    viewportHeight: number,
    centerX: number,
    centerY: number,
    zoom: number,
    prefetchScale = MAP_BACKGROUND_DETAIL_PREFETCH_SCALE
  ): boolean {
    const coverage = this.viewCoverage(
      viewportWidth,
      viewportHeight,
      centerX,
      centerY,
      zoom
    );
    if (!coverage?.clip || coverage.visuals.manifest.backgroundTiles.length === 0) {
      return false;
    }
    if (
      !this.preparedNativeBackgroundCovers(coverage.visuals, coverage.clip)
      && this.visualTextureStore.canPrefetchNativeBackground(
        coverage.visuals, coverage.clip, zoom, coverage.patch.gridSize
      )
    ) {
      return true;
    }
    const requiredSourceScale = Math.min(1, zoom * this.renderResolution);
    const zoomInSourceScale = Math.min(
      1,
      requiredSourceScale * prefetchScale
    );
    const zoomOutFactor = 1.4;
    const zoomOutClip = expandVisibleMapClip(coverage.clip, coverage.patch, zoomOutFactor);
    const zoomOutSourceScale = requiredSourceScale / zoomOutFactor;
    return !this.backgroundCoversAtTargetScale(
      coverage.visuals,
      coverage.clip,
      zoomInSourceScale
    ) || !this.backgroundCoversAtTargetScale(
      coverage.visuals,
      zoomOutClip,
      zoomOutSourceScale
    );
  }

  needsBackgroundResourceTrim(
    viewportWidth: number,
    viewportHeight: number,
    centerX: number,
    centerY: number,
    zoom: number
  ): boolean {
    const coverage = this.viewCoverage(
      viewportWidth,
      viewportHeight,
      centerX,
      centerY,
      zoom
    );
    return Boolean(
      coverage
      && coverage.visuals.presentBackgroundTiles
      && coverage.visuals.backgroundTiles.length > 0
      && !coverage.nativeBackgroundVisible
    );
  }

  private viewCoverage(
    viewportWidth: number,
    viewportHeight: number,
    centerX: number,
    centerY: number,
    zoom: number
  ): ViewCoverage | null {
    const patch = this.patch;
    const visuals = this.preparedVisuals;
    if (!patch || !visuals || zoom <= 0) return null;
    const cached = this.viewCoverageCache;
    if (
      cached?.patch === patch
      && cached.visuals === visuals
      && cached.viewportWidth === viewportWidth
      && cached.viewportHeight === viewportHeight
      && cached.centerX === centerX
      && cached.centerY === centerY
      && cached.zoom === zoom
    ) return cached;
    const clip = visibleMapClip(patch, viewportWidth, viewportHeight, centerX, centerY, zoom);
    let nativeBackgroundVisible = false;
    let continuous = clip === null;
    let sharp = clip === null;
    if (clip) {
      const requiredSourceScale = Math.min(1, zoom * this.renderResolution);
      const patchCoversClip = boundsCover(patch.clip, clip);
      const renderedAreasCoverClip = visuals.areaMaskCacheKey === null
        || boundsCover(visuals.areaMaskRegion, clip) || boundsCover(visuals.areaMaskOverview?.region ?? null, clip);
      const areaMaskIsSharp = visuals.areaMaskCacheKey === null
        || rasterPlanCoversAtScale(visuals.areaMaskRegion, clip, requiredSourceScale);
      continuous = patchCoversClip && renderedAreasCoverClip;
      let backgroundIsSharp = visuals.manifest.backgroundTiles.length === 0;
      if (visuals.manifest.backgroundTiles.length > 0) {
        nativeBackgroundVisible = visuals.presentBackgroundTiles
          && this.nativeBackgroundCovers(visuals, clip);
        backgroundIsSharp = nativeBackgroundVisible
        || rasterPlanCoversAtScale(visuals.backgroundComposite, clip, requiredSourceScale)
        || rasterPlanCoversAtScale(visuals.backgroundOverview, clip, requiredSourceScale);
      }
      sharp = continuous && areaMaskIsSharp && backgroundIsSharp;
    }
    const coverage: ViewCoverage = {
      patch,
      visuals,
      viewportWidth,
      viewportHeight,
      centerX,
      centerY,
      zoom,
      clip,
      nativeBackgroundVisible,
      continuous,
      sharp
    };
    this.viewCoverageCache = coverage;
    return coverage;
  }

  private nativeBackgroundCovers(
    visuals: PreparedMapVisualResources,
    clip: { left: number; top: number; right: number; bottom: number }
  ): boolean {
    let foundRequiredTile = false;
    for (const tile of visuals.manifest.backgroundTiles) {
      if (!rectanglesIntersect(tile, clip)) continue;
      foundRequiredTile = true;
      if (!this.preparedBackgroundTileKeys.has(backgroundTileKey(tile))) return false;
    }
    return foundRequiredTile;
  }

  private backgroundCoversAtScale(
    visuals: PreparedMapVisualResources,
    clip: { left: number; top: number; right: number; bottom: number },
    requiredSourceScale: number
  ): boolean {
    return rasterPlanCoversAtScale(
      visuals.backgroundComposite,
      clip,
      requiredSourceScale
    ) || rasterPlanCoversAtScale(
      visuals.backgroundOverview,
      clip,
      requiredSourceScale
    ) || this.preparedNativeBackgroundCovers(visuals, clip);
  }

  private backgroundCoversAtTargetScale(
    visuals: PreparedMapVisualResources,
    clip: ViewportBounds,
    desiredScale: number
  ): boolean {
    const achievable = mapFocusPlanAtScale(clip, desiredScale, this.maxTextureDimension);
    const scale = Math.min(
      achievable.pixelWidth / (clip.right - clip.left),
      achievable.pixelHeight / (clip.bottom - clip.top)
    );
    return this.backgroundCoversAtScale(visuals, clip, scale);
  }

  private preparedNativeBackgroundCovers(
    visuals: PreparedMapVisualResources,
    clip: { left: number; top: number; right: number; bottom: number }
  ): boolean {
    let foundRequiredTile = false;
    for (const tile of visuals.manifest.backgroundTiles) {
      if (!rectanglesIntersect(tile, clip)) continue;
      foundRequiredTile = true;
      if (!visuals.activeMapAssetKeys.has(tile.assetKey)) return false;
    }
    return foundRequiredTile;
  }

  private canRefreshPatchVisuals(
    patch: ViewportPatch,
    options: ViewportRenderOptions,
    preparedVisuals: PreparedMapVisualResources
  ): boolean {
    const previousOptions = this.renderOptions;
    const previousVisuals = this.preparedVisuals;
    return this.patch === patch
      && previousOptions !== null
      && previousVisuals !== null
      && previousOptions.cacheNamespace === options.cacheNamespace
      && previousOptions.dataRevision === options.dataRevision
      && previousOptions.visualRevision === options.visualRevision
      && previousOptions.gameScene === options.gameScene
      && previousOptions.overlays === options.overlays
      && previousVisuals.manifest.mapId === preparedVisuals.manifest.mapId
      && previousVisuals.cacheScope === preparedVisuals.cacheScope
      && previousVisuals.manifest.retainedBackground === preparedVisuals.manifest.retainedBackground
      && sameStringMap(previousVisuals.atlasFingerprints, preparedVisuals.atlasFingerprints);
  }

  hitTest(worldX: number, worldY: number): ViewportArea | null {
    const patch = this.patch;
    if (!patch || worldX < 0 || worldY < 0 || worldX >= patch.mapWidth || worldY >= patch.mapHeight) {
      return null;
    }
    const gridX = Math.floor(worldX / patch.gridSize);
    const gridY = Math.floor(worldY / patch.gridSize);
    const areaId = this.areaAtCell(patch, gridX, gridY);
    return areaId === undefined || areaId < 0 ? null : (patch.areas.get(areaId) ?? null);
  }

  getObjectTuningTargets(): readonly import('./map-object-tuning').MapTuningTarget[] {
    return this.gameSceneRenderState?.plan.tuningTargets ?? [];
  }

  hitTestArmy(worldX: number, worldY: number): GameObjectArmyHitTarget | null {
    let match: GameObjectArmyHitTarget | null = null;
    let matchZIndex = Number.NEGATIVE_INFINITY;
    for (const entry of this.gameSpriteEntries.values()) {
      const target = entry.command.hitTarget;
      if (
        !target
        || !entry.display.visible
        || !entry.display.renderable
        || worldX < entry.bounds.left
        || worldX > entry.bounds.right
        || worldY < entry.bounds.top
        || worldY > entry.bounds.bottom
        || entry.command.zIndex < matchZIndex
      ) {
        continue;
      }
      match = target;
      matchZIndex = entry.command.zIndex;
    }
    return match ? { ...match } : null;
  }

  setSelectedArea(areaId: number | null): void {
    if (this.selectedAreaId === areaId) return;
    this.selectedAreaId = areaId;
    this.renderSelection();
  }

  setSelectionPulse(timeMs: number): void {
    if (this.selectedAreaId === null) return;
    const time = Number.isFinite(timeMs) ? timeMs : 0;
    const phase = (time / SELECTION_PULSE_PERIOD_MS) * Math.PI * 2 - Math.PI / 2;
    const progress = (Math.sin(phase) + 1) * 0.5;
    const alpha = SELECTION_PULSE_MIN_ALPHA
      + (SELECTION_PULSE_MAX_ALPHA - SELECTION_PULSE_MIN_ALPHA) * progress;
    this.areaIdPaletteLayer.setSelectionAlpha(alpha);
  }

  setPreviewArea(areaId: number | null): void {
    if (this.previewAreaId === areaId) return;
    this.previewAreaId = areaId;
    this.previewAreaAlpha = 0.55;
    if (this.patch && this.preparedVisuals) this.renderPassage(this.patch, this.preparedVisuals);
  }

  setPreviewAreaAlpha(alpha: number): void {
    this.previewAreaAlpha = alpha;
    this.passageIdPaletteLayer.setSelectionAlpha(alpha);
  }

  setHighlightedAreas(areaIds: readonly number[]): void {
    const next = [...new Set(areaIds.filter(Number.isInteger))];
    if (sameNumbers(this.highlightedAreaIds, next)) return;
    this.highlightedAreaIds = next;
    this.renderHighlights();
  }

  appendAreaFillPreview(areaIds: readonly number[], rgba: number, closed = false): void {
    if (!Number.isInteger(rgba) || rgba < 0 || rgba > 0xffff_ffff) return;
    let changed = false;
    for (const areaId of areaIds) {
      if (!Number.isInteger(areaId) || areaId < 0) continue;
      const previous = this.previewAreaFills.get(areaId);
      if (previous?.rgba === rgba && previous.closed === closed) continue;
      this.previewAreaFills.set(areaId, { rgba, closed });
      changed = true;
    }
    if (changed && this.patch) this.updateAreaFills(this.patch);
  }

  clearAreaFillPreview(): void {
    if (this.previewAreaFills.size === 0) return;
    this.previewAreaFills.clear();
    if (this.patch) this.updateAreaFills(this.patch);
  }

  hasPreparedGameAtlases(gameScene: ViewportGameScene | null): boolean {
    return this.preparedGameAtlasesMatch(gameScene, this.preparedVisuals);
  }

  preparedGameAtlasesMatch(gameScene: ViewportGameScene | null | undefined, visuals: PreparedMapVisualResources | null): boolean {
    const required = sceneAtlases(gameScene);
    const prepared = visuals?.atlasFingerprints;
    if (!prepared) return required.length === 0;
    if (prepared.size !== required.length) return false;
    return required.every((atlas) =>
      prepared.get(atlas.descriptorFile) === countryVisualAtlasFingerprint(atlas)
    );
  }

  setOverlays(overlays: readonly ViewportOverlayLayer[]): ViewportRenderResult {
    this.updateOverlaySource(overlays);
    if (!this.patch || !this.renderOptions) {
      this.clearOverlayMarkers();
      this.overlayWarnings = [];
      return this.renderResult();
    }
    this.renderOptions = { ...this.renderOptions, overlays };
    this.updateAreaFills(this.patch);
    this.overlayWarnings = this.renderOverlays(this.patch, this.virtualizationWindow);
    return this.renderResult();
  }

  setTaxIncomeOverlay(
    visible: boolean,
    overrides: Readonly<Record<string, ViewportTaxIncomeOverride>>
  ): ViewportRenderResult {
    if (!this.renderOptions) {
      this.clearTaxIncome();
      return this.renderResult();
    }
    this.renderOptions = {
      ...this.renderOptions,
      showTaxIncome: visible,
      taxIncomeOverrides: overrides
    };
    if (!this.patch) {
      this.clearTaxIncome();
      return this.renderResult();
    }
    this.renderTaxIncome(this.patch, visible, overrides, this.virtualizationWindow);
    return this.renderResult();
  }

  setGameScene(gameScene: ViewportGameScene | null): ViewportRenderResult {
    if (!this.renderOptions) return this.renderResult();
    const previous = this.renderOptions.gameScene;
    const sameObjects = previous && gameScene
      && previous.objectAtlas === gameScene.objectAtlas
      && previous.flagAtlas === gameScene.flagAtlas
      && previous.layoutNamespace === gameScene.layoutNamespace
      && previous.scenarioIdentity === gameScene.scenarioIdentity
      && sameRenderData(previous.scenario, gameScene.scenario)
      && sameRenderData(previous.resourceBuildingAreaIds, gameScene.resourceBuildingAreaIds)
      && sameRenderData(previous.resourceBuildingMarkers, gameScene.resourceBuildingMarkers)
      && sameRenderData(previous.resourceBuildingIds, gameScene.resourceBuildingIds)
      && sameRenderData(previous.areaEnableState, gameScene.areaEnableState)
      && previous.adjacency === gameScene.adjacency
      && previous.armyDefinitions === gameScene.armyDefinitions
      && sameObjectAreaProperties(previous, gameScene)
      && sameRenderData(previous.fogOfWar, gameScene.fogOfWar)
      && previous.viewerCountryId === gameScene.viewerCountryId;
    this.renderOptions = { ...this.renderOptions, gameScene };
    if (sameObjects && this.patch && this.preparedVisuals) {
      if (previous.passageDisplay !== gameScene.passageDisplay) this.renderPassage(this.patch, this.preparedVisuals);
      if (sameRenderData(previous.mapObjectScale, gameScene.mapObjectScale)
        && sameRenderData(previous.hiddenObjectKinds, gameScene.hiddenObjectKinds)
        && previous.objectLayoutRevision === gameScene.objectLayoutRevision) return this.renderResult();
    }
    if (sameObjects && this.patch && this.gameSceneRenderState) {
      const state = this.gameSceneRenderState;
      this.gameSceneRenderState = {
        ...state,
        plan: buildGameSceneRenderPlan(this.patch, gameScene, state.plan.fogOfWar)
      };
      this.syncGameObjects(this.virtualizationWindow, this.viewZoom);
      this.overlayWarnings = this.renderOverlays(this.patch, this.virtualizationWindow);
      return this.renderResult();
    }
    if (this.patch && this.preparedVisuals) {
      this.updateAreaFills(this.patch);
      
      
      if (previous && gameScene && this.gameSceneRenderState
        && previous.objectAtlas === gameScene.objectAtlas && previous.flagAtlas === gameScene.flagAtlas) {
        this.gameSceneRenderState = { ...this.gameSceneRenderState,
          plan: buildGameSceneRenderPlan(this.patch, gameScene) };
        this.syncGameObjects(this.virtualizationWindow, this.viewZoom);
        this.overlayWarnings = this.renderOverlays(this.patch, this.virtualizationWindow);
        this.renderFogOfWar(this.patch, this.preparedVisuals);
        return this.renderResult();
      }
      this.renderGameObjects(this.patch, this.renderOptions, this.preparedVisuals);
    }
    return this.renderResult();
  }

  destroy(): void {
    if (this.destroyed) return;
    this.destroyed = true;
    let firstError: unknown;
    let failed = false;
    const attempt = (cleanup: () => void): void => {
      try {
        cleanup();
      } catch (error) {
        if (!failed) {
          failed = true;
          firstError = error;
        }
      }
    };
    attempt(() => this.clearPatchLayers());
    attempt(() => this.clearLabels());
    attempt(() => this.clearOverlayMarkers());
    attempt(() => this.clearTaxIncome());
    attempt(() => this.boundaryTextureCache.clear());
    attempt(() => this.gameObjectFrameTextureCache.clear());
    attempt(() => this.areaIdPaletteLayer.destroy());
    attempt(() => this.passageIdPaletteLayer.destroy());
    attempt(() => this.closedAreaIdPaletteLayer.destroy());
    attempt(() => this.seaAreaIdPaletteLayer.destroy());
    attempt(() => this.fogIdPaletteLayer.destroy());
    attempt(() => this.root.destroy({ children: true }));
    attempt(() => this.clearOverlayImageTextures());
    this.patch = null;
    this.previewAreaFills.clear();
    this.cacheScope = null;
    this.chunkIndex.clear();
    this.overlays = [];
    this.overlayIndex = new ViewportOverlayIndex([]);
    this.overlayGeneration = 0;
    this.renderOptions = null;
    this.preparedVisuals = null;
    this.virtualizationWindow = null;
    this.labelWarnings = [];
    this.overlayWarnings = [];
    attempt(() => this.visualTextureStore.destroy());
    if (failed) throw firstError;
  }

  private renderBackground(
    patch: ViewportPatch,
    visuals: PreparedMapVisualResources
  ): void {
    this.retainedBackgroundApplied = null;
    const [left, top, width, height] = visuals.manifest.displayBounds ?? [0, 0, patch.mapWidth, patch.mapHeight];
    this.backgroundMask.clear().rect(left, top, width, height).fill({ color: 0xffffff });
    this.backgroundRoot.mask = this.backgroundMask;
    const background = new Graphics()
      .rect(left, top, width, height)
      .fill({ color: 0x17191d });
    this.backgroundLayer.addChild(background);
    const overview = visuals.backgroundOverview;
    if (overview) {
      const texture = this.visualTextureStore.mapTexture(visuals.cacheScope, overview.assetKey);
      const sprite = new Sprite({ texture, roundPixels: false });
      sprite.position.set(overview.left, overview.top);
      sprite.setSize(overview.right - overview.left, overview.bottom - overview.top);
      this.backgroundLayer.addChild(sprite);
    }
    const composite = visuals.backgroundComposite;
    if (composite) {
      const texture = this.visualTextureStore.mapTexture(visuals.cacheScope, composite.assetKey);
      const sprite = new Sprite({ texture, roundPixels: false });
      sprite.position.set(composite.left, composite.top);
      sprite.setSize(composite.right - composite.left, composite.bottom - composite.top);
      this.backgroundLayer.addChild(sprite);
    }
    if (visuals.presentBackgroundTiles) {
      this.appendBackgroundTiles(visuals.cacheScope, visuals.backgroundTiles);
    }
    if (overview || composite || (visuals.presentBackgroundTiles && visuals.backgroundTiles.length > 0)) {
      this.retainedBackgroundApplied = visuals.manifest.retainedBackground ?? null;
    }
    const mapBorder = new Graphics()
      .rect(left, top, width, height)
      .stroke({ color: 0xf5f5f7, alpha: 0.18, width: 1 });
    this.backgroundLayer.addChild(mapBorder);
  }

  private appendBackgroundTiles(
    cacheScope: string,
    tiles: readonly MapVisualBackgroundTile[]
  ): void {
    for (const tile of tiles) {
      const key = backgroundTileKey(tile);
      if (this.preparedBackgroundTileKeys.has(key)) continue;
      const texture = this.createFrameTexture(
        this.visualTextureStore.mapTexture(cacheScope, tile.assetKey),
        tile.textureX,
        tile.textureY,
        tile.width * (tile.assetKey.endsWith("@2x.webp") ? 2 : 1),
        tile.height * (tile.assetKey.endsWith("@2x.webp") ? 2 : 1),
        this.activeMapFrameTextures
      );
      const sprite = new Sprite({ texture, roundPixels: false });
      sprite.position.set(tile.x, tile.y);
      sprite.width = tile.width;
      sprite.height = tile.height;
      this.backgroundDetailLayer.addChild(sprite);
      this.preparedBackgroundTileKeys.add(key);
    }
  }

  private areaMaskTiles(visuals: PreparedMapVisualResources) {
    const detail = visuals.areaMaskCacheKey ? visuals.areaMaskTiles.map(tile => ({ ...tile,
      maskKind: "detail" as const,
      texture: this.visualTextureStore.areaMaskTexture(visuals.cacheScope, visuals.areaMaskCacheKey!, tile.key) })) : [];
    const overview = visuals.areaMaskOverview;
    if (!overview || overview.cacheKey === visuals.areaMaskCacheKey) return detail;
    return [...detail, ...overview.tiles.map(tile => ({ ...tile,
      excludeBounds: visuals.areaMaskRegion ?? undefined,
      maskKind: "overview" as const,
      texture: this.visualTextureStore.areaMaskTexture(visuals.cacheScope, overview.cacheKey, tile.key) }))];
  }

  private renderAreas(
    patch: ViewportPatch,
    visuals: PreparedMapVisualResources
  ): void {
    this.renderPassage(patch, visuals);
    if (this.retainedBackgroundApplied && !this.renderOptions?.gameScene?.scenario) return;
    const areaMaskTiles = this.areaMaskTiles(visuals);
    
    const gridFallbackForArea = (area: ViewportArea) => !visuals.areaFrames.has(area.id);
    this.areaIdPaletteLayer.render(
      this.areaLayer,
      patch,
      patch.areas,
      {
        cacheNamespace: this.renderOptions?.cacheNamespace ?? visuals.cacheScope,
        zoom: this.renderOptions?.zoom ?? this.viewZoom,
        renderResolution: this.renderResolution,
        maxTextureDimension: this.maxTextureDimension,
        paletteAreaCount: visuals.areaFrames.size,
        clip: patch.clip,
        areaMaskEncoding: visuals.areaMaskEncoding,
        areaMaskTiles,
        gridFallbackForArea,
        antialias: true
      },
      (area) => this.isClosedArea(area) ? SCENARIO_TRANSPARENT_AREA_RGBA : this.areaColor(area)
    );
    this.closedAreaIdPaletteLayer.render(
      this.closedAreaLayer,
      patch,
      patch.areas,
      {
        cacheNamespace: this.renderOptions?.cacheNamespace ?? visuals.cacheScope,
        zoom: this.renderOptions?.zoom ?? this.viewZoom,
        renderResolution: this.renderResolution,
        maxTextureDimension: this.maxTextureDimension,
        paletteAreaCount: visuals.areaFrames.size,
        clip: patch.clip,
        areaMaskEncoding: visuals.areaMaskEncoding,
        areaMaskTiles,
        gridFallbackForArea,
        antialias: true,
        blendMode: "normal",
        effect: visuals.areaTextureComposite ? "terrain" : "default",
        effectTexture: visuals.areaTextureComposite
          ? this.visualTextureStore.mapTexture(visuals.cacheScope, visuals.areaTextureComposite.assetKey)
          : Texture.WHITE,
        effectBounds: visuals.areaTextureComposite ?? undefined,
        effectFallbackTexture: visuals.areaTextureOverview
          ? this.visualTextureStore.mapTexture(visuals.cacheScope, visuals.areaTextureOverview.assetKey)
          : undefined,
        effectFallbackBounds: visuals.areaTextureOverview ?? undefined
      },
      (area) => this.isClosedArea(area) ? SCENARIO_CLOSED_AREA_RGBA : SCENARIO_TRANSPARENT_AREA_RGBA
    );
    this.seaAreaIdPaletteLayer.render(this.seaAreaLayer, patch, patch.areas, {
      cacheNamespace: this.renderOptions?.cacheNamespace ?? visuals.cacheScope,
      zoom: this.viewZoom,
      renderResolution: this.renderResolution,
      maxTextureDimension: this.maxTextureDimension,
      paletteAreaCount: visuals.areaFrames.size,
      clip: patch.clip,
      areaMaskEncoding: visuals.areaMaskEncoding,
      areaMaskTiles,
      gridFallbackForArea,
      antialias: true,
      blendMode: "normal",
      effect: "flat"
    }, area => this.seaAreaColor(area));
  }

  private renderPassage(patch: ViewportPatch, visuals: PreparedMapVisualResources): void {
    const display = this.renderOptions?.gameScene?.passageDisplay;
    this.passageLayer.visible = Boolean(display) || this.previewAreaId !== null;
    renderPassageArrows(this.passageArrowLayer, patch, display, this.viewZoom, this.previewAreaId);
    this.passageIdPaletteLayer.setSelection(this.previewAreaId, 0xffc857, this.previewAreaAlpha);
    if (!display && this.previewAreaId === null) {
      return;
    }
    if (this.passageMeshPatch === patch && this.passageMeshVisuals === visuals) {
      this.passageIdPaletteLayer.update(patch.areas, area => passageAreaRgba(display, area.id));
      return;
    }
    const areaMaskTiles = this.areaMaskTiles(visuals);
    this.passageIdPaletteLayer.render(this.passageLayer, patch, patch.areas, {
      cacheNamespace: this.renderOptions?.cacheNamespace ?? visuals.cacheScope,
      zoom: this.viewZoom, renderResolution: this.renderResolution,
      maxTextureDimension: this.maxTextureDimension, paletteAreaCount: visuals.areaFrames.size,
      clip: patch.clip,
      gridFallbackForArea: area => !visuals.areaFrames.has(area.id),
      areaMaskEncoding: visuals.areaMaskEncoding, areaMaskTiles, antialias: true, blendMode: "normal", effect: "default"
    }, area => passageAreaRgba(display, area.id));
    this.passageMeshPatch = patch;
    this.passageMeshVisuals = visuals;
  }

  private updateAreaFills(patch: ViewportPatch): void {
    const visuals = this.preparedVisuals;
    if (!visuals) return;
    this.renderPassage(patch, visuals);
    this.areaIdPaletteLayer.update(
      patch.areas,
      (area) => this.isClosedArea(area) ? SCENARIO_TRANSPARENT_AREA_RGBA : this.areaColor(area)
    );
    this.closedAreaIdPaletteLayer.update(
      patch.areas,
      (area) => this.isClosedArea(area) ? SCENARIO_CLOSED_AREA_RGBA : SCENARIO_TRANSPARENT_AREA_RGBA
    );
    this.seaAreaIdPaletteLayer.update(patch.areas, area => this.seaAreaColor(area));
  }

  private isClosedArea(area: ViewportArea): boolean {
    if (this.areaTerrain(area) === "sea") return false;
    const preview = this.previewAreaFills.get(area.id);
    if (preview !== undefined) return preview.closed;
    return this.renderOptions?.gameScene?.areaEnableState?.enabledAreas[area.id] === false;
  }

  private seaAreaColor(area: ViewportArea): number {
    if (this.areaTerrain(area) !== "sea") return SCENARIO_TRANSPARENT_AREA_RGBA;
    const preview = this.previewAreaFills.get(area.id);
    const state = this.renderOptions?.gameScene?.areaEnableState;
    if (!preview && !state && !this.renderOptions?.gameScene?.scenario) return SCENARIO_TRANSPARENT_AREA_RGBA;
    const closed = preview ? preview.closed : state?.enabledAreas[area.id] === false;
    
    return closed ? SCENARIO_CLOSED_SEA_AREA_RGBA : SCENARIO_TRANSPARENT_AREA_RGBA;
  }

  private areaColor(area: ViewportArea): number {
    if (this.areaTerrain(area) === "sea") return SCENARIO_TRANSPARENT_AREA_RGBA;
    const previewColor = this.previewAreaFills.get(area.id)?.rgba;
    if (previewColor !== undefined) return previewColor;
    if (this.renderOptions?.gameScene?.areaEnableState?.enabledAreas[area.id] === false) {
      return SCENARIO_CLOSED_AREA_RGBA;
    }
    const overlayColor = this.overlayIndex.areaFill(area.id);
    if (overlayColor !== undefined) return overlayColor;
    return this.preparedVisuals?.manifest.backgroundTiles.length
      || this.preparedVisuals?.manifest.overview
      || this.renderOptions?.gameScene?.scenario
      ? SCENARIO_TRANSPARENT_AREA_RGBA
      : area.rgba;
  }

  private areaTerrain(area: ViewportArea): ViewportArea["terrain"] {
    return area.visualTerrain ?? area.terrain;
  }

  private renderBoundaries(
    patch: ViewportPatch,
    options: ViewportRenderOptions,
    clip: ViewportBounds | null
  ): ReadonlySet<string> {
    
    
    if (this.retainedBackgroundApplied
      || this.preparedVisuals?.manifest.backgroundTiles.length
      || this.preparedVisuals?.manifest.overview
      || !options.showBoundaries || !clip) return new Set();
    const renderScale = textureScale(options.zoom);
    const activeBoundaryTextureKeys = new Set<string>();
    let activeBoundaryTextureBytes = 0;
    let activeBoundaryTextureCount = 0;

    for (const chunk of patch.chunks) {
      if (!boundsIntersect(chunkWorldBounds(chunk), clip)) continue;
      const textureBytes = tileTextureBytes(chunk, renderScale);
      if (
        activeBoundaryTextureCount >= MAX_CACHED_BOUNDARY_TEXTURES
        || activeBoundaryTextureBytes + textureBytes > MAX_CACHED_BOUNDARY_TEXTURE_BYTES
      ) {
        continue;
      }
      const areaTextureKey = areaTextureCacheKey({
        namespace: options.cacheNamespace,
        mapId: patch.mapId,
        chunkVersion: chunk.version,
        chunkX: chunk.chunkX,
        chunkY: chunk.chunkY,
        renderScale
      });
      let boundaryCanvas: HTMLCanvasElement | null = null;
      let boundaryContext: CanvasRenderingContext2D | null = null;
      let boundaryTexture: Texture | undefined;
      let boundaryKey: string | undefined;
      boundaryKey = boundaryTextureCacheKey(
        areaTextureKey,
        this.chunkIndex.get(`${chunk.chunkX + 1}:${chunk.chunkY}`)?.version,
        this.chunkIndex.get(`${chunk.chunkX}:${chunk.chunkY + 1}`)?.version
      );
      activeBoundaryTextureKeys.add(boundaryKey);
      activeBoundaryTextureCount += 1;
      activeBoundaryTextureBytes += textureBytes;
      boundaryTexture = this.boundaryTextureCache.get(boundaryKey);
      if (!boundaryTexture) {
        boundaryCanvas = createTileCanvas(chunk, renderScale);
        boundaryContext = boundaryCanvas.getContext("2d", { alpha: true });
        if (!boundaryContext) throw new Error("无法创建地图边界 Canvas 2D 上下文");
        boundaryContext.imageSmoothingEnabled = false;
        boundaryContext.fillStyle = BOUNDARY_COLOR;
      }

      const gridStartX = chunk.worldX / patch.gridSize;
      const gridStartY = chunk.worldY / patch.gridSize;
      if (boundaryContext) {
        for (let row = 0; row < chunk.cellHeight; row += 1) {
          for (let column = 0; column < chunk.cellWidth; column += 1) {
            const areaId = chunk.areaIds[row * chunk.cellWidth + column] ?? -1;
            const x0 = Math.floor(column * patch.gridSize * renderScale);
            const y0 = Math.floor(row * patch.gridSize * renderScale);
            const x1 = Math.ceil((column + 1) * patch.gridSize * renderScale);
            const y1 = Math.ceil((row + 1) * patch.gridSize * renderScale);
            const gridX = gridStartX + column;
            const gridY = gridStartY + row;
            const right = this.areaAtCell(patch, gridX + 1, gridY);
            const bottom = this.areaAtCell(patch, gridX, gridY + 1);
            if (right !== undefined && right !== areaId) {
              boundaryContext.fillRect(
                Math.max(0, x1 - 1),
                y0,
                1,
                Math.max(1, y1 - y0)
              );
            }
            if (bottom !== undefined && bottom !== areaId) {
              boundaryContext.fillRect(
                x0,
                Math.max(0, y1 - 1),
                Math.max(1, x1 - x0),
                1
              );
            }
          }
        }
      }

      if (boundaryCanvas) {
        boundaryTexture = this.textureFromCanvas(boundaryCanvas);
        if (!boundaryKey) throw new Error("地图边界纹理缺少缓存键");
        this.boundaryTextureCache.set(
          boundaryKey,
          boundaryTexture,
          textureBytes
        );
        this.boundaryTextureCache.prune(activeBoundaryTextureKeys);
      }
      if (boundaryTexture) {
        this.boundaryLayer.addChild(this.spriteFromTexture(boundaryTexture, chunk));
      }
    }
    return activeBoundaryTextureKeys;
  }

  private textureFromCanvas(
    canvas: HTMLCanvasElement,
    scaleMode: "nearest" | "linear" = "nearest"
  ): Texture {
    const texture = Texture.from(canvas, true);
    texture.source.scaleMode = scaleMode;
    return texture;
  }

  private spriteFromTexture(texture: Texture, chunk: ViewportChunk): Sprite {
    const sprite = new Sprite({ texture, roundPixels: false });
    sprite.position.set(chunk.worldX, chunk.worldY);
    sprite.setSize(chunk.worldWidth, chunk.worldHeight);
    return sprite;
  }

  private createFrameTexture(
    baseTexture: Texture,
    x: number,
    y: number,
    width: number,
    height: number,
    target?: Texture[]
  ): Texture {
    if (
      x < 0
      || y < 0
      || width <= 0
      || height <= 0
      || x + width > baseTexture.width
      || y + height > baseTexture.height
    ) {
      throw new Error("Atlas 子纹理超出已解码纹理范围");
    }
    const texture = new Texture({
      source: baseTexture.source,
      frame: new Rectangle(x, y, width, height)
    });
    target?.push(texture);
    return texture;
  }

  private gameObjectFrameTexture(
    cacheKey: string,
    baseTexture: Texture,
    x: number,
    y: number,
    width: number,
    height: number
  ): Texture {
    const cached = this.gameObjectFrameTextureCache.get(cacheKey);
    if (cached) return cached;
    const texture = this.createFrameTexture(baseTexture, x, y, width, height);
    this.gameObjectFrameTextureCache.set(cacheKey, texture, 1);
    return texture;
  }

  inspectRenderedFrame() {
    const state = this.gameSceneRenderState;
    const missingResources: string[] = [], expectedVisibleIds: string[] = [];
    for (const command of state?.plan.sprites ?? []) {
      const atlas = state!.atlasesByDescriptor.get(command.atlasDescriptorFile);
      const source = state!.spritesByDescriptor.get(command.atlasDescriptorFile)?.get(command.spriteName);
      if (!atlas || !source || !state!.texturesByDescriptor.get(command.atlasDescriptorFile)) {
        missingResources.push(command.id); continue;
      }
      const crop = command.crop ?? {x:0,y:0,width:source.width,height:source.height};
      if (crop.x < 0 || crop.y < 0 || crop.width <= 0 || crop.height <= 0
        || crop.x + crop.width > source.width || crop.y + crop.height > source.height) {
        missingResources.push(command.id); continue;
      }
      const scale = atlas.descriptorFile.toLocaleLowerCase('en-US').includes('_hd.') ? 0.5 : 1;
      const bounds = spriteWorldBounds(command.position.x + command.offsetX, command.position.y + command.offsetY,
        source.referenceX, source.referenceY, crop.width, crop.height, command.scaleX * scale, command.scaleY * scale);
      if (this.virtualizationWindow && boundsIntersect(bounds, this.virtualizationWindow)) expectedVisibleIds.push(command.id);
    }
    const visuals = this.preparedVisuals;
    const backgroundSprites = [...this.backgroundLayer.children, ...this.backgroundDetailLayer.children]
      .filter(child => child instanceof Sprite && child.visible && !child.destroyed && !child.texture.destroyed).length;
    return {
      mapId: this.patch?.mapId, width: this.patch?.mapWidth, height: this.patch?.mapHeight,
      scenarioFile: this.renderOptions?.gameScene?.scenario?.fileName ?? null,
      gridSize: this.patch?.gridSize, clip: this.patch?.clip, areaIds: [...(this.patch?.areas.keys() ?? [])],
      chunks: this.patch?.chunks.length ?? 0,
      cells: this.patch?.chunks.reduce((sum, chunk) => sum + chunk.areaIds.length, 0) ?? 0,
      plannedSprites: state?.plan.sprites.length ?? 0, expectedVisibleSprites: expectedVisibleIds.length,
      renderedSprites: this.gameSpriteEntries.size, missingResources,
      missingVisibleSprites: expectedVisibleIds.filter(id => !this.gameSpriteEntries.has(id)),
      areaMaskTiles: visuals ? this.areaMaskTiles(visuals).length : 0,
      backgroundReady: backgroundSprites > 0, backgroundSprites,
      atlasCount: state?.texturesByDescriptor.size ?? 0,
      spritePositions: [...this.gameSpriteEntries].map(([id, entry]) => [id, entry.command.position, entry.command.scaleX, entry.command.scaleY])
    };
  }

  private renderGameObjects(
    patch: ViewportPatch,
    options: ViewportRenderOptions,
    visuals: PreparedMapVisualResources
  ): void {
    const scene = options.gameScene;
    if (!scene) {
      this.gameSceneRenderState = null;
      this.syncGameObjects(null, this.viewZoom);
      this.clearFogOfWar();
      return;
    }
    const atlasesByDescriptor = new Map(
      sceneAtlases(scene).map((atlas) => [atlas.descriptorFile, atlas] as const)
    );
    if (!this.preparedGameAtlasesMatch(scene, visuals)) {
      throw new Error("兵模、建筑与旗帜图集已变化，必须完成对应纹理加载后再显示地图");
    }
    const texturesByDescriptor = new Map(
      [...visuals.atlasFingerprints].map(([descriptorFile, fingerprint]) => [
        descriptorFile,
        this.visualTextureStore.atlasTexture(fingerprint)
      ] as const)
    );
    const spriteIndexesByDescriptor = new Map(
      [...atlasesByDescriptor].map(([descriptorFile, atlas]) => [
        descriptorFile,
        new Map(atlas.sprites.map((sprite) => [sprite.name, sprite]))
      ] as const)
    );
    this.gameSceneRenderState = {
      plan: buildGameSceneRenderPlan(patch, scene),
      atlasesByDescriptor,
      texturesByDescriptor,
      spritesByDescriptor: spriteIndexesByDescriptor,
    };
    this.syncGameObjects(this.virtualizationWindow, options.zoom);
    this.renderFogOfWar(patch, visuals);
  }

  private renderFogOfWar(
    patch: ViewportPatch,
    visuals: PreparedMapVisualResources
  ): void {
    const fog = this.gameSceneRenderState?.plan.fogOfWar;
    if (!fog || fog.foggedAreaIds.size === 0) {
      this.clearFogOfWar();
      return;
    }
    const areaMaskTiles = this.areaMaskTiles(visuals);
    const alpha = Math.round(fog.opacity * 255);
    const rgba = ((fog.color << 8) | alpha) >>> 0;
    this.fogLayer.visible = true;
    this.fogIdPaletteLayer.render(
      this.fogLayer,
      patch,
      patch.areas,
      {
        cacheNamespace: `${this.renderOptions?.cacheNamespace ?? visuals.cacheScope}:fog`,
        zoom: this.renderOptions?.zoom ?? this.viewZoom,
        renderResolution: this.renderResolution,
        maxTextureDimension: this.maxTextureDimension,
        paletteAreaCount: visuals.areaFrames.size,
        clip: patch.clip,
        areaMaskEncoding: visuals.areaMaskEncoding,
        areaMaskTiles,
        antialias: true,
        effect: "fog",
        effectTexture: this.fogTexture ?? undefined,
        effectBounds: this.renderOptions?.viewportClip ?? patch.clip
      },
      (area) => fog.foggedAreaIds.has(area.id) ? rgba : 0
    );
  }

  private syncGameObjects(
    clip: ViewportBounds | null,
    zoom: number,
    syncSprites = true
  ): void {
    const state = this.gameSceneRenderState;
    let displayOrderChanged = false;
    if (syncSprites) {
      const activeSpriteIds = new Set<string>();
      const activeFrameKeys = new Set<string>();
      for (const command of state?.plan.sprites ?? []) {
        const atlas = state?.atlasesByDescriptor.get(command.atlasDescriptorFile);
        const baseTexture = state?.texturesByDescriptor.get(command.atlasDescriptorFile);
        const spritesByName = state?.spritesByDescriptor.get(command.atlasDescriptorFile);
        if (!atlas || !baseTexture || !spritesByName) continue;
        const atlasPixelScale = atlas.descriptorFile.toLocaleLowerCase("en-US").includes("_hd.")
          ? 0.5
          : 1;
        const source = spritesByName.get(command.spriteName);
        if (!source) continue;
        const crop = command.crop ?? { x: 0, y: 0, width: source.width, height: source.height };
        if (
          crop.x < 0
          || crop.y < 0
          || crop.width <= 0
          || crop.height <= 0
          || crop.x + crop.width > source.width
          || crop.y + crop.height > source.height
        ) {
          continue;
        }
        const positionX = command.position.x + command.offsetX;
        const positionY = command.position.y + command.offsetY;
        const scaleX = command.scaleX * atlasPixelScale;
        const scaleY = command.scaleY * atlasPixelScale;
        const bounds = spriteWorldBounds(
          positionX,
          positionY,
          source.referenceX,
          source.referenceY,
          crop.width,
          crop.height,
          scaleX,
          scaleY
        );
        if (!clip || !boundsIntersect(bounds, clip)) continue;
        const frameX = source.x + crop.x;
        const frameY = source.y + crop.y;
        const frameKey = gameObjectFrameTextureKey(
          baseTexture.uid,
          frameX,
          frameY,
          crop.width,
          crop.height
        );
        activeSpriteIds.add(command.id);
        activeFrameKeys.add(frameKey);
        const existing = this.gameSpriteEntries.get(command.id);
        if (existing && existing.frameKey === frameKey) {
          displayOrderChanged ||= existing.display.zIndex !== command.zIndex;
          existing.display.position.set(positionX, positionY);
          existing.display.pivot.set(source.referenceX, source.referenceY);
          existing.display.scale.set(scaleX, scaleY);
          existing.display.tint = command.tint;
          existing.display.alpha = command.alpha;
          existing.display.zIndex = command.zIndex;
          existing.command = command;
          existing.bounds = bounds;
        } else {
          if (existing) {
            existing.display.removeFromParent();
            existing.display.destroy();
          }
          const texture = this.gameObjectFrameTexture(
            frameKey,
            baseTexture,
            frameX,
            frameY,
            crop.width,
            crop.height,
          );
          const sprite = new Sprite({ texture, roundPixels: true });
          sprite.position.set(positionX, positionY);
          sprite.pivot.set(source.referenceX, source.referenceY);
          sprite.scale.set(scaleX, scaleY);
          sprite.tint = command.tint;
          sprite.alpha = command.alpha;
          sprite.zIndex = command.zIndex;
          this.gameObjectLayer.addChild(sprite);
          this.gameSpriteEntries.set(command.id, {
            command,
            display: sprite,
            bounds,
            frameKey
          });
          displayOrderChanged = true;
        }
      }

      for (const [id, entry] of this.gameSpriteEntries) {
        if (activeSpriteIds.has(id)) continue;
        entry.display.removeFromParent();
        entry.display.destroy();
        this.gameSpriteEntries.delete(id);
        displayOrderChanged = true;
      }
      this.gameObjectFrameTextureCache.retain(activeFrameKeys);
    }

    const activeTextIds = new Set<string>();
    let renderedTextCount = 0;
    for (const command of state?.plan.texts ?? []) {
      const bounds = gameTextWorldBounds(command);
      if (
        !clip
        || !boundsIntersect(bounds, clip)
        || (bounds.bottom - bounds.top) * zoom < MIN_GAME_OBJECT_TEXT_SCREEN_HEIGHT
      ) continue;
      if (renderedTextCount >= MAX_RENDERED_GAME_OBJECT_TEXTS) break;
      activeTextIds.add(command.id);
      const existing = this.gameTextEntries.get(command.id);
      if (existing) {
        const text = existing.display;
        displayOrderChanged ||= text.zIndex !== command.zIndex;
        if (existing.command.text !== command.text) text.text = command.text;
        if (existing.command.fill !== command.fill) text.style.fill = command.fill;
        if (existing.command.fontSize !== command.fontSize) text.style.fontSize = command.fontSize;
        if (existing.command.stroke !== command.stroke) text.style.stroke = { color: command.stroke, width: 2 };
        text.position.set(command.position.x + command.offsetX, command.position.y + command.offsetY);
        text.zIndex = command.zIndex;
        existing.command = command;
        existing.bounds = bounds;
      } else {
        const text = new Text({
          text: command.text,
          style: {
            fill: command.fill,
            fontFamily: "Segoe UI Variable, Microsoft YaHei UI, sans-serif",
            fontSize: command.fontSize,
            fontWeight: "700",
            stroke: { color: command.stroke, width: 2 }
          }
        });
        text.anchor.set(0.5);
        text.position.set(
          command.position.x + command.offsetX,
          command.position.y + command.offsetY
        );
        text.zIndex = command.zIndex;
        this.gameObjectLayer.addChild(text);
        this.gameTextEntries.set(command.id, { command, display: text, bounds });
        displayOrderChanged = true;
      }
      renderedTextCount += 1;
    }

    for (const [id, entry] of this.gameTextEntries) {
      if (activeTextIds.has(id)) continue;
      entry.display.removeFromParent();
      entry.display.destroy();
      this.gameTextEntries.delete(id);
      displayOrderChanged = true;
    }
    if (displayOrderChanged) this.gameObjectLayer.sortChildren();
  }

  private renderAnchors(patch: ViewportPatch, clip: ViewportBounds | null): void {
    if (!clip) return;
    const graphics = new Graphics();
    const markerRadius = Math.max(1.5, patch.gridSize * 0.28);
    for (const area of patch.areas.values()) {
      if (!boundsIntersect(areaWorldBounds(area), clip)) continue;
      graphics
        .circle(area.anchors.army.x, area.anchors.army.y, markerRadius)
        .fill({ color: ACCENT_COLOR, alpha: 0.92 })
        .stroke({ color: 0x0e1013, alpha: 0.82, width: 0.8 });
      graphics
        .rect(
          area.anchors.construction.x - markerRadius,
          area.anchors.construction.y - markerRadius,
          markerRadius * 2,
          markerRadius * 2
        )
        .fill({ color: 0xf0b35b, alpha: 0.9 })
        .stroke({ color: 0x0e1013, alpha: 0.82, width: 0.8 });
      graphics
        .circle(area.anchors.installation.x, area.anchors.installation.y, markerRadius * 0.72)
        .stroke({ color: 0xf5f5f7, alpha: 0.9, width: 1.2 });
    }
    this.anchorLayer.addChild(graphics);
  }

  private renderLabels(
    patch: ViewportPatch,
    enabled: boolean,
    clip: ViewportBounds | null
  ): LocalizableMessage[] {
    if (!enabled) {
      this.clearLabels();
      return [];
    }
    const warnings: LocalizableMessage[] = [];
    const bakedIds = new Set(this.retainedBackgroundApplied?.bakedLabelIds ?? []);
    const visibleLabels = clip
      ? patch.labels.filter((label) => !bakedIds.has(label.id) && boundsIntersect(labelWorldBounds(label), clip))
      : [];
    const labels = visibleLabels.slice(0, MAX_RENDERED_LABELS);
    if (visibleLabels.length > MAX_RENDERED_LABELS) {
      warnings.push({
        message: `当前可见标签 ${visibleLabels.length} 个，仅渲染前 ${MAX_RENDERED_LABELS} 个以维持交互性能`,
        messageKey: "viewport.canvas.warning.label-limit",
        messageParams: { count: visibleLabels.length, limit: MAX_RENDERED_LABELS }
      });
    }

    const activeLabelIds = new Set<string>();
    const planCache = new Map<string, BentLabelRasterPlan | null>();
    let bentTextureBytes = 0;
    let bentFallbackCount = 0;
    for (const label of labels) {
      activeLabelIds.add(label.id);
      const fingerprint = viewportLabelFingerprint(label);
      const existing = this.labelEntries.get(label.id);
      const wantsBent = labelNeedsBentGeometry(label);
      if (existing?.fingerprint === fingerprint) {
        if (existing.mode === "bent") {
          if (bentTextureBytes + existing.textureBytes <= MAX_BENT_LABEL_TEXTURE_BYTES) {
            bentTextureBytes += existing.textureBytes;
            continue;
          }
          this.labelEntries.delete(label.id);
          this.disposeLabelEntry(existing);
          const fallback = createStraightLabelEntry(
            label,
            fingerprint,
            "bent-fallback-budget",
            existing.requiredTextureBytes ?? existing.textureBytes
          );
          this.labelEntries.set(label.id, fallback);
          addLabelToLayer(this.labelsBelowLayer, this.labelsAboveLayer, label, fallback.display);
          bentFallbackCount += 1;
          continue;
        }
        if (!wantsBent && existing.mode === "straight") continue;
        if (wantsBent && existing.mode === "bent-fallback-capability") {
          bentFallbackCount += 1;
          continue;
        }
        if (wantsBent && existing.mode === "bent-fallback-budget") {
          const requiredBytes = existing.requiredTextureBytes;
          if (
            requiredBytes !== null &&
            bentTextureBytes + requiredBytes > MAX_BENT_LABEL_TEXTURE_BYTES
          ) {
            bentFallbackCount += 1;
            continue;
          }
        }
      }
      if (existing) {
        this.labelEntries.delete(label.id);
        this.disposeLabelEntry(existing);
      }

      let entry: LabelRenderEntry;
      if (!wantsBent) {
        entry = createStraightLabelEntry(label, fingerprint);
      } else {
        const plan = getBentLabelPlan(label, planCache);
        if (!plan) {
          entry = createStraightLabelEntry(label, fingerprint, "bent-fallback-capability");
          bentFallbackCount += 1;
        } else if (bentTextureBytes + plan.textureBytes > MAX_BENT_LABEL_TEXTURE_BYTES) {
          entry = createStraightLabelEntry(
            label,
            fingerprint,
            "bent-fallback-budget",
            plan.textureBytes
          );
          bentFallbackCount += 1;
        } else {
          const bent = createBentLabelEntry(label, fingerprint, plan);
          if (!bent) {
            entry = createStraightLabelEntry(label, fingerprint, "bent-fallback-capability");
            bentFallbackCount += 1;
          } else {
            entry = bent;
            bentTextureBytes += bent.textureBytes;
          }
        }
      }
      this.labelEntries.set(label.id, entry);
      addLabelToLayer(this.labelsBelowLayer, this.labelsAboveLayer, label, entry.display);
    }
    for (const [id, entry] of this.labelEntries) {
      if (activeLabelIds.has(id)) continue;
      this.disposeLabelEntry(entry);
      this.labelEntries.delete(id);
    }
    if (bentFallbackCount > 0) {
      warnings.push({
        message: `${bentFallbackCount} 个弯曲标签因 Canvas 能力或纹理预算限制回退为直线预览，原始 bend 数据未被修改`,
        messageKey: "viewport.canvas.warning.bent-labels",
        messageParams: { count: bentFallbackCount }
      });
    }
    return warnings;
  }

  private renderOverlays(
    patch: ViewportPatch,
    clip: ViewportBounds | null
  ): LocalizableMessage[] {
    this.renderOverlayBoundaries(patch);
    const resolved = clip
      ? this.overlayIndex.resolve(patch.areas, MAX_RENDERED_OVERLAY_MARKERS, clip, this.gameSceneRenderState?.plan.buildingPositions)
      : {
          markers: [],
          invalidCount: this.overlayIndex.invalidCount,
          limitedCount: 0
        };
    const activeKeys = new Set<string>();
    resolved.markers.forEach((marker, index) => {
      activeKeys.add(marker.key);
      const fingerprint = viewportOverlayFingerprint(marker);
      const existing = this.overlayEntries.get(marker.key);
      if (existing?.fingerprint === fingerprint) {
        existing.container.zIndex = marker.layerOrder * MAX_RENDERED_OVERLAY_MARKERS + index;
        existing.container.scale.set(marker.scaleWithWorld ? 1 : 1 / this.viewZoom);
        existing.position.x = marker.position.x;
        existing.position.y = marker.position.y;
        return;
      }
      if (existing) {
        this.overlayEntries.delete(marker.key);
        existing.container.removeFromParent();
        existing.container.destroy({ children: true });
      }
      const container = this.createOverlayMarker(marker);
      container.zIndex = marker.layerOrder * MAX_RENDERED_OVERLAY_MARKERS + index;
      this.overlayLayer.addChild(container);
      this.overlayEntries.set(marker.key, {
        fingerprint,
        container,
        position: { x: marker.position.x, y: marker.position.y },
        scaleWithWorld: marker.scaleWithWorld === true
      });
    });
    for (const [key, entry] of this.overlayEntries) {
      if (activeKeys.has(key)) continue;
      entry.container.removeFromParent();
      entry.container.destroy({ children: true });
      this.overlayEntries.delete(key);
    }
    this.overlayLayer.sortChildren();

    const imageKeys = new Set(this.overlays.flatMap(layer => (layer.markers ?? []).flatMap(marker =>
      marker.imageUrl ? [`${marker.imageUrl}:${marker.buildingLevel === undefined ? 'full' : 'building'}`] : [])));
    for (const [key, texture] of this.overlayImageTextures) if (!imageKeys.has(key)) {
      texture.destroy(true); this.overlayImageTextures.delete(key);
    }

    const warnings: LocalizableMessage[] = [];
    if (resolved.invalidCount > 0) {
      warnings.push({
        message: `已忽略 ${resolved.invalidCount} 个无效或重复的视口叠加 marker`,
        messageKey: "viewport.canvas.warning.overlay-invalid",
        messageParams: { count: resolved.invalidCount }
      });
    }
    if (this.overlayIndex.invalidAreaFillCount > 0) {
      warnings.push({
        message: `已忽略 ${this.overlayIndex.invalidAreaFillCount} 个无效或重复的视口地块填色`,
        messageKey: "viewport.canvas.warning.overlay-fill-invalid",
        messageParams: { count: this.overlayIndex.invalidAreaFillCount }
      });
    }
    if (this.overlayIndex.invalidBoundaryEdgeCount > 0) {
      warnings.push({
        message: `已忽略 ${this.overlayIndex.invalidBoundaryEdgeCount} 个无效或重复的阻断边界`,
        messageKey: "viewport.canvas.warning.overlay-boundary-invalid",
        messageParams: { count: this.overlayIndex.invalidBoundaryEdgeCount }
      });
    }
    if (resolved.limitedCount > 0) {
      warnings.push({
        message: `视口叠加 marker 超过 ${MAX_RENDERED_OVERLAY_MARKERS} 个，已省略 ${resolved.limitedCount} 个以维持交互性能`,
        messageKey: "viewport.canvas.warning.overlay-limit",
        messageParams: {
          count: resolved.limitedCount,
          limit: MAX_RENDERED_OVERLAY_MARKERS
        }
      });
    }
    return warnings;
  }

  private renderTaxIncome(
    patch: ViewportPatch,
    enabled: boolean,
    overrides: Readonly<Record<string, ViewportTaxIncomeOverride>>,
    clip: ViewportBounds | null,
    zoom = this.viewZoom
  ): void {
    if (!enabled || !clip) {
      this.clearTaxIncome();
      return;
    }

    const activeAreaIds = new Set<number>();
    for (const area of patch.areas.values()) {
      if (!boundsIntersect(areaWorldBounds(area), clip)) continue;
      const metrics = viewportTaxIncomeMetrics(area, zoom);
      if (!metrics.visible) continue;
      activeAreaIds.add(area.id);
      const income = resolveViewportTaxIncome(area, overrides[String(area.id)]);
      const existing = this.taxIncomeEntries.get(area.id);
      if (existing?.fingerprint === income.fingerprint) {
        existing.container.scale.set(metrics.worldScale);
        existing.position.x = income.position.x;
        existing.position.y = income.position.y;
        continue;
      }
      if (existing) {
        existing.container.removeFromParent();
        existing.container.destroy({ children: true });
      }
      const container = this.createTaxIncomeLabel(income, metrics.worldScale);
      this.taxIncomeLayer.addChild(container);
      this.taxIncomeEntries.set(area.id, {
        fingerprint: income.fingerprint,
        container,
        position: { ...income.position }
      });
    }

    for (const [areaId, entry] of this.taxIncomeEntries) {
      if (activeAreaIds.has(areaId)) continue;
      entry.container.removeFromParent();
      entry.container.destroy({ children: true });
      this.taxIncomeEntries.delete(areaId);
    }
  }

  private createTaxIncomeLabel(
    income: ResolvedViewportTaxIncome,
    worldScale: number
  ): Container {
    const container = new Container();
    container.eventMode = "none";
    container.position.set(income.position.x, income.position.y);
    container.scale.set(worldScale);
    const rows = [
      { text: `金钱  ${income.tax}`, color: 0xffd88a },
      { text: `工业  ${income.industry}`, color: 0xb8d8cf }
    ] as const;
    rows.forEach((row, index) => {
      const label = new Text({
        text: row.text,
        style: {
          fill: row.color,
          fontFamily: "ui-monospace, Segoe UI Variable, Microsoft YaHei UI, sans-serif",
          fontSize: VIEWPORT_TAX_INCOME_FONT_SIZE,
          fontWeight: "800",
          stroke: { color: 0x101820, width: 2 }
        }
      });
      const y = (index - 0.5) * VIEWPORT_TAX_INCOME_ROW_HEIGHT;
      label.anchor.set(0.5, 0.5);
      const textFitScale = Math.min(
        1,
        (VIEWPORT_TAX_INCOME_PANEL_WIDTH - VIEWPORT_TAX_INCOME_BOUNDARY_INSET * 2)
          / Math.max(1, label.width),
        (VIEWPORT_TAX_INCOME_ROW_HEIGHT - VIEWPORT_TAX_INCOME_BOUNDARY_INSET * 2)
          / Math.max(1, label.height)
      );
      label.scale.set(Math.max(0, textFitScale));
      label.position.set(0, y);
      label.roundPixels = true;
      container.addChild(label);
    });
    return container;
  }

  private renderOverlayBoundaries(patch: ViewportPatch): void {
    clearContainer(this.overlayBoundaryLayer);
    if (!this.overlayIndex.boundaryEdges.length) return;
    const edges = new Map(
      this.overlayIndex.boundaryEdges.map((edge) => [
        overlayBoundaryPairKey(edge.leftAreaId, edge.rightAreaId),
        edge
      ] as const)
    );
    const shadow = new Graphics();
    const foreground = new Graphics();
    let segmentCount = 0;
    for (const chunk of patch.chunks) {
      for (let y = 0; y < chunk.cellHeight; y += 1) {
        for (let x = 0; x < chunk.cellWidth; x += 1) {
          const areaId = chunk.areaIds[y * chunk.cellWidth + x];
          if (areaId === undefined || areaId < 0) continue;
          const right = this.adjacentChunkArea(chunk, x, y, 1, 0);
          if (right !== undefined && right >= 0 && edges.has(overlayBoundaryPairKey(areaId, right))) {
            const worldX = chunk.worldX + (x + 1) * patch.gridSize;
            const worldY = chunk.worldY + y * patch.gridSize;
            shadow.moveTo(worldX, worldY).lineTo(worldX, worldY + patch.gridSize);
            foreground.moveTo(worldX, worldY).lineTo(worldX, worldY + patch.gridSize);
            segmentCount += 1;
          }
          const down = this.adjacentChunkArea(chunk, x, y, 0, 1);
          if (down !== undefined && down >= 0 && edges.has(overlayBoundaryPairKey(areaId, down))) {
            const worldX = chunk.worldX + x * patch.gridSize;
            const worldY = chunk.worldY + (y + 1) * patch.gridSize;
            shadow.moveTo(worldX, worldY).lineTo(worldX + patch.gridSize, worldY);
            foreground.moveTo(worldX, worldY).lineTo(worldX + patch.gridSize, worldY);
            segmentCount += 1;
          }
        }
      }
    }
    if (!segmentCount) {
      shadow.destroy({ context: true });
      foreground.destroy({ context: true });
      return;
    }
    shadow.stroke({ color: 0x0d1014, alpha: 0.94, width: 6 / this.viewZoom });
    foreground.stroke({ color: 0xff4f32, alpha: 1, width: 3 / this.viewZoom });
    this.overlayBoundaryLayer.addChild(shadow, foreground);
  }

  private adjacentChunkArea(
    chunk: ViewportChunk,
    x: number,
    y: number,
    offsetX: 0 | 1,
    offsetY: 0 | 1
  ): number | undefined {
    let target = chunk;
    let targetX = x + offsetX;
    let targetY = y + offsetY;
    if (targetX >= chunk.cellWidth) {
      const next = this.chunkIndex.get(`${chunk.chunkX + 1}:${chunk.chunkY}`);
      if (!next) return undefined;
      target = next;
      targetX = 0;
    }
    if (targetY >= chunk.cellHeight) {
      const next = this.chunkIndex.get(`${chunk.chunkX}:${chunk.chunkY + 1}`);
      if (!next) return undefined;
      target = next;
      targetY = 0;
    }
    return target.areaIds[targetY * target.cellWidth + targetX];
  }

  private createOverlayMarker(marker: ResolvedViewportOverlayMarker): Container {
    const container = new Container();
    try {
      container.eventMode = "none";
      container.position.set(marker.position.x, marker.position.y);
      container.scale.set(marker.scaleWithWorld ? 1 : 1 / this.viewZoom);
      if (marker.imageUrl && marker.imageSource) {
        const content = new Container();
        content.rotation = marker.rotation ?? 0;
        content.alpha = marker.opacity ?? 1;
        const textureKey = `${marker.imageUrl}:${marker.buildingLevel === undefined ? 'full' : 'building'}`;
        let texture = this.overlayImageTextures.get(textureKey);
        if (!texture) {
          texture = Texture.from(marker.imageSource, true);
          if (marker.buildingLevel !== undefined) {
            const bounds = imageContentBounds(marker.imageSource);
            const original = texture;
            texture = new Texture({ source: original.source, frame: new Rectangle(bounds.x, bounds.y, bounds.width, bounds.height) });
            original.destroy(false);
          }
          texture.source.scaleMode = "linear";
          texture.source.autoGarbageCollect = false;
          this.initializeTexture(texture);
          this.overlayImageTextures.set(textureKey, texture);
        }
        const sprite = new Sprite({
          texture,
          roundPixels: false
        });
        const width = marker.width ?? 1;
        const height = marker.height ?? 1;
        sprite.anchor.set(0.5);
        sprite.setSize(width, height);
        content.addChild(sprite);
        if (marker.selected) {
          const handleSize = Math.min(
            Math.max(3, 7 / this.viewZoom),
            Math.max(3, Math.min(width, height) / 4)
          );
          const outline = new Graphics()
            .rect(-width / 2, -height / 2, width, height)
            .stroke({ color: 0xffd166, alpha: 1, width: Math.max(1, 2 / this.viewZoom) });
          for (const [x, y] of [
            [-width / 2, -height / 2],
            [width / 2, -height / 2],
            [width / 2, height / 2],
            [-width / 2, height / 2]
          ] as const) {
            outline
              .rect(x - handleSize / 2, y - handleSize / 2, handleSize, handleSize)
              .fill({ color: 0xfff7df, alpha: 1 })
              .stroke({ color: 0x7d2c34, alpha: 1, width: Math.max(0.75, 1 / this.viewZoom) });
          }
          content.addChild(outline);
        }
        container.addChild(content);
        return container;
      }
      const radius = marker.symbol || (marker.text && marker.text.length > 2) ? 11 : 9;
      const color = overlayToneColor(marker.tone);
      const graphics = new Graphics();
      container.addChild(graphics);
      if (marker.shape === "circle") {
        graphics
          .circle(0, 0, radius)
          .fill({ color, alpha: 0.96 })
          .stroke({ color: 0x0e1013, alpha: 0.92, width: 1.5 });
      } else if (marker.shape === "square") {
        graphics
          .roundRect(-radius, -radius, radius * 2, radius * 2, 3)
          .fill({ color, alpha: 0.96 })
          .stroke({ color: 0x0e1013, alpha: 0.92, width: 1.5 });
      } else if (marker.shape === "diamond") {
        graphics
          .poly([0, -radius, radius, 0, 0, radius, -radius, 0])
          .fill({ color, alpha: 0.96 })
          .stroke({ color: 0x0e1013, alpha: 0.92, width: 1.5 });
      } else {
        graphics
          .circle(0, 0, radius)
          .fill({ color: 0x17191d, alpha: 0.82 })
          .stroke({ color, alpha: 1, width: 2 });
      }
      if (marker.text) {
        const text = new Text({
          text: marker.text,
          style: {
            fill: 0xf5f5f7,
            fontFamily: "Segoe UI Variable, Inter, Microsoft YaHei UI, sans-serif",
            fontSize: marker.text.length > 2 ? 8 : 10,
            fontWeight: "700"
          }
        });
        text.anchor.set(0.5);
        container.addChild(text);
      }
      if (marker.symbol) drawOverlaySymbol(graphics, marker.symbol);
      return container;
    } catch (error) {
      container.destroy({ children: true });
      throw error;
    }
  }

  private refreshVirtualizedLayers(): void {
    const patch = this.patch;
    const options = this.renderOptions;
    const visuals = this.preparedVisuals;
    if (!patch || !options || !visuals) return;
    const detailed = visuals.detailMode !== "palette";

    clearContainer(this.boundaryLayer);
    const boundaryKeys = detailed
      ? this.renderBoundaries(patch, options, this.virtualizationWindow)
      : new Set<string>();
    this.boundaryTextureCache.prune(boundaryKeys);

    this.syncGameObjects(this.virtualizationWindow, this.viewZoom);

    clearContainer(this.anchorLayer);
    if (detailed && options.showAnchors) {
      this.renderAnchors(patch, this.virtualizationWindow);
    }

    this.labelWarnings = this.renderLabels(
      patch,
      (detailed || !!this.retainedBackgroundApplied) && options.showLabels,
      this.virtualizationWindow
    );
    this.overlayWarnings = this.renderOverlays(patch, this.virtualizationWindow);
    this.renderTaxIncome(
      patch,
      options.showTaxIncome === true,
      options.taxIncomeOverrides ?? {},
      this.virtualizationWindow
    );
  }

  private updateSpatialVisibility(
    clip: WorldBounds | null,
    zoom: number,
    zoomChanged: boolean
  ): void {
    const gameClip = clip ? expandBounds(clip, 96 / zoom) : null;
    for (const entry of this.gameSpriteEntries.values()) {
      setRenderable(
        entry.display,
        gameClip !== null && boundsIntersect(entry.bounds, gameClip)
      );
    }
    for (const entry of this.gameTextEntries.values()) {
      setRenderable(
        entry.display,
        gameClip !== null
          && (entry.bounds.bottom - entry.bounds.top) * zoom >= MIN_GAME_OBJECT_TEXT_SCREEN_HEIGHT
          && boundsIntersect(entry.bounds, gameClip)
      );
    }

    const labelClip = clip ? expandBounds(clip, 64 / zoom) : null;
    for (const entry of this.labelEntries.values()) {
      setRenderable(entry.display, labelClip !== null && boundsIntersect(entry.bounds, labelClip));
    }

    const overlayPadding = 256 / zoom;
    const overlayScale = 1 / zoom;
    for (const entry of this.overlayEntries.values()) {
      if (zoomChanged && !entry.scaleWithWorld) entry.container.scale.set(overlayScale);
      setRenderable(
        entry.container,
        clip !== null
          && entry.position.x >= clip.left - overlayPadding
          && entry.position.x <= clip.right + overlayPadding
          && entry.position.y >= clip.top - overlayPadding
          && entry.position.y <= clip.bottom + overlayPadding
      );
    }

    const taxIncomePadding = (
      Math.max(VIEWPORT_TAX_INCOME_PANEL_WIDTH, VIEWPORT_TAX_INCOME_PANEL_HEIGHT) / 2
      + 8
    ) / zoom;
    const patch = this.patch;
    for (const [areaId, entry] of this.taxIncomeEntries) {
      const area = patch?.areas.get(areaId);
      const metrics = area ? viewportTaxIncomeMetrics(area, zoom) : null;
      if (zoomChanged && metrics) entry.container.scale.set(metrics.worldScale);
      setRenderable(
        entry.container,
        metrics?.visible === true
          && clip !== null
          && entry.position.x >= clip.left - taxIncomePadding
          && entry.position.x <= clip.right + taxIncomePadding
          && entry.position.y >= clip.top - taxIncomePadding
          && entry.position.y <= clip.bottom + taxIncomePadding
      );
    }
  }

  private updateOverlaySource(overlays: readonly ViewportOverlayLayer[]): void {
    if (overlays === this.overlays) return;
    this.overlays = overlays;
    this.overlayIndex = new ViewportOverlayIndex(overlays);
    this.overlayGeneration += 1;
  }

  private renderResult(): ViewportRenderResult {
    const warnings = [...this.labelWarnings, ...this.overlayWarnings];
    if (this.retainedBackgroundApplied && this.renderOptions) {
      if (!this.renderOptions.showLabels && this.retainedBackgroundApplied.bakedLabelIds.length > 0) {
        warnings.push({
          message: "保留背景中的烘焙标签仍然可见；标签开关只能隐藏独立绘制的标签。",
          messageKey: "viewport.canvas.warning.retained-labels"
        });
      }
      if (!this.renderOptions.showBoundaries) {
        warnings.push({
          message: "边界开关不能移除保留背景中已有的边界像素。",
          messageKey: "viewport.canvas.warning.retained-boundaries"
        });
      }
    }
    return { warnings };
  }

  private renderHighlights(): void {
    const patch = this.patch;
    const areaIds = patch
      ? this.highlightedAreaIds.filter((areaId) => patch.areas.has(areaId))
      : [];
    this.areaIdPaletteLayer.setHighlights(areaIds, AREA_HIGHLIGHT_COLOR, 0.18);
  }

  private renderSelection(): void {
    this.areaIdPaletteLayer.setSelection(null);
    const patch = this.patch;
    if (this.selectedAreaId === null || !patch) return;
    const area = patch.areas.get(this.selectedAreaId);
    if (!area) return;
    this.areaIdPaletteLayer.setSelection(area.id, ACCENT_COLOR, SELECTION_ALPHA);
  }

  private areaAtCell(patch: ViewportPatch, gridX: number, gridY: number): number | undefined {
    if (
      gridX < 0 ||
      gridY < 0 ||
      gridX >= patch.mapWidth / patch.gridSize ||
      gridY >= patch.mapHeight / patch.gridSize
    ) {
      return undefined;
    }
    const worldX = gridX * patch.gridSize;
    const worldY = gridY * patch.gridSize;
    const chunkX = Math.floor(worldX / patch.chunkSize);
    const chunkY = Math.floor(worldY / patch.chunkSize);
    const chunk = this.chunkIndex.get(`${chunkX}:${chunkY}`);
    if (!chunk) return undefined;
    const localX = Math.floor((worldX - chunk.worldX) / patch.gridSize);
    const localY = Math.floor((worldY - chunk.worldY) / patch.gridSize);
    return chunk.areaIds[localY * chunk.cellWidth + localX];
  }

  private clearPatchLayers(): void {
    this.passageMeshPatch = null;
    this.passageMeshVisuals = null;
    this.clearBackgroundLayers();
    this.areaIdPaletteLayer.clearMeshes();
    this.passageIdPaletteLayer.clearMeshes();
    clearContainer(this.passageLayer);
    clearContainer(this.passageArrowLayer);
    this.closedAreaIdPaletteLayer.clearMeshes();
    this.seaAreaIdPaletteLayer.clearMeshes();
    clearContainer(this.seaAreaLayer);
    clearContainer(this.closedAreaLayer);
    clearContainer(this.areaLayer);
    clearContainer(this.boundaryLayer);
    this.clearGameObjects();
    clearContainer(this.anchorLayer);
    this.areaIdPaletteLayer.setHighlights([], AREA_HIGHLIGHT_COLOR, 0.18);
    this.areaIdPaletteLayer.setSelection(null);
  }

  private clearBackgroundLayers(): void {
    this.retainedBackgroundApplied = null;
    this.viewCoverageCache = null;
    clearContainer(this.backgroundLayer);
    this.clearBackgroundDetailTextures();
  }

  private clearBackgroundDetailTextures(): void {
    this.preparedBackgroundTileKeys.clear();
    clearContainer(this.backgroundDetailLayer);
    this.backgroundDetailLayer.visible = false;
    for (const texture of this.activeMapFrameTextures.splice(0)) texture.destroy(false);
  }

  private clearGameObjects(): void {
    this.gameSpriteEntries.clear();
    this.gameTextEntries.clear();
    this.gameSceneRenderState = null;
    clearContainer(this.gameObjectLayer);
    this.gameObjectFrameTextureCache.retain(new Set());
    this.clearFogOfWar();
  }

  private clearFogOfWar(): void {
    this.fogIdPaletteLayer.clearMeshes();
    clearContainer(this.fogLayer);
    this.fogLayer.visible = false;
  }

  private clearLabels(): void {
    for (const entry of this.labelEntries.values()) {
      this.disposeLabelEntry(entry);
    }
    this.labelEntries.clear();
  }

  private disposeLabelEntry(entry: LabelRenderEntry): void {
    entry.display.removeFromParent();
    entry.display.destroy();
    entry.texture?.destroy(true);
  }

  private clearOverlayMarkers(): void {
    clearContainer(this.overlayBoundaryLayer);
    for (const entry of this.overlayEntries.values()) {
      entry.container.removeFromParent();
      entry.container.destroy({ children: true });
    }
    this.overlayEntries.clear();
  }

  private clearOverlayImageTextures(): void {
    for (const texture of this.overlayImageTextures.values()) texture.destroy(true);
    this.overlayImageTextures.clear();
  }

  private clearTaxIncome(): void {
    for (const entry of this.taxIncomeEntries.values()) {
      entry.container.removeFromParent();
      entry.container.destroy({ children: true });
    }
    this.taxIncomeEntries.clear();
  }
}

let labelMeasurementContext: CanvasRenderingContext2D | null | undefined;

function labelNeedsBentGeometry(label: ViewportLabel): boolean {
  return label.visible && Math.abs(label.bend) >= 0.001 && Array.from(label.text).length >= 2;
}

function getBentLabelPlan(
  label: ViewportLabel,
  cache: Map<string, BentLabelRasterPlan | null>
): BentLabelRasterPlan | null {
  if (cache.has(label.id)) return cache.get(label.id) ?? null;
  const plan = prepareBentLabelPlan(label);
  cache.set(label.id, plan);
  return plan;
}

function prepareBentLabelPlan(label: ViewportLabel): BentLabelRasterPlan | null {
  const context = getLabelMeasurementContext();
  if (!context) return null;
  context.font = `600 ${label.fontSize}px ${label.fontFamily}`;
  const measuredGlyphs = Array.from(label.text).map((text) => ({
    text,
    width: context.measureText(text).width
  }));
  if (measuredGlyphs.some((glyph) => !Number.isFinite(glyph.width) || glyph.width < 0)) {
    return null;
  }
  const totalWidth = measuredGlyphs.reduce((sum, glyph) => sum + glyph.width, 0);
  if (!Number.isFinite(totalWidth) || totalWidth <= 0) return null;

  const start =
    label.align === "left" ? 0 : label.align === "right" ? -totalWidth : -totalWidth / 2;
  const halfWidth = Math.max(1, totalWidth / 2);
  const height = label.bend * label.fontSize * 1.5;
  const glyphPadding = Math.max(2, label.strokeWidth + 2);
  const glyphHalfHeight = label.fontSize * 0.72 + glyphPadding;
  const glyphs: BentLabelGlyph[] = [];
  let cursor = start;
  let minX = Number.POSITIVE_INFINITY;
  let minY = Number.POSITIVE_INFINITY;
  let maxX = Number.NEGATIVE_INFINITY;
  let maxY = Number.NEGATIVE_INFINITY;
  for (const glyph of measuredGlyphs) {
    const x = cursor + glyph.width / 2;
    const normalized = Math.max(-1, Math.min(1, (x - start - halfWidth) / halfWidth));
    const y = -height * (1 - normalized * normalized);
    const rotation = Math.atan((2 * height * normalized) / halfWidth);
    const glyphHalfWidth = glyph.width / 2 + glyphPadding;
    const cosine = Math.abs(Math.cos(rotation));
    const sine = Math.abs(Math.sin(rotation));
    const rotatedHalfWidth = cosine * glyphHalfWidth + sine * glyphHalfHeight;
    const rotatedHalfHeight = sine * glyphHalfWidth + cosine * glyphHalfHeight;
    minX = Math.min(minX, x - rotatedHalfWidth);
    minY = Math.min(minY, y - rotatedHalfHeight);
    maxX = Math.max(maxX, x + rotatedHalfWidth);
    maxY = Math.max(maxY, y + rotatedHalfHeight);
    glyphs.push({ text: glyph.text, x, y, rotation });
    cursor += glyph.width;
  }

  const worldWidth = Math.max(1, maxX - minX);
  const worldHeight = Math.max(1, maxY - minY);
  const rasterScale = Math.min(
    BENT_LABEL_RASTER_SCALE,
    (MAX_BENT_LABEL_TEXTURE_DIMENSION - 1) / worldWidth,
    (MAX_BENT_LABEL_TEXTURE_DIMENSION - 1) / worldHeight,
    Math.sqrt(
      (MAX_BENT_LABEL_TEXTURE_PIXELS - MAX_BENT_LABEL_TEXTURE_DIMENSION * 2) /
        (worldWidth * worldHeight)
    )
  );
  if (!Number.isFinite(rasterScale) || rasterScale <= 0) return null;
  const pixelWidth = Math.max(1, Math.ceil(worldWidth * rasterScale));
  const pixelHeight = Math.max(1, Math.ceil(worldHeight * rasterScale));
  const texturePixels = pixelWidth * pixelHeight;
  if (
    pixelWidth > MAX_BENT_LABEL_TEXTURE_DIMENSION ||
    pixelHeight > MAX_BENT_LABEL_TEXTURE_DIMENSION ||
    texturePixels > MAX_BENT_LABEL_TEXTURE_PIXELS
  ) {
    return null;
  }
  return {
    glyphs,
    minX,
    minY,
    pixelWidth,
    pixelHeight,
    rasterScale,
    textureBytes: texturePixels * 4
  };
}

function getLabelMeasurementContext(): CanvasRenderingContext2D | null {
  if (labelMeasurementContext !== undefined) return labelMeasurementContext;
  if (typeof document === "undefined") {
    labelMeasurementContext = null;
    return null;
  }
  try {
    const canvas = document.createElement("canvas");
    labelMeasurementContext = canvas.getContext("2d", { alpha: true });
  } catch {
    labelMeasurementContext = null;
  }
  return labelMeasurementContext;
}

function createStraightLabelEntry(
  label: ViewportLabel,
  fingerprint: string,
  mode: LabelRenderMode = "straight",
  requiredTextureBytes: number | null = null
): LabelRenderEntry {
  const text = new Text({
    text: label.text,
    style: {
      fill: packedRgbaToHex(label.rgba),
      fontFamily: label.fontFamily,
      fontSize: label.fontSize,
      fontWeight: "600",
      ...(label.strokeWidth > 0
        ? {
            stroke: {
              color: packedRgbaToHex(label.strokeRgba),
              width: label.strokeWidth
            }
          }
        : {})
    }
  });
  text.anchor.set(label.align === "left" ? 0 : label.align === "center" ? 0.5 : 1, 0.5);
  applyLabelTransform(text, label, 1, label.opacity * ((label.rgba & 0xff) / 255));
  return {
    fingerprint,
    display: text,
    bounds: labelWorldBounds(label),
    textureBytes: 0,
    requiredTextureBytes,
    mode
  };
}

function createBentLabelEntry(
  label: ViewportLabel,
  fingerprint: string,
  plan: BentLabelRasterPlan
): LabelRenderEntry | null {
  if (typeof document === "undefined") return null;
  const canvas = document.createElement("canvas");
  canvas.width = plan.pixelWidth;
  canvas.height = plan.pixelHeight;
  let texture: Texture | undefined;
  try {
    const context = canvas.getContext("2d", { alpha: true });
    if (!context) return null;
    context.setTransform(
      plan.rasterScale,
      0,
      0,
      plan.rasterScale,
      -plan.minX * plan.rasterScale,
      -plan.minY * plan.rasterScale
    );
    context.font = `600 ${label.fontSize}px ${label.fontFamily}`;
    context.textAlign = "center";
    context.textBaseline = "middle";
    context.lineJoin = "round";
    context.fillStyle = packedRgbaToCss(label.rgba);
    context.strokeStyle = packedRgbaToCss(label.strokeRgba);
    context.lineWidth = label.strokeWidth * 2;
    for (const glyph of plan.glyphs) {
      context.save();
      context.translate(glyph.x, glyph.y);
      context.rotate(glyph.rotation);
      if (label.strokeWidth > 0) context.strokeText(glyph.text, 0, 0);
      context.fillText(glyph.text, 0, 0);
      context.restore();
    }

    texture = Texture.from(canvas, true);
    texture.source.scaleMode = "linear";
    const sprite = new Sprite({ texture });
    sprite.anchor.set(
      (-plan.minX * plan.rasterScale) / plan.pixelWidth,
      (-plan.minY * plan.rasterScale) / plan.pixelHeight
    );
    applyLabelTransform(sprite, label, 1 / plan.rasterScale, label.opacity);
    return {
      fingerprint,
      display: sprite,
      bounds: labelWorldBounds(label),
      texture,
      textureBytes: plan.textureBytes,
      requiredTextureBytes: plan.textureBytes,
      mode: "bent"
    };
  } catch {
    texture?.destroy(true);
    return null;
  }
}

function applyLabelTransform(
  display: LabelDisplay,
  label: ViewportLabel,
  baseScale: number,
  alpha: number
): void {
  display.position.set(label.position.x, label.position.y);
  display.rotation = degreesToRadians(label.rotation);
  display.scale.set(baseScale * label.scaleX, baseScale * label.scaleY);
  display.skew.set(degreesToRadians(label.skewX), degreesToRadians(label.skewY));
  display.alpha = alpha;
  display.visible = label.visible;
}

function addLabelToLayer(
  belowLayer: Container,
  aboveLayer: Container,
  label: ViewportLabel,
  display: LabelDisplay
): void {
  const layer = label.boundaryPlacement === "below" ? belowLayer : aboveLayer;
  layer.addChild(display);
}

function overlayToneColor(tone: ViewportOverlayTone): number {
  if (tone === "crimson") return 0xb7344f;
  if (tone === "brass") return 0x5967c9;
  return 0x087c98;
}

function drawOverlaySymbol(graphics: Graphics, symbol: ViewportOverlaySymbol): void {
  const color = 0xf8f4e8;
  if (symbol === "peace") {
    graphics.roundRect(-6, -1.4, 12, 2.8, 1.4).fill({ color, alpha: 1 });
    return;
  }
  if (symbol === "war") {
    graphics
      .moveTo(-5.8, -6)
      .lineTo(5.8, 6)
      .moveTo(5.8, -6)
      .lineTo(-5.8, 6)
      .moveTo(-4.8, 2.8)
      .lineTo(-2.6, 5)
      .moveTo(4.8, 2.8)
      .lineTo(2.6, 5)
      .stroke({ color, alpha: 1, width: 1.8, cap: "round" });
    return;
  }
  if (symbol === "pin") {
    graphics
      .circle(0, -2.4, 3.2)
      .stroke({ color, alpha: 1, width: 1.7 })
      .circle(0, -2.4, 0.9)
      .fill({ color, alpha: 1 })
      .moveTo(-2.2, 0)
      .lineTo(0, 5.8)
      .lineTo(2.2, 0)
      .stroke({ color, alpha: 1, width: 1.7, cap: "round" });
    return;
  }
  graphics
    .poly([-7, -2, -3.8, -5, -0.8, -2.8, 1.3, -4.1, 7, 0.6, 4.1, 4.4, 1.7, 2.8, -0.3, 4.8, -7, 0.4])
    .fill({ color, alpha: 1 })
    .moveTo(-1.7, -1.4)
    .lineTo(3.5, 2.9)
    .moveTo(-3.2, 0)
    .lineTo(1.5, 3.9)
    .stroke({ color: 0x30343a, alpha: 0.72, width: 1, cap: "round" });
}

function overlayBoundaryPairKey(left: number, right: number): string {
  return left < right ? `${left}:${right}` : `${right}:${left}`;
}

function createTileCanvas(chunk: ViewportChunk, scale: number): HTMLCanvasElement {
  const canvas = document.createElement("canvas");
  canvas.width = Math.max(1, Math.ceil(chunk.worldWidth * scale));
  canvas.height = Math.max(1, Math.ceil(chunk.worldHeight * scale));
  return canvas;
}

function tileTextureBytes(chunk: ViewportChunk, scale: number): number {
  return Math.max(1, Math.ceil(chunk.worldWidth * scale))
    * Math.max(1, Math.ceil(chunk.worldHeight * scale))
    * 4;
}

function textureScale(zoom: number): number {
  if (zoom >= 0.75) return 1;
  if (zoom >= 0.35) return 0.5;
  if (zoom >= 0.15) return 0.25;
  return 0.125;
}

function visibleMapClip(
  patch: ViewportPatch,
  viewportWidth: number,
  viewportHeight: number,
  centerX: number,
  centerY: number,
  zoom: number
): { left: number; top: number; right: number; bottom: number } | null {
  const halfWidth = viewportWidth / (2 * zoom);
  const halfHeight = viewportHeight / (2 * zoom);
  const clip = {
    left: Math.max(0, centerX - halfWidth),
    top: Math.max(0, centerY - halfHeight),
    right: Math.min(patch.mapWidth, centerX + halfWidth),
    bottom: Math.min(patch.mapHeight, centerY + halfHeight)
  };
  return clip.left < clip.right && clip.top < clip.bottom ? clip : null;
}

function chunkWorldBounds(chunk: ViewportChunk): WorldBounds {
  return {
    left: chunk.worldX,
    top: chunk.worldY,
    right: chunk.worldX + chunk.worldWidth,
    bottom: chunk.worldY + chunk.worldHeight
  };
}

function areaWorldBounds(area: ViewportArea): WorldBounds {
  return {
    left: area.bounds.x,
    top: area.bounds.y,
    right: area.bounds.x + area.bounds.width,
    bottom: area.bounds.y + area.bounds.height
  };
}

function expandVisibleMapClip(
  clip: WorldBounds,
  patch: ViewportPatch,
  factor: number
): WorldBounds {
  const centerX = (clip.left + clip.right) / 2;
  const centerY = (clip.top + clip.bottom) / 2;
  const halfWidth = (clip.right - clip.left) * factor / 2;
  const halfHeight = (clip.bottom - clip.top) * factor / 2;
  return {
    left: Math.max(0, centerX - halfWidth),
    top: Math.max(0, centerY - halfHeight),
    right: Math.min(patch.mapWidth, centerX + halfWidth),
    bottom: Math.min(patch.mapHeight, centerY + halfHeight)
  };
}

function spriteWorldBounds(
  x: number,
  y: number,
  pivotX: number,
  pivotY: number,
  width: number,
  height: number,
  scaleX: number,
  scaleY: number
): WorldBounds {
  const x0 = x - pivotX * scaleX;
  const x1 = x + (width - pivotX) * scaleX;
  const y0 = y - pivotY * scaleY;
  const y1 = y + (height - pivotY) * scaleY;
  return {
    left: Math.min(x0, x1),
    top: Math.min(y0, y1),
    right: Math.max(x0, x1),
    bottom: Math.max(y0, y1)
  };
}

function gameTextWorldBounds(command: GameTextCommand): WorldBounds {
  const characterCount = Math.max(1, Array.from(command.text).length);
  const halfWidth = command.fontSize * (characterCount * 0.45 + 0.75);
  const halfHeight = command.fontSize;
  const x = command.position.x + command.offsetX;
  const y = command.position.y + command.offsetY;
  return {
    left: x - halfWidth,
    top: y - halfHeight,
    right: x + halfWidth,
    bottom: y + halfHeight
  };
}

function labelWorldBounds(label: ViewportLabel): WorldBounds {
  const characterCount = Math.max(1, Array.from(label.text).length);
  const scale = Math.max(1, Math.abs(label.scaleX), Math.abs(label.scaleY));
  const skewExpansion = Math.min(
    2,
    (Math.abs(label.skewX) + Math.abs(label.skewY)) / 45
  );
  const horizontalSpan = label.fontSize * (characterCount * 0.72 + 1) * scale;
  const verticalSpan = label.fontSize
    * (2 + Math.abs(label.bend) * 1.5 + skewExpansion)
    * scale;
  const radius = Math.hypot(horizontalSpan, verticalSpan)
    + Math.max(2, label.strokeWidth * 2);
  return {
    left: label.position.x - radius,
    top: label.position.y - radius,
    right: label.position.x + radius,
    bottom: label.position.y + radius
  };
}

function expandBounds(bounds: WorldBounds, padding: number): WorldBounds {
  return {
    left: bounds.left - padding,
    top: bounds.top - padding,
    right: bounds.right + padding,
    bottom: bounds.bottom + padding
  };
}

function boundsIntersect(left: WorldBounds, right: WorldBounds): boolean {
  return left.left < right.right
    && left.right > right.left
    && left.top < right.bottom
    && left.bottom > right.top;
}

function setRenderable(display: { renderable: boolean }, renderable: boolean): void {
  if (display.renderable !== renderable) display.renderable = renderable;
}

function rasterPlanCoversAtScale(
  plan: {
    left: number;
    top: number;
    right: number;
    bottom: number;
    pixelWidth: number;
    pixelHeight: number;
  } | null,
  clip: { left: number; top: number; right: number; bottom: number },
  requiredScale: number
): boolean {
  if (!plan) return false;
  if (
    plan.left > clip.left + 0.001
    || plan.top > clip.top + 0.001
    || plan.right < clip.right - 0.001
    || plan.bottom < clip.bottom - 0.001
  ) return false;
  const scaleX = plan.pixelWidth / Math.max(0.000_001, plan.right - plan.left);
  const scaleY = plan.pixelHeight / Math.max(0.000_001, plan.bottom - plan.top);
  return Math.min(scaleX, scaleY) + 0.000_001 >= requiredScale;
}

function boundsCover(
  bounds: { left: number; top: number; right: number; bottom: number } | null,
  clip: { left: number; top: number; right: number; bottom: number }
): boolean {
  return Boolean(
    bounds
    && bounds.left <= clip.left + 0.001
    && bounds.top <= clip.top + 0.001
    && bounds.right >= clip.right - 0.001
    && bounds.bottom >= clip.bottom - 0.001
  );
}

function backgroundTileKey(tile: {
  assetKey: string;
  x: number;
  y: number;
  width: number;
  height: number;
  textureX: number;
  textureY: number;
}): string {
  return [
    tile.assetKey,
    tile.x,
    tile.y,
    tile.width,
    tile.height,
    tile.textureX,
    tile.textureY
  ].join(":");
}

function sameStringMap(
  left: ReadonlyMap<string, string>,
  right: ReadonlyMap<string, string>
): boolean {
  if (left.size !== right.size) return false;
  for (const [key, value] of left) {
    if (right.get(key) !== value) return false;
  }
  return true;
}

function sameBounds(left: WorldBounds, right: WorldBounds): boolean {
  return left.left === right.left && left.top === right.top
    && left.right === right.right && left.bottom === right.bottom;
}

function sameNumbers(left: readonly number[], right: readonly number[]): boolean {
  return left.length === right.length && left.every((value, index) => value === right[index]);
}

function rectanglesIntersect(
  bounds: { x: number; y: number; width: number; height: number },
  clip: { left: number; top: number; right: number; bottom: number }
): boolean {
  return bounds.x < clip.right
    && bounds.x + bounds.width > clip.left
    && bounds.y < clip.bottom
    && bounds.y + bounds.height > clip.top;
}

function clearContainer(container: Container): void {
  for (const child of container.removeChildren()) {
    if (child instanceof Graphics) child.destroy({ context: true });
    else child.destroy();
  }
}

function degreesToRadians(value: number): number {
  return (value * Math.PI) / 180;
}

function gameObjectFrameTextureKey(
  atlasTextureId: number,
  x: number,
  y: number,
  width: number,
  height: number
): string {
  
  
  return `${atlasTextureId}:${x}:${y}:${width}:${height}`;
}

function rendererMaxTextureDimension(application: Application): number {
  const renderer = application.renderer as typeof application.renderer & {
    readonly gl?: WebGLRenderingContext | WebGL2RenderingContext;
  };
  const gl = renderer.gl;
  if (!gl) return 4_096;
  const value = Number(gl.getParameter(gl.MAX_TEXTURE_SIZE));
  return Number.isFinite(value) && value > 0 ? Math.floor(value) : 4_096;
}

function isMemoryConstrainedDevice(): boolean {
  if (typeof navigator === "undefined") return false;
  const deviceMemory = (navigator as Navigator & { deviceMemory?: number }).deviceMemory;
  if (typeof deviceMemory === "number" && deviceMemory <= 4) return true;
  return typeof window !== "undefined"
    && window.matchMedia("(pointer: coarse)").matches
    && window.matchMedia("(max-width: 900px)").matches;
}
