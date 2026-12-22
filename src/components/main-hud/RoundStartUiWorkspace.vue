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
  MAIN_HUD_IMPORT_ID,
  MAIN_HUD_ZOOM_STEP,
  ROUND_START_UI_ELEMENT_IDS,
  ROUND_START_UI_SIZE,
  mainHudElementLabelKey,
  type RoundStartUiElementId,
  validateMainHudLayoutDraft
} from "../../features/main-hud/model";
import {
  resizeCanvasRect,
  type CanvasResizeHandle,
  type CanvasRect
} from "../../features/canvas-resize";
import { selectMainHudAssetFile } from "../../services/native-dialog";
import { useLocaleStore } from "../../stores/locale";
import { useMainHudStore } from "../../stores/main-hud";
import { useWorkspaceStore } from "../../stores/workspace";
import type {
  CanonicalMainHudLayout,
  MainHudElementId,
  MainHudImagePreviewPayload
} from "../../types/contracts";
import CanvasAssetContextMenu from "../common/CanvasAssetContextMenu.vue";
import CanvasResizeHandles from "../common/CanvasResizeHandles.vue";
import GameBitmapText from "../common/GameBitmapText.vue";
import ManagedImagePreviewSource from "../common/ManagedImagePreviewSource.vue";
import MainHudGameMapPreview from "./MainHudGameMapPreview.vue";
import GameplayResourceStripPreview from '../gameplay/GameplayResourceStripPreview.vue';
import ResourceDisplaySettings from '../gameplay/ResourceDisplaySettings.vue';
import type { ResourceDisplayId } from '../../types/gameplay-rules';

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
const dragging = ref(false);
const resourceDisplaySelection = ref<ResourceDisplayId | null>(null);
const replacingElement = ref<RoundStartUiElementId | null>(null);
const contextMenu = ref<{ x: number; y: number; id: RoundStartUiElementId } | null>(null);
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

const GAME_CANVAS = Object.freeze({ width: 480, height: 320 });
const POPUP_ORIGIN = Object.freeze({ x: 145, y: 19 });
const TEXT_SAMPLE: Readonly<Partial<Record<RoundStartUiElementId, string>>> = Object.freeze({
  roundPopupRoundText: "ROUND 1",
  roundPopupMoneyText: "348",
  roundPopupIndustryText: "50"
});
const TEXT_NATURAL_WIDTH: Readonly<Partial<Record<RoundStartUiElementId, number>>> = Object.freeze({
  roundPopupRoundText: 81,
  roundPopupMoneyText: 28.5,
  roundPopupIndustryText: 19
});
const {
  changeZoom,
  fitCanvas: fitBoard,
  onWheel: onCanvasWheel,
  resetZoom
} = useCanvasViewportZoom({
  viewport: stageScroll,
  canvas: boardCanvas,
  contentWidth: () => GAME_CANVAS.width,
  contentHeight: () => GAME_CANVAS.height,
  zoom: () => mainHud.zoom,
  setZoom: mainHud.setZoom,
  zoomStep: MAIN_HUD_ZOOM_STEP,
  fitPadding: 16,
  maximumFitZoom: 1.5
});

const project = computed(() => workspace.mainHud);
const layout = computed(() => mainHud.draft);
const busy = computed(() => workspace.busyAction?.includes("main-hud") ?? false);
const saveBusy = computed(() => workspace.busyAction === "replace-main-hud-layout");
const layoutBusy = computed(() => Boolean(workspace.busyAction) && !(saveBusy.value && mainHud.saving));
const draftIssues = computed(() => layout.value ? validateMainHudLayoutDraft(layout.value) : []);
const previewRevision = computed(() => workspace.summary?.revision);
const selectedPopupElement = computed<RoundStartUiElementId>(() =>
  (ROUND_START_UI_ELEMENT_IDS as readonly MainHudElementId[]).includes(mainHud.selectedElement)
    ? mainHud.selectedElement as RoundStartUiElementId
    : "roundPopupBoard"
);
const localizedError = computed(() =>
  dropMessage.value
  || (workspace.mainHudEditMessage ? locale.localizeMessage(workspace.mainHudEditMessage) : "")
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
  const requests = {} as Record<RoundStartUiElementId, MainHudImagePreviewPayload | null>;
  for (const id of ROUND_START_UI_ELEMENT_IDS) {
    requests[id] = project.value
      ? {
          resourceId: MAIN_HUD_IMPORT_ID,
          selector: { element: id, variant: "normal" }
        }
      : null;
  }
  return requests;
});

