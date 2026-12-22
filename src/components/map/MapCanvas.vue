<script setup lang="ts">
import type { Application } from "pixi.js";
import {
  computed,
  nextTick,
  onActivated,
  onBeforeUnmount,
  onDeactivated,
  onMounted,
  reactive,
  ref,
  shallowRef,
  watch,
  type CSSProperties
} from "vue";
import {
  appendRasterBrushSegment,
  worldPointToRasterCell,
  type RasterBrushSize,
  type RasterCell
} from "../../features/map-raster/model";
import {
  ScenarioAreaBrushSampler,
  scenarioAreaBrushPointThreshold
} from "../../features/scenario-area-brush/model";
import type { LocalizableMessage, TranslationParams } from "../../i18n/contracts";
import type { MapCanvasInteractionMode, MapToolTranslate } from "../../map-tools/contracts";
import type {
  GameObjectArmyHitTarget,
  ViewportGameScene
} from "../../rendering/game-scene-render-plan";
import {
  MAP_BACKGROUND_INTERACTION_PREFETCH_SCALE,
  type PreparedMapVisualResources
} from "../../rendering/map-visual-texture-store";
import {
  acquireSharedMapApplication,
  deactivateSharedMapApplication,
  isSharedMapApplicationOwner,
  releaseSharedMapApplication,
  type SharedMapApplicationCallbacks
} from "../../rendering/shared-map-application";
import {
  ViewportRenderer,
  type ViewportRenderOptions
} from "../../rendering/viewport-renderer";
import type { ViewportOverlayLayer } from "../../rendering/viewport-overlays";
import {
  hitViewportTaxIncome,
  resolveViewportTaxIncome,
  VIEWPORT_TAX_INCOME_FONT_SIZE,
  viewportTaxIncomeEditorRect,
  viewportTaxIncomeLayouts,
  type ViewportTaxIncomeField,
  type ViewportTaxIncomeLayout,
  type ViewportTaxIncomeOverride
} from "../../rendering/viewport-tax-income";
import { appLogger } from "../../services/app-logger";
import { prepareGameSceneLayout } from '../../rendering/game-scene-render-plan';
import { fixedMapLayoutError, fixedMapLayoutRevision } from '../../rendering/fixed-map-object-layout';
import { recordMapLoadBenchmarkFrame, recordMapLoadBenchmarkStage } from "../../services/map-load-benchmark";
import { CONTINUOUS_VIEWPORT_CELL_BUDGET, loadViewportPatch } from "../../services/viewport-query";
import {
  type ViewportArea,
  type ViewportPatch,
  type ViewportPoint
} from "../../services/viewport-patch";
import { useResourcePolicyStore } from "../../stores/resource-policy";
import { useWorkspaceStore } from "../../stores/workspace";
import { queryMapAreaAnchor } from "../../services/tauri-client";
import type { ImportedMapSummary, ViewportLayer } from "../../types/contracts";
import { defineAsyncComponent } from 'vue';
const MapObjectTuning = defineAsyncComponent(() => import('./MapObjectTuning.vue'));
import { useMapObjectTuning } from '../../composables/use-map-object-tuning';
import { useMapTuningCatalog } from '../../composables/use-map-tuning-catalog';
import { mergeMapPlacements, type MapPlacementPatch, type MapTuningTarget } from '../../rendering/map-object-tuning';

const MIN_ZOOM = 1e-9;
const displayWorkspace = useWorkspaceStore();
const MAX_ZOOM = 16;
const QUERY_DELAY_MS = 90;
const MIN_QUERY_INTERVAL_MS = 80;
const RESOURCE_CLIP_SCREEN_PADDING = 192;
const RESOURCE_CLIP_VIEWPORT_RATIO = 0.22;
const VIEWPORT_FIT_INSET = 12;
const MAX_RENDER_SURFACE_PIXELS = 8_294_400;
const MAX_RENDER_RESOLUTION = 2;
const VISUAL_PREFETCH_RETRY_DELAY_MS = 2_000;
const REVISION_CONFLICT_RETRY_DELAY_MS = 120;
const VISUAL_RESOURCE_TRIM_DELAY_MS = 320;

interface MapViewState {
  centerX: number;
  centerY: number;
  zoom: number;
}

interface TaxIncomeEditorState {
  areaId: number;
  field: ViewportTaxIncomeField;
  draft: string;
}

const props = withDefaults(
  defineProps<{
    importId: string;
    map: ImportedMapSummary;
    revision: number;
    mapDataRevision?: number;
    mapGeometryRevision?: number;
    mapVisualRevision?: number;
    layers: ViewportLayer[];
    interactionMode?: MapCanvasInteractionMode;
    brushSize?: RasterBrushSize;
    areaBrushRadius?: number;
    areaBrushRgba?: number | null;
    areaBrushClosed?: boolean;
    interactionDisabled?: boolean;
    selectedAreaId?: number | null;
    previewAreaId?: number | null;
    highlightedAreaIds?: readonly number[];
    overlays?: readonly ViewportOverlayLayer[];
    displayScale?: number;
    translate?: MapToolTranslate;
    localizeMessage?: (message: LocalizableMessage) => string;
    gameScene?: ViewportGameScene | null;
    showTaxIncome?: boolean;
    taxIncomeOverrides?: Readonly<Record<string, ViewportTaxIncomeOverride>>;
    continuousCoverage?: boolean;
    retainOnDeactivate?: boolean;
    initialFocusAreaIds?: readonly number[];
    initialFocusPadding?: number;
    initialFocusZoomMultiplier?: number;
    allowObjectTuning?: boolean;
  }>(),
  {
    interactionMode: "navigate",
    brushSize: 1,
    areaBrushRadius: 0,
    areaBrushRgba: null,
    areaBrushClosed: false,
    interactionDisabled: false,
    selectedAreaId: null,
    previewAreaId: null,
    highlightedAreaIds: () => [],
    overlays: () => [],
    displayScale: 1,
    translate: (key: string, _params: TranslationParams = {}, fallback?: string) => fallback ?? key,
    localizeMessage: (message: LocalizableMessage) => message.message,
    gameScene: null,
    showTaxIncome: false,
    taxIncomeOverrides: () => ({}),
    continuousCoverage: false,
    retainOnDeactivate: false,
    initialFocusAreaIds: () => [],
    initialFocusPadding: 0.08,
    initialFocusZoomMultiplier: 1
  }
);
const displayedAreaProperties = computed(() => displayWorkspace.mapAreaDisplayProperties(props.importId, props.map.mapId));
const tuningSession = useMapObjectTuning();
const tuningPatch = tuningSession?.patch ?? shallowRef<MapPlacementPatch>({});
const objectTuning = ref<{ keydown: (event: KeyboardEvent) => void } | null>(null);
const tuningActive = computed(() => props.allowObjectTuning && !props.showTaxIncome && !!tuningSession?.active.value);
const tuningTargets = shallowRef<readonly MapTuningTarget[]>([]);
const tuningView = shallowRef({ centerX: 0, centerY: 0, zoom: 1, width: 1, height: 1 });
const effectiveGameScene = computed(() => {
  const scene = props.gameScene;
  if (!scene) return scene;
  
  return { ...scene,
    hiddenObjectKinds: tuningActive.value ? [...(tuningSession?.hiddenKinds.value ?? [])] : [],
    layoutNamespace: `${props.importId}:${props.map.mapId}`,
    objectLayoutRevision: fixedMapLayoutRevision.value,
    mapObjectScale: scene.mapObjectScale ? { ...scene.mapObjectScale,
      placements: mergeMapPlacements(displayWorkspace.mapObjectScale?.placements, tuningPatch.value) } : null,
    areaProperties: scene.areaProperties ?? displayWorkspace.mapAreaDisplayProperties(props.importId, props.map.mapId) };
});
useMapTuningCatalog({ enabled: () => !!tuningActive.value, importId: () => props.importId, map: () => props.map,
  revision: () => props.revision, dataRevision: () => props.mapDataRevision ?? props.revision, scene: () => effectiveGameScene.value });
const resourcePolicy = useResourcePolicyStore();
const sharedMapApplicationOwner = Symbol("map-canvas");
const sharedMapApplicationCallbacks: SharedMapApplicationCallbacks = {
  onOwnershipLost: handleSharedApplicationOwnershipLost,
  onOwnershipAvailable: activateRenderer,
  onContextInvalidated: handleSharedApplicationContextInvalidated
};

const emit = defineEmits<{
  "view-change": [value: { zoom: number; chunkCount: number }];
  ready: [];
  "data-ready": [snapshot: { importId: string; mapId: number; dataRevision: number }];
  "load-error": [message: string];
  "preview-error": [message: string];
  "retry-resources": [];
  "selection-change": [area: ViewportArea | null];
  "area-activate": [area: ViewportArea | null, point?: ViewportPoint];
  "army-activate": [target: GameObjectArmyHitTarget | null, area: ViewportArea | null];
  "context-menu": [value: { x: number; y: number; point: ViewportPoint; area: ViewportArea | null }];
  "pointer-coordinate": [point: ViewportPoint | null];
  "area-hover": [area: ViewportArea | null];
  "overlay-pointer-down": [point: ViewportPoint];
  "overlay-pointer-move": [point: ViewportPoint];
  "overlay-pointer-up": [point: ViewportPoint];
  "overlay-pointer-cancel": [];
  "raster-stroke": [indices: number[]];
  "area-stroke": [areaIds: number[]];
  "area-brush-radius-step": [direction: -1 | 1];
  "tax-income-change": [value: {
    areaId: number;
    field: ViewportTaxIncomeField;
    value: number;
  }];
}>();

const canvasHost = ref<HTMLDivElement | null>(null);
const loading = ref(true);
const hasRenderedFrame = ref(false);
let readyEmitted = false;
const errorMessage = ref("");
const liveStatus = shallowRef<LocalizableMessage>({
  message: "正在初始化地图渲染器",
  messageKey: "viewport.canvas.live.initializing"
});
const renderWarnings = shallowRef<LocalizableMessage[]>([]);
const liveMessage = computed(() => props.localizeMessage(liveStatus.value));
const renderWarning = computed(() =>
  renderWarnings.value
    .map((warning) => props.localizeMessage(warning))
    .join(t("viewport.canvas.warning.separator", {}, "；"))
);

function updateRenderWarnings(warnings: LocalizableMessage[]): void {
  const current = renderWarnings.value;
  if (
    current.length === warnings.length
    && current.every((warning, index) => warning === warnings[index])
  ) return;
  renderWarnings.value = warnings;
}

const view: MapViewState = { centerX: 0, centerY: 0, zoom: 1 };
const presentedView: MapViewState = { centerX: 0, centerY: 0, zoom: 1 };
const areaBrushZoom = ref(1);
const areaBrushPreview = reactive({ visible: false, x: 0, y: 0 });
let hoveredAreaId: number | null = null;
const areaBrushPreviewStyle = computed(() => ({
  width: `${Math.max(0, props.areaBrushRadius * 2 * areaBrushZoom.value)}px`,
  height: `${Math.max(0, props.areaBrushRadius * 2 * areaBrushZoom.value)}px`,
  transform: `translate3d(${areaBrushPreview.x}px, ${areaBrushPreview.y}px, 0) translate(-50%, -50%)`
}));

let application: Application | null = null;
let viewportRenderer: ViewportRenderer | null = null;
let resizeObserver: ResizeObserver | null = null;
let resizeFrame: number | null = null;
let queryTimer: number | null = null;
let renderFrame: number | null = null;
let pointerFrame: number | null = null;
let pendingPointerCoordinate: ViewportPoint | null = null;
let pointerCoordinatePending = false;
let visualDetailPrefetchPending = false;
let visualDetailPrefetchInvalidated = false;
let visualDetailPrefetchRetryAfter = 0;
let visualDetailPrefetchTarget: MapViewState | null = null;
let visualResourceTrimTimer: number | null = null;
let requestSequence = 0;
let viewportRequestInFlight = false;
let viewportRequestQueued = false;
let viewportRequestInvalidated = false;
let viewportRequestAbortController: AbortController | null = null;
let queuedViewportQueryDelay: number | null = null;
let lastViewportRequestAt = Number.NEGATIVE_INFINITY;
let lastViewportRequestKey: string | null = null;
let revisionConflictRetryCount = 0;
let rendererMountSequence = 0;
let pendingRendererMountSequence: number | null = null;
let applicationAcquireSequence = 0;
let disposed = false;
let currentPatch: ViewportPatch | null = null;
let currentPatchIdentity: { importId: string; mapId: number; dataRevision: number;
  geometryRevision: number; width: number; height: number; gridSize: number } | null = null;
let currentPatchVisualRevision: number | null = null;
let preparedViewOptions: Pick<ViewportRenderOptions, "zoom" | "viewportClip" | "resourceClip"> | null = null;
let preparedRenderResolution = 0;
const taxIncomeInput = ref<HTMLInputElement | null>(null);
const taxIncomeEditor = ref<TaxIncomeEditorState | null>(null);
const taxIncomeLayoutRevision = ref(0);
let lastViewEmissionKey: string | null = null;
let lastPointerEmissionKey: string | null = null;
let lastRendererWidth = 0;
let lastRendererHeight = 0;
let rendererLifecycleActive = false;
let rendererVisible = false;
let hiddenRendererReleaseTimer: number | null = null;
let fitMultiplier: number | null = null;
let mapDisplayBounds: readonly [number, number, number, number] | null = null;
let appliedInitialFocusKey: string | null = null;
let suspendedRendererView: {
  importId: string;
  mapId: number;
  centerX: number;
  centerY: number;
  zoom: number;
} | null = null;
let selectedAreaId: number | null = null;
let spacePressed = false;
const touchPointers = new Map<number, { x: number; y: number }>();
let pinchState: {
  pointerIds: readonly [number, number];
  lastDistance: number;
  lastMidpointX: number;
  lastMidpointY: number;
} | null = null;
let gestureState:
  | {
      kind: "pan";
      pointerId: number;
      lastX: number;
      lastY: number;
      distance: number;
      selectOnClick: boolean;
    }
  | {
      kind: "raster";
      pointerId: number;
      lastCell: RasterCell;
      indices: Set<number>;
    }
  | {
      kind: "area-brush";
      pointerId: number;
      lastPoint: ViewportPoint;
      areaIds: Set<number>;
      sampler: ScenarioAreaBrushSampler;
    }
  | {
      kind: "army-select";
      pointerId: number;
    }
  | {
      kind: "area-target";
      pointerId: number;
    }
  | {
      kind: "overlay-transform";
      pointerId: number;
    }
  | null = null;

