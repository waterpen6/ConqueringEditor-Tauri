import { BufferImageSource, Texture } from "pixi.js";
import {
  COUNTRY_ATLAS_MAX_DECODED_BYTES,
  inspectRasterImage,
  queryCountryVisualAtlasTexture,
  queryMapVisualAreaMask,
  queryMapVisualAsset,
  queryMapVisualManifest
} from "../services/tauri-client";
import type {
  CanonicalCountryVisualAtlas,
  CountryVisualAtlasTexturePayload,
  MapVisualAreaFrame,
  MapVisualBackgroundTile,
  MapVisualManifest,
  MapVisualOverview
} from "../types/contracts";
import { ChunkTextureCache } from "./chunk-texture-cache";
import { cachedVisualSource } from "./map-visual-source-cache";
import { recordMapLoadBenchmarkStage } from "../services/map-load-benchmark";
import { applyClosedLandMaterial } from "./closed-land-material";
import { alignAreaIdTextureRows } from "./area-id-texture";
import type { ViewportArea } from "../services/viewport-patch";
import { MAX_MAP_TEXTURE_CACHE_BYTES, mapTextureRetentionBytes } from "../performance/resource-policy-model";

const MAP_TEXTURE_CONCURRENCY = 2;
const MAP_BACKGROUND_TEXTURE_CONCURRENCY = 4;
const MAP_OVERVIEW_CONCURRENCY = 8;
const MAP_TEXTURE_CACHE_ENTRIES = 20;
const MAP_TEXTURE_CACHE_BYTES = 48 * 1024 * 1024;
const MAP_TEXTURE_MAX_DECODED_BYTES = 24 * 1024 * 1024;
const MAP_TEXTURE_MAX_ADAPTIVE_DECODED_BYTES = 64 * 1024 * 1024;
function readVisualAsset(request: PrepareMapVisualResourcesRequest, assetKey: string): Promise<ArrayBuffer> {
  const read = () => queryMapVisualAsset(request.queryRevision, { importId: request.importId, mapId: request.mapId, assetKey });
  return assetKey.endsWith("/minimap-overview.webp")
    ? cachedVisualSource(JSON.stringify([mapVisualCacheScope(request.importId, request.mapId,
      request.geometryRevision ?? request.dataRevision, request.visualRevision), assetKey]), read)
    : read();
}


const ATLAS_TEXTURE_CACHE_BYTES = 48 * 1024 * 1024;
const ATLAS_TEXTURE_ACTIVE_BYTES = COUNTRY_ATLAS_MAX_DECODED_BYTES * 2;
export const MAP_NATIVE_BACKGROUND_ASSET_LIMIT = 16;
export const MAP_BACKGROUND_DETAIL_PREFETCH_SCALE = 2.4;
export const MAP_BACKGROUND_INTERACTION_PREFETCH_SCALE = 3.2;
const MAP_NATIVE_ACTIVE_ASSETS = 18;
const MAP_NATIVE_MIN_ZOOM = 0.08;
const MAP_NATIVE_TARGET_CELL_SCREEN_SIZE = 1.8;
const MAP_OVERVIEW_MAX_DIMENSION = 3_072;
const MAP_OVERVIEW_MAX_PIXELS = 6_291_456;
const MAP_FOCUS_MAX_PIXELS = 6_291_456;
const MAP_FOCUS_PADDING_SEARCH_STEPS = 12;
const MAP_AREA_MASK_REGION_MAX_BYTES = 16 * 1024 * 1024;
const MAP_AREA_MASK_REGION_ALIGNMENT = 512;
const MAP_AREA_MASK_REGION_PADDING = 512;
const MAP_TEXTURE_UPLOAD_FRAME_BUDGET_MS = 3;
const MAP_TEXTURE_UPLOAD_FRAME_RESET_MS = 8;

type DecodedResource = ImageBitmap | HTMLImageElement | HTMLCanvasElement;

class MapTextureBudgetExceeded extends Error {
  constructor() {
    super("Map texture working set requires a bounded composite");
    this.name = "MapTextureBudgetExceeded";
  }
}

interface DecodedTexture {
  readonly texture: Texture;
  resource: DecodedResource | null;
  readonly bytes: number;
  readonly releaseResource?: () => void;
}

interface DecodedImage {
  readonly resource: ImageBitmap | HTMLImageElement;
  readonly bytes: number;
  references: number;
}

export type MapVisualAreaMaskEncoding = "id12-coverage4" | "id16-opaque";

export interface MapVisualAreaMaskTile extends MapVisualRasterPlan {
  readonly key: string;
}

interface DecodedAreaMask {
  readonly encoding: MapVisualAreaMaskEncoding;
  readonly region: MapVisualAreaMaskRegionPlan;
  readonly tiles: readonly MapVisualAreaMaskTile[];
  readonly textures: ReadonlyMap<string, Texture>;
  readonly bytes: number;
}

export interface MapVisualAreaFrameRef extends MapVisualAreaFrame {
  readonly assetKey: string;
}

export interface MapVisualRasterPlan {
  readonly left: number;
  readonly top: number;
  readonly right: number;
  readonly bottom: number;
  readonly pixelWidth: number;
  readonly pixelHeight: number;
}

interface MapVisualAreaMaskRegionPlan extends MapVisualRasterPlan {
  readonly sampleStep: number;
}

export interface MapVisualBackgroundComposite extends MapVisualRasterPlan {
  readonly assetKey: string;
}

interface MapCompositeTile extends MapVisualBackgroundTile {
  readonly textureWidth?: number;
  readonly textureHeight?: number;
}

export interface PreparedMapVisualResources {
  readonly cacheScope: string;
  readonly manifest: MapVisualManifest;
  readonly backgroundTiles: readonly MapVisualBackgroundTile[];
  readonly presentBackgroundTiles: boolean;
  readonly backgroundOverview: MapVisualBackgroundComposite | null;
  readonly backgroundComposite: MapVisualBackgroundComposite | null;
  readonly areaTextureComposite: MapVisualBackgroundComposite | null;
  readonly areaTextureOverview: MapVisualBackgroundComposite | null;
  readonly areaMaskCacheKey: string | null;
  readonly areaMaskRegion: MapVisualRasterPlan | null;
  readonly areaMaskEncoding?: MapVisualAreaMaskEncoding;
  readonly areaMaskTiles: readonly MapVisualAreaMaskTile[];
  readonly areaMaskOverview?: { readonly cacheKey: string; readonly region: MapVisualRasterPlan; readonly tiles: readonly MapVisualAreaMaskTile[] } | null;
  readonly areaFrames: ReadonlyMap<number, MapVisualAreaFrameRef>;
  readonly detailMode: "native" | "hybrid" | "palette";
  readonly activeMapAssetKeys: ReadonlySet<string>;
  readonly atlasFingerprints: ReadonlyMap<string, string>;
}

export interface PrepareMapVisualResourcesRequest {
  readonly importId: string;
  readonly mapId: number;
  readonly queryRevision: number;
  readonly dataRevision: number;
  readonly geometryRevision?: number;
  readonly visualRevision: number;
  readonly mapWidth: number;
  readonly mapHeight: number;
  readonly gridSize: number;
  readonly maxTextureDimension: number;
  readonly renderResolution: number;
  readonly zoom: number;
  readonly clip: { left: number; top: number; right: number; bottom: number };
  readonly viewportClip: { left: number; top: number; right: number; bottom: number };
  readonly prefetchBackgroundDetail?: boolean;
  readonly performanceTextureBudgetBytes?: number;
  readonly backgroundDetailClip?: { left: number; top: number; right: number; bottom: number };
  readonly backgroundDetailScale?: number;
  readonly atlases?: readonly CanonicalCountryVisualAtlas[];
  readonly areas?: ReadonlyMap<number, ViewportArea>;
  readonly initializeTexture?: (texture: Texture) => void;
  readonly signal?: AbortSignal;
}

export class MapVisualTextureStore {
  private performanceMode = false;
  private textureBudgetCeiling = MAP_TEXTURE_CACHE_BYTES;
  private idleReleaseTimer: ReturnType<typeof setTimeout> | null = null;
  private readonly mapTextureLimits = { maxEntries: MAP_TEXTURE_CACHE_ENTRIES, maxBytes: MAP_TEXTURE_CACHE_BYTES };
  private readonly backgroundImageLimits = { maxEntries: 1, maxBytes: MAP_TEXTURE_MAX_DECODED_BYTES };
  private readonly backgroundImages = new ChunkTextureCache<DecodedImage>(
    this.backgroundImageLimits, releaseDecodedImage
  );
  private readonly pendingBackgroundImages = new Map<string, Promise<DecodedImage>>();
  private readonly backgroundImageUsers = new Map<string, number>();
  private readonly mapTextures = new ChunkTextureCache<DecodedTexture>(
    this.mapTextureLimits,
    disposeDecodedTexture
  );
  private readonly atlasTextures = new ChunkTextureCache<DecodedTexture>(
    { maxEntries: 2, maxBytes: ATLAS_TEXTURE_CACHE_BYTES },
    disposeDecodedTexture
  );
  private readonly areaMaskLimits = { maxEntries: 4, maxBytes: MAP_AREA_MASK_REGION_MAX_BYTES * 3 };
  private readonly areaMasks = new ChunkTextureCache<DecodedAreaMask>(
    this.areaMaskLimits,
    disposeAreaMask
  );
  private readonly pendingMapTextures = new Map<string, Promise<DecodedTexture>>();
  private readonly sourceTextureBytes = new Map<string, number>();
  private readonly pendingAtlasTextures = new Map<string, Promise<DecodedTexture>>();
  private readonly pendingAreaMasks = new Map<string, Promise<DecodedAreaMask>>();
  private scope = "";
  private generation = 0;
  private manifest: MapVisualManifest | null = null;
  private manifestPromise: Promise<MapVisualManifest> | null = null;
  private areaFrames = new Map<number, MapVisualAreaFrameRef>();
  private committedScope: string | null = null;
  private committedMapTextureKeys = new Set<string>();
  private preparingMapTextureKeys = new Set<string>();
  private committedMapAssetKeys = new Set<string>();
  private committedAtlasTextureKeys = new Set<string>();
  private committedAreaMaskKey: string | null = null;
  private committedAreaMaskOverviewKey: string | null = null;
  private preparingAreaMaskKeys = new Set<string>();
  private committedAreaMaskRegion: MapVisualAreaMaskRegionPlan | null = null;
  private committedBackgroundComposite: MapVisualBackgroundComposite | null = null;
  private disposed = false;

  async preload(request: PrepareMapVisualResourcesRequest): Promise<void> {
    this.assertActive();
    assertRequestActive(request);
    this.cancelIdleRelease();
    const scope = mapVisualCacheScope(request.importId, request.mapId,
      request.geometryRevision ?? request.dataRevision, request.visualRevision);
    if (scope !== this.scope) this.resetScope(scope);
    const generation = this.generation;
    const atlases = collectAtlasRequests(request.atlases ?? []);
    let bytes = 0;
    const results = await Promise.allSettled([
      this.loadManifest(request, generation),
      runWithConcurrency([...atlases.values()], 2, async ({ atlas, fingerprint }) => {
        assertRequestActive(request);
        const decoded = await this.loadAtlasTexture(request.queryRevision, atlas, fingerprint, generation);
        assertRequestActive(request);
        bytes += decoded.bytes;
        if (bytes > ATLAS_TEXTURE_ACTIVE_BYTES) throw new Error("当前地图对象 Atlas 解码内存超过渲染安全上限");
      })
    ]);
    try {
      const failed = results.find((result): result is PromiseRejectedResult => result.status === "rejected");
      if (failed) throw failed.reason;
      assertRequestActive(request);
      if (generation !== this.generation) throw new Error("地图视觉资源请求已失效");
    } catch (error) {
      if (generation === this.generation && !this.disposed) this.rollback();
      throw error;
    }
  }