useWorkspaceLeaveGuard({
  id: "main-hud.round-popup-layout-draft",
  moduleId: props.hostModuleId,
  label: "Round popup layout draft",
  labelKey: "main-hud.workspace.unsaved.title",
  description: "Round popup layout changes have not been written to the working copy.",
  descriptionKey: "main-hud.workspace.unsaved.description",
  isBlocking: () => mainHud.dirty,
  save: persistPendingLayout,
  saveWhileEditing: true,
  canSave: () => Boolean(layout.value) && !draftIssues.value.length,
  discard: () => mainHud.resetDraft()
});

const { activeKey: dropTarget } = useNativeImageDropTargets<RoundStartUiElementId>({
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
  mainHud.selectedVariant = "normal";
  if (!(ROUND_START_UI_ELEMENT_IDS as readonly MainHudElementId[]).includes(mainHud.selectedElement)) {
    mainHud.selectedElement = "roundPopupBoard";
  }
}, { immediate: true });
watch(() => Boolean(project.value), () => void nextTick(fitBoard));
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

function elementLabel(id: RoundStartUiElementId): string {
  return locale.t(mainHudElementLabelKey(id));
}

function selectElement(id: RoundStartUiElementId): void {
  resourceDisplaySelection.value = null;
  mainHud.selectedVariant = "normal";
  mainHud.selectedElement = id;
  mainHud.saveSucceeded = false;
}

function elementRect(id: RoundStartUiElementId): CanvasRect | null {
  const value = layout.value?.elements[id].layouts.normal;
  return value ? { ...value } : null;
}

function elementStyle(id: RoundStartUiElementId): Record<string, string> {
  const rect = elementRect(id);
  if (!rect) return {};
  const zIndex = id === "roundPopupBoard"
    ? 1
    : id === "roundPopupBank" || id === "roundPopupConfirm"
      ? 4
      : 3;
  return {
    left: `${POPUP_ORIGIN.x + rect.x}px`,
    top: `${POPUP_ORIGIN.y + rect.y}px`,
    width: `${rect.width}px`,
    height: `${rect.height}px`,
    zIndex: String(zIndex)
  };
}

function bitmapTextStyle(id: RoundStartUiElementId): Record<string, string> {
  const rect = elementRect(id);
  const naturalWidth = TEXT_NATURAL_WIDTH[id];
  if (!rect || !naturalWidth) return {};
  const widthAtCurrentHeight = naturalWidth * rect.height / 19;
  return {
    transform: `scaleX(${rect.width / widthAtCurrentHeight})`,
    transformOrigin: "left top"
  };
}

function textColor(id: RoundStartUiElementId): string {
  return id === "roundPopupRoundText" ? "#8f1a16" : "#3d3007";
}

function sampleText(id: RoundStartUiElementId): string {
  return TEXT_SAMPLE[id] ?? "";
}

function openElementContextMenu(event: MouseEvent, id: RoundStartUiElementId): void {
  if (busy.value) return;
  selectElement(id);
  contextMenu.value = { x: event.clientX, y: event.clientY, id };
}