function t(key: string, params: TranslationParams = {}, fallback?: string): string {
  return props.translate(key, params, fallback);
}

function appendAreaBrushPreview(areaIds: readonly number[]): void {
  if (props.areaBrushRgba === null || areaIds.length === 0) return;
  viewportRenderer?.appendAreaFillPreview(areaIds, props.areaBrushRgba, props.areaBrushClosed);
  scheduleApplicationRender();
}

function clearAreaBrushPreview(): void {
  viewportRenderer?.clearAreaFillPreview();
  scheduleApplicationRender();
}

function effectiveMapDataRevision(): number {
  return props.mapDataRevision ?? props.revision;
}

function effectiveMapVisualRevision(): number {
  return props.mapVisualRevision ?? props.revision;
}

function announce(
  messageKey: string,
  message: string,
  messageParams: TranslationParams = {}
): void {
  liveStatus.value = { message, messageKey, messageParams };
}

function fitToView(): void {
  fitToScale(1);
}

function fitToConfiguredScale(): void {
  fitToScale(normalizedDisplayScale(props.displayScale));
}

function fitToScale(multiplier: number): void {
  const host = canvasHost.value;
  if (!host || !rendererVisible) return;
  visualDetailPrefetchTarget = null;
  fitMultiplier = multiplier;
  if (!applyFittedView(multiplier, host.clientWidth, host.clientHeight)) return;
  applyView();
  scheduleViewportQueryForViewChange(0);
}

function applyFittedView(multiplier: number, width: number, height: number): boolean {
  const availableWidth = width - VIEWPORT_FIT_INSET;
  const availableHeight = height - VIEWPORT_FIT_INSET;
  if (availableWidth <= 0 || availableHeight <= 0) return false;
  const [left, top, mapWidth, mapHeight] = mapDisplayBounds ?? [0, 0, props.map.width, props.map.height];
  view.zoom = clamp(
    Math.min(availableWidth / mapWidth, availableHeight / mapHeight) * multiplier,
    MIN_ZOOM,
    MAX_ZOOM
  );
  view.centerX = left + mapWidth / 2;
  view.centerY = top + mapHeight / 2;
  return true;
}

function initialAreaFocusKey(): string {
  return [
    props.importId,
    props.map.mapId,
    effectiveMapDataRevision(),
    props.initialFocusAreaIds.join(","),
    props.initialFocusPadding,
    props.initialFocusZoomMultiplier
  ].join(":");
}

function applyInitialAreaFocus(patch: ViewportPatch): boolean {
  const areaIds = props.initialFocusAreaIds;
  const host = canvasHost.value;
  if (!host || !areaIds.length) return false;
  const focusKey = initialAreaFocusKey();
  if (appliedInitialFocusKey === focusKey) return false;

  let left = Number.POSITIVE_INFINITY;
  let top = Number.POSITIVE_INFINITY;
  let right = Number.NEGATIVE_INFINITY;
  let bottom = Number.NEGATIVE_INFINITY;
  for (const areaId of areaIds) {
    const area = patch.areas.get(areaId);
    if (!area) continue;
    left = Math.min(left, area.bounds.x);
    top = Math.min(top, area.bounds.y);
    right = Math.max(right, area.bounds.x + area.bounds.width);
    bottom = Math.max(bottom, area.bounds.y + area.bounds.height);
  }
  if (![left, top, right, bottom].every(Number.isFinite)) return false;

  const padding = clamp(props.initialFocusPadding, 0, 0.45);
  const focusWidth = Math.max(1, right - left) * (1 + padding * 2);
  const focusHeight = Math.max(1, bottom - top) * (1 + padding * 2);
  view.centerX = (left + right) / 2;
  view.centerY = (top + bottom) / 2;
  view.zoom = clamp(
    Math.min(host.clientWidth / focusWidth, host.clientHeight / focusHeight)
      * clamp(props.initialFocusZoomMultiplier, 0.25, 4),
    MIN_ZOOM,
    MAX_ZOOM
  );
  fitMultiplier = null;
  appliedInitialFocusKey = focusKey;
  applyView();
  return true;
}

function focusCanvas(): void {
  canvasHost.value?.focus({ preventScroll: true });
}

function zoomIn(): void {
  zoomAt(1.2);
}

function zoomOut(): void {
  zoomAt(1 / 1.2);
}

function retry(): void {
  emit("retry-resources");
  if (!viewportRenderer) {
    void mountRenderer();
    return;
  }
  scheduleViewportQuery(0);
}

function zoomAt(factor: number, screenX?: number, screenY?: number): void {
  const host = canvasHost.value;
  if (!host) return;
  const focusX = screenX ?? host.clientWidth / 2;
  const focusY = screenY ?? host.clientHeight / 2;
  const worldBefore = screenToWorld(focusX, focusY);
  const nextZoom = clamp(view.zoom * factor, MIN_ZOOM, MAX_ZOOM);
  if (nextZoom === view.zoom) return;
  fitMultiplier = null;
  view.zoom = nextZoom;
  view.centerX = worldBefore.x - (focusX - host.clientWidth / 2) / nextZoom;
  view.centerY = worldBefore.y - (focusY - host.clientHeight / 2) / nextZoom;
  if (factor > 1) {
    const detailZoom = Math.min(
      MAX_ZOOM,
      nextZoom * MAP_BACKGROUND_INTERACTION_PREFETCH_SCALE
    );
    visualDetailPrefetchTarget = {
      centerX: worldBefore.x - (focusX - host.clientWidth / 2) / detailZoom,
      centerY: worldBefore.y - (focusY - host.clientHeight / 2) / detailZoom,
      zoom: detailZoom
    };
  } else {
    visualDetailPrefetchTarget = null;
  }
  applyView();
  if (factor > 1) {
    if (visualDetailPrefetchPending) {
      visualDetailPrefetchInvalidated = true;
    } else {
      visualDetailPrefetchPending = true;
      visualDetailPrefetchInvalidated = false;
    }
  }
  scheduleInteractiveViewportQuery();
}

function panBy(screenDeltaX: number, screenDeltaY: number): void {
  if (screenDeltaX === 0 && screenDeltaY === 0) return;
  visualDetailPrefetchTarget = null;
  fitMultiplier = null;
  view.centerX -= screenDeltaX / view.zoom;
  view.centerY -= screenDeltaY / view.zoom;
  applyView();
  scheduleInteractiveViewportQuery();
}

function applyView(): boolean {
  const host = canvasHost.value;
  const renderer = viewportRenderer;
  if (!host || !renderer) return false;
  presentView(view);
  invalidateTaxIncomeLayout();
  scheduleApplicationRender();
  scheduleVisualResourceTrim();
  return true;
}

function presentView(candidate: MapViewState): void {
  presentedView.centerX = candidate.centerX;
  presentedView.centerY = candidate.centerY;
  presentedView.zoom = candidate.zoom;
  if (props.interactionMode === "area-brush") areaBrushZoom.value = candidate.zoom;
}

function scheduleApplicationRender(): void {
  if (renderFrame !== null || disposed || !rendererVisible || !application) return;
  renderFrame = window.requestAnimationFrame(() => {
    renderFrame = null;
    renderApplicationFrame();
  });
}

function hasActiveSelection(): boolean {
  return selectedAreaId !== null && currentPatch?.areas.has(selectedAreaId) === true;
}

let previewPulseTimer: ReturnType<typeof setInterval> | null = null;
let previewPulseKey = "";
let previewLocateTimer: ReturnType<typeof setTimeout> | null = null;
let previewLocateSequence = 0;
function stopPreviewLocate(): void {
  previewLocateSequence += 1;
  if (previewLocateTimer !== null) clearTimeout(previewLocateTimer);
  previewLocateTimer = null;
}
function schedulePreviewLocate(): void {
  stopPreviewLocate();
  emit("preview-error", "");
  const id = props.previewAreaId;
  if (id === null || !rendererVisible || !viewportRenderer) return;
  const sequence = previewLocateSequence;
  const session = displayWorkspace.projectSessionGeneration;
  const importId = props.importId, mapId = props.map.mapId;
  const geometry = props.mapGeometryRevision ?? effectiveMapDataRevision();
  const { width, height, gridSize } = props.map;
  const requestedView = { centerX: view.centerX, centerY: view.centerY, zoom: view.zoom };
  const current = () => !disposed && rendererVisible && previewLocateSequence === sequence
    && displayWorkspace.projectSessionGeneration === session && props.importId === importId
    && props.map.mapId === mapId && (props.mapGeometryRevision ?? effectiveMapDataRevision()) === geometry
    && props.map.width === width && props.map.height === height && props.map.gridSize === gridSize
    && props.previewAreaId === id;
  const viewUnchanged = () => view.centerX === requestedView.centerX
    && view.centerY === requestedView.centerY && view.zoom === requestedView.zoom;
  const locate = async (retry: boolean): Promise<void> => {
    previewLocateTimer = null;
    if (!current() || !viewUnchanged()) return;
    try {
      const anchor = currentPatchMatchesProps() ? currentPatch?.areas.get(id)?.anchors.army : null;
      const point = anchor ?? await queryMapAreaAnchor(props.revision, { importId, mapId, areaId: id });
      if (!current() || !viewUnchanged()) return;
      const host = canvasHost.value;
      if (!host) return;
      const dx = point.x - view.centerX;
      const dy = point.y - view.centerY;
      if (Math.abs(dx * view.zoom) > host.clientWidth * 0.32 || Math.abs(dy * view.zoom) > host.clientHeight * 0.4) {
        view.centerX += dx; view.centerY = point.y; fitMultiplier = null;
        applyView(); scheduleViewportQueryForViewChange(0);
      }
      refreshAreaPreview();
    } catch (cause) {
      if (!current()) return;
      if (retry && isViewportRevisionConflict(cause)) {
        previewLocateTimer = setTimeout(() => { void locate(false); }, REVISION_CONFLICT_RETRY_DELAY_MS);
        return;
      }
      emit("preview-error", `无法定位地块 #${id}：${errorText(cause)}`);
    }
  };
  previewLocateTimer = setTimeout(() => { void locate(true); }, 300);
}
function stopPreviewPulse(): void {
  if (previewPulseTimer !== null) clearInterval(previewPulseTimer);
  previewPulseTimer = null;
  previewPulseKey = "";
}
function refreshAreaPreview(): void {
  const id = currentPatchSupportsInteraction() ? props.previewAreaId : null;
  viewportRenderer?.setPreviewArea(id);
  scheduleApplicationRender();
  if (id === null || !rendererVisible || !currentPatch?.areas.has(id) || !viewportRenderer) {
    stopPreviewPulse();
    return;
  }
  const key = `${props.importId}:${props.map.mapId}:${id}`;
  if (previewPulseKey === key) return;
  stopPreviewPulse(); previewPulseKey = key;
  viewportRenderer.setPreviewAreaAlpha(0.55);
  scheduleApplicationRender();
  if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;
  let step = 0;
  previewPulseTimer = setInterval(() => {
    if (disposed || !rendererVisible || props.previewAreaId !== id) { stopPreviewPulse(); return; }
    viewportRenderer?.setPreviewAreaAlpha(++step % 2 ? 0.12 : 0.55);
    scheduleApplicationRender();
    if (step === 6 && previewPulseTimer !== null) { clearInterval(previewPulseTimer); previewPulseTimer = null; }
  }, 360);
}

function renderApplicationFrame(): boolean {
  const host = canvasHost.value;
  const renderer = viewportRenderer;
  const app = application;
  if (
    disposed
    || !rendererVisible
    || !host
    || !renderer
    || !app
    || !isSharedMapApplicationOwner(sharedMapApplicationOwner)
  ) return false;
  const activeSelection = hasActiveSelection();
  const result = renderer.setView(
    host.clientWidth,
    host.clientHeight,
    presentedView.centerX,
    presentedView.centerY,
    presentedView.zoom
  );
  if (activeSelection) renderer.setSelectionPulse(performance.now());
  updateRenderWarnings(result.warnings);
  app.render();
  if (props.allowObjectTuning) {
    tuningTargets.value = renderer.getObjectTuningTargets();
    if (tuningSession) tuningSession.mapTargets.value = tuningTargets.value;
    tuningView.value = { ...presentedView, width: host.clientWidth, height: host.clientHeight };
  }
  if (hasRenderedFrame.value && !readyEmitted && !effectiveGameScene.value?.visualResourceError
    && !effectiveGameScene.value?.visualResourcesPending
    && !viewportRequestInFlight && !viewportRequestQueued
    && currentPatchSupportsInteraction() && renderer.hasPreparedGameAtlases(effectiveGameScene.value)) {
    readyEmitted = true;
    recordMapLoadBenchmarkFrame(props.map, effectiveGameScene.value?.scenario?.fileName);
    emit("ready");
    
    
    ensureVisualDetailPrefetch();
  }
  renderer.releaseTextureUploadResources();
  emitViewChange();
  
  return true;
}

function emitViewChange(): void {
  const key = [
    props.importId,
    props.map.mapId,
    effectiveMapDataRevision(),
    presentedView.zoom,
    currentPatch?.chunks.length ?? 0
  ].join(":");
  if (key === lastViewEmissionKey) return;
  lastViewEmissionKey = key;
  emit("view-change", {
    zoom: presentedView.zoom,
    chunkCount: currentPatch?.chunks.length ?? 0
  });
}

