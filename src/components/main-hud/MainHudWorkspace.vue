<script setup lang="ts">
import '../../styles/resource-layout-workspace.css';
import PreviewHeightHandle from '../common/PreviewHeightHandle.vue';
import {
  AlertTriangle,
  Eye,
  EyeOff,
  Layers3,
  Minus,
  MousePointer2,
  Plus,
  RotateCcw,
  Save
} from "@lucide/vue";
import { computed, nextTick, onBeforeUnmount, onMounted, onScopeDispose, ref, watch } from "vue";
import {
  useNativeImageDropTargets,
  type NativeImageDropRejection
} from "../../composables/use-native-image-drop-targets";
import { useCanvasViewportZoom } from "../../composables/use-canvas-viewport-zoom";
import { useWorkspaceLeaveGuard } from "../../composables/use-workspace-leave-guard";
import {
  MAIN_HUD_BATTLE_ELEMENT_IDS,
  MAIN_HUD_IMPORT_ID,
  MAIN_HUD_VARIANTS,
  MAIN_HUD_ZOOM_STEP,
  mainHudElementLabelKey,
  type MainHudBattleElementId,
  validateMainHudLayoutDraft
} from "../../features/main-hud/model";
import {
  resizeCanvasRect,
  type CanvasResizeHandle,
  type CanvasRect
} from "../../features/canvas-resize";
import CanvasAssetContextMenu from "../common/CanvasAssetContextMenu.vue";
import CanvasResizeHandles from "../common/CanvasResizeHandles.vue";
import GameBitmapText from "../common/GameBitmapText.vue";
import ManagedImagePreviewSource from "../common/ManagedImagePreviewSource.vue";
import MainHudGameMapPreview from "./MainHudGameMapPreview.vue";
import GameplayResourceStripPreview from '../gameplay/GameplayResourceStripPreview.vue';
import ResourceDisplaySettings from '../gameplay/ResourceDisplaySettings.vue';
import type { ResourceDisplayId } from '../../types/gameplay-rules';
import { selectMainHudAssetFile } from "../../services/native-dialog";
import { useLocaleStore } from "../../stores/locale";
import { useMainHudStore } from "../../stores/main-hud";
import { useWorkspaceStore } from "../../stores/workspace";
import type {
  CardUiImagePreviewPayload,
  CanonicalMainHudLayout,
  MainHudImagePreviewPayload
} from "../../types/contracts";
import { CARD_UI_IMPORT_ID } from "../../features/card-ui/model";

const props = withDefaults(defineProps<{ hostModuleId?: string }>(), {
  hostModuleId: "main-hud"
});
const workspace = useWorkspaceStore();
const mainHud = useMainHudStore();
const locale = useLocaleStore();
const workspaceRoot = ref<HTMLElement | null>(null);
const stageScroll = ref<HTMLElement | null>(null);
const previewHeight = ref<number | null>(null);
const boardCanvas = ref<HTMLElement | null>(null);
const resourcesSelected = computed(() => resourceDisplaySelection.value !== null);
const resourceDisplaySelection = ref<ResourceDisplayId | null>(null);
const dragging = ref(false);
const gamePreview = ref(false);
function selectResourceDisplay(id: ResourceDisplayId): void {
  gamePreview.value = false;
  resourceDisplaySelection.value = id;
}
const replacingElement = ref<MainHudBattleElementId | null>(null);
const contextMenu = ref<{ x: number; y: number; id: MainHudBattleElementId } | null>(null);
const dropMessage = ref("");
const detachHost = mainHud.attachHost();
let dragState: {
  pointerId: number;
  startX: number;
  startY: number;
  layout: CanonicalMainHudLayout;
} | null = null;
let resizeState: {
  pointerId: number;
  startX: number;
  startY: number;
  rect: CanvasRect;
  handle: CanvasResizeHandle;
} | null = null;