  async prepare(request: PrepareMapVisualResourcesRequest): Promise<PreparedMapVisualResources> {
    try {
      return await this.prepareResources(request, true);
    } catch (error) {
      if (!(error instanceof MapTextureBudgetExceeded)) throw error;
      assertRequestActive(request);
      this.assertActive();
      if (this.scope !== mapVisualCacheScope(
        request.importId, request.mapId, request.geometryRevision ?? request.dataRevision, request.visualRevision
      )) throw new Error("地图视觉资源请求已失效");
      
      
      return this.prepareResources({
        ...request,
        performanceTextureBudgetBytes: this.performanceMode ? this.textureBudgetCeiling : undefined,
        prefetchBackgroundDetail: false
      }, false);
    }
  }

  private async prepareResources(
    request: PrepareMapVisualResourcesRequest,
    allowNativeDetail: boolean
  ): Promise<PreparedMapVisualResources> {
    this.assertActive();
    this.cancelIdleRelease();
    this.performanceMode = Number.isFinite(request.performanceTextureBudgetBytes)
      && (request.performanceTextureBudgetBytes ?? 0) > 0;
    this.updateTextureBudget(request.performanceTextureBudgetBytes);
    this.mapTextureLimits.maxEntries = this.performanceMode ? 128 : MAP_TEXTURE_CACHE_ENTRIES;
    this.backgroundImageLimits.maxEntries = this.performanceMode ? 16 : 1;
    this.areaMaskLimits.maxEntries = this.performanceMode ? 8 : 4;
    this.areaMaskLimits.maxBytes = MAP_AREA_MASK_REGION_MAX_BYTES * 3;
    if (!this.performanceMode) this.backgroundImages.clear();
    const textureBudget = this.textureBudgetCeiling;
    const scope = mapVisualCacheScope(
      request.importId,
      request.mapId,
      request.geometryRevision ?? request.dataRevision,
      request.visualRevision
    );
    if (scope !== this.scope) this.resetScope(scope);
    const generation = this.generation;
    const fallbackMapTextureKeys = new Set<string>();
    try {
      assertRequestActive(request);
      const manifest = await this.loadManifest(request, generation);
      if (generation !== this.generation) throw new Error("地图视觉资源请求已失效");
      assertRequestActive(request);
      if (manifest.width !== request.mapWidth || manifest.height !== request.mapHeight) {
        throw new Error("地图视觉清单尺寸与当前视口地图不一致");
      }
      const directOverview = manifest.overview ?? null;
      const areaTextureOverviewPlan = request.areas?.size
        && (this.areaFrames.size || manifest.backgroundTiles.length || manifest.overview)
        ? limitRasterBytes(createMapOverviewPlan(request), 4 * 1024 * 1024)
        : null;
      
      const areaTextureIds = request.areas ? [...request.areas.keys()].sort((a, b) => a - b) : [];
      const areaTextureOverview = areaTextureOverviewPlan
        ? { ...areaTextureOverviewPlan, assetKey: JSON.stringify(["@closed-land-overview-v2", areaTextureOverviewPlan, areaTextureIds]) }
        : null;
      const areaTextureScale = Math.min(1, request.zoom * request.renderResolution);
      const areaTexturePlan = areaTextureOverview && !rasterPlanCoversAtScale(areaTextureOverview, request.clip, areaTextureScale)
        ? limitRasterBytes(createMapFocusPlan(request, areaTextureScale), 16 * 1024 * 1024)
        : null;
      const areaTextureComposite = areaTexturePlan
        ? { ...areaTexturePlan, assetKey: JSON.stringify(["@closed-land-detail-v2", areaTexturePlan, areaTextureIds]) }
        : areaTextureOverview;
      const areaTextureBytes = (areaTexturePlan ? areaTexturePlan.pixelWidth * areaTexturePlan.pixelHeight * 4 : 0)
        + (areaTextureOverviewPlan ? areaTextureOverviewPlan.pixelWidth * areaTextureOverviewPlan.pixelHeight * 4 : 0);
      const useBackgroundOverview = directOverview !== null || manifest.backgroundTiles.length > 0;
      const overviewPlan = directOverview
        ? createNativeOverviewPlan(request, directOverview)
        : useBackgroundOverview
          ? createMapOverviewPlan(request)
          : null;
      const overviewScale = overviewPlan
        ? Math.min(
            overviewPlan.pixelWidth / request.mapWidth,
            overviewPlan.pixelHeight / request.mapHeight
          )
        : 0;
      const intersectingBackgroundTiles = manifest.backgroundTiles.filter((tile) =>
        rectanglesIntersect(tile, request.clip)
      );
      const requestedBackgroundAssetKeys = new Set(
        intersectingBackgroundTiles.map((tile) => tile.assetKey)
      );
      const requiredSourceScale = Math.min(
        1,
        Math.max(0.000_001, request.zoom * Math.max(1, request.renderResolution))
      );
      const nativeDetailZoom = Math.max(
        MAP_NATIVE_MIN_ZOOM,
        MAP_NATIVE_TARGET_CELL_SCREEN_SIZE / Math.max(1, request.gridSize),
        overviewScale
      );
      const backgroundDetailScale = request.backgroundDetailScale
        ?? MAP_BACKGROUND_DETAIL_PREFETCH_SCALE;
      const retainedBackgroundComposite = this.cachedCommittedBackgroundComposite();
      const nativeDetailRequired = request.zoom >= nativeDetailZoom;
      const nativeDetailEnabled = nativeDetailRequired
        || (
          request.prefetchBackgroundDetail === true
          && retainedBackgroundComposite !== null
          && request.zoom * backgroundDetailScale >= nativeDetailZoom
        );
      const activeTextureLimit = this.performanceMode ? this.mapTextureLimits.maxEntries : MAP_NATIVE_ACTIVE_ASSETS;
      const reservedTextureSlots = Number(useBackgroundOverview) + 1
        + Number(areaTextureComposite !== null)
        + Number(areaTextureOverview !== null && areaTextureOverview !== areaTextureComposite);
      const backgroundAssetLimit = Math.min(
        this.performanceMode ? activeTextureLimit : MAP_NATIVE_BACKGROUND_ASSET_LIMIT,
        Math.max(0, activeTextureLimit - reservedTextureSlots)
      );
      
      
      const overviewBytes = directOverview
        ? this.sourceTextureBytes.get(directOverview.assetKey) ?? MAP_TEXTURE_MAX_DECODED_BYTES
        : overviewPlan ? overviewPlan.pixelWidth * overviewPlan.pixelHeight * 4 : 0;
      const retainedFocusBytes = !nativeDetailRequired && retainedBackgroundComposite
        ? retainedBackgroundComposite.pixelWidth * retainedBackgroundComposite.pixelHeight * 4
        : 0;
      const backgroundDetailClip = request.prefetchBackgroundDetail
        ? request.backgroundDetailClip ?? request.viewportClip
        : request.viewportClip;
      const backgroundAssetKeys = allowNativeDetail && nativeDetailEnabled
        ? selectBackgroundAssetKeys(
            intersectingBackgroundTiles,
            request.viewportClip,
            backgroundDetailClip,
            backgroundAssetLimit,
            this.committedMapAssetKeys,
            {
              maxBytes: Math.max(0, textureBudget - overviewBytes - retainedFocusBytes - areaTextureBytes),
              bytesByAssetKey: this.sourceTextureBytes
            }
          )
        : new Set<string>();
      const backgroundTiles = intersectingBackgroundTiles.filter((tile) =>
        backgroundAssetKeys.has(tile.assetKey)
      );
      const nativeBackgroundCoversViewport = backgroundAssetsCoverClip(
        manifest.backgroundTiles,
        backgroundAssetKeys,
        request.viewportClip
      );
      const presentBackgroundTiles = nativeDetailRequired
        && nativeBackgroundCoversViewport;
      const activeMapAssetKeys = new Set<string>();
      if (areaTextureComposite) activeMapAssetKeys.add(areaTextureComposite.assetKey);
      if (areaTextureOverview) activeMapAssetKeys.add(areaTextureOverview.assetKey);
      let activeMapTextureBytes = 0;
      const reserveMapTexture = (bytes: number): void => {
        const nextBytes = activeMapTextureBytes + bytes;
        if (nextBytes > Math.min(textureBudget, this.textureBudgetCeiling)) {
          throw new MapTextureBudgetExceeded();
        }
        activeMapTextureBytes = nextBytes;
      };
      let backgroundOverview: MapVisualBackgroundComposite | null = null;
      let backgroundComposite: MapVisualBackgroundComposite | null = null;
      
      
      if (useBackgroundOverview) {
        if (!overviewPlan) throw new Error("地图概览背景缺少栅格计划");
        const assetKey = directOverview?.assetKey ?? backgroundOverviewAssetKey(overviewPlan);
        activeMapAssetKeys.add(assetKey);
        backgroundOverview = { ...overviewPlan, assetKey };
        fallbackMapTextureKeys.add(mapTextureCacheKey(scope, assetKey));
      }
      const focusSourceScale = manifest.backgroundTiles.length > 0
        ? mapFocusSourceScale(request, requiredSourceScale)
        : 0;
      const retainedCoversCurrent = rasterPlanCoversAtScale(
        retainedBackgroundComposite,
        request.clip,
        requiredSourceScale
      );
      const retainedCoversPrefetch = rasterPlanCoversAtScale(
        retainedBackgroundComposite,
        request.clip,
        Math.min(1, requiredSourceScale * backgroundDetailScale)
      );
      const shouldCreateFocus = focusSourceScale > overviewScale + 0.000_001
        && (
          (!nativeBackgroundCoversViewport
            && requiredSourceScale > overviewScale + 0.000_001
            && !retainedCoversCurrent)
          || (
            request.prefetchBackgroundDetail === true
            && backgroundAssetKeys.size === 0
            && !retainedCoversPrefetch
          )
        );
      if (shouldCreateFocus) {
        const focusPlan = createMapFocusPlan(
          request,
          focusSourceScale
        );
        const assetKey = backgroundFocusAssetKey(focusPlan);
        activeMapAssetKeys.add(assetKey);
        backgroundComposite = { ...focusPlan, assetKey };
      } else if (retainedBackgroundComposite && !presentBackgroundTiles) {
        activeMapAssetKeys.add(retainedBackgroundComposite.assetKey);
        backgroundComposite = retainedBackgroundComposite;
      }
      if (backgroundComposite && areaTextureBytes > 0) {
        activeMapAssetKeys.delete(backgroundComposite.assetKey);
        const bounded = limitRasterBytes(backgroundComposite, Math.max(4, textureBudget - overviewBytes - areaTextureBytes));
        backgroundComposite = { ...bounded, assetKey: backgroundFocusAssetKey(bounded) };
        activeMapAssetKeys.add(backgroundComposite.assetKey);
      }
      const detailMode = presentBackgroundTiles
        ? backgroundAssetKeys.size === requestedBackgroundAssetKeys.size ? "native" : "hybrid"
        : nativeDetailRequired && backgroundComposite ? "hybrid" : "palette";
      if (backgroundComposite) {
        fallbackMapTextureKeys.add(mapTextureCacheKey(scope, backgroundComposite.assetKey));
      }
      backgroundAssetKeys.forEach((assetKey) => activeMapAssetKeys.add(assetKey));
      if (activeMapAssetKeys.size > activeTextureLimit) {
        throw new MapTextureBudgetExceeded();
      }
      if (activeMapAssetKeys.size > this.mapTextureLimits.maxEntries) {
        throw new MapTextureBudgetExceeded();
      }
      this.preparingMapTextureKeys = new Set(
        [...activeMapAssetKeys].map((key) => mapTextureCacheKey(scope, key))
      );
      this.pruneMapTextures();
      const atlasRequests = collectAtlasRequests(request.atlases ?? []);
      const atlasFingerprints = new Map([...atlasRequests].map(([descriptor, value]) => [descriptor, value.fingerprint]));
      let activeAtlasTextureBytes = 0;
      const primeMapTexture = createMapTextureUploadPrimer(
        request.initializeTexture,
        request.signal
      );
      const overviewPromise = backgroundOverview
        ? (directOverview
            ? this.loadMapTexture(request, directOverview.assetKey, generation, reserveMapTexture)
            : this.loadBackgroundComposite(
                request,
                manifest.backgroundTiles,
                backgroundOverview,
                backgroundOverview.assetKey,
                generation,
                reserveMapTexture
              )
          ).then(async (decoded) => {
            await primeMapTexture(decoded);
            return decoded;
          })
        : Promise.resolve(null);
      const loadFocusComposite = () => backgroundComposite
        ? this.loadBackgroundComposite(
            request,
            intersectingBackgroundTiles.filter((tile) => rectanglesIntersect(tile, backgroundComposite!)),
            backgroundComposite,
            backgroundComposite.assetKey,
            generation,
            reserveMapTexture
          ).then(async (decoded) => {
            await primeMapTexture(decoded);
            return decoded;
          })
        : Promise.resolve(null);
      const focusPromise = directOverview || this.performanceMode
        ? loadFocusComposite()
        : overviewPromise.then(loadFocusComposite);
      const loadDetailTextures = () => runWithConcurrency(
        [...backgroundAssetKeys],
        this.sourceDecodeConcurrency(backgroundAssetKeys, MAP_BACKGROUND_TEXTURE_CONCURRENCY),
        async (assetKey) => {
          assertRequestActive(request);
          const decoded = await this.loadMapTexture(request, assetKey, generation, reserveMapTexture);
          assertRequestActive(request);
          await primeMapTexture(decoded);
          assertRequestActive(request);
        }
      );
      const detailPromise = directOverview || this.performanceMode
        ? loadDetailTextures()
        : Promise.all([overviewPromise, focusPromise]).then(loadDetailTextures);
      const atlasPromise = runWithConcurrency(
        [...atlasRequests.values()],
        [...atlasRequests.values()].some(({ atlas }) =>
          atlas.textureWidth * atlas.textureHeight * 4 > ATLAS_TEXTURE_CACHE_BYTES)
          ? 1 : MAP_TEXTURE_CONCURRENCY,
        async ({ atlas, fingerprint }) => {
          assertRequestActive(request);
          const decoded = await this.loadAtlasTexture(
            request.queryRevision,
            atlas,
            fingerprint,
            generation
          );
          assertRequestActive(request);
          activeAtlasTextureBytes += decoded.bytes;
          if (activeAtlasTextureBytes > ATLAS_TEXTURE_ACTIVE_BYTES) {
            throw new Error("当前地图对象 Atlas 解码内存超过渲染安全上限");
          }
          await primeMapTexture(decoded);
        }
      );
      const areaMaskPromise = this.loadAreaMask(request, manifest, generation);
      const areaMaskOverviewPromise = this.loadAreaMask(request, manifest, generation, true);
      const areaTexturePlans = areaTextureComposite && areaTextureOverview
        ? areaTextureComposite.assetKey === areaTextureOverview.assetKey
          ? [areaTextureOverview]
          : [areaTextureOverview, areaTextureComposite]
        : [];
      const areaTexturePromise = runWithConcurrency(areaTexturePlans, 1, async (plan) => {
        const decoded = await this.loadBackgroundComposite(
          request, this.areaTextureTiles(request, plan), plan,
          plan.assetKey, generation, reserveMapTexture, true
        );
        await primeMapTexture(decoded);
      });
      const timed = <T>(name: string, promise: Promise<T>): Promise<T> => promise.then(value => {
        recordMapLoadBenchmarkStage(request, name);
        return value;
      });
      const results = await Promise.allSettled([
        timed("background-overview", overviewPromise),
        timed("background-focus", focusPromise),
        timed("background-detail", detailPromise),
        timed("object-atlas", atlasPromise),
        timed("area-mask", areaMaskPromise),
        timed("area-texture", areaTexturePromise),
        timed("area-mask-overview", areaMaskOverviewPromise)
      ] as const);
      
      
      const reusableImageKeys = new Set(this.backgroundImageUsers.keys());
      if (this.performanceMode && backgroundComposite) {
        for (const tile of intersectingBackgroundTiles) {
          if (rectanglesIntersect(tile, backgroundComposite)) {
            reusableImageKeys.add(mapTextureCacheKey(scope, tile.assetKey));
          }
        }
      }
      this.backgroundImages.retain(reusableImageKeys);
      this.backgroundImages.prune(new Set(this.backgroundImageUsers.keys()));
      const rejected = results.filter(
        (result): result is PromiseRejectedResult => result.status === "rejected"
      );
      
      if (rejected.length) {
        throw (rejected.find(result => !(result.reason instanceof MapTextureBudgetExceeded)) ?? rejected[0]!).reason;
      }
      const areaMaskResult = results[4];
      if (areaMaskResult.status !== "fulfilled") {
        throw new Error("地图真实地块蒙版准备状态无效");
      }
      const preparedAreaMask = areaMaskResult.value;
      const preparedOverviewMask = results[6].status === 'fulfilled' ? results[6].value : null;
      if (generation !== this.generation) throw new Error("地图视觉资源请求已失效");
      assertRequestActive(request);
      if (activeMapTextureBytes > this.textureBudgetCeiling) throw new MapTextureBudgetExceeded();
      return {
        cacheScope: scope,
        manifest,
        backgroundTiles,
        presentBackgroundTiles,
        backgroundOverview,
        backgroundComposite,
        areaTextureComposite,
        areaTextureOverview,
        areaMaskCacheKey: preparedAreaMask?.cacheKey ?? null,
        areaMaskRegion: preparedAreaMask?.mask.region ?? null,
        areaMaskEncoding: preparedAreaMask?.mask.encoding ?? preparedOverviewMask?.mask.encoding,
        areaMaskTiles: preparedAreaMask?.mask.tiles ?? [],
        areaMaskOverview: preparedOverviewMask ? { cacheKey: preparedOverviewMask.cacheKey,
          region: preparedOverviewMask.mask.region, tiles: preparedOverviewMask.mask.tiles } : null,
        areaFrames: this.areaFrames,
        detailMode,
        activeMapAssetKeys,
        atlasFingerprints
      };
    } catch (error) {
      if (generation === this.generation) {
        this.rollbackUncommittedTextures(error instanceof MapTextureBudgetExceeded ? fallbackMapTextureKeys : undefined);
        this.scheduleIdleRelease();
      }
      throw error;
    }
  }