function currentPatchCoversMap(): boolean {
  const patch = currentPatch;
  return Boolean(
    props.continuousCoverage
    && patch
    && currentPatchMatchesProps()
    && patch.clip.left <= 0
    && patch.clip.top <= 0
    && patch.clip.right >= props.map.width
    && patch.clip.bottom >= props.map.height
  );
}

function currentPatchCanServe(
  bounds: { left: number; top: number; right: number; bottom: number }
): boolean {
  const patch = currentPatch;
  if (!patch || !currentPatchMatchesProps()) return false;
  if (props.layers.includes("labels") && !patch.layers.includes("labels")) return false;
  const required = {
    left: clamp(bounds.left, 0, props.map.width),
    top: clamp(bounds.top, 0, props.map.height),
    right: clamp(bounds.right, 0, props.map.width),
    bottom: clamp(bounds.bottom, 0, props.map.height)
  };
  if (required.left >= required.right || required.top >= required.bottom) return true;
  return patch.clip.left <= required.left + 0.001
    && patch.clip.top <= required.top + 0.001
    && patch.clip.right >= required.right - 0.001
    && patch.clip.bottom >= required.bottom - 0.001;
}

function viewportClipFor(
  candidate: MapViewState
): { left: number; top: number; right: number; bottom: number } {
  const host = canvasHost.value;
  if (!host || host.clientWidth <= 0 || host.clientHeight <= 0) {
    return { left: 0, top: 0, right: props.map.width, bottom: props.map.height };
  }
  const halfWidth = host.clientWidth / (2 * candidate.zoom);
  const halfHeight = host.clientHeight / (2 * candidate.zoom);
  const clip = {
    left: Math.max(0, candidate.centerX - halfWidth),
    top: Math.max(0, candidate.centerY - halfHeight),
    right: Math.min(props.map.width, candidate.centerX + halfWidth),
    bottom: Math.min(props.map.height, candidate.centerY + halfHeight)
  };
  return clip.left < clip.right && clip.top < clip.bottom
    ? clip
    : { left: 0, top: 0, right: 0, bottom: 0 };
}

function currentViewportClip(): { left: number; top: number; right: number; bottom: number } {
  return viewportClipFor(view);
}

function currentResourceClip(): { left: number; top: number; right: number; bottom: number } {
  const viewportClip = currentViewportClip();
  const viewportWidth = viewportClip.right - viewportClip.left;
  const viewportHeight = viewportClip.bottom - viewportClip.top;
  if (viewportWidth <= 0 || viewportHeight <= 0) return viewportClip;
  const paddingX = Math.max(
    props.map.gridSize * 2,
    RESOURCE_CLIP_SCREEN_PADDING / view.zoom,
    viewportWidth * RESOURCE_CLIP_VIEWPORT_RATIO
  );
  const paddingY = Math.max(
    props.map.gridSize * 2,
    RESOURCE_CLIP_SCREEN_PADDING / view.zoom,
    viewportHeight * RESOURCE_CLIP_VIEWPORT_RATIO
  );
  return {
    left: clamp(viewportClip.left - paddingX, 0, props.map.width),
    top: clamp(viewportClip.top - paddingY, 0, props.map.height),
    right: clamp(viewportClip.right + paddingX, 0, props.map.width),
    bottom: clamp(viewportClip.bottom + paddingY, 0, props.map.height)
  };
}

function scheduleVisualDetailPrefetch(delay = 0): void {
  if (visualDetailPrefetchPending) {
    visualDetailPrefetchInvalidated = true;
    return;
  }
  if (performance.now() < visualDetailPrefetchRetryAfter) return;
  visualDetailPrefetchPending = true;
  visualDetailPrefetchInvalidated = false;
  scheduleViewportQuery(delay);
}

function ensureVisualDetailPrefetch(): boolean {
  const host = canvasHost.value;
  const renderer = viewportRenderer;
  if (
    !readyEmitted
    || !visualDetailPrefetchTarget
    || !host
    || !renderer
    || visualDetailPrefetchPending
    || performance.now() < visualDetailPrefetchRetryAfter
  ) return false;
  if (renderer.needsBackgroundDetailPrefetch(
    host.clientWidth,
    host.clientHeight,
    view.centerX,
    view.centerY,
    view.zoom
  )) {
    scheduleVisualDetailPrefetch(0);
    return true;
  }
  return false;
}

function scheduleVisualResourceTrim(): void {
  if (visualResourceTrimTimer !== null) {
    window.clearTimeout(visualResourceTrimTimer);
  }
  visualResourceTrimTimer = window.setTimeout(
    runVisualResourceTrim,
    VISUAL_RESOURCE_TRIM_DELAY_MS
  );
}

function runVisualResourceTrim(): void {
  visualResourceTrimTimer = null;
  const host = canvasHost.value;
  const renderer = viewportRenderer;
  if (disposed || !rendererVisible || !host || !renderer) return;
  if (visualDetailPrefetchPending || viewportRequestInFlight) {
    scheduleVisualResourceTrim();
    return;
  }
  if (renderer.needsBackgroundResourceTrim(
    host.clientWidth,
    host.clientHeight,
    view.centerX,
    view.centerY,
    view.zoom
  )) {
    scheduleViewportQuery(0);
  }
}

function scheduleViewportQueryForViewChange(delay = QUERY_DELAY_MS): void {
  scheduleViewportQuery(delay);
}

function scheduleViewportQuery(delay = QUERY_DELAY_MS): void {
  if (disposed || !rendererVisible) return;
  if (queueViewportRequestWhileBusy(delay)) return;
  requestSequence += 1;
  armViewportQuery(delay);
}

function queueViewportRequestWhileBusy(delay: number): boolean {
  if (!viewportRequestInFlight) return false;
  if (!viewportRequestInvalidated) {
    requestSequence += 1;
    viewportRequestInvalidated = true;
  }
  
  
  
  if (!currentPatchCoversMap()) viewportRequestAbortController?.abort();
  viewportRequestQueued = true;
  queuedViewportQueryDelay = queuedViewportQueryDelay === null
    ? delay
    : Math.min(queuedViewportQueryDelay, delay);
  if (queryTimer !== null) {
    window.clearTimeout(queryTimer);
    queryTimer = null;
  }
  return true;
}

function armViewportQuery(delay: number): void {
  if (disposed || !rendererVisible) return;
  if (queryTimer !== null) window.clearTimeout(queryTimer);
  const performanceMode = resourcePolicy.mode === "performance" && !resourcePolicy.memoryPressureActive;
  const minimumInterval = performanceMode ? 16 : MIN_QUERY_INTERVAL_MS;
  const requestDelay = performanceMode && delay === QUERY_DELAY_MS ? 16 : delay;
  const elapsed = performance.now() - lastViewportRequestAt;
  const throttleDelay = Number.isFinite(elapsed)
    ? Math.max(0, minimumInterval - elapsed)
    : 0;
  queryTimer = window.setTimeout(() => {
    queryTimer = null;
    void loadViewport();
  }, Math.max(requestDelay, throttleDelay));
}

function scheduleInteractiveViewportQuery(): void {
  
  
  if (viewportRequestInFlight) {
    viewportRequestQueued = true;
    queuedViewportQueryDelay = 0;
    return;
  }
  if (queryTimer === null) scheduleViewportQuery(0);
}

async function loadViewport(): Promise<void> {
  if (disposed || !rendererVisible) return;
  if (queueViewportRequestWhileBusy(QUERY_DELAY_MS)) return;
  const host = canvasHost.value;
  const renderer = viewportRenderer;
  if (!host || !renderer || host.clientWidth <= 0 || host.clientHeight <= 0) return;
  viewportRequestInFlight = true;
  viewportRequestQueued = false;
  viewportRequestInvalidated = false;
  queuedViewportQueryDelay = null;
  lastViewportRequestAt = performance.now();
  const sequence = requestSequence;
  const mountSequence = rendererMountSequence;
  const requestedImportId = props.importId;
  const requestedQueryRevision = props.revision;
  const requestedDataRevision = effectiveMapDataRevision();
  const requestedGeometryRevision = props.mapGeometryRevision ?? requestedDataRevision;
  const requestedGeometry = { width: props.map.width, height: props.map.height, gridSize: props.map.gridSize };
  const requestedVisualRevision = effectiveMapVisualRevision();
  const requestedMapId = props.map.mapId;
  const requestedVisualDetailPrefetch = visualDetailPrefetchPending;
  if (requestedVisualDetailPrefetch) visualDetailPrefetchInvalidated = false;
  const halfWidth = host.clientWidth / (2 * view.zoom);
  const halfHeight = host.clientHeight / (2 * view.zoom);
  const areaBrushOverscan = props.interactionMode === "area-brush"
    ? props.areaBrushRadius + props.map.gridSize * 2
    : 0;
  const overscan = Math.max(
    props.map.gridSize * 2,
    192 / view.zoom,
    areaBrushOverscan
  );
  const keepFullCoverage = props.continuousCoverage
    && ((props.map.width / props.map.gridSize) * (props.map.height / props.map.gridSize)
      <= CONTINUOUS_VIEWPORT_CELL_BUDGET
      || (props.initialFocusAreaIds.length > 0 && appliedInitialFocusKey !== initialAreaFocusKey()));
  const queryBounds = keepFullCoverage
    ? { left: 0, top: 0, right: props.map.width, bottom: props.map.height }
    : {
        left: view.centerX - halfWidth - overscan,
        top: view.centerY - halfHeight - overscan,
        right: view.centerX + halfWidth + overscan,
        bottom: view.centerY + halfHeight + overscan
      };
  const visualOnlyRefresh = currentPatchCanServe(queryBounds);
  if (!visualOnlyRefresh) loading.value = true;
  errorMessage.value = "";
  if (!visualOnlyRefresh) {
    announce(
      currentPatch ? "viewport.canvas.live.refreshing" : "viewport.canvas.live.loading",
      currentPatch ? "正在刷新可见地图分块" : "正在加载可见地图分块"
    );
  }
  const renderOptions = currentRenderOptions(requestedVisualDetailPrefetch);
  const requestKey = JSON.stringify([
    requestedImportId,
    requestedMapId,
    requestedDataRevision,
    requestedVisualRevision,
    queryBounds.left,
    queryBounds.top,
    queryBounds.right,
    queryBounds.bottom,
    view.zoom,
    renderOptions.viewportClip.left,
    renderOptions.viewportClip.top,
    renderOptions.viewportClip.right,
    renderOptions.viewportClip.bottom,
    renderOptions.resourceClip.left,
    renderOptions.resourceClip.top,
    renderOptions.resourceClip.right,
    renderOptions.resourceClip.bottom,
    renderOptions.prefetchBackgroundDetail,
    renderOptions.performanceTextureBudgetBytes,
    renderOptions.backgroundDetailClip?.left,
    renderOptions.backgroundDetailClip?.top,
    renderOptions.backgroundDetailClip?.right,
    renderOptions.backgroundDetailClip?.bottom,
    renderOptions.backgroundDetailScale,
    props.layers
  ]);
  if (
    requestKey === lastViewportRequestKey
    && !effectiveGameScene.value?.visualResourceError
    && currentPatchMatchesProps()
    && renderer.hasPreparedGameAtlases(effectiveGameScene.value)
  ) {
    viewportRequestInFlight = false;
    loading.value = false;
    if (requestedVisualDetailPrefetch) {
      
      
      visualDetailPrefetchPending = false;
      visualDetailPrefetchInvalidated = false;
      visualDetailPrefetchTarget = null;
    } else {
      ensureVisualDetailPrefetch();
    }
    scheduleApplicationRender();
    return;
  }
  const abortController = new AbortController();
  viewportRequestAbortController = abortController;
  recordMapLoadBenchmarkStage(props.map, "query-viewport", { queryBounds, zoom: view.zoom });

  try {
    if (effectiveGameScene.value?.visualResourceError) throw new Error(effectiveGameScene.value.visualResourceError);
    const candidatePatch = currentPatch;
    const reusablePatch = visualOnlyRefresh ? candidatePatch : null;
    let patch: ViewportPatch;
    let metadataResult: Promise<PromiseSettledResult<void>> = Promise.resolve({ status: 'fulfilled', value: undefined });
    if (reusablePatch) {
      patch = reusablePatch;
    } else {
      const patchRequest = loadViewportPatch({
        importId: requestedImportId,
        mapId: requestedMapId,
        revision: requestedQueryRevision,
        ...queryBounds,
        zoom: view.zoom,
        layers: props.layers
      }, requestedGeometry, () => !abortController.signal.aborted && isCurrentViewportRequest(
        mountSequence,
        sequence,
        requestedImportId,
        requestedDataRevision,
        requestedVisualRevision,
        requestedMapId,
        requestedGeometryRevision
      ));
      metadataResult = renderer.preloadPatchVisuals({ mapId: requestedMapId, mapWidth: requestedGeometry.width,
        mapHeight: requestedGeometry.height, gridSize: requestedGeometry.gridSize }, renderOptions, abortController.signal)
        .then(() => {
          recordMapLoadBenchmarkStage(props.map, "visual-metadata-ready");
          return { status: 'fulfilled' as const, value: undefined };
        }, reason => ({ status: 'rejected' as const, reason }));
      const loaded = await patchRequest.catch(async error => { await metadataResult; throw error; });
      recordMapLoadBenchmarkStage(props.map, "viewport-transfer-ready");
      if (!loaded) {
        await metadataResult;
        if (mountSequence === rendererMountSequence && !disposed) renderer.discardPreparedVisuals();
        return;
      }
      patch = loaded;
      if (mountSequence !== rendererMountSequence || disposed || sequence !== requestSequence) {
        await metadataResult;
        return;
      }
    }
    if (!visualOnlyRefresh) {
      announce(
        "viewport.canvas.live.preparing-visuals",
        "正在准备游戏地图纹理、地块蒙版与对象图集"
      );
    }
    recordMapLoadBenchmarkStage(props.map, "viewport-data", { areas: patch.areas.size, chunks: patch.chunks.length });
    const [visualsResult, layoutResult, preloadResult] = await Promise.allSettled([
      renderer.preparePatchVisuals(patch, renderOptions, abortController.signal),
      visualOnlyRefresh ? Promise.resolve() : prepareGameSceneLayout(patch, renderOptions.gameScene, abortController.signal)
        .then(() => { recordMapLoadBenchmarkStage(props.map, "object-layout-ready"); }),
      metadataResult.then(result => { if (result.status === 'rejected') throw result.reason; })
    ]);
    const preparationFailure = [visualsResult, layoutResult, preloadResult]
      .find((result): result is PromiseRejectedResult => result.status === 'rejected');
    if (preparationFailure) { renderer.discardPreparedVisuals(); throw preparationFailure.reason; }
    if (visualsResult.status !== 'fulfilled') return;
    const preparedVisuals = visualsResult.value;
    recordMapLoadBenchmarkStage(props.map, "visuals-prepared");
    if (!isCurrentViewportRequest(
      mountSequence,
      sequence,
      requestedImportId,
      requestedDataRevision,
      requestedVisualRevision,
      requestedMapId,
      requestedGeometryRevision
    )) {
      renderer.discardPreparedVisuals();
      return;
    }
    const refreshPropertiesOnly = !visualOnlyRefresh && currentPatchSupportsInteraction()
      && currentPatchVisualRevision === requestedVisualRevision;
    const refreshVisualsOnly = visualOnlyRefresh
      && reusablePatch === candidatePatch
      && currentPatchVisualRevision === requestedVisualRevision;
    
    
    const latestOptions = {
      ...currentRenderOptions(requestedVisualDetailPrefetch),
      zoom: renderOptions.zoom,
      viewportClip: renderOptions.viewportClip,
      resourceClip: renderOptions.resourceClip
    };
    if (!renderer.preparedGameAtlasesMatch(latestOptions.gameScene, preparedVisuals)) {
      renderer.discardPreparedVisuals();
      scheduleViewportQuery(0);
      return;
    }
    currentPatchIdentity = null;
    currentPatch = patch;
    renderCurrentPatch(preparedVisuals, latestOptions, refreshVisualsOnly, refreshPropertiesOnly);
    recordMapLoadBenchmarkStage(props.map, "patch-rendered");
    if (!visualOnlyRefresh && applyInitialAreaFocus(patch)) {
      scheduleViewportQueryForViewChange(0);
    }
    currentPatchIdentity = {
      importId: requestedImportId,
      mapId: requestedMapId,
      dataRevision: requestedDataRevision,
      geometryRevision: requestedGeometryRevision,
      ...requestedGeometry
    };
    currentPatchVisualRevision = requestedVisualRevision;
    displayWorkspace.captureViewportAreas(requestedImportId, requestedMapId, patch.areas, requestedDataRevision, requestedGeometryRevision);
    emit("data-ready", currentPatchIdentity);
    invalidateTaxIncomeLayout();
    revisionConflictRetryCount = 0;
    lastViewportRequestKey = requestKey;
    scheduleApplicationRender();
    hasRenderedFrame.value = true;
    if (requestedVisualDetailPrefetch) {
      const prefetchWasInvalidated = visualDetailPrefetchInvalidated;
      visualDetailPrefetchPending = false;
      visualDetailPrefetchInvalidated = false;
      visualDetailPrefetchRetryAfter = 0;
      if (!prefetchWasInvalidated || !ensureVisualDetailPrefetch()) {
        visualDetailPrefetchTarget = null;
      }
    } else {
      ensureVisualDetailPrefetch();
    }
    if (!visualOnlyRefresh) {
      announce(
        "viewport.canvas.live.loaded",
        `已加载 ${patch.chunks.length} 个可见分块、${patch.areas.size} 个地块`,
        { chunks: patch.chunks.length, areas: patch.areas.size }
      );
    }
  } catch (error) {
    if (mountSequence !== rendererMountSequence || disposed || sequence !== requestSequence) return;
    if (isViewportRevisionConflict(error)) {
      revisionConflictRetryCount += 1;
      const retryDelay = Math.min(
        1_500,
        REVISION_CONFLICT_RETRY_DELAY_MS * 2 ** Math.min(4, revisionConflictRetryCount - 1)
      );
      lastViewportRequestKey = null;
      viewportRequestQueued = true;
      queuedViewportQueryDelay = queuedViewportQueryDelay === null
        ? retryDelay
        : Math.min(queuedViewportQueryDelay, retryDelay);
      announce(
        "viewport.canvas.live.refreshing",
        "地图数据已更新，正在载入最新画面"
      );
      return;
    }
    if (requestedVisualDetailPrefetch) {
      visualDetailPrefetchPending = false;
      visualDetailPrefetchInvalidated = false;
      visualDetailPrefetchRetryAfter = performance.now() + VISUAL_PREFETCH_RETRY_DELAY_MS;
      visualDetailPrefetchTarget = null;
    }
    lastViewportRequestKey = null;
    errorMessage.value = errorText(error);
    appLogger.error("map.visuals", "地图素材准备失败", error, {
      importId: requestedImportId, mapId: requestedMapId,
      visualRevision: requestedVisualRevision, atlas: effectiveGameScene.value?.objectAtlas?.descriptorFile
    });
    if (!readyEmitted) emit("load-error", errorMessage.value);
    announce("viewport.canvas.live.load-failed", `地图加载失败：${errorMessage.value}`, {
      error: errorMessage.value
    });
  } finally {
    if (viewportRequestAbortController === abortController) {
      viewportRequestAbortController = null;
    }
    if (mountSequence !== rendererMountSequence) return;
    viewportRequestInFlight = false;
    viewportRequestInvalidated = false;
    const shouldLoadLatest = viewportRequestQueued || sequence !== requestSequence;
    const nextDelay = viewportRequestQueued
      ? queuedViewportQueryDelay ?? QUERY_DELAY_MS
      : QUERY_DELAY_MS;
    viewportRequestQueued = false;
    queuedViewportQueryDelay = null;
    if (shouldLoadLatest && !disposed && rendererVisible) {
      armViewportQuery(nextDelay);
    } else if (sequence === requestSequence) {
      loading.value = false;
    }
  }
}