const project = computed(() => workspace.mainHud);
const layout = computed(() => mainHud.draft);
const variant = computed(() => mainHud.selectedVariant);
const selectedBattleElement = computed(() =>
  MAIN_HUD_BATTLE_ELEMENT_IDS.includes(mainHud.selectedElement as MainHudBattleElementId)
    ? mainHud.selectedElement as MainHudBattleElementId
    : "round"
);
const boardSize = computed(() => MAIN_HUD_VARIANTS[variant.value]);
const MAIN_HUD_NORMAL_RUNTIME_WIDTH = 640;
const MAIN_HUD_NORMAL_PRESENTATION_HEIGHT = 360;
const previewBoardSize = computed(() =>
  gamePreview.value && variant.value === "normal"
    ? { width: MAIN_HUD_NORMAL_RUNTIME_WIDTH, height: boardSize.value.height }
    : boardSize.value
);
const previewScaleY = computed(() =>
  gamePreview.value && variant.value === "normal"
    ? MAIN_HUD_NORMAL_PRESENTATION_HEIGHT / boardSize.value.height
    : 1
);
const {
  changeZoom,
  fitCanvas: fitBoard,
  onWheel: onCanvasWheel,
  resetZoom
} = useCanvasViewportZoom({
  viewport: stageScroll,
  canvas: boardCanvas,
  contentWidth: () => previewBoardSize.value.width,
  contentHeight: () => previewBoardSize.value.height * previewScaleY.value,
  zoom: () => mainHud.zoom,
  setZoom: mainHud.setZoom,
  zoomStep: MAIN_HUD_ZOOM_STEP,
  fitPadding: 16,
  maximumFitZoom: 1
});
const busy = computed(() => workspace.busyAction?.includes("main-hud") ?? false);
const saveBusy = computed(() => workspace.busyAction === "replace-main-hud-layout");
const layoutBusy = computed(() => Boolean(workspace.busyAction) && !(saveBusy.value && mainHud.saving));
const draftIssues = computed(() => layout.value ? validateMainHudLayoutDraft(layout.value) : []);
useWorkspaceLeaveGuard({
  id: "main-hud.layout-draft",
  moduleId: props.hostModuleId,
  label: "Main HUD layout draft",
  labelKey: "main-hud.workspace.unsaved.title",
  description: "HUD layout changes have not been written to the controlled working copy.",
  descriptionKey: "main-hud.workspace.unsaved.description",
  isBlocking: () => mainHud.dirty,
  save: persistPendingLayout,
  saveWhileEditing: true,
  canSave: () => Boolean(layout.value) && !draftIssues.value.length,
  discard: () => mainHud.resetDraft()
});
const localizedError = computed(() =>
  dropMessage.value
  || (workspace.mainHudEditMessage ? locale.localizeMessage(workspace.mainHudEditMessage) : "")
);
const previewRevision = computed(() => workspace.summary?.revision);
const numericFontPreviewRequest = computed<CardUiImagePreviewPayload | null>(() =>
  workspace.cardUi
    ? {
        resourceId: CARD_UI_IMPORT_ID,
        selector: { decoration: "numericFont" }
      }
    : null
);
const previewMap = computed(() => {
  const activeMapId = workspace.activeImportedMapId;
  const artifact = (activeMapId === null
    ? null
    : workspace.importedProjectArtifacts.find((candidate) =>
        candidate.maps.some((map) => map.mapId === activeMapId)
      ))
    ?? workspace.importedArtifact
    ?? workspace.importedProjectArtifacts[0]
    ?? null;
  if (!artifact) return null;
  const map = (activeMapId === null
    ? null
    : artifact.maps.find((candidate) => candidate.mapId === activeMapId))
    ?? artifact.maps[0]
    ?? null;
  return map ? { importId: artifact.importId, mapId: map.mapId } : null;
});
const elementPreviewRequests = computed(() => {
  const requests = {} as Record<MainHudBattleElementId, MainHudImagePreviewPayload | null>;
  for (const id of MAIN_HUD_BATTLE_ELEMENT_IDS) {
    requests[id] = project.value
      ? {
          resourceId: MAIN_HUD_IMPORT_ID,
          selector: { element: id, variant: variant.value }
        }
      : null;
  }
  return requests;
});