  mapTexture(cacheScope: string, assetKey: string): Texture {
    const entry = this.mapTextures.get(mapTextureCacheKey(cacheScope, assetKey));
    if (!entry) throw new Error(`地图纹理 ${assetKey} 尚未准备完成`);
    return entry.texture;
  }

  areaMaskTexture(cacheScope: string, maskCacheKey: string, key: string): Texture {
    if (
      cacheScope !== this.scope
      && (cacheScope !== this.committedScope || !this.committedMaskKeys().has(maskCacheKey))
    ) throw new Error("地图真实地块蒙版作用域已失效");
    const texture = this.areaMasks.get(maskCacheKey)?.textures.get(key);
    if (!texture) throw new Error(`地图真实地块蒙版分块 ${key} 尚未准备完成`);
    return texture;
  }

  atlasTexture(fingerprint: string): Texture {
    const entry = this.atlasTextures.get(fingerprint);
    if (!entry) throw new Error("地图对象 Atlas 纹理尚未准备完成");
    return entry.texture;
  }

  commit(resources: PreparedMapVisualResources): void {
    this.assertActive();
    if (resources.cacheScope !== this.scope) throw new Error("地图视觉资源请求已失效");
    const mapTextureKeys = new Set(
      [...resources.activeMapAssetKeys].map((assetKey) =>
        mapTextureCacheKey(resources.cacheScope, assetKey)
      )
    );
    const atlasTextureKeys = new Set(resources.atlasFingerprints.values());
    
    
    this.mapTextureLimits.maxBytes = mapTextureRetentionBytes(
      this.textureBytesFor(mapTextureKeys), this.textureBudgetCeiling
    );
    this.mapTextures.prune(mapTextureKeys);
    this.atlasTextures.prune(atlasTextureKeys);
    const areaMaskKeys = resources.areaMaskCacheKey
      ? new Set([resources.areaMaskCacheKey])
      : new Set<string>();
    if (resources.areaMaskOverview) areaMaskKeys.add(resources.areaMaskOverview.cacheKey);
    this.areaMasks.prune(areaMaskKeys);
    this.committedScope = resources.cacheScope;
    this.committedMapTextureKeys = mapTextureKeys;
    this.preparingMapTextureKeys.clear();
    this.committedMapAssetKeys = new Set(resources.activeMapAssetKeys);
    this.committedAtlasTextureKeys = atlasTextureKeys;
    this.committedAreaMaskKey = resources.areaMaskCacheKey;
    this.committedAreaMaskOverviewKey = resources.areaMaskOverview?.cacheKey ?? null;
    this.preparingAreaMaskKeys.clear();
    this.committedAreaMaskRegion = resources.areaMaskCacheKey
      ? this.areaMasks.get(resources.areaMaskCacheKey)?.region ?? null
      : null;
    this.committedBackgroundComposite = resources.backgroundComposite;
    this.scheduleIdleRelease();
  }

  updateTextureBudget(performanceBudgetBytes?: number): boolean {
    if (this.disposed) return false;
    const previousBudget = this.textureBudgetCeiling;
    this.textureBudgetCeiling = Number.isFinite(performanceBudgetBytes) && performanceBudgetBytes! > 0
      ? Math.floor(Math.min(MAX_MAP_TEXTURE_CACHE_BYTES, Math.max(MAP_TEXTURE_CACHE_BYTES, performanceBudgetBytes!)))
      : MAP_TEXTURE_CACHE_BYTES;
    this.backgroundImageLimits.maxBytes = Math.max(MAP_TEXTURE_MAX_DECODED_BYTES,
      Math.min(128 * 1024 * 1024, Math.floor(this.textureBudgetCeiling / 4)));
    this.backgroundImages.prune(new Set(this.backgroundImageUsers.keys()));
    
    this.pruneMapTextures();
    return previousBudget !== this.textureBudgetCeiling;
  }

  needsTextureBudgetRefresh(resources: PreparedMapVisualResources): boolean {
    return this.textureBytesFor(new Set(
      [...resources.activeMapAssetKeys].map(key => mapTextureCacheKey(resources.cacheScope, key))
    )) > this.textureBudgetCeiling;
  }