function isCurrentViewportRequest(
  mountSequence: number,
  sequence: number,
  requestedImportId: string,
  requestedDataRevision: number,
  requestedVisualRevision: number,
  requestedMapId: number,
  requestedGeometryRevision: number
): boolean {
  return mountSequence === rendererMountSequence
    && !disposed
    && sequence === requestSequence
    && requestedImportId === props.importId
    && requestedDataRevision === effectiveMapDataRevision()
    && requestedVisualRevision === effectiveMapVisualRevision()
    && requestedGeometryRevision === (props.mapGeometryRevision ?? effectiveMapDataRevision())
    && requestedMapId === props.map.mapId;
}

function currentRenderOptions(prefetchBackgroundDetail = false): ViewportRenderOptions {
  const shouldPrefetchBackgroundDetail = prefetchBackgroundDetail && !resourcePolicy.memoryPressureActive;
  const backgroundDetailView = shouldPrefetchBackgroundDetail
    ? visualDetailPrefetchTarget ?? {
        centerX: view.centerX,
        centerY: view.centerY,
        zoom: Math.min(MAX_ZOOM, view.zoom * MAP_BACKGROUND_INTERACTION_PREFETCH_SCALE)
      }
    : null;
  return {
    cacheNamespace: props.importId,
    revision: props.revision,
    dataRevision: effectiveMapDataRevision(),
    geometryRevision: props.mapGeometryRevision ?? effectiveMapDataRevision(),
    visualRevision: effectiveMapVisualRevision(),
    zoom: view.zoom,
    viewportClip: currentViewportClip(),
    resourceClip: currentResourceClip(),
    prefetchBackgroundDetail: shouldPrefetchBackgroundDetail,
    performanceTextureBudgetBytes: resourcePolicy.mode === "performance" && !resourcePolicy.memoryPressureActive
      ? resourcePolicy.performanceTextureBudgetBytes
      : undefined,
    backgroundDetailScale: shouldPrefetchBackgroundDetail
      ? MAP_BACKGROUND_INTERACTION_PREFETCH_SCALE
      : undefined,
    backgroundDetailClip: backgroundDetailView
      ? viewportClipFor(backgroundDetailView)
      : undefined,
    showBoundaries: props.layers.includes("boundaries"),
    showAnchors: props.layers.includes("anchors"),
    showLabels: props.layers.includes("labels"),
    overlays: props.overlays,
    gameScene: effectiveGameScene.value,
    showTaxIncome: props.showTaxIncome,
    taxIncomeOverrides: props.taxIncomeOverrides
  };
}

function renderCurrentPatch(
  preparedVisuals?: PreparedMapVisualResources,
  renderOptions = currentRenderOptions(),
  refreshVisualsOnly = false,
  refreshPropertiesOnly = false
): void {
  const patch = projectedViewportPatch();
  if (!patch || !viewportRenderer) return;
  if (preparedVisuals) {
    const bounds = preparedVisuals.manifest.displayBounds ?? null;
    if (bounds?.join(":") !== mapDisplayBounds?.join(":")) {
      mapDisplayBounds = bounds;
      const host = canvasHost.value;
      if (fitMultiplier !== null && host && applyFittedView(fitMultiplier, host.clientWidth, host.clientHeight)) {
        scheduleViewportQueryForViewChange(0);
      }
    }
  }
  if (!preparedVisuals && preparedViewOptions) renderOptions = { ...renderOptions, ...preparedViewOptions };
  const result = refreshPropertiesOnly && preparedVisuals
    ? viewportRenderer.refreshPropertyPatch(patch, renderOptions, preparedVisuals)
    : refreshVisualsOnly && preparedVisuals
    ? viewportRenderer.refreshPatchVisuals(patch, renderOptions, preparedVisuals)
    : viewportRenderer.renderPatch(patch, renderOptions, preparedVisuals);
  preparedViewOptions = { zoom: renderOptions.zoom, viewportClip: renderOptions.viewportClip, resourceClip: renderOptions.resourceClip };
  if (preparedVisuals) preparedRenderResolution = application?.renderer.resolution ?? 1;
  viewportRenderer.setSelectedArea(selectedAreaId);
  viewportRenderer.setHighlightedAreas(props.highlightedAreaIds);
  refreshAreaPreview();
  updateRenderWarnings(result.warnings);
  if (selectedAreaId !== null) {
    const selectedArea = patch.areas.get(selectedAreaId);
    if (selectedArea) emit("selection-change", selectedArea);
  }
  applyView();
}

function projectedViewportPatch(): ViewportPatch | null {
  if (!currentPatch) return null;
  const properties = displayedAreaProperties.value;
  const areas = new Map(currentPatch.areas);
  for (const [id, area] of areas) {
    
    
    const property = properties[id];
    if (!property) continue;
    areas.set(id, { ...area, ...property, visualTerrain: property.visualTerrain ?? area.visualTerrain
      ?? (property.terrain !== area.terrain ? area.terrain : undefined) });
  }
  return { ...currentPatch, areas };
}

watch(displayedAreaProperties, () => {
  if (!viewportRenderer || !rendererVisible || !currentPatchSupportsInteraction()) return;
  const patch = projectedViewportPatch();
  if (!patch) return;
  const options = { ...currentRenderOptions(), ...preparedViewOptions };
  updateRenderWarnings(viewportRenderer.refreshDisplayPatch(patch, options).warnings);
  invalidateTaxIncomeLayout();
  scheduleApplicationRender();
}, { flush: "post" });

function canRenderLayersLocally(): boolean {
  const patch = currentPatch;
  if (!patch || !currentPatchMatchesProps()) return false;
  return !props.layers.includes("labels") || patch.layers.includes("labels");
}

function currentPatchMatchesProps(): boolean {
  return currentPatchSupportsInteraction()
    && currentPatchIdentity?.dataRevision === effectiveMapDataRevision();
}

function currentPatchSupportsInteraction(): boolean {
  return !effectiveGameScene.value?.visualResourceError
    && currentPatchIdentity?.importId === props.importId
    && currentPatchIdentity.mapId === props.map.mapId
    && currentPatchIdentity.geometryRevision === (props.mapGeometryRevision ?? effectiveMapDataRevision())
    && currentPatchIdentity.width === props.map.width && currentPatchIdentity.height === props.map.height
    && currentPatchIdentity.gridSize === props.map.gridSize;
}

function invalidateTaxIncomeLayout(): void {
  if (taxIncomeEditor.value) taxIncomeLayoutRevision.value += 1;
}

function taxIncomeLayoutsForHitTest(): readonly ViewportTaxIncomeLayout[] {
  taxIncomeLayoutRevision.value += 1;
  return taxIncomeLayouts.value;
}

const taxIncomeLayouts = computed<ViewportTaxIncomeLayout[]>(() => {
  void taxIncomeLayoutRevision.value;
  const host = canvasHost.value;
  if (!props.showTaxIncome || !host || !currentPatch) {
    return [];
  }
  return viewportTaxIncomeLayouts(
    currentPatch,
    { width: host.clientWidth, height: host.clientHeight },
    presentedView,
    selectedAreaId
  );
});

const taxIncomeEditorStyle = computed<CSSProperties>(() => {
  const editor = taxIncomeEditor.value;
  if (!editor) return {};
  const layout = taxIncomeLayouts.value.find((candidate) => candidate.areaId === editor.areaId);
  if (!layout) return { display: "none" };
  if (!layout.visible) return { display: "none" };
  const rect = viewportTaxIncomeEditorRect(layout, editor.field);
  const scale = layout.screenScale;
  const fontSize = Math.max(1, VIEWPORT_TAX_INCOME_FONT_SIZE * scale);
  const paddingX = Math.max(0, 8 * scale);
  const paddingY = Math.max(0, 2 * scale);
  return {
    left: `${rect.x}px`,
    top: `${rect.y}px`,
    width: `${rect.width}px`,
    height: `${rect.height}px`,
    fontSize: `${fontSize}px`,
    padding: `${paddingY}px ${paddingX}px`,
    lineHeight: "1"
  };
});