const { activeKey: dropTarget } = useNativeImageDropTargets<MainHudBattleElementId>({
  root: workspaceRoot,
  disabled: () => busy.value || replacingElement.value !== null,
  onDrop: replaceDroppedElementAsset,
  onRejected: handleDropRejection,
  onError: (error) => {
    dropMessage.value = error instanceof Error ? error.message : String(error);
  }
});

watch([project, () => workspace.displayHistoryEpoch], ([value]) => {
  mainHud.synchronize(value, workspace.displayHistoryEpoch);
  if (!MAIN_HUD_BATTLE_ELEMENT_IDS.includes(mainHud.selectedElement as MainHudBattleElementId)) {
    mainHud.selectedElement = "round";
  }
}, { immediate: true });
watch(variant, () => void nextTick(fitBoard));
watch(() => Boolean(project.value), () => void nextTick(fitBoard));
watch(gamePreview, () => void nextTick(fitBoard));
onScopeDispose(detachHost);

onMounted(() => {
  window.addEventListener("pointermove", resizeFromPointer);
  window.addEventListener("pointerup", finishResize);
  window.addEventListener("pointercancel", finishResize);
  void nextTick(fitBoard);
});

onBeforeUnmount(() => {
  window.removeEventListener("pointermove", resizeFromPointer);
  window.removeEventListener("pointerup", finishResize);
  window.removeEventListener("pointercancel", finishResize);
});

function elementLabel(id: MainHudBattleElementId): string {
  return locale.t(mainHudElementLabelKey(id));
}

function selectElement(id: MainHudBattleElementId): void {
  resourceDisplaySelection.value=null;
  mainHud.selectedElement = id;
  mainHud.saveSucceeded = false;
}

function toggleElementVisibility(id: MainHudBattleElementId): void {
  const element = layout.value?.elements[id];
  if (!element || layoutBusy.value) return;
  selectElement(id);
  mainHud.setVisible(!element.visible);
  contextMenu.value = null;
}

async function replaceElementAsset(event: MouseEvent, id: MainHudBattleElementId): Promise<void> {
  event.stopPropagation();
  await chooseElementAsset(id);
}

async function chooseElementAsset(id: MainHudBattleElementId): Promise<void> {
  if (busy.value || replacingElement.value) return;
  contextMenu.value = null;
  const sourcePath = await selectMainHudAssetFile(elementLabel(id));
  if (!sourcePath || !await persistPendingLayout()) return;
  replacingElement.value = id;
  try {
    await workspace.putMainHudAsset(id, sourcePath);
  } finally {
    replacingElement.value = null;
  }
}

async function removeElementAsset(id: MainHudBattleElementId): Promise<void> {
  if (busy.value || replacingElement.value || !layout.value?.elements[id].asset) {
    return;
  }
  contextMenu.value = null;
  if (!await persistPendingLayout()) return;
  replacingElement.value = id;
  try {
    await workspace.removeMainHudAsset(id);
  } finally {
    replacingElement.value = null;
  }
}

function openElementContextMenu(event: MouseEvent, id: MainHudBattleElementId): void {
  if (busy.value) return;
  selectElement(id);
  contextMenu.value = { x: event.clientX, y: event.clientY, id };
}

async function replaceDroppedElementAsset(
  id: MainHudBattleElementId,
  sourcePath: string
): Promise<void> {
  if (busy.value || replacingElement.value || !await persistPendingLayout()) return;
  replacingElement.value = id;
  dropMessage.value = "";
  try {
    await workspace.putMainHudAsset(id, sourcePath);
  } finally {
    replacingElement.value = null;
  }
}