  canPrefetchNativeBackground(
    resources: PreparedMapVisualResources,
    clip: PrepareMapVisualResourcesRequest["viewportClip"],
    zoom: number,
    gridSize: number
  ): boolean {
    if (this.disposed || resources.cacheScope !== this.scope) return false;
    const overview = resources.backgroundOverview;
    const overviewScale = overview ? Math.min(
      overview.pixelWidth / resources.manifest.width,
      overview.pixelHeight / resources.manifest.height
    ) : 0;
    const nativeZoom = Math.max(MAP_NATIVE_MIN_ZOOM, MAP_NATIVE_TARGET_CELL_SCREEN_SIZE / gridSize, overviewScale);
    const focus = zoom < nativeZoom ? resources.backgroundComposite : null;
    if (zoom < nativeZoom && (!focus || zoom * MAP_BACKGROUND_INTERACTION_PREFETCH_SCALE < nativeZoom)) return false;
    const overviewBytes = overview
      ? this.mapTextures.get(mapTextureCacheKey(resources.cacheScope, overview.assetKey))?.bytes ?? MAP_TEXTURE_MAX_DECODED_BYTES
      : 0;
    const focusBytes = focus ? focus.pixelWidth * focus.pixelHeight * 4 : 0;
    const selected = selectBackgroundAssetKeys(
      resources.manifest.backgroundTiles, clip, clip,
      this.performanceMode ? this.mapTextureLimits.maxEntries - 2 : MAP_NATIVE_BACKGROUND_ASSET_LIMIT,
      this.committedMapAssetKeys,
      { maxBytes: this.textureBudgetCeiling - overviewBytes - focusBytes, bytesByAssetKey: this.sourceTextureBytes }
    );
    return selected.size > 0 && backgroundAssetsCoverClip(resources.manifest.backgroundTiles, selected, clip);
  }

  private sourceDecodeConcurrency(assetKeys: Iterable<string>, maximum: number): number {
    let largestSourceBytes = 1;
    for (const key of assetKeys) {
      largestSourceBytes = Math.max(largestSourceBytes, this.sourceTextureBytes.get(key) ?? MAP_TEXTURE_MAX_DECODED_BYTES);
    }
    const transientBudget = Math.min(this.backgroundImageLimits.maxBytes, this.textureBudgetCeiling / 2);
    return Math.max(1, Math.min(maximum, Math.floor(transientBudget / largestSourceBytes)));
  }

  private decodedTextureBudgetBytes(): number {
    if (!this.performanceMode) return MAP_TEXTURE_MAX_DECODED_BYTES;
    return Math.min(
      MAP_TEXTURE_MAX_ADAPTIVE_DECODED_BYTES,
      Math.max(MAP_TEXTURE_MAX_DECODED_BYTES, Math.floor(this.textureBudgetCeiling / 2))
    );
  }

  releaseUploadResources(
    resources: PreparedMapVisualResources,
    initializeTexture: (texture: Texture) => void
  ): number {
    if (this.disposed || resources.cacheScope !== this.scope) return 0;
    let releasedBytes = 0;
    for (const assetKey of resources.activeMapAssetKeys) {
      const entry = this.mapTextures.get(mapTextureCacheKey(resources.cacheScope, assetKey));
      if (entry) releasedBytes += releaseDecodedTextureUploadResource(entry, initializeTexture);
    }
    for (const fingerprint of new Set(resources.atlasFingerprints.values())) {
      const entry = this.atlasTextures.get(fingerprint);
      if (entry) releasedBytes += releaseDecodedTextureUploadResource(entry, initializeTexture);
    }
    for (const key of new Set([resources.areaMaskCacheKey, resources.areaMaskOverview?.cacheKey])) {
      const areaMask = key ? this.areaMasks.get(key) : undefined;
      if (areaMask) {
        releasedBytes += releaseAreaMaskUploadResources(areaMask, initializeTexture);
      }
    }
    return releasedBytes;
  }

  async primeMapTextureUploads(
    resources: PreparedMapVisualResources,
    initializeTexture: (texture: Texture) => void,
    signal?: AbortSignal
  ): Promise<number> {
    if (this.disposed || resources.cacheScope !== this.scope) return 0;
    const assetKeys = [...resources.activeMapAssetKeys];
    let releasedBytes = 0;
    let frameStartedAt = performance.now();
    try {
      for (let index = 0; index < assetKeys.length; index += 1) {
        assertSignalActive(signal);
        const entry = this.mapTextures.get(
          mapTextureCacheKey(resources.cacheScope, assetKeys[index]!)
        );
        if (entry) {
          releasedBytes += releaseDecodedTextureUploadResource(entry, initializeTexture);
        }
        if (
          index + 1 < assetKeys.length
          && performance.now() - frameStartedAt >= MAP_TEXTURE_UPLOAD_FRAME_BUDGET_MS
        ) {
          await nextAnimationFrame(signal);
          assertSignalActive(signal);
          frameStartedAt = performance.now();
        }
      }
      for (const key of new Set([resources.areaMaskCacheKey, resources.areaMaskOverview?.cacheKey])) {
        assertSignalActive(signal);
        const mask = key ? this.areaMasks.get(key) : undefined;
        if (mask) releasedBytes += releaseAreaMaskUploadResources(mask, initializeTexture);
        if (performance.now() - frameStartedAt >= MAP_TEXTURE_UPLOAD_FRAME_BUDGET_MS) {
          await nextAnimationFrame(signal);
          frameStartedAt = performance.now();
        }
      }
      return releasedBytes;
    } catch (error) {
      if (resources.cacheScope === this.scope) this.rollbackUncommittedTextures();
      throw error;
    }
  }

  rollback(): void {
    this.assertActive();
    this.rollbackUncommittedTextures();
    this.scheduleIdleRelease();
  }

  destroy(): void {
    if (this.disposed) return;
    this.disposed = true;
    this.cancelIdleRelease();
    this.generation += 1;
    this.backgroundImages.clear();
    this.pendingBackgroundImages.clear();
    let firstError: unknown;
    let failed = false;
    try {
      this.mapTextures.clear();
    } catch (error) {
      failed = true;
      firstError = error;
    }
    try {
      this.atlasTextures.clear();
    } catch (error) {
      if (!failed) {
        failed = true;
        firstError = error;
      }
    }
    try {
      this.areaMasks.clear();
    } catch (error) {
      if (!failed) {
        failed = true;
        firstError = error;
      }
    }
    this.pendingMapTextures.clear();
    this.sourceTextureBytes.clear();
    this.pendingAtlasTextures.clear();
    this.pendingAreaMasks.clear();
    this.manifest = null;
    this.manifestPromise = null;
    this.areaFrames.clear();
    this.committedScope = null;
    this.committedMapTextureKeys.clear();
    this.preparingMapTextureKeys.clear();
    this.committedMapAssetKeys.clear();
    this.committedAtlasTextureKeys.clear();
    this.committedAreaMaskKey = null;
    this.committedAreaMaskOverviewKey = null;
    this.preparingAreaMaskKeys.clear();
    this.committedAreaMaskRegion = null;
    this.committedBackgroundComposite = null;
    if (failed) throw firstError;
  }

  private resetScope(scope: string): void {
    this.generation += 1;
    this.backgroundImages.clear();
    this.pendingBackgroundImages.clear();
    
    this.rollbackUncommittedTextures();
    this.scope = scope;
    this.pendingMapTextures.clear();
    this.sourceTextureBytes.clear();
    this.pendingAtlasTextures.clear();
    this.pendingAreaMasks.clear();
    this.manifest = null;
    this.manifestPromise = null;
    this.areaFrames = new Map();
    this.committedMapAssetKeys.clear();
    this.committedAreaMaskRegion = null;
    this.committedBackgroundComposite = null;
  }

  private cachedCommittedBackgroundComposite(): MapVisualBackgroundComposite | null {
    const composite = this.committedBackgroundComposite;
    if (!composite) return null;
    const cacheKey = mapTextureCacheKey(this.scope, composite.assetKey);
    if (this.mapTextures.get(cacheKey)) return composite;
    this.committedBackgroundComposite = null;
    return null;
  }

  private rollbackUncommittedTextures(fallbackKeys: ReadonlySet<string> = new Set()): void {
    this.preparingMapTextureKeys = new Set(fallbackKeys);
    const protectedKeys = new Set([...this.committedMapTextureKeys, ...fallbackKeys]);
    if (this.performanceMode && fallbackKeys.size === 0) this.mapTextures.prune(protectedKeys);
    else this.mapTextures.retain(protectedKeys);
    this.atlasTextures.prune(this.committedAtlasTextureKeys);
    this.preparingAreaMaskKeys.clear();
    const areaMaskKeys = this.committedMaskKeys();
    
    
    this.areaMasks.prune(areaMaskKeys);
  }

  private pruneMapTextures(): void {
    const workingBytes = Math.max(
      this.textureBytesFor(this.committedMapTextureKeys),
      this.textureBytesFor(this.preparingMapTextureKeys)
    );
    this.mapTextureLimits.maxBytes = mapTextureRetentionBytes(workingBytes, this.textureBudgetCeiling);
    this.mapTextures.prune(new Set([
      ...this.committedMapTextureKeys,
      ...this.preparingMapTextureKeys
    ]));
  }

  private textureBytesFor(keys: ReadonlySet<string>): number {
    let bytes = 0;
    for (const key of keys) bytes += this.mapTextures.get(key)?.bytes ?? 0;
    return bytes;
  }

  private cancelIdleRelease(): void {
    if (this.idleReleaseTimer !== null) clearTimeout(this.idleReleaseTimer);
    this.idleReleaseTimer = null;
  }

  private scheduleIdleRelease(): void {
    this.cancelIdleRelease();
    if (this.disposed) return;
    this.idleReleaseTimer = setTimeout(() => {
      this.idleReleaseTimer = null;
      this.mapTextures.retain(this.committedMapTextureKeys);
      this.backgroundImages.retain(new Set(this.backgroundImageUsers.keys()));
      this.areaMasks.retain(this.committedMaskKeys());
      this.mapTextureLimits.maxBytes = Math.max(MAP_TEXTURE_CACHE_BYTES, this.mapTextures.bytes);
    }, 30_000);
  }

  private storeMapTexture(key: string, decoded: DecodedTexture): void {
    this.mapTextures.set(key, decoded, decoded.bytes);
    
    this.pruneMapTextures();
  }

  private async loadManifest(
    request: PrepareMapVisualResourcesRequest,
    generation: number
  ): Promise<MapVisualManifest> {
    if (this.manifest) return this.manifest;
    if (!this.manifestPromise) {
      this.manifestPromise = queryMapVisualManifest(request.queryRevision, {
        importId: request.importId,
        mapId: request.mapId
      });
    }
    try {
      const manifest = await this.manifestPromise;
      if (generation !== this.generation) throw new Error("地图视觉清单请求已失效");
      const areaFrames = new Map<number, MapVisualAreaFrameRef>();
      for (const atlas of manifest.areaAtlases) {
        for (const frame of atlas.frames) {
          areaFrames.set(frame.areaId, { ...frame, assetKey: atlas.assetKey });
        }
      }
      this.areaFrames = areaFrames;
      for (const [key, [width, height]] of Object.entries(manifest.textureDimensions ?? {})) {
        if (!Number.isSafeInteger(width) || !Number.isSafeInteger(height) || width <= 0 || height <= 0
          || width * height * 4 > MAP_TEXTURE_MAX_ADAPTIVE_DECODED_BYTES) {
          throw new Error("地图纹理尺寸清单超出解码预算");
        }
        this.sourceTextureBytes.set(key, width * height * 4);
      }
      this.manifest = manifest;
      return manifest;
    } catch (error) {
      if (generation === this.generation) this.manifestPromise = null;
      throw error;
    }
  }