async function chooseElementAsset(id: RoundStartUiElementId): Promise<void> {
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

async function removeElementAsset(id: RoundStartUiElementId): Promise<void> {
  if (busy.value || replacingElement.value || !layout.value?.elements[id].asset) return;
  contextMenu.value = null;
  if (!await persistPendingLayout()) return;
  replacingElement.value = id;
  try {
    await workspace.removeMainHudAsset(id);
  } finally {
    replacingElement.value = null;
  }
}

async function replaceDroppedElementAsset(
  id: RoundStartUiElementId,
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

function toggleElementVisibility(id: RoundStartUiElementId): void {
  const element = layout.value?.elements[id];
  if (!element || layoutBusy.value) return;
  selectElement(id);
  mainHud.setVisible(!element.visible);
  contextMenu.value = null;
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

function beginDrag(event: PointerEvent, id: RoundStartUiElementId): void {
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
  if (!rect || layoutBusy.value || event.button !== 0) return;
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
    ROUND_START_UI_SIZE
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
  const directions: Partial<Record<string, readonly [number, number]>> = {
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
    class="main-hud-workspace round-start-ui-workspace resource-layout-workspace solid-surface"
    :aria-busy="busy"
    :aria-label="locale.t('main-hud.round-popup.title')"
  >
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
              v-for="id in ROUND_START_UI_ELEMENT_IDS"
              :key="id"
              class="main-hud-layer-row"
              :class="{ 'is-selected': mainHud.selectedElement === id }"
              @contextmenu.prevent.stop="openElementContextMenu($event, id)"
            >
              <button
                class="main-hud-layer-thumbnail round-start-ui-layer-thumbnail"
                :class="{ 'is-drop-target': dropTarget === id }"
                type="button"
                :data-native-image-drop-key="id"
                :disabled="busy || Boolean(replacingElement)"
                :aria-busy="replacingElement === id"
                :aria-label="`${elementLabel(id)}：点击替换图片`"
                @click="chooseElementAsset(id)"
              >
                <GameBitmapText
                  v-if="TEXT_SAMPLE[id] && !layout.elements[id].asset"
                  font="num4"
                  :text="sampleText(id)"
                  :font-size="19"
                  :color="textColor(id)"
                  :request="elementPreviewRequests[id]"
                  :revision="previewRevision"
                />
                <ManagedImagePreviewSource
                  v-else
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
                :aria-pressed="mainHud.selectedElement === id"
                @click="selectElement(id)"
              >
                <strong>{{ elementLabel(id) }}</strong>
                <small>{{ elementRect(id)?.width }} × {{ elementRect(id)?.height }}</small>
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
            <span class="round-start-ui-canvas-size">{{ locale.t("main-hud.round-popup.canvas-size") }}</span>
            <div class="main-hud-zoom-controls">
              <span><MousePointer2 :size="15" aria-hidden="true" />{{ elementLabel(selectedPopupElement) }}</span>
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
              :style="{ width: `${GAME_CANVAS.width * mainHud.zoom}px`, height: `${GAME_CANVAS.height * mainHud.zoom}px` }"
            >
              <div
                ref="boardCanvas"
                class="main-hud-board round-start-ui-board"
                :class="{ 'is-dragging': dragging }"
                :style="{ width: `${GAME_CANVAS.width}px`, height: `${GAME_CANVAS.height}px`, transform: `scale(${mainHud.zoom})` }"
                tabindex="0"
                role="group"
                :aria-label="locale.t('main-hud.round-popup.canvas')"
                @keydown="onBoardKeydown"
              >
                <MainHudGameMapPreview
                  v-if="previewMap"
                  class="main-hud-game-map"
                  :import-id="previewMap.importId"
                  :map-id="previewMap.mapId"
                  :revision="previewRevision"
                />
                <div v-else class="main-hud-game-map is-unavailable" />
                <span class="round-start-ui-dim" aria-hidden="true" />
                <button
                  v-for="id in ROUND_START_UI_ELEMENT_IDS"
                  v-show="layout.elements[id].visible"
                  :key="id"
                  class="main-hud-canvas-element round-start-ui-element"
                  :class="{
                    'is-selected': !resourceDisplaySelection && mainHud.selectedElement === id,
                    'is-drop-target': dropTarget === id,
                    'has-custom-asset': Boolean(layout.elements[id].asset)
                  }"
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
                    v-if="layout.elements[id].asset || (!TEXT_SAMPLE[id] && id !== 'roundPopupMedals')"
                    class="main-hud-canvas-preview"
                    :request="elementPreviewRequests[id]"
                    :revision="previewRevision"
                    :alt="elementLabel(id)"
                    :loading-label="locale.t('main-hud.preview.loading')"
                    :unavailable-label="locale.t('main-hud.preview.unavailable')"
                    :error-label="locale.t('main-hud.preview.failed')"
                    :interactive="false"
                    compact
                  />
                  <GameBitmapText
                    v-else
                    class="round-start-ui-bitmap-text"
                    font="num4"
                    :text="sampleText(id)"
                    :font-size="elementRect(id)?.height ?? 19"
                    :color="textColor(id)"
                    :request="elementPreviewRequests[id]"
                    :revision="previewRevision"
                    :style="bitmapTextStyle(id)"
                  />
                  <CanvasResizeHandles
                    v-if="!resourceDisplaySelection && mainHud.selectedElement === id"
                    :disabled="layoutBusy"
                    @resize-start="beginResize"
                  />
                </button>
                <div v-if="layout.elements.roundPopupBoard.visible" :style="{position:'absolute',left:(POPUP_ORIGIN.x+3)+'px',top:(POPUP_ORIGIN.y+12)+'px',zIndex:'5',pointerEvents:'none'}">
                  <GameplayResourceStripPreview mode="round" :module-id="hostModuleId" :paper="!layout.elements.roundPopupBoard.asset" :base-money="348" :base-industry="50" show-all editable interactive :selected="resourceDisplaySelection==='roundIncome'" :zoom="mainHud.zoom" @select="resourceDisplaySelection=$event"/>
                </div>
              </div>
            </div>
          </div>
          <p class="main-hud-board-help">{{ locale.t("main-hud.workspace.board-help") }}</p>
          <PreviewHeightHandle v-model="previewHeight" storage-key="round-start" />
        </div>
        <ResourceDisplaySettings :module-id="hostModuleId" :ids="['roundIncome']" :selected="resourceDisplaySelection" @select="resourceDisplaySelection=$event"/>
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