async function persistPendingLayout(): Promise<boolean> {
  if (!mainHud.dirty) return true;
  const draft = layout.value;
  if (!draft || validateMainHudLayoutDraft(draft).length) return false;
  const saved = await mainHud.saveDraft(workspace.replaceMainHudLayout);
  if (saved) mainHud.markSaved();
  return saved;
}

function handleDropRejection(reason: NativeImageDropRejection): void {
  dropMessage.value = locale.t(`common.image-drop.${reason}`);
}

interface OriginalPreviewGeometry {
  readonly offsetX: number;
  readonly offsetY: number;
  readonly width: number;
  readonly height: number;
  readonly layoutWidth: number;
  readonly layoutHeight: number;
}

const ORIGINAL_PREVIEW_GEOMETRY: Readonly<Record<
  "normal" | "wide",
  Readonly<Record<MainHudBattleElementId, OriginalPreviewGeometry>>
>> = {
  
  
  normal: {
    round: { offsetX: -1, offsetY: 1, width: 33, height: 29, layoutWidth: 32, layoutHeight: 30 },
    card: { offsetX: -0.5, offsetY: 1, width: 35.5, height: 29, layoutWidth: 32, layoutHeight: 30 },
    pause: { offsetX: -0.5, offsetY: 0, width: 32.5, height: 33, layoutWidth: 32, layoutHeight: 30 },
    resources: { offsetX: -0.5, offsetY: 0, width: 101, height: 29, layoutWidth: 104, layoutHeight: 38 },
    tileInfo: { offsetX: -0.5, offsetY: 0, width: 91.5, height: 72, layoutWidth: 104, layoutHeight: 38 },
    armySelector: { offsetX: -6, offsetY: -9, width: 71, height: 264.5, layoutWidth: 60, layoutHeight: 240 }
  },
  wide: {
    round: { offsetX: -3, offsetY: -3, width: 43, height: 41, layoutWidth: 40, layoutHeight: 38 },
    card: { offsetX: 0, offsetY: -3, width: 47, height: 41, layoutWidth: 40, layoutHeight: 38 },
    pause: { offsetX: -3, offsetY: 0, width: 43, height: 45, layoutWidth: 40, layoutHeight: 38 },
    resources: { offsetX: -0.5, offsetY: 0, width: 101, height: 29, layoutWidth: 104, layoutHeight: 38 },
    tileInfo: { offsetX: -0.5, offsetY: 0, width: 91.5, height: 72, layoutWidth: 104, layoutHeight: 38 },
    armySelector: { offsetX: -6, offsetY: -9, width: 71, height: 264.5, layoutWidth: 60, layoutHeight: 240 }
  }
};

function elementCanvasRect(id: MainHudBattleElementId): CanvasRect | null {
  const element = layout.value?.elements[id];
  if (!element) return null;
  const rect = { ...element.layouts[variant.value] };
  if (!element.asset) {
    const geometry = ORIGINAL_PREVIEW_GEOMETRY[variant.value][id];
    rect.x += geometry.offsetX;
    rect.y += geometry.offsetY;
    rect.width = Math.max(1, geometry.width + rect.width - geometry.layoutWidth);
    rect.height = Math.max(1, geometry.height + rect.height - geometry.layoutHeight);
  }
  if (gamePreview.value && variant.value === "normal") {
    const rightAnchored = id === "round" || id === "pause" || id === "armySelector";
    if (rightAnchored && rect.x + rect.width >= boardSize.value.width - 0.5) {
      rect.x = MAIN_HUD_NORMAL_RUNTIME_WIDTH - rect.width;
    }
  }
  return rect;
}

function elementStyle(id: MainHudBattleElementId): Record<string, string> {
  const rect = elementCanvasRect(id);
  if (!rect) return {};
  return {
    left: `${rect.x}px`,
    top: `${rect.y}px`,
    width: `${rect.width}px`,
    height: `${rect.height}px`,
    zIndex: id === "resources" ? "4" : id === "tileInfo" ? "3" : "5"
  };
}