  private committedMaskKeys(): Set<string> {
    return new Set([this.committedAreaMaskKey, this.committedAreaMaskOverviewKey].filter((key): key is string => key !== null));
  }

  private async loadAreaMask(
    request: PrepareMapVisualResourcesRequest,
    manifest: MapVisualManifest,
    generation: number,
    overview = false
  ): Promise<{ cacheKey: string; mask: DecodedAreaMask } | null> {
    
    if (manifest.retainedBackground) return null;
    const resourceClip = clippedRasterPlan(
      request.clip,
      manifest.width,
      manifest.height
    );
    if (!resourceClip) return null;
    const requiredScale = Math.min(
      1,
      Math.max(0.000_001, request.zoom * Math.max(1, request.renderResolution))
    );
    const region = overview ? areaMaskRegionPlan(0, 0, manifest.width, manifest.height, 16) : rasterPlanCoversAtScale(
      this.committedAreaMaskRegion,
      resourceClip,
      requiredScale
    )
      ? this.committedAreaMaskRegion!
      : createAreaMaskRegionPlan(
          resourceClip,
          manifest.width,
          manifest.height,
          requiredScale
        );
    if (!region || !areaMaskRegionFits(region)) return null;
    const cacheKey = areaMaskRegionCacheKey(this.scope, region);
    this.preparingAreaMaskKeys.add(cacheKey);
    const cached = this.areaMasks.get(cacheKey);
    if (cached) return { cacheKey, mask: cached };
    const pending = this.pendingAreaMasks.get(cacheKey);
    if (pending) {
      const mask = await pending;
      assertRequestActive(request);
      return { cacheKey, mask };
    }
    const promise = (async () => {
      const buffer = await cachedVisualSource(`mask:${cacheKey}`, () => queryMapVisualAreaMask(request.queryRevision, {
        importId: request.importId,
        mapId: request.mapId,
        region: {
          left: region.left,
          top: region.top,
          width: region.right - region.left,
          height: region.bottom - region.top,
          sampleStep: region.sampleStep
        }
      }));
      const expectedBytes = region.pixelWidth * region.pixelHeight * 2;
      if (
        !Number.isSafeInteger(expectedBytes)
        || expectedBytes <= 0
        || expectedBytes > MAP_AREA_MASK_REGION_MAX_BYTES
        || buffer.byteLength !== expectedBytes
      ) {
        throw new Error("地图真实地块蒙版尺寸与请求区域不一致");
      }
      const decoded = createAreaMaskTextures(
        buffer,
        region.left,
        region.top,
        region.right - region.left,
        region.bottom - region.top,
        region.sampleStep,
        request.maxTextureDimension,
        areaMaskEncodingFor(manifest)
      );
      if (generation !== this.generation || this.disposed) {
        disposeAreaMask(decoded);
        throw new Error("地图真实地块蒙版请求已失效");
      }
      this.areaMasks.set(cacheKey, decoded, decoded.bytes);
      const protectedKeys = new Set([...this.preparingAreaMaskKeys, ...this.committedMaskKeys()]);
      this.areaMasks.prune(protectedKeys);
      return decoded;
    })();
    this.pendingAreaMasks.set(cacheKey, promise);
    try {
      const mask = await promise;
      assertRequestActive(request);
      return { cacheKey, mask };
    } finally {
      if (this.pendingAreaMasks.get(cacheKey) === promise) {
        this.pendingAreaMasks.delete(cacheKey);
      }
    }
  }

  private async loadMapTexture(
    request: PrepareMapVisualResourcesRequest,
    assetKey: string,
    generation: number,
    reserveBytes?: (bytes: number) => void
  ): Promise<DecodedTexture> {
    const cacheKey = mapTextureCacheKey(this.scope, assetKey);
    const cached = this.mapTextures.get(cacheKey);
    if (cached) {
      reserveBytes?.(cached.bytes);
      return cached;
    }
    const pending = this.pendingMapTextures.get(cacheKey);
    if (pending) {
      const decoded = await pending;
      reserveBytes?.(decoded.bytes);
      return decoded;
    }
    const promise = (async () => {
      if (this.performanceMode) {
        this.backgroundImageUsers.set(cacheKey, (this.backgroundImageUsers.get(cacheKey) ?? 0) + 1);
        try {
          const image = await this.loadBackgroundImage(request, assetKey, generation, true, reserveBytes);
          assertRequestActive(request);
          if (generation !== this.generation || this.disposed) throw new Error("地图纹理请求已失效");
          const texture = Texture.from(image.resource, true);
          texture.source.scaleMode = "linear";
          image.references += 1;
          const decoded: DecodedTexture = {
            texture, resource: image.resource, bytes: image.bytes,
            releaseResource: () => releaseDecodedImage(image)
          };
          this.storeMapTexture(cacheKey, decoded);
          return decoded;
        } finally {
          const remaining = (this.backgroundImageUsers.get(cacheKey) ?? 1) - 1;
          if (remaining > 0) this.backgroundImageUsers.set(cacheKey, remaining);
          else this.backgroundImageUsers.delete(cacheKey);
          this.backgroundImages.prune(new Set(this.backgroundImageUsers.keys()));
        }
      }
      const buffer = await readVisualAsset(request, assetKey);
      assertRequestActive(request);
      if (generation !== this.generation || this.disposed) throw new Error("地图纹理请求已失效");
      const decoded = await decodeRasterTexture(
        buffer,
        this.decodedTextureBudgetBytes(),
        `地图纹理 ${assetKey}`,
        this.expectedTextureDimensions(assetKey),
        bytes => {
          this.sourceTextureBytes.set(assetKey, bytes);
          reserveBytes?.(bytes);
        }
      );
      decoded.texture.source.scaleMode = "linear";
      if (generation !== this.generation || this.disposed || request.signal?.aborted) {
        disposeDecodedTexture(decoded);
        throw new Error("地图纹理请求已失效");
      }
      this.storeMapTexture(cacheKey, decoded);
      return decoded;
    })();
    this.pendingMapTextures.set(cacheKey, promise);
    try {
      return await promise;
    } finally {
      if (this.pendingMapTextures.get(cacheKey) === promise) {
        this.pendingMapTextures.delete(cacheKey);
      }
    }
  }

  private areaTextureTiles(request: PrepareMapVisualResourcesRequest, plan: MapVisualRasterPlan): MapCompositeTile[] {
    
    
    const manifest = this.manifest;
    const overview = manifest?.overview;
    if (manifest && overview
      && overview.pixelWidth / manifest.width >= plan.pixelWidth / (plan.right - plan.left)
      && overview.pixelHeight / manifest.height >= plan.pixelHeight / (plan.bottom - plan.top)) {
      return [{
        assetKey: overview.assetKey,
        x: 0, y: 0, width: manifest.width, height: manifest.height,
        textureX: 0, textureY: 0,
        textureWidth: overview.pixelWidth, textureHeight: overview.pixelHeight
      }];
    }
    if (manifest?.backgroundTiles.length) {
      return manifest.backgroundTiles.filter(tile => rectanglesIntersect(tile, plan));
    }
    if (manifest?.overview) {
      return [{
        assetKey: manifest.overview.assetKey,
        x: 0, y: 0, width: manifest.width, height: manifest.height,
        textureX: 0, textureY: 0,
        textureWidth: manifest.overview.pixelWidth, textureHeight: manifest.overview.pixelHeight
      }];
    }
    const tiles: MapCompositeTile[] = [];
    for (const area of request.areas?.values() ?? []) {
      if ((area.visualTerrain ?? area.terrain) === "sea") continue;
      const frame = this.areaFrames.get(area.id);
      if (!frame) continue;
      const scale = (frame.renderScaleUnits ?? 100_000_000) / 100_000_000;
      const tile = {
        assetKey: frame.assetKey,
        x: area.bounds.x - frame.referenceX * scale,
        y: area.bounds.y - frame.referenceY * scale,
        width: frame.width * scale, height: frame.height * scale,
        textureX: frame.x, textureY: frame.y,
        textureWidth: frame.width, textureHeight: frame.height
      };
      if (rectanglesIntersect(tile, plan)) tiles.push(tile);
    }
    return tiles;
  }

  private async loadBackgroundComposite(
    request: PrepareMapVisualResourcesRequest,
    tiles: readonly MapCompositeTile[],
    plan: MapVisualRasterPlan,
    assetKey: string,
    generation: number,
    reserveBytes?: (bytes: number) => void,
    transparent = false
  ): Promise<DecodedTexture> {
    reserveBytes?.(plan.pixelWidth * plan.pixelHeight * 4);
    const cacheKey = mapTextureCacheKey(this.scope, assetKey);
    const cached = this.mapTextures.get(cacheKey);
    if (cached) return cached;
    const pending = this.pendingMapTextures.get(cacheKey);
    if (pending) return pending;
    const promise = (async () => {
      const canvas = document.createElement("canvas");
      canvas.width = plan.pixelWidth;
      canvas.height = plan.pixelHeight;
      let retained = false;
      try {
        const context = canvas.getContext("2d", { alpha: transparent });
        if (!context) throw new Error("无法创建地图概览背景 Canvas");
        context.imageSmoothingEnabled = true;
        context.imageSmoothingQuality = "high";
        if (!transparent) {
          context.fillStyle = "#17191d";
          context.fillRect(0, 0, canvas.width, canvas.height);
        }
        const tilesByAssetKey = groupBackgroundTiles(tiles);
        const scaleX = plan.pixelWidth / (plan.right - plan.left);
        const scaleY = plan.pixelHeight / (plan.bottom - plan.top);
        const position = transparent && !this.manifest?.backgroundTiles.length && !this.manifest?.overview
          ? (value: number) => value : Math.round;
        await runWithConcurrency(
          [...tilesByAssetKey],
          this.sourceDecodeConcurrency(tilesByAssetKey.keys(), MAP_OVERVIEW_CONCURRENCY),
          async ([sourceAssetKey, sourceTiles], waitForTurn) => {
            assertRequestActive(request);
            if (generation !== this.generation || this.disposed) {
              throw new Error("地图概览背景请求已失效");
            }
            const keepDecoded = this.performanceMode;
            const imageKey = mapTextureCacheKey(this.scope, sourceAssetKey);
            if (keepDecoded) this.backgroundImageUsers.set(imageKey, (this.backgroundImageUsers.get(imageKey) ?? 0) + 1);
            let decoded: DecodedImage | null = null;
            try {
              decoded = await this.loadBackgroundImage(request, sourceAssetKey, generation, keepDecoded);
              
              
              await waitForTurn();
              assertRequestActive(request);
              if (generation !== this.generation || this.disposed) {
                throw new Error("地图概览背景请求已失效");
              }
              const sourceWidth = resourceWidth(decoded.resource);
              const sourceHeight = resourceHeight(decoded.resource);
              for (const tile of sourceTiles) {
                const density = tile.assetKey.endsWith("@2x.webp") ? 2 : 1;
                const textureWidth = tile.textureWidth ?? tile.width * density;
                const textureHeight = tile.textureHeight ?? tile.height * density;
                if (
                  tile.textureX < 0
                  || tile.textureY < 0
                  || tile.width <= 0
                  || tile.height <= 0
                  || tile.textureX + textureWidth > sourceWidth
                  || tile.textureY + textureHeight > sourceHeight
                ) {
                  throw new Error(`地图背景纹理 ${sourceAssetKey} 的切片超出纹理范围`);
                }
                const destinationLeft = position((tile.x - plan.left) * scaleX);
                const destinationTop = position((tile.y - plan.top) * scaleY);
                const destinationRight = position(
                  (tile.x + tile.width - plan.left) * scaleX
                );
                const destinationBottom = position(
                  (tile.y + tile.height - plan.top) * scaleY
                );
                context.drawImage(
                  decoded.resource,
                  tile.textureX,
                  tile.textureY,
                  textureWidth,
                  textureHeight,
                  destinationLeft,
                  destinationTop,
                  destinationRight - destinationLeft,
                  destinationBottom - destinationTop
                );
              }
            } finally {
              if (!keepDecoded && decoded) releaseDecodedResource(decoded.resource);
              if (keepDecoded) {
                const remaining = (this.backgroundImageUsers.get(imageKey) ?? 1) - 1;
                if (remaining > 0) this.backgroundImageUsers.set(imageKey, remaining);
                else this.backgroundImageUsers.delete(imageKey);
                this.backgroundImages.prune(new Set(this.backgroundImageUsers.keys()));
              }
            }
          },
          true
        );
        assertRequestActive(request);
        if (transparent) await applyClosedLandMaterial(context, plan, request.signal);
        assertRequestActive(request);
        const decoded = textureFromCanvas(canvas);
        if (generation !== this.generation || this.disposed) {
          disposeDecodedTexture(decoded);
          throw new Error("地图概览背景请求已失效");
        }
        this.storeMapTexture(cacheKey, decoded);
        retained = true;
        return decoded;
      } finally {
        if (!retained) releaseCanvas(canvas);
      }
    })();
    this.pendingMapTextures.set(cacheKey, promise);
    try {
      return await promise;
    } finally {
      if (this.pendingMapTextures.get(cacheKey) === promise) {
        this.pendingMapTextures.delete(cacheKey);
      }
    }
  }