function openTaxIncomeEditor(areaId: number, field: ViewportTaxIncomeField): void {
  const currentEditor = taxIncomeEditor.value;
  if (
    currentEditor
    && (currentEditor.areaId !== areaId || currentEditor.field !== field)
  ) {
    commitTaxIncomeEditor();
  }
  const area = currentPatch?.areas.get(areaId);
  if (!area) return;
  const income = resolveViewportTaxIncome(
    area,
    props.taxIncomeOverrides[String(areaId)]
  );
  const value = field === "tax" ? income.tax : income.industry;
  taxIncomeEditor.value = { areaId, field, draft: String(value) };
  invalidateTaxIncomeLayout();
  void nextTick(() => {
    const input = taxIncomeInput.value;
    if (!input) return;
    input.focus({ preventScroll: true });
    input.select();
  });
}

function cancelTaxIncomeEditor(): void {
  if (!taxIncomeEditor.value) return;
  taxIncomeEditor.value = null;
  invalidateTaxIncomeLayout();
  void nextTick(() => canvasHost.value?.focus({ preventScroll: true }));
}

function commitTaxIncomeEditor(focusCanvas = false): void {
  const editor = taxIncomeEditor.value;
  if (!editor) return;
  const raw = String(taxIncomeInput.value?.value ?? editor.draft ?? "");
  const parsed = raw.trim() === "" ? Number.NaN : Number(raw);
  const value = Number.isFinite(parsed) && Number.isInteger(parsed)
    ? Math.max(-9999, Math.min(9999, parsed))
    : null;
  const area = currentPatch?.areas.get(editor.areaId);
  const currentIncome = area
    ? resolveViewportTaxIncome(area, props.taxIncomeOverrides[String(editor.areaId)])
    : null;
  const currentValue = currentIncome
    ? (editor.field === "tax" ? currentIncome.tax : currentIncome.industry)
    : null;
  taxIncomeEditor.value = null;
  invalidateTaxIncomeLayout();
  if (value === null) {
    announce(
      "viewport.canvas.live.tax-income-invalid",
      "税收数值必须是 -9999 到 9999 的整数"
    );
    if (focusCanvas) void nextTick(() => canvasHost.value?.focus({ preventScroll: true }));
    return;
  }
  if (currentValue === value) {
    if (focusCanvas) void nextTick(() => canvasHost.value?.focus({ preventScroll: true }));
    return;
  }
  emit("tax-income-change", { areaId: editor.areaId, field: editor.field, value });
  if (focusCanvas) void nextTick(() => canvasHost.value?.focus({ preventScroll: true }));
}

function commitTaxIncomeEditorAndFocus(): void {
  commitTaxIncomeEditor(true);
}

function onTaxIncomeEditorBlur(): void {
  commitTaxIncomeEditor();
}

function onTaxIncomeEditorKeydown(event: KeyboardEvent): void {
  event.stopPropagation();
  if (event.key === "Enter") {
    event.preventDefault();
    commitTaxIncomeEditorAndFocus();
  } else if (event.key === "Escape") {
    event.preventDefault();
    cancelTaxIncomeEditor();
  }
}

function selectTaxIncomeArea(area: ViewportArea | null): void {
  if (taxIncomeEditor.value && taxIncomeEditor.value.areaId !== area?.id) {
    commitTaxIncomeEditor();
  }
  selectedAreaId = area?.id ?? null;
  viewportRenderer?.setSelectedArea(selectedAreaId);
  scheduleApplicationRender();
  emit("selection-change", area);
}

function onPointerDown(event: PointerEvent): void {
  if (event.button !== 0 && event.button !== 1) return;
  const host = canvasHost.value;
  if (!host) return;
  if (taxIncomeEditor.value && event.target !== taxIncomeInput.value) {
    commitTaxIncomeEditor();
  }
  if (tuningActive.value && tuningSession) tuningSession.surface.value = 'map';
  host.focus();
  if (event.pointerType === "touch") {
    touchPointers.set(event.pointerId, { x: event.clientX, y: event.clientY });
    host.setPointerCapture(event.pointerId);
    if (touchPointers.size >= 2) {
      beginPinchGesture();
      event.preventDefault();
      return;
    }
  }
  const shouldPan = tuningActive.value || props.interactionMode === "navigate" || event.button === 1 || spacePressed;
  if (!shouldPan && props.interactionDisabled) {
    touchPointers.delete(event.pointerId);
    if (host.hasPointerCapture(event.pointerId)) host.releasePointerCapture(event.pointerId);
    return;
  }
  if (!shouldPan) {
    if (props.interactionMode === "army-select") {
      host.setPointerCapture(event.pointerId);
      gestureState = { kind: "army-select", pointerId: event.pointerId };
      event.preventDefault();
      return;
    }
    if (props.interactionMode === "area-target") {
      host.setPointerCapture(event.pointerId);
      gestureState = { kind: "area-target", pointerId: event.pointerId };
      event.preventDefault();
      return;
    }
    if (props.interactionMode === "overlay-transform") {
      const point = pointerWorldPoint(event);
      if (!point) return;
      host.setPointerCapture(event.pointerId);
      gestureState = { kind: "overlay-transform", pointerId: event.pointerId };
      emit("overlay-pointer-down", point);
      event.preventDefault();
      return;
    }
    if (props.interactionMode === "area-brush") {
      const point = pointerWorldPoint(event);
      if (
        !point
        || !currentPatch
        || !currentPatchSupportsInteraction()
        || props.areaBrushRadius <= 0
      ) return;
      const sampler = new ScenarioAreaBrushSampler(currentPatch);
      const areaIds = new Set<number>();
      clearAreaBrushPreview();
      appendAreaBrushPreview(
        sampler.appendSegment(areaIds, point, point, props.areaBrushRadius)
      );
      host.setPointerCapture(event.pointerId);
      gestureState = {
        kind: "area-brush",
        pointerId: event.pointerId,
        lastPoint: point,
        areaIds,
        sampler
      };
      announce(
        "viewport.canvas.live.area-brush-drawing",
        `正在快速填色，已覆盖 ${areaIds.size} 个地块`,
        { count: areaIds.size }
      );
      event.preventDefault();
      return;
    }
    const cell = pointerRasterCell(event);
    if (!cell) return;
    const indices = new Set<number>();
    appendRasterBrushSegment(indices, props.map, cell, cell, props.brushSize);
    host.setPointerCapture(event.pointerId);
    gestureState = { kind: "raster", pointerId: event.pointerId, lastCell: cell, indices };
    announce(
      "viewport.canvas.live.raster-drawing",
      `正在绘制栅格笔划，已覆盖 ${indices.size} 个单元`,
      { count: indices.size }
    );
    event.preventDefault();
    return;
  }
  host.setPointerCapture(event.pointerId);
  gestureState = {
    kind: "pan",
    pointerId: event.pointerId,
    lastX: event.clientX,
    lastY: event.clientY,
    distance: 0,
    selectOnClick: event.button === 0 && !spacePressed && (tuningActive.value || props.interactionMode === "navigate")
  };
}

function onPointerMove(event: PointerEvent): void {
  const host = canvasHost.value;
  if (!host) return;
  const rect = host.getBoundingClientRect();
  const point = screenToWorld(event.clientX - rect.left, event.clientY - rect.top);
  if (event.pointerType === "touch" && touchPointers.has(event.pointerId)) {
    touchPointers.set(event.pointerId, { x: event.clientX, y: event.clientY });
    if (pinchState) {
      updatePinchGesture(rect);
      event.preventDefault();
      return;
    }
  }
  if (props.interactionMode === "area-brush") {
    areaBrushPreview.visible = point.x >= 0
      && point.y >= 0
      && point.x < props.map.width
      && point.y < props.map.height;
    areaBrushPreview.x = event.clientX - rect.left;
    areaBrushPreview.y = event.clientY - rect.top;
  } else if (areaBrushPreview.visible) {
    areaBrushPreview.visible = false;
  }
  schedulePointerCoordinate(
    point.x >= 0 && point.y >= 0 && point.x < props.map.width && point.y < props.map.height
      ? point
      : null
  );
  if (props.interactionMode === "area-target" && currentPatchSupportsInteraction()) {
    emitHoveredArea(viewportRenderer?.hitTest(point.x, point.y) ?? null);
  } else {
    emitHoveredArea(null);
  }
  if (!gestureState || gestureState.pointerId !== event.pointerId) return;
  if (gestureState.kind === "overlay-transform") {
    emit("overlay-pointer-move", point);
    return;
  }
  if (gestureState.kind === "army-select" || gestureState.kind === "area-target") return;
  if (gestureState.kind === "area-brush") {
    const threshold = scenarioAreaBrushPointThreshold(
      props.map.gridSize,
      props.areaBrushRadius
    );
    if (
      Math.hypot(
        point.x - gestureState.lastPoint.x,
        point.y - gestureState.lastPoint.y
      ) < threshold
    ) return;
    const addedAreaIds = gestureState.sampler.appendSegment(
      gestureState.areaIds,
      gestureState.lastPoint,
      point,
      props.areaBrushRadius
    );
    appendAreaBrushPreview(addedAreaIds);
    gestureState.lastPoint = point;
    announce(
      "viewport.canvas.live.area-brush-drawing",
      `正在快速填色，已覆盖 ${gestureState.areaIds.size} 个地块`,
      { count: gestureState.areaIds.size }
    );
    return;
  }
  if (gestureState.kind === "raster") {
    const cell = worldPointToRasterCell(props.map, point);
    if (!cell) return;
    if (cell.index === gestureState.lastCell.index) return;
    appendRasterBrushSegment(
      gestureState.indices,
      props.map,
      gestureState.lastCell,
      cell,
      props.brushSize
    );
    gestureState.lastCell = cell;
    announce(
      "viewport.canvas.live.raster-drawing",
      `正在绘制栅格笔划，已覆盖 ${gestureState.indices.size} 个单元`,
      { count: gestureState.indices.size }
    );
    return;
  }
  const deltaX = event.clientX - gestureState.lastX;
  const deltaY = event.clientY - gestureState.lastY;
  const movement = Math.hypot(deltaX, deltaY);
  const nextDistance = gestureState.distance + movement;
  gestureState.lastX = event.clientX;
  gestureState.lastY = event.clientY;
  gestureState.distance = nextDistance;
  panBy(deltaX, deltaY);
}

function onPointerUp(event: PointerEvent): void {
  const host = canvasHost.value;
  if (!host) return;
  if (event.pointerType === "touch") {
    touchPointers.delete(event.pointerId);
    if (pinchState) {
      if (host.hasPointerCapture(event.pointerId)) host.releasePointerCapture(event.pointerId);
      pinchState = null;
      gestureState = null;
      scheduleViewportQueryForViewChange(0);
      return;
    }
  }
  if (!gestureState || gestureState.pointerId !== event.pointerId) return;
  const completedGesture = gestureState;
  gestureState = null;
  if (host.hasPointerCapture(event.pointerId)) host.releasePointerCapture(event.pointerId);
  if (completedGesture.kind === "army-select") {
    if (props.interactionDisabled || !currentPatchSupportsInteraction()) return;
    const rect = host.getBoundingClientRect();
    const point = screenToWorld(event.clientX - rect.left, event.clientY - rect.top);
    const target = viewportRenderer?.hitTestArmy(point.x, point.y) ?? null;
    const area = target ? currentPatch?.areas.get(target.areaId) ?? null : null;
    emit("army-activate", target, area);
    announce(
      target
        ? "viewport.canvas.live.army-selected"
        : "viewport.canvas.live.army-missed",
      target ? "已选择兵模" : "当前位置没有兵模"
    );
    return;
  }
  if (completedGesture.kind === "area-target") {
    if (props.interactionDisabled || !currentPatchSupportsInteraction()) return;
    const rect = host.getBoundingClientRect();
    const screen = {
      x: event.clientX - rect.left,
      y: event.clientY - rect.top
    };
    const point = screenToWorld(screen.x, screen.y);
    const area = viewportRenderer?.hitTest(point.x, point.y) ?? null;
    if (props.showTaxIncome) {
      const incomeHit = hitViewportTaxIncome(taxIncomeLayoutsForHitTest(), screen);
      const incomeArea = incomeHit
        ? currentPatch?.areas.get(incomeHit.areaId) ?? area
        : area;
      selectTaxIncomeArea(incomeArea);
      if (incomeHit?.field && !props.interactionDisabled) {
        openTaxIncomeEditor(incomeHit.areaId, incomeHit.field);
      }
      emit("area-activate", incomeArea, point);
      return;
    }
    emit("area-activate", area, point);
    return;
  }
  if (completedGesture.kind === "overlay-transform") {
    const rect = host.getBoundingClientRect();
    emit(
      "overlay-pointer-up",
      screenToWorld(event.clientX - rect.left, event.clientY - rect.top)
    );
    return;
  }
  if (completedGesture.kind === "raster") {
    const indices = [...completedGesture.indices].sort((left, right) => left - right);
    if (!props.interactionDisabled && indices.length > 0) {
      emit("raster-stroke", indices);
      announce(
        "viewport.canvas.live.raster-submitted",
        `已提交覆盖 ${indices.length} 个单元的栅格笔划`,
        { count: indices.length }
      );
    }
    return;
  }
  if (completedGesture.kind === "area-brush") {
    const endpoint = pointerWorldPoint(event);
    if (endpoint && !props.interactionDisabled && currentPatchSupportsInteraction()) {
      completedGesture.sampler.appendSegment(
        completedGesture.areaIds, completedGesture.lastPoint, endpoint, props.areaBrushRadius
      );
    }
    const areaIds = [...completedGesture.areaIds].sort((left, right) => left - right);
    if (!props.interactionDisabled && areaIds.length > 0) {
      emit("area-stroke", areaIds);
      announce(
        "viewport.canvas.live.area-brush-submitted",
        `已提交覆盖 ${areaIds.length} 个地块的快速填色笔划`,
        { count: areaIds.length }
      );
    }
    return;
  }
  const wasClick = completedGesture.selectOnClick && completedGesture.distance < 5;
  if (wasClick) {
    if (!currentPatchSupportsInteraction()) {
      selectedAreaId = null;
      viewportRenderer?.setSelectedArea(null);
      scheduleApplicationRender();
      emit("selection-change", null);
      return;
    }
    const rect = host.getBoundingClientRect();
    const screen = {
      x: event.clientX - rect.left,
      y: event.clientY - rect.top
    };
    const point = screenToWorld(screen.x, screen.y);
    const area = viewportRenderer?.hitTest(point.x, point.y) ?? null;
    if (props.showTaxIncome) {
      const incomeHit = hitViewportTaxIncome(taxIncomeLayoutsForHitTest(), screen);
      const incomeArea = incomeHit
        ? currentPatch?.areas.get(incomeHit.areaId) ?? area
        : area;
      selectTaxIncomeArea(incomeArea);
      if (incomeHit?.field && !props.interactionDisabled) {
        openTaxIncomeEditor(incomeHit.areaId, incomeHit.field);
      }
      emit("area-activate", incomeArea);
      return;
    }
    selectedAreaId = area?.id ?? null;
    viewportRenderer?.setSelectedArea(selectedAreaId);
    scheduleApplicationRender();
    emit("selection-change", area);
    if (!tuningActive.value) emit("area-activate", area);
  } else {
    scheduleViewportQueryForViewChange(0);
  }
}