function runtimeElementVisible(id: MainHudBattleElementId): boolean {
  if (!gamePreview.value) return true;
  if (id === "armySelector") return mainHud.selectedElement === "armySelector";
  return true;
}

function selectVariant(next: "normal" | "wide"): void {
  mainHud.selectedVariant = next;
}

function beginDrag(event: PointerEvent, id: MainHudBattleElementId): void {
  if (!layout.value || event.button !== 0 || layoutBusy.value) return;
  selectElement(id);
  dragState = {
    pointerId: event.pointerId,
    startX: event.clientX,
    startY: event.clientY,
    layout: structuredClone(layout.value)
  };
  dragging.value = true;
  (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
  event.preventDefault();
}

function drag(event: PointerEvent): void {
  if (!dragState || event.pointerId !== dragState.pointerId) return;
  const deltaX = Math.round((event.clientX - dragState.startX) / mainHud.zoom);
  const deltaY = Math.round((event.clientY - dragState.startY) / mainHud.zoom);
  mainHud.replaceDraft(structuredClone(dragState.layout));
  mainHud.moveSelected(deltaX, deltaY);
}

function endDrag(event: PointerEvent): void {
  if (!dragState || event.pointerId !== dragState.pointerId) return;
  dragState = null;
  dragging.value = false;
}

function beginResize(event: PointerEvent, handle: CanvasResizeHandle): void {
  const rect = mainHud.selectedRect;
  if (!rect || layoutBusy.value || gamePreview.value || event.button !== 0) return;
  resizeState = {
    pointerId: event.pointerId,
    startX: event.clientX,
    startY: event.clientY,
    rect: { ...rect },
    handle
  };
  dragging.value = true;
}

function resizeFromPointer(event: PointerEvent): void {
  const active = resizeState;
  if (!active || event.pointerId !== active.pointerId) return;
  const next = resizeCanvasRect(
    active.rect,
    active.handle,
    (event.clientX - active.startX) / mainHud.zoom,
    (event.clientY - active.startY) / mainHud.zoom,
    boardSize.value
  );
  mainHud.patchSelectedRect(next);
  event.preventDefault();
}

function finishResize(event: PointerEvent): void {
  if (resizeState?.pointerId !== event.pointerId) return;
  resizeState = null;
  dragging.value = false;
}

function onBoardKeydown(event: KeyboardEvent): void {
  if(resourcesSelected.value)return;
  const directions: Record<string, readonly [number, number]> = {
    ArrowLeft: [-1, 0],
    ArrowRight: [1, 0],
    ArrowUp: [0, -1],
    ArrowDown: [0, 1]
  };
  const direction = directions[event.key];
  if (!direction || layoutBusy.value) return;
  const step = event.shiftKey ? 10 : 1;
  mainHud.moveSelected(direction[0] * step, direction[1] * step);
  event.preventDefault();
}

async function saveLayout(): Promise<void> {
  if (!layout.value || !mainHud.dirty || busy.value || draftIssues.value.length) return;
  if (await mainHud.saveDraft(workspace.replaceMainHudLayout)) mainHud.markSaved();
}

</script>

<template>
  <section
    ref="workspaceRoot"
    class="main-hud-workspace resource-layout-workspace solid-surface"
    :aria-busy="busy"
    aria-labelledby="main-hud-workspace-title"
  >
    <header class="main-hud-workspace-header">
      <div>
        <p class="eyebrow">{{ locale.t("main-hud.workspace.eyebrow") }}</p>
        <h1 id="main-hud-workspace-title">{{ locale.t("main-hud.workspace.title") }}</h1>
        <p>{{ locale.t("main-hud.workspace.summary") }}</p>
      </div>
      <span
        v-if="project"
        class="main-hud-state-badge"
        :class="{ 'is-projected': !project.initialized }"
      >
        {{ locale.t(project.initialized ? "main-hud.workspace.initialized" : "main-hud.workspace.projected") }}
      </span>
    </header>

    <div v-if="!project || !layout" class="main-hud-empty-state">
      <AlertTriangle :size="32" aria-hidden="true" />
      <strong>{{ locale.t("main-hud.workspace.empty-title") }}</strong>
      <span>{{ locale.t("main-hud.workspace.empty-description") }}</span>
    </div>

    <template v-else>
      <div class="main-hud-layout">
        <aside class="main-hud-layer-panel" :aria-label="locale.t('main-hud.workspace.layers')">
          <div class="main-hud-layer-heading">
            <h2><Layers3 :size="17" aria-hidden="true" />{{ locale.t("main-hud.workspace.layers") }}</h2>
          </div>
          <div class="main-hud-layer-list">
            <div
              v-for="id in MAIN_HUD_BATTLE_ELEMENT_IDS"
              :key="id"
              class="main-hud-layer-row"
              :class="{ 'is-selected': !resourcesSelected && mainHud.selectedElement === id }"
              @contextmenu.prevent.stop="openElementContextMenu($event, id)"
            >
              <button
                class="main-hud-layer-thumbnail"
                :class="{ 'is-drop-target': dropTarget === id }"
                type="button"
                :data-native-image-drop-key="id"
                :disabled="busy || Boolean(replacingElement)"
                :aria-busy="replacingElement === id"
                :aria-label="`${elementLabel(id)}：点击替换图片`"
                @click="replaceElementAsset($event, id)"
              >
                <ManagedImagePreviewSource
                  :request="elementPreviewRequests[id]"
                  :revision="previewRevision"
                  alt=""
                  :loading-label="locale.t('main-hud.preview.loading')"
                  :unavailable-label="locale.t('main-hud.preview.unavailable')"
                  :error-label="locale.t('main-hud.preview.failed')"
                  :interactive="false"
                  compact
                />
              </button>
              <button
                class="main-hud-layer-select"
                type="button"
                :aria-pressed="!resourcesSelected && mainHud.selectedElement === id"
                @click="selectElement(id)"
              >
                <strong>{{ elementLabel(id) }}</strong>
                  <small>{{ elementCanvasRect(id)?.width }} × {{ elementCanvasRect(id)?.height }}</small>
              </button>
              <button
                class="main-hud-layer-visibility"
                type="button"
                :aria-label="`${layout.elements[id].visible ? '隐藏' : '显示'}${elementLabel(id)}`"
                :aria-pressed="layout.elements[id].visible"
                @click="toggleElementVisibility(id)"
              >
                <Eye v-if="layout.elements[id].visible" :size="15" aria-hidden="true" />
                <EyeOff v-else :size="15" aria-hidden="true" />
              </button>
            </div>
          </div>
        </aside>

        <div class="main-hud-stage" :style="{ '--preview-stage-height': previewHeight === null ? undefined : `${previewHeight}px` }">
          <div class="main-hud-stage-toolbar">
            <div class="main-hud-variant-switch" role="group" :aria-label="locale.t('main-hud.workspace.variant-switch')">
              <button
                v-for="mode in ['normal', 'wide'] as const"
                :key="mode"
                type="button"
                :class="{ 'is-active': variant === mode }"
                :aria-pressed="variant === mode"
                @click="selectVariant(mode)"
              >
                {{ locale.t(`main-hud.variant.${mode}`) }}
              </button>
            </div>
            <div class="main-hud-zoom-controls">
              <span><MousePointer2 :size="15" aria-hidden="true" />{{ resourcesSelected?'自定义资源栏':elementLabel(selectedBattleElement) }}</span>
              <button
                class="main-hud-preview-toggle"
                type="button"
                :class="{ 'is-active': gamePreview }"
                :aria-pressed="gamePreview"
                @click="gamePreview = !gamePreview"
              >
                <Eye :size="16" aria-hidden="true" />
                <span>{{ locale.t(gamePreview ? "main-hud.workspace.edit-mode" : "main-hud.workspace.preview-mode") }}</span>
              </button>
              <button type="button" :aria-label="locale.t('main-hud.workspace.zoom-out')" @click="changeZoom(-0.1)"><Minus :size="16" aria-hidden="true" /></button>
              <button type="button" :aria-label="locale.t('main-hud.workspace.zoom-reset')" @click="resetZoom">{{ Math.round(mainHud.zoom * 100) }}%</button>
              <button type="button" :aria-label="locale.t('main-hud.workspace.zoom-in')" @click="changeZoom(0.1)"><Plus :size="16" aria-hidden="true" /></button>
            </div>
          </div>

          <div
            ref="stageScroll"
            class="main-hud-stage-scroll"
            data-wheel-interaction
            @wheel="onCanvasWheel"
          >
            <div
              class="main-hud-board-frame"
              :style="{
                width: `${previewBoardSize.width * mainHud.zoom}px`,
                height: `${previewBoardSize.height * previewScaleY * mainHud.zoom}px`
              }"
            >
              <div
                ref="boardCanvas"
                class="main-hud-board"
                :class="[`is-${variant}`, { 'is-dragging': dragging, 'is-game-preview': gamePreview }]"
                :style="{
                  width: `${previewBoardSize.width}px`,
                  height: `${previewBoardSize.height}px`,
                  transform: `scale(${mainHud.zoom}, ${mainHud.zoom * previewScaleY})`
                }"
                tabindex="0"
                role="group"
                :aria-label="locale.t('main-hud.workspace.canvas')"
                @keydown="onBoardKeydown"
              >
                <MainHudGameMapPreview
                  v-if="previewMap"
                  class="main-hud-game-map"
                  :import-id="previewMap.importId"
                  :map-id="previewMap.mapId"
                  :revision="previewRevision"
                />
                <div v-else class="main-hud-game-map is-unavailable" aria-hidden="true" />
                <button
                  v-for="id in MAIN_HUD_BATTLE_ELEMENT_IDS"
                  :key="id"
                  class="main-hud-canvas-element"
                  :class="[
                    `is-${id}`,
                    {
                      'is-selected': !resourcesSelected && mainHud.selectedElement === id,
                      'is-hidden': !layout.elements[id].visible,
                      'is-runtime-hidden': !runtimeElementVisible(id),
                      'has-preview': Boolean(elementPreviewRequests[id]),
                      'has-custom-asset': Boolean(layout.elements[id].asset),
                      'is-drop-target': dropTarget === id
                    }
                  ]"
                  :style="elementStyle(id)"
                  type="button"
                  :data-native-image-drop-key="id"
                  :aria-label="elementLabel(id)"
                  @pointerdown="beginDrag($event, id)"
                  @pointermove="drag"
                  @pointerup="endDrag"
                  @pointercancel="endDrag"
                  @contextmenu.prevent.stop="openElementContextMenu($event, id)"
                >
                  <ManagedImagePreviewSource
                    class="main-hud-canvas-preview"
                    :request="elementPreviewRequests[id]"
                    :revision="previewRevision"
                    :alt="locale.t('main-hud.preview.element-alt', { element: elementLabel(id) })"
                    :loading-label="locale.t('main-hud.preview.loading')"
                    :unavailable-label="locale.t('main-hud.preview.unavailable')"
                    :error-label="locale.t('main-hud.preview.failed')"
                    :interactive="false"
                    compact
                  />
                  <span
                    v-if="gamePreview && id === 'resources' && !layout.elements.resources.asset"
                    class="main-hud-runtime-resource-values"
                    aria-hidden="true"
                  >
                    <GameBitmapText font="num3" text="300" :font-size="12" color="#0f2632" :request="numericFontPreviewRequest" :revision="previewRevision" />
                    <GameBitmapText font="num3" text="200" :font-size="12" color="#0f2632" :request="numericFontPreviewRequest" :revision="previewRevision" />
                  </span>
                  <span
                    v-if="gamePreview && id === 'tileInfo' && !layout.elements.tileInfo.asset"
                    class="main-hud-runtime-tile-values"
                    aria-hidden="true"
                  >
                    <GameBitmapText font="num3" text="3" :font-size="12" color="#0f2632" :request="numericFontPreviewRequest" :revision="previewRevision" />
                    <GameBitmapText font="num3" text="0" :font-size="12" color="#0f2632" :request="numericFontPreviewRequest" :revision="previewRevision" />
                  </span>
                  <CanvasResizeHandles
                    v-if="!resourcesSelected && mainHud.selectedElement === id && !gamePreview"
                    :disabled="layoutBusy"
                    @resize-start="beginResize"
                  />
                </button>
                <div v-for="id in (['resources','tileInfo'] as const)" :key="'resource-strip-'+id"
                  v-show="layout.elements[id].visible"
                  :style="{...elementStyle(id),position:'absolute',pointerEvents:'none',zIndex:'9'}">
                  <GameplayResourceStripPreview :mode="id === 'resources' ? 'stock' : 'income'" :module-id="hostModuleId" :paper="!layout.elements[id].asset" :base-money="id==='resources'?300:3" :base-industry="id==='resources'?200:0" :show-all="!gamePreview" :interactive="gamePreview" :editable="!gamePreview" :selected="resourceDisplaySelection===(id==='resources'?'stock':'income')" :zoom="mainHud.zoom" @select="selectResourceDisplay"/>
                </div>
              </div>
            </div>
          </div>
          <p v-if="draftIssues.length" class="main-hud-workspace-error" role="alert">
            {{ locale.t("main-hud.workspace.error.invalid-layout", { count: draftIssues.length, field: draftIssues[0]?.field ?? "layout" }) }}
          </p>
          <PreviewHeightHandle v-model="previewHeight" storage-key="battlefield" />
        </div>
        <ResourceDisplaySettings :module-id="hostModuleId" :ids="['stock','income']" :selected="resourceDisplaySelection" @select="selectResourceDisplay"/>
      </div>

      <footer class="main-hud-workspace-footer">
        <div aria-live="polite">
          <span v-if="localizedError" class="main-hud-workspace-error" role="alert">{{ localizedError }}</span>
          <span v-else-if="mainHud.saveSucceeded">{{ locale.t("main-hud.workspace.status.saved") }}</span>
          <span v-else>{{ locale.t(mainHud.dirty ? "main-hud.workspace.status.dirty" : "main-hud.workspace.status.clean") }}</span>
        </div>
        <div>
          <button class="button button--quiet" type="button" :disabled="!mainHud.dirty || busy" @click="mainHud.resetDraft"><RotateCcw :size="17" aria-hidden="true" />{{ locale.t("main-hud.workspace.reset") }}</button>
        </div>
      </footer>
    </template>
    <CanvasAssetContextMenu
      v-if="contextMenu && layout"
      :x="contextMenu.x"
      :y="contextMenu.y"
      :title="elementLabel(contextMenu.id)"
      replace-label="替换素材"
      reset-label="重置素材"
      :visibility-label="layout.elements[contextMenu.id].visible ? '隐藏元素' : '显示元素'"
      :visible-state="layout.elements[contextMenu.id].visible"
      :busy="busy || Boolean(replacingElement)"
      :reset-disabled="!layout.elements[contextMenu.id].asset"
      @replace="chooseElementAsset(contextMenu.id)"
      @reset="removeElementAsset(contextMenu.id)"
      @visibility="toggleElementVisibility(contextMenu.id)"
      @close="contextMenu = null"
    />
  </section>
</template>
<style scoped>
</style>