  private expectedTextureDimensions(assetKey: string): { width: number; height: number } | undefined {
    const size = this.manifest?.textureDimensions?.[assetKey];
    return size ? { width: size[0], height: size[1] } : undefined;
  }

  private async loadBackgroundImage(
    request: PrepareMapVisualResourcesRequest,
    assetKey: string,
    generation: number,
    retain: boolean,
    reserveBytes?: (bytes: number) => void
  ): Promise<DecodedImage> {
    const key = mapTextureCacheKey(this.scope, assetKey);
    if (retain) {
      const cached = this.backgroundImages.get(key);
      if (cached) {
        reserveBytes?.(cached.bytes);
        return cached;
      }
      const pending = this.pendingBackgroundImages.get(key);
      if (pending) {
        const decoded = await pending;
        reserveBytes?.(decoded.bytes);
        return decoded;
      }
    }
    const promise = (async () => {
      const buffer = await readVisualAsset(request, assetKey);
      assertRequestActive(request);
      if (generation !== this.generation || this.disposed) throw new Error("地图背景解码请求已失效");
      const decoded = await decodeRasterImage(
        buffer, this.decodedTextureBudgetBytes(), `地图背景纹理 ${assetKey}`, this.expectedTextureDimensions(assetKey),
        bytes => {
          this.sourceTextureBytes.set(assetKey, bytes);
          reserveBytes?.(bytes);
        }
      );
      if (generation !== this.generation || this.disposed || request.signal?.aborted) {
        releaseDecodedResource(decoded.resource);
        throw new Error("地图背景解码请求已失效");
      }
      if (retain) this.backgroundImages.set(key, decoded, decoded.bytes);
      return decoded;
    })();
    if (retain) this.pendingBackgroundImages.set(key, promise);
    try { return await promise; }
    finally {
      if (this.pendingBackgroundImages.get(key) === promise) this.pendingBackgroundImages.delete(key);
    }
  }

  private async loadAtlasTexture(
    revision: number,
    atlas: CanonicalCountryVisualAtlas,
    fingerprint: string,
    generation: number
  ): Promise<DecodedTexture> {
    const cached = this.atlasTextures.get(fingerprint);
    if (cached) return cached;
    const pending = this.pendingAtlasTextures.get(fingerprint);
    if (pending) return pending;
    const promise = (async () => {
      const descriptorFile = mapObjectAtlasDescriptor(atlas.descriptorFile);
      const buffer = await cachedVisualSource(JSON.stringify(["atlas", this.scope, fingerprint]),
        () => queryCountryVisualAtlasTexture(revision, { descriptorFile }));
      const decoded = await decodeRasterTexture(
        buffer,
        COUNTRY_ATLAS_MAX_DECODED_BYTES,
        `${descriptorFile} Atlas 纹理`,
        { width: atlas.textureWidth, height: atlas.textureHeight }
      );
      if (generation !== this.generation || this.disposed) {
        disposeDecodedTexture(decoded);
        throw new Error(`${descriptorFile} Atlas 纹理请求已失效`);
      }
      this.atlasTextures.set(fingerprint, decoded, decoded.bytes);
      return decoded;
    })();
    this.pendingAtlasTextures.set(fingerprint, promise);
    try {
      return await promise;
    } finally {
      if (this.pendingAtlasTextures.get(fingerprint) === promise) {
        this.pendingAtlasTextures.delete(fingerprint);
      }
    }
  }

  private assertActive(): void {
    if (this.disposed) throw new Error("地图视觉纹理缓存已释放");
  }
}

async function decodeRasterTexture(
  buffer: ArrayBuffer,
  maximumDecodedBytes: number,
  label: string,
  expectedDimensions?: { width: number; height: number },
  beforeDecode?: (bytes: number) => void
): Promise<DecodedTexture> {
  const decoded = await decodeRasterImage(buffer, maximumDecodedBytes, label, expectedDimensions, beforeDecode);
  let texture: Texture | null = null;
  try {
    texture = Texture.from(decoded.resource, true);
    texture.source.scaleMode = "nearest";
    return { texture, resource: decoded.resource, bytes: decoded.bytes };
  } catch (error) {
    try {
      texture?.destroy(true);
    } finally {
      releaseDecodedResource(decoded.resource);
    }
    throw error;
  }
}

async function decodeRasterImage(
  buffer: ArrayBuffer,
  maximumDecodedBytes: number,
  label: string,
  expectedDimensions?: { width: number; height: number },
  beforeDecode?: (bytes: number) => void
): Promise<DecodedImage> {
  const declared = inspectRasterImage(buffer, label);
  const decodedBytes = declared.decodedBytes;
  if (decodedBytes > maximumDecodedBytes) {
    throw new Error(`${label}解码后超过 ${formatMib(maximumDecodedBytes)} MiB 内存上限`);
  }
  if (
    expectedDimensions
    && (declared.width !== expectedDimensions.width || declared.height !== expectedDimensions.height)
  ) {
    throw new Error(`${label}尺寸与当前冻结清单不一致`);
  }
  beforeDecode?.(decodedBytes);
  const blob = new Blob([buffer], { type: declared.mimeType });
  const resource = typeof createImageBitmap === "function"
    ? await createImageBitmap(blob)
    : await loadImage(blob);
  try {
    const width = resourceWidth(resource);
    const height = resourceHeight(resource);
    if (width !== declared.width || height !== declared.height) {
      throw new Error(`${label}解码尺寸与图片头部不一致`);
    }
    return { resource, bytes: decodedBytes, references: 1 };
  } catch (error) {
    releaseDecodedResource(resource);
    throw error;
  }
}

function textureFromCanvas(canvas: HTMLCanvasElement): DecodedTexture {
  let texture: Texture | null = null;
  try {
    texture = Texture.from(canvas, true);
    texture.source.scaleMode = "linear";
    return { texture, resource: canvas, bytes: canvas.width * canvas.height * 4 };
  } catch (error) {
    try {
      texture?.destroy(true);
    } finally {
      releaseCanvas(canvas);
    }
    throw error;
  }
}

function loadImage(blob: Blob): Promise<HTMLImageElement> {
  const url = URL.createObjectURL(blob);
  return new Promise((resolve, reject) => {
    const image = new Image();
    image.decoding = "async";
    image.onload = () => {
      image.onload = null;
      image.onerror = null;
      URL.revokeObjectURL(url);
      resolve(image);
    };
    image.onerror = () => {
      image.onload = null;
      image.onerror = null;
      URL.revokeObjectURL(url);
      reject(new Error("WebP 纹理解码失败"));
    };
    image.src = url;
  });
}

function disposeDecodedTexture(entry: DecodedTexture): void {
  const resource = entry.resource;
  entry.resource = null;
  try {
    entry.texture.destroy(true);
  } finally {
    if (resource) {
      if (entry.releaseResource) entry.releaseResource();
      else releaseDecodedResource(resource);
    }
  }
}

function releaseDecodedTextureUploadResource(
  entry: DecodedTexture,
  initializeTexture: (texture: Texture) => void
): number {
  const resource = entry.resource;
  if (!resource || entry.texture.source.resource !== resource) return 0;
  detachTextureUploadResource(entry.texture, initializeTexture);
  entry.resource = null;
  if (entry.releaseResource) entry.releaseResource();
  else releaseDecodedResource(resource);
  return entry.bytes;
}

function releaseDecodedImage(image: DecodedImage): void {
  image.references -= 1;
  if (image.references === 0) releaseDecodedResource(image.resource);
}

function detachTextureUploadResource(
  texture: Texture,
  initializeTexture: (texture: Texture) => void
): void {
  initializeTexture(texture);
  
  texture.source.autoGarbageCollect = false;
  texture.source.resource = null as never;
  texture.source.uploadMethodId = "unknown";
}

function releaseDecodedResource(resource: DecodedResource): void {
  if (typeof HTMLCanvasElement !== "undefined" && resource instanceof HTMLCanvasElement) {
    releaseCanvas(resource);
    return;
  }
  if ("close" in resource) {
    resource.close();
    return;
  }
  resource.onload = null;
  resource.onerror = null;
  resource.removeAttribute("src");
}

function releaseCanvas(canvas: HTMLCanvasElement): void {
  canvas.width = 1;
  canvas.height = 1;
}

function resourceWidth(resource: ImageBitmap | HTMLImageElement): number {
  return "naturalWidth" in resource ? resource.naturalWidth : resource.width;
}

function resourceHeight(resource: ImageBitmap | HTMLImageElement): number {
  return "naturalHeight" in resource ? resource.naturalHeight : resource.height;
}

function formatMib(bytes: number): string {
  return (bytes / (1024 * 1024)).toFixed(0);
}

function rectanglesIntersect(
  tile: MapVisualBackgroundTile,
  clip: { left: number; top: number; right: number; bottom: number }
): boolean {
  return tile.x < clip.right
    && tile.x + tile.width > clip.left
    && tile.y < clip.bottom
    && tile.y + tile.height > clip.top;
}