function onTuningAreaSelected(areaId: number): void {
  if (!tuningActive.value || !currentPatchSupportsInteraction()) return;
  const area = currentPatch?.areas.get(areaId);
  if (!area) return;
  selectedAreaId = area.id;
  viewportRenderer?.setSelectedArea(area.id);
  scheduleApplicationRender();
  emit('selection-change', area);
}

function onPointerCancel(event: PointerEvent): void {
  touchPointers.delete(event.pointerId);
  if (pinchState) {
    const host = canvasHost.value;
    if (host?.hasPointerCapture(event.pointerId)) host.releasePointerCapture(event.pointerId);
    pinchState = null;
    gestureState = null;
    scheduleViewportQueryForViewChange(0);
    return;
  }
  if (gestureState?.pointerId !== event.pointerId) return;
  const host = canvasHost.value;
  if (host?.hasPointerCapture(event.pointerId)) host.releasePointerCapture(event.pointerId);
  const canceledKind = gestureState.kind;
  gestureState = null;
  if (canceledKind === "overlay-transform") {
    emit("overlay-pointer-cancel");
    return;
  }
  if (canceledKind === "pan") scheduleViewportQueryForViewChange(0);
  else if (canceledKind === "raster") {
    announce("viewport.canvas.live.raster-canceled", "已取消栅格笔划");
  } else if (canceledKind === "area-brush") {
    clearAreaBrushPreview();
    announce("viewport.canvas.live.area-brush-canceled", "已取消快速填色笔划");
  }
}

function onPointerLeave(): void {
  areaBrushPreview.visible = false;
  emitHoveredArea(null);
  if (!gestureState) schedulePointerCoordinate(null);
}

function emitHoveredArea(area: ViewportArea | null): void {
  const nextId = area?.id ?? null;
  if (nextId === hoveredAreaId) return;
  hoveredAreaId = nextId;
  emit("area-hover", area);
}

function schedulePointerCoordinate(point: ViewportPoint | null): void {
  if (disposed) return;
  pendingPointerCoordinate = point;
  pointerCoordinatePending = true;
  if (pointerFrame !== null) return;
  pointerFrame = window.requestAnimationFrame(() => {
    pointerFrame = null;
    if (!pointerCoordinatePending) return;
    pointerCoordinatePending = false;
    const pending = pendingPointerCoordinate;
    pendingPointerCoordinate = null;
    if (disposed) return;
    const key = pending ? `${Math.round(pending.x)}:${Math.round(pending.y)}` : "";
    if (key === lastPointerEmissionKey) return;
    lastPointerEmissionKey = key;
    emit("pointer-coordinate", pending);
  });
}

function onWheel(event: WheelEvent): void {
  if (event.defaultPrevented) return;
  const host = canvasHost.value;
  if (!host) return;
  event.preventDefault();
  const rect = host.getBoundingClientRect();
  zoomAt(
    Math.exp(-event.deltaY * 0.0015),
    event.clientX - rect.left,
    event.clientY - rect.top
  );
}

function onContextMenu(event: MouseEvent): void {
  const host = canvasHost.value;
  if (!host) return;
  event.preventDefault();
  const rect = host.getBoundingClientRect();
  const x = event.clientX - rect.left;
  const y = event.clientY - rect.top;
  const point = screenToWorld(x, y);
  const area = currentPatchSupportsInteraction()
    ? viewportRenderer?.hitTest(point.x, point.y) ?? null
    : null;
  selectedAreaId = area?.id ?? selectedAreaId;
  if (area) {
    viewportRenderer?.setSelectedArea(area.id);
    scheduleApplicationRender();
    emit("selection-change", area);
  }
  emit("context-menu", { x, y, point, area });
}

function onKeydown(event: KeyboardEvent): void {
  if (tuningActive.value) {
    objectTuning.value?.keydown(event);
    if (event.defaultPrevented) { event.stopPropagation(); return; }
  }
  
  if (event.target instanceof Element && event.target.closest(".map-render-warning")) return;
  if (event.key === "ContextMenu" || (event.shiftKey && event.key === "F10")) {
    const host = canvasHost.value;
    if (!host) return;
    event.preventDefault();
    const x = host.clientWidth / 2;
    const y = host.clientHeight / 2;
    const area = !currentPatchSupportsInteraction()
      ? null
      : selectedAreaId === null
      ? viewportRenderer?.hitTest(view.centerX, view.centerY) ?? null
      : currentPatch?.areas.get(selectedAreaId) ?? null;
    const point = area
      ? {
          x: area.bounds.x + area.bounds.width / 2,
          y: area.bounds.y + area.bounds.height / 2
        }
      : screenToWorld(x, y);
    emit("context-menu", { x, y, point, area });
    return;
  }
  if (event.code === "Space") {
    spacePressed = true;
    event.preventDefault();
    return;
  }
  const step = event.shiftKey ? 192 : 64;
  if (event.key === "ArrowLeft") panBy(step, 0);
  else if (event.key === "ArrowRight") panBy(-step, 0);
  else if (event.key === "ArrowUp") panBy(0, step);
  else if (event.key === "ArrowDown") panBy(0, -step);
  else if (event.key === "+" || event.key === "=") zoomIn();
  else if (event.key === "-") zoomOut();
  else if (event.key === "0") fitToView();
  else return;
  event.preventDefault();
  scheduleViewportQueryForViewChange();
}

function onKeyup(event: KeyboardEvent): void {
  if (event.target instanceof Element && event.target.closest(".map-render-warning")) return;
  if (event.code !== "Space") return;
  spacePressed = false;
  event.preventDefault();
}

function onBlur(): void {
  spacePressed = false;
}

function screenToWorld(screenX: number, screenY: number): ViewportPoint {
  const host = canvasHost.value;
  if (!host) return { x: 0, y: 0 };
  return {
    x: presentedView.centerX + (screenX - host.clientWidth / 2) / presentedView.zoom,
    y: presentedView.centerY + (screenY - host.clientHeight / 2) / presentedView.zoom
  };
}

function pointerRasterCell(event: PointerEvent): RasterCell | null {
  const host = canvasHost.value;
  if (!host) return null;
  const rect = host.getBoundingClientRect();
  return worldPointToRasterCell(
    props.map,
    screenToWorld(event.clientX - rect.left, event.clientY - rect.top)
  );
}

function pointerWorldPoint(event: PointerEvent): ViewportPoint | null {
  const host = canvasHost.value;
  if (!host) return null;
  const rect = host.getBoundingClientRect();
  const point = screenToWorld(event.clientX - rect.left, event.clientY - rect.top);
  return point.x >= 0
    && point.y >= 0
    && point.x < props.map.width
    && point.y < props.map.height
    ? point
    : null;
}

function beginPinchGesture(): void {
  const entries = [...touchPointers.entries()].slice(0, 2);
  if (entries.length < 2) return;
  const firstEntry = entries[0];
  const secondEntry = entries[1];
  if (!firstEntry || !secondEntry) return;
  const [firstId, first] = firstEntry;
  const [secondId, second] = secondEntry;
  if (gestureState?.kind === "raster") {
    announce("viewport.canvas.live.raster-canceled", "已取消栅格笔划");
  } else if (gestureState?.kind === "area-brush") {
    clearAreaBrushPreview();
    announce("viewport.canvas.live.area-brush-canceled", "已取消快速填色笔划");
  }
  gestureState = null;
  areaBrushPreview.visible = false;
  pinchState = {
    pointerIds: [firstId, secondId],
    lastDistance: Math.max(1, Math.hypot(second.x - first.x, second.y - first.y)),
    lastMidpointX: (first.x + second.x) / 2,
    lastMidpointY: (first.y + second.y) / 2
  };
}

function updatePinchGesture(rect: DOMRect): void {
  const state = pinchState;
  if (!state) return;
  const first = touchPointers.get(state.pointerIds[0]);
  const second = touchPointers.get(state.pointerIds[1]);
  if (!first || !second) return;
  const midpointX = (first.x + second.x) / 2;
  const midpointY = (first.y + second.y) / 2;
  const distance = Math.max(1, Math.hypot(second.x - first.x, second.y - first.y));
  panBy(midpointX - state.lastMidpointX, midpointY - state.lastMidpointY);
  zoomAt(distance / state.lastDistance, midpointX - rect.left, midpointY - rect.top);
  state.lastDistance = distance;
  state.lastMidpointX = midpointX;
  state.lastMidpointY = midpointY;
}

function handleSharedApplicationOwnershipLost(): void {
  if (rendererVisible) suspendRenderer();
}

function handleSharedApplicationContextInvalidated(wasActive: boolean): void {
  const shouldRemount = wasActive && rendererVisible && rendererLifecycleActive && !disposed;
  const recoveryView = {
    centerX: view.centerX,
    centerY: view.centerY,
    zoom: view.zoom
  };
  disposed = true;
  disposeRenderer();
  rendererLifecycleActive = false;
  if (!shouldRemount) return;
  rendererLifecycleActive = true;
  rendererVisible = true;
  disposed = false;
  window.setTimeout(() => {
    if (disposed || !rendererLifecycleActive || !rendererVisible) return;
    void mountRenderer(recoveryView);
  }, 0);
}

async function mountRenderer(
  recoveryView?: { centerX: number; centerY: number; zoom: number }
): Promise<void> {
  const host = canvasHost.value;
  if (!host || disposed) return;
  recordMapLoadBenchmarkStage(props.map, "renderer-mount", { width: host.clientWidth, height: host.clientHeight });
  const sequence = ++rendererMountSequence;
  pendingRendererMountSequence = sequence;
  const acquireSequence = ++applicationAcquireSequence;
  loading.value = true;
  errorMessage.value = "";
  announce("viewport.canvas.live.initializing", "正在初始化地图渲染器");
  try {
    const app = await acquireSharedMapApplication(
      sharedMapApplicationOwner,
      host,
      {
        width: Math.max(1, host.clientWidth),
        height: Math.max(1, host.clientHeight),
        resolution: mapRenderResolution(host.clientWidth, host.clientHeight)
      },
      sharedMapApplicationCallbacks
    );
    if (
      disposed
      || sequence !== rendererMountSequence
      || acquireSequence !== applicationAcquireSequence
      || canvasHost.value !== host
      || !isSharedMapApplicationOwner(sharedMapApplicationOwner)
    ) {
      if (
        sequence === rendererMountSequence
        && acquireSequence === applicationAcquireSequence
      ) {
        releaseSharedMapApplication(sharedMapApplicationOwner);
      }
      return;
    }
    const renderer = new ViewportRenderer(app);
    application = app;
    viewportRenderer = renderer;
    
    
    lastRendererWidth = app.screen.width;
    lastRendererHeight = app.screen.height;
    visualDetailPrefetchPending = false;
    visualDetailPrefetchInvalidated = false;
    visualDetailPrefetchRetryAfter = 0;
    visualDetailPrefetchTarget = null;
    renderer.setPresentationActive(true);
    resizeObserver?.disconnect();
    resizeObserver = new ResizeObserver(scheduleRendererResize);
    resizeObserver.observe(host);
    if (recoveryView) {
      view.centerX = recoveryView.centerX;
      view.centerY = recoveryView.centerY;
      view.zoom = recoveryView.zoom;
      applyView();
      scheduleViewportQueryForViewChange(0);
    } else {
      fitToConfiguredScale();
    }
    schedulePreviewLocate();
  } catch (error) {
    if (
      disposed
      || sequence !== rendererMountSequence
      || canvasHost.value !== host
    ) return;
    if (!host.isConnected || host.clientWidth <= 0 || host.clientHeight <= 0) {
      suspendRenderer();
      return;
    }
    try {
      viewportRenderer?.setPresentationActive(false);
      viewportRenderer?.destroy();
    } catch {
      
    }
    releaseSharedMapApplication(sharedMapApplicationOwner);
    application = null;
    viewportRenderer = null;
    loading.value = false;
    errorMessage.value = errorText(error);
    appLogger.error("map.renderer", "地图渲染器初始化失败", error, {
      importId: props.importId,
      mapId: props.map.mapId
    });
    if (!hasRenderedFrame.value) emit("load-error", errorMessage.value);
    announce("viewport.canvas.live.load-failed", `地图渲染器初始化失败：${errorMessage.value}`, {
      error: errorMessage.value
    });
  } finally {
    if (pendingRendererMountSequence === sequence) {
      pendingRendererMountSequence = null;
    }
  }
}