export function selectBackgroundAssetKeys(
  tiles: readonly MapVisualBackgroundTile[],
  requiredClip: { left: number; top: number; right: number; bottom: number },
  preferredClip: { left: number; top: number; right: number; bottom: number },
  limit: number,
  retained: ReadonlySet<string>,
  budget?: { maxBytes: number; bytesByAssetKey: ReadonlyMap<string, number> }
): Set<string> {
  const centerX = (preferredClip.left + preferredClip.right) / 2;
  const centerY = (preferredClip.top + preferredClip.bottom) / 2;
  const scores = new Map<
    string,
    { required: boolean; preferred: boolean; distance: number }
  >();
  for (const tile of tiles) {
    const distance = Math.hypot(
      tile.x + tile.width / 2 - centerX,
      tile.y + tile.height / 2 - centerY
    );
    const previous = scores.get(tile.assetKey);
    scores.set(tile.assetKey, {
      required: (previous?.required ?? false) || rectanglesIntersect(tile, requiredClip),
      preferred: (previous?.preferred ?? false) || rectanglesIntersect(tile, preferredClip),
      distance: Math.min(previous?.distance ?? Number.POSITIVE_INFINITY, distance)
    });
  }
  const required = new Set(
    [...scores.entries()]
      .filter(([, score]) => score.required)
      .map(([assetKey]) => assetKey)
  );
  if (required.size === 0 || required.size > limit) return new Set();
  const bytesFor = (assetKey: string): number =>
    budget?.bytesByAssetKey.get(assetKey) ?? MAP_TEXTURE_MAX_DECODED_BYTES;
  let selectedBytes = 0;
  for (const assetKey of required) selectedBytes += bytesFor(assetKey);
  
  
  if (budget && selectedBytes > budget.maxBytes) return new Set();
  const selected = new Set(required);
  const prefetched = [...scores.entries()]
    .filter(([assetKey, score]) => !required.has(assetKey) && score.preferred)
    .sort(([leftKey, left], [rightKey, right]) =>
      Number(right.preferred) - Number(left.preferred)
      || left.distance - right.distance
      || Number(retained.has(rightKey)) - Number(retained.has(leftKey))
      || leftKey.localeCompare(rightKey, "en-US")
    );
  for (const [assetKey] of prefetched) {
    if (selected.size >= limit) break;
    const bytes = bytesFor(assetKey);
    if (budget && selectedBytes + bytes > budget.maxBytes) continue;
    selected.add(assetKey);
    selectedBytes += bytes;
  }
  return selected;
}

function groupBackgroundTiles(
  tiles: readonly MapCompositeTile[]
): Map<string, MapCompositeTile[]> {
  const grouped = new Map<string, MapCompositeTile[]>();
  for (const tile of tiles) {
    const entries = grouped.get(tile.assetKey) ?? [];
    entries.push(tile);
    grouped.set(tile.assetKey, entries);
  }
  return grouped;
}

function backgroundAssetsCoverClip(
  tiles: readonly MapVisualBackgroundTile[],
  assetKeys: ReadonlySet<string>,
  clip: { left: number; top: number; right: number; bottom: number }
): boolean {
  let foundRequiredTile = false;
  for (const tile of tiles) {
    if (!rectanglesIntersect(tile, clip)) continue;
    foundRequiredTile = true;
    if (!assetKeys.has(tile.assetKey)) return false;
  }
  return foundRequiredTile;
}

function assertRequestActive(request: PrepareMapVisualResourcesRequest): void {
  if (request.signal?.aborted) throw new Error("地图视觉资源请求已取消");
}

function assertSignalActive(signal?: AbortSignal): void {
  if (signal?.aborted) throw new Error("地图视觉资源请求已取消");
}

function createMapTextureUploadPrimer(
  initializeTexture: ((texture: Texture) => void) | undefined,
  signal?: AbortSignal,
  frameBudgetMs = MAP_TEXTURE_UPLOAD_FRAME_BUDGET_MS
): (entry: DecodedTexture) => Promise<number> {
  if (!initializeTexture) return async () => 0;
  let pending: Promise<unknown> = Promise.resolve();
  let frameStartedAt = performance.now();
  let lastUploadFinishedAt = Number.NEGATIVE_INFINITY;
  return (entry) => {
    const current = pending.then(async () => {
      assertSignalActive(signal);
      if (!entry.resource || entry.texture.source.resource !== entry.resource) return 0;
      const now = performance.now();
      if (now - lastUploadFinishedAt >= MAP_TEXTURE_UPLOAD_FRAME_RESET_MS) {
        frameStartedAt = now;
      } else if (now - frameStartedAt >= frameBudgetMs) {
        await nextAnimationFrame(signal);
        assertSignalActive(signal);
        frameStartedAt = performance.now();
      }
      const releasedBytes = releaseDecodedTextureUploadResource(entry, initializeTexture);
      lastUploadFinishedAt = performance.now();
      return releasedBytes;
    });
    
    pending = current;
    return current;
  };
}

function nextAnimationFrame(signal?: AbortSignal): Promise<void> {
  return new Promise((resolve) => {
    const finish = () => {
      signal?.removeEventListener("abort", onAbort);
      resolve();
    };
    const frame = requestAnimationFrame(finish);
    const onAbort = () => {
      cancelAnimationFrame(frame);
      finish();
    };
    signal?.addEventListener("abort", onAbort, { once: true });
  });
}

function createNativeOverviewPlan(
  request: PrepareMapVisualResourcesRequest,
  overview: MapVisualOverview
): MapVisualRasterPlan {
  if (
    overview.pixelWidth <= 0
    || overview.pixelHeight <= 0
    || overview.pixelWidth > MAP_OVERVIEW_MAX_DIMENSION
    || overview.pixelHeight > MAP_OVERVIEW_MAX_DIMENSION
    || overview.pixelWidth * overview.pixelHeight > MAP_OVERVIEW_MAX_PIXELS
  ) {
    throw new Error("原生地图概览尺寸超过渲染安全上限");
  }
  return {
    left: 0,
    top: 0,
    right: request.mapWidth,
    bottom: request.mapHeight,
    pixelWidth: overview.pixelWidth,
    pixelHeight: overview.pixelHeight
  };
}

function createMapOverviewPlan(request: PrepareMapVisualResourcesRequest): MapVisualRasterPlan {
  const left = 0;
  const top = 0;
  const right = request.mapWidth;
  const bottom = request.mapHeight;
  const worldWidth = right - left;
  const worldHeight = bottom - top;
  if (worldWidth <= 0 || worldHeight <= 0) throw new Error("地图概览范围为空");
  const preferredScale = 0.25;
  const constrainedScale = Math.min(
    preferredScale,
    MAP_OVERVIEW_MAX_DIMENSION / worldWidth,
    MAP_OVERVIEW_MAX_DIMENSION / worldHeight,
    Math.sqrt(MAP_OVERVIEW_MAX_PIXELS / (worldWidth * worldHeight))
  );
  return {
    left,
    top,
    right,
    bottom,
    pixelWidth: Math.max(1, Math.floor(worldWidth * constrainedScale)),
    pixelHeight: Math.max(1, Math.floor(worldHeight * constrainedScale))
  };
}

function createMapFocusPlan(
  request: PrepareMapVisualResourcesRequest,
  sourceScale: number
): MapVisualRasterPlan {
  const viewport = request.viewportClip;
  const desired = {
    left: Math.min(viewport.left, request.clip.left),
    top: Math.min(viewport.top, request.clip.top),
    right: Math.max(viewport.right, request.clip.right),
    bottom: Math.max(viewport.bottom, request.clip.bottom)
  };
  const planAt = (paddingProgress: number): MapVisualRasterPlan => {
    const left = viewport.left + (desired.left - viewport.left) * paddingProgress;
    const top = viewport.top + (desired.top - viewport.top) * paddingProgress;
    const right = viewport.right + (desired.right - viewport.right) * paddingProgress;
    const bottom = viewport.bottom + (desired.bottom - viewport.bottom) * paddingProgress;
    const worldWidth = right - left;
    const worldHeight = bottom - top;
    return {
      left,
      top,
      right,
      bottom,
      pixelWidth: Math.max(1, Math.ceil(worldWidth * sourceScale)),
      pixelHeight: Math.max(1, Math.ceil(worldHeight * sourceScale))
    };
  };
  const viewportPlan = planAt(0);
  if (!mapFocusPlanFits(request, viewportPlan)) {
    
    
    return mapFocusPlanAtScale(viewport, sourceScale, request.maxTextureDimension);
  }
  const desiredPlan = planAt(1);
  if (mapFocusPlanFits(request, desiredPlan)) return desiredPlan;

  let lower = 0;
  let upper = 1;
  for (let index = 0; index < MAP_FOCUS_PADDING_SEARCH_STEPS; index += 1) {
    const middle = (lower + upper) / 2;
    if (mapFocusPlanFits(request, planAt(middle))) {
      lower = middle;
    } else {
      upper = middle;
    }
  }
  return planAt(lower);
}

function limitRasterBytes(plan: MapVisualRasterPlan, maxBytes: number): MapVisualRasterPlan {
  const scale = Math.min(1, Math.sqrt(maxBytes / (plan.pixelWidth * plan.pixelHeight * 4)));
  return { ...plan, pixelWidth: Math.max(1, Math.floor(plan.pixelWidth * scale)), pixelHeight: Math.max(1, Math.floor(plan.pixelHeight * scale)) };
}

export function mapFocusPlanAtScale(
  clip: PrepareMapVisualResourcesRequest["viewportClip"],
  sourceScale: number,
  maxTextureDimension: number
): MapVisualRasterPlan {
  const width = clip.right - clip.left;
  const height = clip.bottom - clip.top;
  if (width <= 0 || height <= 0) throw new Error("地图视口范围为空");
  const scale = Math.min(sourceScale, maxTextureDimension / width, maxTextureDimension / height,
    Math.sqrt(MAP_FOCUS_MAX_PIXELS / (width * height)));
  return {
    ...clip,
    pixelWidth: Math.max(1, Math.floor(width * scale)),
    pixelHeight: Math.max(1, Math.floor(height * scale))
  };
}

function mapFocusSourceScale(
  request: PrepareMapVisualResourcesRequest,
  requiredSourceScale: number
): number {
  const worldWidth = Math.max(
    request.viewportClip.right - request.viewportClip.left,
    request.clip.right - request.clip.left
  );
  const worldHeight = Math.max(
    request.viewportClip.bottom - request.viewportClip.top,
    request.clip.bottom - request.clip.top
  );
  if (worldWidth <= 0 || worldHeight <= 0) return requiredSourceScale;
  const maximumScale = Math.min(
    1,
    request.maxTextureDimension / worldWidth,
    request.maxTextureDimension / worldHeight,
    Math.sqrt(MAP_FOCUS_MAX_PIXELS / (worldWidth * worldHeight))
  );
  if (maximumScale <= requiredSourceScale) return requiredSourceScale;
  const fitsPixelBudget = (scale: number): boolean => {
    const pixelWidth = Math.max(1, Math.ceil(worldWidth * scale));
    const pixelHeight = Math.max(1, Math.ceil(worldHeight * scale));
    return pixelWidth <= request.maxTextureDimension
      && pixelHeight <= request.maxTextureDimension
      && pixelWidth * pixelHeight <= MAP_FOCUS_MAX_PIXELS;
  };
  if (fitsPixelBudget(maximumScale)) return maximumScale;
  let lower = requiredSourceScale;
  let upper = maximumScale;
  for (let index = 0; index < MAP_FOCUS_PADDING_SEARCH_STEPS; index += 1) {
    const middle = (lower + upper) / 2;
    if (fitsPixelBudget(middle)) lower = middle;
    else upper = middle;
  }
  return lower;
}