function scheduleRendererResize(): void {
  if (
    disposed
    || !rendererVisible
    || resizeFrame !== null
    || !isSharedMapApplicationOwner(sharedMapApplicationOwner)
  ) return;
  resizeFrame = window.requestAnimationFrame(() => {
    resizeFrame = null;
    const host = canvasHost.value;
    const app = application;
    if (
      !host
      || !app
      || disposed
      || !isSharedMapApplicationOwner(sharedMapApplicationOwner)
    ) return;
    const width = Math.max(1, host.clientWidth);
    const height = Math.max(1, host.clientHeight);
    if (width === lastRendererWidth && height === lastRendererHeight) return;
    lastRendererWidth = width;
    lastRendererHeight = height;
    const resolution = mapRenderResolution(width, height);
    app.renderer.resize(width, height, resolution);
    viewportRenderer?.setRenderResolution(resolution);
    if (fitMultiplier !== null && !applyFittedView(fitMultiplier, width, height)) return;
    presentView(view);
    invalidateTaxIncomeLayout();
    scheduleVisualResourceTrim();
    if (renderFrame !== null) {
      window.cancelAnimationFrame(renderFrame);
      renderFrame = null;
    }
    renderApplicationFrame();
    scheduleViewportQueryForViewChange();
  });
}

function errorText(error: unknown): string {
  if (error instanceof Error) return error.message;
  if (typeof error === "object" && error && "message" in error) {
    return String((error as { message: unknown }).message);
  }
  return String(error);
}

function isViewportRevisionConflict(error: unknown): boolean {
  if (typeof error !== "object" || error === null) return false;
  if ("code" in error && (error as { code?: unknown }).code === "REVISION_CONFLICT") {
    return true;
  }
  return "message" in error
    && /(?:视口查询|请求)\s*revision\s*\d+\s*(?:已过期|与当前)/iu.test(
      String((error as { message?: unknown }).message ?? "")
    );
}

function clamp(value: number, minimum: number, maximum: number): number {
  return Math.min(maximum, Math.max(minimum, value));
}

function mapRenderResolution(width: number, height: number): number {
  const cssPixels = Math.max(1, width * height);
  const pixelBudgetResolution = Math.sqrt(MAX_RENDER_SURFACE_PIXELS / cssPixels);
  const deviceResolution = Math.max(1, window.devicePixelRatio || 1);
  const target = Math.max(
    1,
    Math.min(deviceResolution, MAX_RENDER_RESOLUTION, pixelBudgetResolution)
  );
  if (target >= Math.min(deviceResolution, MAX_RENDER_RESOLUTION) - 0.000_001) {
    return Math.min(deviceResolution, MAX_RENDER_RESOLUTION);
  }
  return Math.max(1, Math.floor(target * 4) / 4);
}

function normalizedDisplayScale(value: number): number {
  return Number.isFinite(value) ? clamp(value, 0.75, 3) : 1;
}

function disposeRenderer(): void {
  stopPreviewPulse();
  stopPreviewLocate();
  rendererMountSequence += 1;
  pendingRendererMountSequence = null;
  applicationAcquireSequence += 1;
  requestSequence += 1;
  viewportRequestInFlight = false;
  viewportRequestQueued = false;
  viewportRequestInvalidated = false;
  viewportRequestAbortController?.abort();
  viewportRequestAbortController = null;
  queuedViewportQueryDelay = null;
  if (queryTimer !== null) window.clearTimeout(queryTimer);
  queryTimer = null;
  if (resizeFrame !== null) window.cancelAnimationFrame(resizeFrame);
  if (renderFrame !== null) window.cancelAnimationFrame(renderFrame);
  if (pointerFrame !== null) window.cancelAnimationFrame(pointerFrame);
  if (visualResourceTrimTimer !== null) window.clearTimeout(visualResourceTrimTimer);
  if (hiddenRendererReleaseTimer !== null) {
    window.clearTimeout(hiddenRendererReleaseTimer);
  }
  resizeFrame = null;
  renderFrame = null;
  pointerFrame = null;
  visualResourceTrimTimer = null;
  hiddenRendererReleaseTimer = null;
  pendingPointerCoordinate = null;
  pointerCoordinatePending = false;
  visualDetailPrefetchPending = false;
  visualDetailPrefetchInvalidated = false;
  visualDetailPrefetchRetryAfter = 0;
  visualDetailPrefetchTarget = null;
  resizeObserver?.disconnect();
  resizeObserver = null;
  const host = canvasHost.value;
  if (gestureState && host?.hasPointerCapture(gestureState.pointerId)) {
    host.releasePointerCapture(gestureState.pointerId);
  }
  for (const pointerId of touchPointers.keys()) {
    if (host?.hasPointerCapture(pointerId)) host.releasePointerCapture(pointerId);
  }
  touchPointers.clear();
  pinchState = null;
  gestureState = null;
  spacePressed = false;
  areaBrushPreview.visible = false;
  try {
    viewportRenderer?.setPresentationActive(false);
    viewportRenderer?.destroy();
  } catch {
    
  }
  releaseSharedMapApplication(sharedMapApplicationOwner);
  viewportRenderer = null;
  application = null;
  currentPatch = null;
  taxIncomeEditor.value = null;
  invalidateTaxIncomeLayout();
  currentPatchIdentity = null;
  currentPatchVisualRevision = null;
  lastViewportRequestKey = null;
  lastViewEmissionKey = null;
  lastPointerEmissionKey = null;
  lastRendererWidth = 0;
  lastRendererHeight = 0;
  renderWarnings.value = [];
  hasRenderedFrame.value = false;
  readyEmitted = false;
}

async function resumeRenderer(): Promise<void> {
  const host = canvasHost.value;
  const renderer = viewportRenderer;
  if (!host || !renderer || disposed || !rendererLifecycleActive || !rendererVisible) return;
  const acquireSequence = ++applicationAcquireSequence;
  try {
    const app = await acquireSharedMapApplication(
      sharedMapApplicationOwner,
      host,
      {
        width: Math.max(1, host.clientWidth),
        height: Math.max(1, host.clientHeight),
        resolution: mapRenderResolution(host.clientWidth, host.clientHeight)
      },
      sharedMapApplicationCallbacks
    );
    if (
      acquireSequence !== applicationAcquireSequence
      || disposed
      || !rendererLifecycleActive
      || !rendererVisible
      || viewportRenderer !== renderer
      || canvasHost.value !== host
      || !isSharedMapApplicationOwner(sharedMapApplicationOwner)
    ) {
      if (acquireSequence === applicationAcquireSequence) {
        deactivateSharedMapApplication(sharedMapApplicationOwner);
      }
      return;
    }
    application = app;
    renderer.setPresentationActive(true);
    renderer.setRenderResolution(app.renderer.resolution);
    const clip = currentViewportClip();
    const retainedViewReady = lastRendererWidth === host.clientWidth && lastRendererHeight === host.clientHeight
      && preparedRenderResolution === app.renderer.resolution
      && currentPatchCanServe(clip) && currentPatchVisualRevision === effectiveMapVisualRevision()
      && preparedViewOptions?.zoom === view.zoom
      && preparedViewOptions.viewportClip.left === clip.left && preparedViewOptions.viewportClip.top === clip.top
      && preparedViewOptions.viewportClip.right === clip.right && preparedViewOptions.viewportClip.bottom === clip.bottom
      && !effectiveGameScene.value?.visualResourcesPending && renderer.hasPreparedGameAtlases(effectiveGameScene.value);
    if (window.__CE_MAP_LOAD_BENCHMARK__) appLogger.audit("map.benchmark.resume", "地图保留画面接纳条件", {
      retainedViewReady, retainedSize: [lastRendererWidth, lastRendererHeight], size: [host.clientWidth, host.clientHeight],
      resolution: [preparedRenderResolution, app.renderer.resolution], patchReady: currentPatchCanServe(clip),
      visualRevision: [currentPatchVisualRevision, effectiveMapVisualRevision()], zoom: [preparedViewOptions?.zoom, view.zoom],
      preparedClip: preparedViewOptions?.viewportClip, clip, pending: effectiveGameScene.value?.visualResourcesPending,
      atlasesReady: renderer.hasPreparedGameAtlases(effectiveGameScene.value)
    });
    if (!retainedViewReady) {
      lastRendererWidth = 0;
      lastRendererHeight = 0;
    }
    resizeObserver?.observe(host);
    
    if (currentPatch && currentPatchSupportsInteraction()) {
      presentView(view);
      if (renderer.hasPreparedGameAtlases(effectiveGameScene.value)) renderer.setGameScene(effectiveGameScene.value);
      refreshAreaPreview();
      renderApplicationFrame();
    }
    
    
    if (retainedViewReady) {
      schedulePreviewLocate();
      return;
    }
    if (!currentPatch || !currentPatchMatchesProps()) {
      fitToConfiguredScale();
      schedulePreviewLocate();
      return;
    }
    scheduleRendererResize();
    applyView();
    scheduleViewportQueryForViewChange(0);
    schedulePreviewLocate();
  } catch (error) {
    if (acquireSequence !== applicationAcquireSequence || disposed) return;
    if (!host.isConnected || host.clientWidth <= 0 || host.clientHeight <= 0) {
      suspendRenderer();
      return;
    }
    renderer.setPresentationActive(false);
    deactivateSharedMapApplication(sharedMapApplicationOwner);
    application = null;
    loading.value = false;
    errorMessage.value = errorText(error);
    appLogger.error("map.renderer", "地图渲染器恢复失败", error, {
      importId: props.importId,
      mapId: props.map.mapId
    });
    emit("load-error", errorMessage.value);
    announce("viewport.canvas.live.load-failed", `地图渲染器恢复失败：${errorMessage.value}`, {
      error: errorMessage.value
    });
  }
}

function activateRenderer(): void {
  const host = canvasHost.value;
  if (!host?.isConnected) return;
  if (!rendererVisible) readyEmitted = false;
  if (hiddenRendererReleaseTimer !== null) {
    window.clearTimeout(hiddenRendererReleaseTimer);
    hiddenRendererReleaseTimer = null;
  }
  rendererVisible = true;
  if (rendererLifecycleActive && viewportRenderer) {
    suspendedRendererView = null;
    void resumeRenderer();
    return;
  }
  if (rendererLifecycleActive && pendingRendererMountSequence !== null) return;
  rendererLifecycleActive = true;
  disposed = false;
  const suspended = suspendedRendererView;
  suspendedRendererView = null;
  const recoveryView = suspended
    && suspended.importId === props.importId
    && suspended.mapId === props.map.mapId
    && fitMultiplier === null
    ? {
        centerX: suspended.centerX,
        centerY: suspended.centerY,
        zoom: suspended.zoom
      }
    : undefined;
  void mountRenderer(recoveryView);
}

function suspendRenderer(): void {
  stopPreviewLocate();
  stopPreviewPulse();
  if (!rendererLifecycleActive || !rendererVisible) return;
  rendererVisible = false;
  rendererMountSequence += 1;
  pendingRendererMountSequence = null;
  applicationAcquireSequence += 1;
  requestSequence += 1;
  if (viewportRequestInFlight) lastViewportRequestKey = null;
  viewportRequestAbortController?.abort();
  viewportRequestAbortController = null;
  
  
  viewportRequestInFlight = false;
  loading.value = false;
  viewportRequestQueued = false;
  viewportRequestInvalidated = false;
  queuedViewportQueryDelay = null;
  if (queryTimer !== null) window.clearTimeout(queryTimer);
  if (resizeFrame !== null) window.cancelAnimationFrame(resizeFrame);
  if (renderFrame !== null) window.cancelAnimationFrame(renderFrame);
  if (pointerFrame !== null) window.cancelAnimationFrame(pointerFrame);
  if (visualResourceTrimTimer !== null) window.clearTimeout(visualResourceTrimTimer);
  queryTimer = null;
  resizeFrame = null;
  renderFrame = null;
  pointerFrame = null;
  visualResourceTrimTimer = null;
  pendingPointerCoordinate = null;
  pointerCoordinatePending = false;
  visualDetailPrefetchPending = false;
  visualDetailPrefetchInvalidated = false;
  visualDetailPrefetchRetryAfter = 0;
  resizeObserver?.disconnect();
  viewportRenderer?.setPresentationActive(false);
  deactivateSharedMapApplication(sharedMapApplicationOwner);
  suspendedRendererView = {
    importId: props.importId,
    mapId: props.map.mapId,
    centerX: view.centerX,
    centerY: view.centerY,
    zoom: view.zoom
  };
  scheduleHiddenRendererRelease();
}

function scheduleHiddenRendererRelease(forceRelease = false): void {
  if (hiddenRendererReleaseTimer !== null) {
    window.clearTimeout(hiddenRendererReleaseTimer);
    hiddenRendererReleaseTimer = null;
  }
  
  
  if (props.retainOnDeactivate && !resourcePolicy.memoryPressureActive && !forceRelease) return;
  const delay = resourcePolicy.hiddenResourceReleaseDelayMs;
  hiddenRendererReleaseTimer = window.setTimeout(() => {
    hiddenRendererReleaseTimer = null;
    if (rendererVisible || !rendererLifecycleActive) return;
    rendererLifecycleActive = false;
    disposed = true;
    disposeRenderer();
  }, delay);
}

function deactivateRenderer(): void {
  stopPreviewLocate();
  stopPreviewPulse();
  suspendedRendererView = null;
  if (!rendererLifecycleActive) {
    if (hiddenRendererReleaseTimer !== null) {
      window.clearTimeout(hiddenRendererReleaseTimer);
      hiddenRendererReleaseTimer = null;
    }
    return;
  }
  rendererVisible = false;
  rendererLifecycleActive = false;
  disposed = true;
  disposeRenderer();
}

watch(
  [
    () => props.importId,
    () => props.map.mapId,
    () => props.map.width,
    () => props.map.height,
    () => props.map.gridSize
  ] as const,
  () => {
    clearAreaBrushPreview();
    readyEmitted = false;
    hasRenderedFrame.value = false;
    visualDetailPrefetchPending = false;
    visualDetailPrefetchInvalidated = false;
    visualDetailPrefetchRetryAfter = 0;
    visualDetailPrefetchTarget = null;
    preparedViewOptions = null;
    requestSequence += 1;
    currentPatch = null;
    mapDisplayBounds = null;
    taxIncomeEditor.value = null;
    invalidateTaxIncomeLayout();
    currentPatchIdentity = null;
    currentPatchVisualRevision = null;
    revisionConflictRetryCount = 0;
    lastViewportRequestKey = null;
    selectedAreaId = props.selectedAreaId;
    emit("selection-change", null);
    fitToConfiguredScale();
  }
);