function rasterPlanCoversAtScale(
  plan: MapVisualRasterPlan | null,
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

function mapFocusPlanFits(
  request: PrepareMapVisualResourcesRequest,
  plan: MapVisualRasterPlan
): boolean {
  return plan.right > plan.left
    && plan.bottom > plan.top
    && plan.pixelWidth <= request.maxTextureDimension
    && plan.pixelHeight <= request.maxTextureDimension
    && plan.pixelWidth * plan.pixelHeight <= MAP_FOCUS_MAX_PIXELS;
}

function backgroundOverviewAssetKey(plan: MapVisualRasterPlan): string {
  return JSON.stringify([
    "@background-overview",
    plan.pixelWidth,
    plan.pixelHeight
  ]);
}

function backgroundFocusAssetKey(plan: MapVisualRasterPlan): string {
  return JSON.stringify([
    "@background-focus",
    Number(plan.left.toFixed(3)),
    Number(plan.top.toFixed(3)),
    Number(plan.right.toFixed(3)),
    Number(plan.bottom.toFixed(3)),
    plan.pixelWidth,
    plan.pixelHeight
  ]);
}

export function countryVisualAtlasFingerprint(atlas: CanonicalCountryVisualAtlas): string {
  return [
    atlas.descriptorFile,
    atlas.textureFile,
    atlas.textureWidth,
    atlas.textureHeight,
    ...atlas.sprites.map((sprite) => [
      sprite.name,
      sprite.x,
      sprite.y,
      sprite.width,
      sprite.height,
      sprite.referenceX,
      sprite.referenceY,
      sprite.pixelSha256
    ].join(":"))
  ].join("|");
}

function collectAtlasRequests(atlases: readonly CanonicalCountryVisualAtlas[]) {
  const requests = new Map<string, { atlas: CanonicalCountryVisualAtlas; fingerprint: string }>();
  for (const atlas of atlases) {
    const fingerprint = countryVisualAtlasFingerprint(atlas);
    const previous = requests.get(atlas.descriptorFile);
    if (previous && previous.fingerprint !== fingerprint) {
      throw new Error(`地图场景包含重复且不一致的 Atlas：${atlas.descriptorFile}`);
    }
    if (!previous) requests.set(atlas.descriptorFile, { atlas, fingerprint });
  }
  return requests;
}

function mapObjectAtlasDescriptor(
  descriptorFile: string
): CountryVisualAtlasTexturePayload["descriptorFile"] {
  if (descriptorFile === "army_hd.xml" || descriptorFile === "flag_hd.xml") {
    return descriptorFile;
  }
  throw new Error(`Atlas ${descriptorFile} 不允许用于地图对象渲染`);
}

function mapVisualCacheScope(
  importId: string,
  mapId: number,
  geometryRevision: number,
  visualRevision: number
): string {
  return JSON.stringify([importId, mapId, geometryRevision, visualRevision]);
}

function mapTextureCacheKey(cacheScope: string, assetKey: string): string {
  return JSON.stringify([cacheScope, assetKey]);
}

function clippedRasterPlan(
  clip: { left: number; top: number; right: number; bottom: number },
  mapWidth: number,
  mapHeight: number
): MapVisualRasterPlan | null {
  const left = Math.max(0, Math.min(mapWidth, Math.floor(clip.left)));
  const top = Math.max(0, Math.min(mapHeight, Math.floor(clip.top)));
  const right = Math.max(0, Math.min(mapWidth, Math.ceil(clip.right)));
  const bottom = Math.max(0, Math.min(mapHeight, Math.ceil(clip.bottom)));
  if (right <= left || bottom <= top) return null;
  return {
    left,
    top,
    right,
    bottom,
    pixelWidth: right - left,
    pixelHeight: bottom - top
  };
}

function createAreaMaskRegionPlan(
  viewport: MapVisualRasterPlan,
  mapWidth: number,
  mapHeight: number,
  requiredScale: number
): MapVisualAreaMaskRegionPlan | null {
  const sampleStep = areaMaskSampleStep(requiredScale);
  const fullMap = areaMaskRegionPlan(0, 0, mapWidth, mapHeight, sampleStep);
  if (areaMaskRegionFits(fullMap)) return fullMap;
  const padded = alignedAreaMaskRegion(
    viewport,
    mapWidth,
    mapHeight,
    MAP_AREA_MASK_REGION_ALIGNMENT,
    MAP_AREA_MASK_REGION_PADDING,
    sampleStep
  );
  if (areaMaskRegionFits(padded)) return padded;
  const visible = alignedAreaMaskRegion(
    viewport,
    mapWidth,
    mapHeight,
    MAP_AREA_MASK_REGION_ALIGNMENT / 2,
    0,
    sampleStep
  );
  return areaMaskRegionFits(visible) ? visible : null;
}

function areaMaskSampleStep(requiredScale: number): number {
  let sampleStep = 1;
  while (sampleStep < 16 && 1 / (sampleStep * 2) + 0.000_001 >= requiredScale) {
    sampleStep *= 2;
  }
  return sampleStep;
}

function alignedAreaMaskRegion(
  viewport: MapVisualRasterPlan,
  mapWidth: number,
  mapHeight: number,
  alignment: number,
  padding: number,
  sampleStep: number
): MapVisualAreaMaskRegionPlan {
  const left = Math.max(0, Math.floor((viewport.left - padding) / alignment) * alignment);
  const top = Math.max(0, Math.floor((viewport.top - padding) / alignment) * alignment);
  const right = Math.min(
    mapWidth,
    Math.ceil((viewport.right + padding) / alignment) * alignment
  );
  const bottom = Math.min(
    mapHeight,
    Math.ceil((viewport.bottom + padding) / alignment) * alignment
  );
  return areaMaskRegionPlan(left, top, right, bottom, sampleStep);
}

function areaMaskRegionPlan(
  left: number,
  top: number,
  right: number,
  bottom: number,
  sampleStep: number
): MapVisualAreaMaskRegionPlan {
  return {
    left,
    top,
    right,
    bottom,
    pixelWidth: Math.ceil((right - left) / sampleStep),
    pixelHeight: Math.ceil((bottom - top) / sampleStep),
    sampleStep
  };
}

function areaMaskRegionFits(plan: MapVisualAreaMaskRegionPlan): boolean {
  const bytes = plan.pixelWidth * plan.pixelHeight * 2;
  return plan.pixelWidth > 0
    && plan.pixelHeight > 0
    && Number.isSafeInteger(bytes)
    && bytes <= MAP_AREA_MASK_REGION_MAX_BYTES;
}

function areaMaskRegionCacheKey(
  cacheScope: string,
  plan: MapVisualAreaMaskRegionPlan
): string {
  return JSON.stringify([
    cacheScope,
    "@area-mask-region",
    plan.left,
    plan.top,
    plan.right,
    plan.bottom,
    plan.pixelWidth,
    plan.pixelHeight,
    plan.sampleStep
  ]);
}

function areaMaskEncodingFor(manifest: MapVisualManifest): MapVisualAreaMaskEncoding {
  for (const atlas of manifest.areaAtlases) {
    for (const frame of atlas.frames) {
      if (frame.areaId + 1 > 0x0fff) return "id16-opaque";
    }
  }
  return "id12-coverage4";
}

function createAreaMaskTextures(
  buffer: ArrayBuffer,
  originLeft: number,
  originTop: number,
  worldWidth: number,
  worldHeight: number,
  sampleStep: number,
  maxTextureDimension: number,
  encoding: MapVisualAreaMaskEncoding
): DecodedAreaMask {
  const width = Math.ceil(worldWidth / sampleStep);
  const height = Math.ceil(worldHeight / sampleStep);
  const region = areaMaskRegionPlan(
    originLeft,
    originTop,
    originLeft + worldWidth,
    originTop + worldHeight,
    sampleStep
  );
  const limit = Math.max(1, Math.min(
    8_192,
    Number.isFinite(maxTextureDimension) ? Math.floor(maxTextureDimension) : 4_096
  ));
  const sourceData = new Uint8Array(buffer);
  const textures = new Map<string, Texture>();
  const tiles: MapVisualAreaMaskTile[] = [];
  let retainedBytes = 0;
  try {
    for (let top = 0; top < height; top += limit) {
      const tileHeight = Math.min(limit, height - top);
      for (let left = 0; left < width; left += limit) {
        const tileWidth = Math.min(limit, width - left);
        const fullTexture = left === 0 && top === 0 && tileWidth === width && tileHeight === height;
        const packedData = fullTexture
          ? sourceData
          : copyAreaMaskTile(sourceData, width, left, top, tileWidth, tileHeight);
        const data = alignAreaIdTextureRows(packedData, tileWidth, tileHeight);
        const source = new BufferImageSource({
          alphaMode: "no-premultiply-alpha",
          autoGenerateMipmaps: false,
          format: "rg8unorm",
          height: tileHeight,
          resource: data,
          width: tileWidth
        });
        source.style.scaleMode = "nearest";
        source.style.addressMode = "clamp-to-edge";
        const texture = new Texture({ source });
        const worldLeft = originLeft + left * sampleStep;
        const worldTop = originTop + top * sampleStep;
        const worldRight = Math.min(
          region.right,
          originLeft + (left + tileWidth) * sampleStep
        );
        const worldBottom = Math.min(
          region.bottom,
          originTop + (top + tileHeight) * sampleStep
        );
        const key = JSON.stringify([
          "@area-mask",
          worldLeft,
          worldTop,
          worldRight,
          worldBottom,
          tileWidth,
          tileHeight,
          sampleStep
        ]);
        textures.set(key, texture);
        tiles.push({
          key,
          left: worldLeft,
          top: worldTop,
          right: worldRight,
          bottom: worldBottom,
          pixelWidth: tileWidth,
          pixelHeight: tileHeight
        });
        retainedBytes += data.byteLength;
      }
    }
    return { encoding, region, tiles, textures, bytes: retainedBytes };
  } catch (error) {
    for (const texture of textures.values()) texture.destroy(true);
    throw error;
  }
}

function copyAreaMaskTile(
  source: Uint8Array,
  sourceWidth: number,
  left: number,
  top: number,
  width: number,
  height: number
): Uint8Array {
  const target = new Uint8Array(width * height * 2);
  const sourceStride = sourceWidth * 2;
  const targetStride = width * 2;
  for (let row = 0; row < height; row += 1) {
    const sourceOffset = (top + row) * sourceStride + left * 2;
    target.set(source.subarray(sourceOffset, sourceOffset + targetStride), row * targetStride);
  }
  return target;
}

function disposeAreaMask(mask: DecodedAreaMask): void {
  let firstError: unknown;
  for (const texture of mask.textures.values()) {
    try {
      texture.destroy(true);
    } catch (error) {
      firstError ??= error;
    }
  }
  if (firstError) throw firstError;
}

function releaseAreaMaskUploadResources(
  mask: DecodedAreaMask,
  initializeTexture: (texture: Texture) => void
): number {
  let releasedBytes = 0;
  for (const texture of mask.textures.values()) {
    const source = texture.source as BufferImageSource;
    const resource = source.resource;
    if (
      !resource
      || (!(resource instanceof ArrayBuffer) && !ArrayBuffer.isView(resource))
    ) continue;
    detachTextureUploadResource(texture, initializeTexture);
    releasedBytes += resource.byteLength;
  }
  return releasedBytes;
}

async function runWithConcurrency<T>(
  values: readonly T[],
  limit: number,
  task: (value: T, waitForTurn: () => Promise<void>) => Promise<unknown>,
  ordered = false
): Promise<void> {
  let cursor = 0;
  let failed = false;
  let firstError: unknown;
  let precedingTurn = Promise.resolve();
  const workers = Array.from({ length: Math.min(limit, values.length) }, async () => {
    while (!failed && cursor < values.length) {
      const index = cursor;
      cursor += 1;
      const turn = precedingTurn;
      let releaseTurn: (() => void) | undefined;
      if (ordered) precedingTurn = new Promise<void>(resolve => { releaseTurn = resolve; });
      try {
        await task(values[index]!, async () => {
          if (ordered) await turn;
          if (failed) throw firstError;
        });
      } catch (error) {
        if (!failed) {
          failed = true;
          firstError = error;
        }
      } finally {
        releaseTurn?.();
      }
    }
  });
  await Promise.all(workers);
  if (failed) throw firstError;
}