watch(
  () => props.displayScale,
  (next, previous) => {
    if (!rendererVisible || !viewportRenderer) return;
    if (fitMultiplier !== null) {
      fitToScale(normalizedDisplayScale(next));
      return;
    }
    const factor = normalizedDisplayScale(next) / normalizedDisplayScale(previous);
    if (Math.abs(factor - 1) < 0.0001) return;
    zoomAt(factor);
  }
);

watch(
  () => props.selectedAreaId,
  (areaId) => {
    if (taxIncomeEditor.value && taxIncomeEditor.value.areaId !== areaId) {
      commitTaxIncomeEditor();
    }
    selectedAreaId = areaId;
    viewportRenderer?.setSelectedArea(areaId);
    invalidateTaxIncomeLayout();
    scheduleApplicationRender();
  },
  { immediate: true }
);

watch(
  () => props.highlightedAreaIds,
  (areaIds) => {
    viewportRenderer?.setHighlightedAreas(areaIds);
    scheduleApplicationRender();
  },
  { immediate: true }
);

watch([
  () => props.previewAreaId,
  () => props.importId,
  () => props.map.mapId,
  () => props.mapGeometryRevision ?? effectiveMapDataRevision(),
  () => props.map.width,
  () => props.map.height,
  () => props.map.gridSize,
  () => displayWorkspace.projectSessionGeneration
], () => {
  stopPreviewPulse();
  refreshAreaPreview();
  schedulePreviewLocate();
}, { immediate: true });

watch(
  () => props.overlays,
  (overlays) => {
    if (!viewportRenderer || !currentPatchSupportsInteraction()) return;
    updateRenderWarnings(viewportRenderer.setOverlays(overlays).warnings);
    scheduleApplicationRender();
  }
);

watch(
  () => [props.showTaxIncome, props.taxIncomeOverrides] as const,
  ([visible, overrides]) => {
    if (!visible) {
      cancelTaxIncomeEditor();
    }
    invalidateTaxIncomeLayout();
    if (!viewportRenderer || !currentPatchSupportsInteraction()) return;
    updateRenderWarnings(
      viewportRenderer.setTaxIncomeOverlay(visible, overrides).warnings
    );
    scheduleApplicationRender();
  },
  { deep: true }
);

watch(
  effectiveGameScene,
  (gameScene, previous) => {
    if (!viewportRenderer) return;
    const requiresVisualPrepare = !viewportRenderer.hasPreparedGameAtlases(gameScene);
    if (requiresVisualPrepare || gameScene?.visualResourceError || previous?.visualResourceError) {
      scheduleViewportQuery(0);
      return;
    }
    
    if (currentPatchIdentity?.importId !== props.importId || currentPatchIdentity.mapId !== props.map.mapId) return;
    updateRenderWarnings(viewportRenderer.setGameScene(gameScene).warnings);
    scheduleApplicationRender();
  }
);

watch(fixedMapLayoutError, message => {
  if (rendererVisible) emit("preview-error", message);
});

watch(() => [effectiveGameScene.value?.scenarioIdentity, effectiveGameScene.value?.scenario?.id, effectiveGameScene.value?.scenario?.fileName], () => {
  readyEmitted = false;
  if (visualDetailPrefetchPending) {
    visualDetailPrefetchPending = false;
    visualDetailPrefetchInvalidated = false;
    visualDetailPrefetchTarget = null;
    visualDetailPrefetchRetryAfter = 0;
    if (viewportRequestInFlight) {
      requestSequence += 1;
      viewportRequestInvalidated = true;
      viewportRequestAbortController?.abort();
    }
    scheduleViewportQuery(0);
  }
  scheduleApplicationRender();
});

watch(
  () => props.revision,
  () => {
    if (props.mapDataRevision !== undefined || props.mapVisualRevision !== undefined) return;
    if (!viewportRequestInFlight && currentPatchMatchesProps()) return;
    lastViewportRequestKey = null;
    scheduleViewportQuery(0);
  }
);

watch(
  () => props.mapDataRevision,
  () => {
    invalidateTaxIncomeLayout();
    lastViewportRequestKey = null;
    scheduleViewportQuery(0);
  }
);

watch(
  () => props.mapGeometryRevision,
  () => {
    gestureState = null;
    clearAreaBrushPreview();
    lastViewportRequestKey = null;
    scheduleViewportQuery(0);
  }
);

watch(
  () => props.mapVisualRevision,
  () => {
    lastViewportRequestKey = null;
    invalidateTaxIncomeLayout();
    scheduleViewportQuery(0);
  }
);

watch(
  () => props.layers.join("|"),
  () => {
    const queryPending = queryTimer !== null || loading.value;
    if (canRenderLayersLocally()) {
      renderCurrentPatch();
      if (queryPending) scheduleViewportQuery(0);
      return;
    }
    scheduleViewportQuery(0);
  }
);

watch(
  () => [props.interactionMode, props.interactionDisabled] as const,
  () => {
    areaBrushZoom.value = presentedView.zoom;
    if (props.interactionDisabled) cancelTaxIncomeEditor();
    let canceledAreaBrush = false;
    if (gestureState && gestureState.kind !== "pan") {
      canceledAreaBrush = gestureState.kind === "area-brush";
      const host = canvasHost.value;
      if (host?.hasPointerCapture(gestureState.pointerId)) {
        host.releasePointerCapture(gestureState.pointerId);
      }
      gestureState = null;
      announce("viewport.canvas.live.tool-updated", "地图工具状态已更新");
    }
    if (props.interactionMode !== "area-brush" || canceledAreaBrush) {
      clearAreaBrushPreview();
    }
    areaBrushPreview.visible = props.interactionMode === "area-brush" && !props.interactionDisabled;
    if (areaBrushPreview.visible && areaBrushPreview.x === 0 && areaBrushPreview.y === 0) {
      areaBrushPreview.x = (canvasHost.value?.clientWidth ?? 0) / 2;
      areaBrushPreview.y = (canvasHost.value?.clientHeight ?? 0) / 2;
    }
    if (props.interactionMode !== "area-target" || props.interactionDisabled) {
      emitHoveredArea(null);
    }
    scheduleInteractiveViewportQuery();
  }
);

watch(
  () => props.areaBrushRadius,
  () => {
    areaBrushZoom.value = presentedView.zoom;
  }
);

watch(
  () => [props.areaBrushRgba, props.areaBrushClosed],
  () => {
    if (gestureState?.kind !== "area-brush") return;
    clearAreaBrushPreview();
    appendAreaBrushPreview([...gestureState.areaIds]);
  }
);

watch(
  () => [
    resourcePolicy.mode,
    resourcePolicy.memoryPressureActive,
    resourcePolicy.releaseEpoch
  ] as const,
  (next, previous) => {
    if (!rendererVisible && rendererLifecycleActive) scheduleHiddenRendererRelease(next[2] !== previous[2]);
    if (rendererVisible && rendererLifecycleActive) scheduleViewportQuery(0);
  },
  { flush: "post" }
);

watch(
  () => [resourcePolicy.performanceTextureBudgetBytes, resourcePolicy.mode, resourcePolicy.memoryPressureActive] as const,
  () => {
    const needsRefresh = viewportRenderer?.updateTextureBudget(
      resourcePolicy.mode === "performance" && !resourcePolicy.memoryPressureActive
        ? resourcePolicy.performanceTextureBudgetBytes : undefined
    );
    if (needsRefresh && rendererVisible && rendererLifecycleActive) scheduleViewportQuery(0);
  },
  { flush: "post" }
);

onMounted(activateRenderer);
onActivated(activateRenderer);
onDeactivated(suspendRenderer);
onBeforeUnmount(deactivateRenderer);

defineExpose({
  inspectRenderedFrame: () => viewportRenderer ? { ...viewportRenderer.inspectRenderedFrame(),
    ready: readyEmitted && hasRenderedFrame.value && currentPatchSupportsInteraction()
      && !viewportRequestInFlight && !viewportRequestQueued } : null,
  getArea: (areaId: number) => currentPatch?.areas.get(areaId) ?? null,
  clearAreaBrushPreview,
  commitTaxIncomeEditor,
  fitToView,
  focusCanvas,
  zoomIn,
  zoomOut
});
</script>

<template>
  <div
    ref="canvasHost"
    class="map-canvas-host"
    :class="{
      'map-canvas-host--raster': interactionMode === 'raster',
      'map-canvas-host--area-brush': interactionMode === 'area-brush',
      'map-canvas-host--army-select': interactionMode === 'army-select',
      'map-canvas-host--area-target': interactionMode === 'area-target',
      'map-canvas-host--tax-income': showTaxIncome
    }"
    role="region"
    tabindex="0"
    :aria-label="
      showTaxIncome
        ? t('viewport.canvas.aria.tax-income', {}, '税收编辑画布')
        : interactionMode === 'raster'
        ? t('viewport.canvas.aria.raster', {}, '栅格归属编辑画布')
        : interactionMode === 'area-brush'
          ? t('viewport.canvas.aria.area-brush', {}, '场景快速填色画布')
          : interactionMode === 'army-select'
            ? t('viewport.canvas.aria.army-select', {}, '兵模选择画布')
          : interactionMode === 'area-target'
            ? t('viewport.canvas.aria.area-target', {}, '部队目标地块选择画布')
            : t('viewport.canvas.aria.navigate', {}, '可交互地图画布')
    "
    aria-describedby="map-canvas-instructions"
    :aria-busy="loading"
    :data-tax-income-visible="showTaxIncome ? 'true' : 'false'"
    @pointerdown="onPointerDown"
    @pointermove="onPointerMove"
    @pointerup="onPointerUp"
    @pointercancel="onPointerCancel"
    @pointerleave="onPointerLeave"
    @wheel="onWheel"
    @contextmenu="onContextMenu"
    @keydown="onKeydown"
    @keyup="onKeyup"
    @blur="onBlur"
  >
    <MapObjectTuning v-if="allowObjectTuning && effectiveGameScene && !showTaxIncome"
      ref="objectTuning"
      :key="`${displayWorkspace.projectSessionGeneration}:${importId}:${map.mapId}`"
      :targets="tuningTargets" :view="tuningView" :disabled="interactionDisabled"
      :geometry-revision="mapGeometryRevision ?? revision"
      @select-area="onTuningAreaSelected"
    />
    <div
      v-if="interactionMode === 'area-brush' && areaBrushPreview.visible"
      class="map-area-brush-preview"
      :style="areaBrushPreviewStyle"
      aria-hidden="true"
    />
    <input
      v-if="taxIncomeEditor"
      ref="taxIncomeInput"
      v-model="taxIncomeEditor.draft"
      class="map-tax-income-input"
      :style="taxIncomeEditorStyle"
      type="number"
      inputmode="numeric"
      min="-9999"
      max="9999"
      step="1"
      :aria-label="taxIncomeEditor.field === 'tax'
        ? t('editor.economy.tax', {}, '编辑地块金钱收入')
        : t('editor.economy.industry', {}, '编辑地块工业收入')"
      @pointerdown.stop
      @click.stop
      @wheel.prevent.stop
      @keydown="onTaxIncomeEditorKeydown"
      @blur="onTaxIncomeEditorBlur"
    />
    <p id="map-canvas-instructions" class="visually-hidden">
      {{
        showTaxIncome
          ? t(
              "viewport.canvas.instructions.tax-income",
              {},
              "点击金钱或工业文字或数值直接编辑；切换地块、字段或范围时会先保存当前输入，按 Enter 保存，按 Esc 取消。"
            )
          : interactionMode === "raster"
          ? t(
              "viewport.canvas.instructions.raster",
              {},
              "按住并拖动绘制地块归属，按住空格拖动可平移，方向键平移，滚轮或加减键缩放，Shift+F10 打开快捷菜单。"
            )
          : interactionMode === "area-brush"
            ? t(
                "viewport.canvas.instructions.area-brush",
                {},
                "按住并拖动快速填色，按住空格拖动可平移，方括号调整笔刷，滚轮缩放，Shift+F10 打开快捷菜单。"
              )
            : interactionMode === "area-target"
              ? t(
                  "viewport.canvas.instructions.area-target",
                  {},
        "左键选择任意有国家归属的目标地块；按住空格拖动可平移，滚轮或加减键缩放。"
                )
              : interactionMode === "army-select"
                ? t(
                    "viewport.canvas.instructions.army-select",
                    {},
                    "左键选择要操作的兵模；按住空格拖动可平移，滚轮或加减键缩放。"
                )
              : t(
                  "viewport.canvas.instructions.navigate",
                  {},
                  "拖拽或使用方向键平移，滚轮或加减键缩放，按 0 适配窗口，单击选择地块，Shift+F10 打开快捷菜单。"
                )
      }}
    </p>
    <div v-if="loading && !hasRenderedFrame" class="map-canvas-state" role="status">
      <span class="map-loading-indicator" aria-hidden="true" />
      <strong>{{ t("viewport.canvas.loading.title", {}, "正在载入地图") }}</strong>
      <span>{{ t("viewport.canvas.loading.description", {}, "构建可见分块与 GPU 纹理") }}</span>
    </div>
    <div v-if="errorMessage" class="map-canvas-error" role="alert">
      <strong>{{ t("viewport.canvas.error.title", {}, "地图视口不可用") }}</strong>
      <span>{{ errorMessage }}</span>
      <button class="button button--quiet" type="button" :disabled="loading" @click.stop="retry">
        {{ t("viewport.canvas.error.retry", {}, "重新加载") }}
      </button>
    </div>
    <p class="visually-hidden" aria-live="polite">{{ liveMessage }}</p>
    <p
      v-if="renderWarning"
      class="map-render-warning"
      role="status"
      tabindex="0"
      @wheel.stop
      @pointerdown.stop
      @contextmenu.stop
    >{{ renderWarning }}</p>
  </div>
</template>
