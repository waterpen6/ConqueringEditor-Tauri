<script setup lang="ts">
import nativeHdLabel from "../../assets/native-options/text_map_quality@2x.png";
import nativeOptionsBoard from "../../assets/native-options/board_options@2x.webp";
import {
  Eye,
  EyeOff,
  Minus,
  Monitor,
  Plus,
  RotateCcw,
  Save,
  Tablet,
  Type
} from "@lucide/vue";
import { computed, nextTick, onBeforeUnmount, onMounted, onScopeDispose, ref, watch } from "vue";
import {
  useNativeImageDropTargets,
  type NativeImageDropRejection
} from "../../composables/use-native-image-drop-targets";
import { useCanvasViewportZoom } from "../../composables/use-canvas-viewport-zoom";
import { useWorkspaceLeaveGuard } from "../../composables/use-workspace-leave-guard";
import {
  resizeCanvasRect,
  type CanvasRect,
  type CanvasResizeHandle
} from "../../features/canvas-resize";
import {
  INTERFACE_SCREEN_SIZE,
  MAIN_HUD_IMPORT_ID,
  cloneMainHudProject,
  mainHudElement,
  mainHudElementCanvasSize,
  mainHudElementLabelKey,
  validateMainHudLayoutDraft
} from "../../features/main-hud/model";
import {
  INTERFACE_SCREEN_SPECS,
  type InterfaceScreenId,
  type InterfaceScreenSpec
} from "../../features/main-hud/interface-screens";
import { selectMainHudAssetFile } from "../../services/native-dialog";
import { useLocaleStore } from "../../stores/locale";
import { useMainHudStore } from "../../stores/main-hud";
import { useWorkspaceStore } from "../../stores/workspace";
import { effectiveVictoryGroups, victoryDisplayText } from "../../features/gameplay/victory-display";
import type {
  InterfaceScreenElementId,
  MainHudImagePreviewPayload,
  MainHudVariantId
} from "../../types/contracts";
import CanvasAssetContextMenu from "../common/CanvasAssetContextMenu.vue";
import CanvasResizeHandles from "../common/CanvasResizeHandles.vue";
import PreviewHeightHandle from "../common/PreviewHeightHandle.vue";
import ManagedImagePreviewSource from "../common/ManagedImagePreviewSource.vue";
import MainHudGameMapPreview from "./MainHudGameMapPreview.vue";
import CountrySelectNewPagePreview from "./CountrySelectNewPagePreview.vue";
import VictoryResultPagePreview from "./VictoryResultPagePreview.vue";
import LoadingScreenPagePreview from "./LoadingScreenPagePreview.vue";
import BankScreenPagePreview from "./BankScreenPagePreview.vue";

const props = withDefaults(defineProps<{
  screenId: InterfaceScreenId;
  hostModuleId?: string;
  loadingPreviewText?: string;
  scenarioImportId?: string;
  conquestIndex?: number;
  selectedCountryId?: string;
  textContent?: Partial<Record<InterfaceScreenElementId, string>>;
  compact?: boolean;
}>(), {
  hostModuleId: "interface"
});

const workspace = useWorkspaceStore();
const mainHud = useMainHudStore();
const locale = useLocaleStore();
const root = ref<HTMLElement | null>(null);
const stageScroll = ref<HTMLElement | null>(null);
const previewHeight = ref<number | null>(null);
const stageCanvas = ref<HTMLElement | null>(null);
const replacingElement = ref<InterfaceScreenElementId | null>(null);
const contextMenu = ref<{ x: number; y: number; id: InterfaceScreenElementId } | null>(null);
const localError = ref("");
const loadingArtworkVariant = ref<"default" | "cn">("cn");
const detachHost = mainHud.attachHost();
let dragState: {
  id: InterfaceScreenElementId;
  pointerId: number;
  startX: number;
  startY: number;
  rect: CanvasRect;
} | null = null;
let resizeState: {
  id: InterfaceScreenElementId;
  pointerId: number;
  startX: number;
  startY: number;
  rect: CanvasRect;
  handle: CanvasResizeHandle;
} | null = null;

const spec = computed<InterfaceScreenSpec>(() => INTERFACE_SCREEN_SPECS[props.screenId]);
const screenVariants = computed<readonly MainHudVariantId[]>(() => spec.value.variants ?? ["normal"]);
const selectedVariant = computed<MainHudVariantId>(() =>
  screenVariants.value.includes(mainHud.selectedVariant)
    ? mainHud.selectedVariant
    : screenVariants.value[0] ?? "normal"
);
const canvasSize = computed(() => {
  const first = spec.value.elements[0]?.id;
  return first
    ? mainHudElementCanvasSize(first, selectedVariant.value)
    : INTERFACE_SCREEN_SIZE;
});
const isNewCountrySelect = computed(() => props.screenId === "countrySelectNew");
const isVictoryResult = computed(() => props.screenId === "victoryResult");
const isLoadingScreen = computed(() => props.screenId === "loading");
const isBankScreen = computed(() => props.screenId === "bank");
const isSpecialPreview = computed(() =>
  isNewCountrySelect.value || isVictoryResult.value || isLoadingScreen.value || isBankScreen.value
);
const project = computed(() => workspace.mainHud);
const layout = computed(() => mainHud.draft);
const busy = computed(() => workspace.busyAction?.includes("main-hud") ?? false);
const saveBusy = computed(() => workspace.busyAction === "replace-main-hud-layout");
const layoutBusy = computed(() => Boolean(workspace.busyAction) && !(saveBusy.value && mainHud.saving));
const selectedId = computed<InterfaceScreenElementId>(() => {
  const ids = spec.value.elements.map((entry) => entry.id);
  return ids.includes(mainHud.selectedElement as InterfaceScreenElementId)
    ? mainHud.selectedElement as InterfaceScreenElementId
    : ids[0]!;
});
const issues = computed(() => layout.value ? validateMainHudLayoutDraft(layout.value) : []);
const revision = computed(() => workspace.summary?.revision);
const displayedText = computed(() => {
  if (props.screenId !== 'countrySelect' && props.screenId !== 'countrySelectNew') return props.textContent ?? {};
  const imported = workspace.importedScenarioArtifacts.find(a => a.importId === props.scenarioImportId)?.scenario;
  const entry = workspace.scenarioRuntimeIdentity?.entries.find(e => e.mode === 'conquest' && (props.conquestIndex === undefined || e.displayIndex === props.conquestIndex));
  const file = imported?.fileName ?? entry?.scenarioFileName ?? '';
  return { countrySelectVictoryText: victoryDisplayText(effectiveVictoryGroups(workspace.gameplayRules, file).victory), ...props.textContent };
});
const errorMessage = computed(() => localError.value
  || (workspace.mainHudEditMessage ? locale.localizeMessage(workspace.mainHudEditMessage) : ""));
const previewMap = computed(() => {
  const activeMapId = workspace.activeImportedMapId;
  const artifact = workspace.importedProjectArtifacts.find((candidate) =>
    activeMapId !== null && candidate.maps.some((map) => map.mapId === activeMapId)
  ) ?? workspace.importedArtifact ?? workspace.importedProjectArtifacts[0] ?? null;
  const map = artifact?.maps.find((candidate) => candidate.mapId === activeMapId)
    ?? artifact?.maps[0]
    ?? null;
  return artifact && map ? { importId: artifact.importId, mapId: map.mapId } : null;
});
const previewRequests = computed(() => Object.fromEntries(
  spec.value.elements.map((entry) => [
    entry.id,
    project.value && entry.assetEditable !== false
      ? {
          resourceId: MAIN_HUD_IMPORT_ID,
          selector: { element: entry.id, variant: selectedVariant.value }
        } satisfies MainHudImagePreviewPayload
      : null
  ])
) as Record<InterfaceScreenElementId, MainHudImagePreviewPayload | null>);
const {
  changeZoom: adjustZoom,
  fitCanvas: fitBoard,
  onWheel: onCanvasWheel,
  resetZoom
} = useCanvasViewportZoom({
  viewport: stageScroll,
  canvas: stageCanvas,
  contentWidth: () => canvasSize.value.width,
  contentHeight: () => canvasSize.value.height,
  zoom: () => mainHud.zoom,
  setZoom: mainHud.setZoom,
  zoomStep: 0.05,
  fitPadding: 18,
  maximumFitZoom: 1.5
});

useWorkspaceLeaveGuard({
  id: `main-hud.interface-screen.${props.screenId.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`)}`,
  moduleId: props.hostModuleId,
  label: `${props.screenId} interface layout draft`,
  labelKey: "main-hud.workspace.unsaved.title",
  description: "Interface screen geometry or visibility has not been saved.",
  descriptionKey: "main-hud.workspace.unsaved.description",
  isBlocking: () => mainHud.dirty,
  save: persistPendingLayout,
  saveWhileEditing: true,
  canSave: () => Boolean(layout.value) && !issues.value.length && !dragState && !resizeState,
  discard: () => mainHud.resetDraft()
});

const { activeKey: dropTarget } = useNativeImageDropTargets<InterfaceScreenElementId>({
  root,
  disabled: () => busy.value || replacingElement.value !== null,
  onDrop: replaceDroppedAsset,
  onRejected: handleDropRejection,
  onError: (error) => {
    localError.value = error instanceof Error ? error.message : String(error);
  }
});

watch([project, () => workspace.displayHistoryEpoch], ([value]) => {
  mainHud.synchronize(value, workspace.displayHistoryEpoch);
  if (!screenVariants.value.includes(mainHud.selectedVariant)) {
    mainHud.selectedVariant = screenVariants.value[0] ?? "normal";
  }
  const ids = spec.value.elements.map((entry) => entry.id);
  if (!ids.includes(mainHud.selectedElement as InterfaceScreenElementId)) {
    mainHud.selectedElement = ids[0]!;
  }
}, { immediate: true });
watch(() => props.screenId, () => {
  mainHud.selectedVariant = screenVariants.value[0] ?? "normal";
  loadingArtworkVariant.value = "cn";
  const first = spec.value.elements[0]?.id;
  if (first) mainHud.selectedElement = first;
  void nextTick(fitBoard);
});
watch(() => Boolean(project.value), () => void nextTick(fitBoard));
watch(selectedVariant, () => void nextTick(fitBoard));
onScopeDispose(detachHost);

onMounted(() => {
  window.addEventListener("pointermove", onPointerMove);
  window.addEventListener("pointerup", finishPointerInteraction);
  window.addEventListener("pointercancel", finishPointerInteraction);
  void nextTick(fitBoard);
});

onBeforeUnmount(() => {
  void persistPendingLayout();
  window.removeEventListener("pointermove", onPointerMove);
  window.removeEventListener("pointerup", finishPointerInteraction);
  window.removeEventListener("pointercancel", finishPointerInteraction);
});

function label(id: InterfaceScreenElementId): string {
  return locale.t(mainHudElementLabelKey(id));
}

function screenElement(id: InterfaceScreenElementId) {
  return layout.value ? mainHudElement(layout.value, id) : null;
}

function displayedVisible(id: InterfaceScreenElementId): boolean {
  return screenElement(id)?.visible ?? isSpecialPreview.value;
}

function screenElementSpec(id: InterfaceScreenElementId) {
  return spec.value.elements.find((entry) => entry.id === id);
}

function assetEditable(id: InterfaceScreenElementId): boolean {
  return screenElementSpec(id)?.assetEditable !== false;
}

function visibilityEditable(id: InterfaceScreenElementId): boolean {
  return screenElementSpec(id)?.visibilityEditable !== false;
}

function resizable(id: InterfaceScreenElementId): boolean {
  return screenElementSpec(id)?.resizable !== false;
}

function horizontalSliceRatio(id: InterfaceScreenElementId): number {
  if (id === "floatingOverlayCommandStatus") return 0.48;
  if (id === "floatingOverlayAutoPlayStatusBar") return 1.35;
  return 0;
}

function activeInLoadingPreview(id: InterfaceScreenElementId): boolean {
  const variant = screenElementSpec(id)?.artworkVariant;
  return !variant || variant === loadingArtworkVariant.value;
}

function usesOriginalAsset(id: InterfaceScreenElementId): boolean {
  return !screenElement(id)?.asset;
}

function elementRect(id: InterfaceScreenElementId): CanvasRect | null {
  const rect = screenElement(id)?.layouts[selectedVariant.value];
  return rect ? { ...rect } : null;
}

function elementStyle(id: InterfaceScreenElementId): Record<string, string> {
  const rect = elementRect(id);
  const elementSpec = spec.value.elements.find((candidate) => candidate.id === id);
  if (!rect || !elementSpec) return {};
  return {
    left: `${rect.x}px`,
    top: `${rect.y}px`,
    width: `${rect.width}px`,
    height: `${rect.height}px`,
    zIndex: String(elementSpec.zIndex)
  };
}

function selectElement(id: InterfaceScreenElementId): void {
  const artworkVariant = screenElementSpec(id)?.artworkVariant;
  if (artworkVariant) loadingArtworkVariant.value = artworkVariant;
  mainHud.selectedVariant = selectedVariant.value;
  mainHud.selectedElement = id;
  mainHud.saveSucceeded = false;
}

function replaceRect(id: InterfaceScreenElementId, rect: CanvasRect): void {
  if (!layout.value) return;
  const next = cloneMainHudProject({ initialized: true, layout: layout.value, assets: [] }).layout;
  const element = mainHudElement(next, id);
  const normalized = {
    x: Math.round(rect.x),
    y: Math.round(rect.y),
    width: Math.round(rect.width),
    height: Math.round(rect.height)
  };
  element.layouts[selectedVariant.value] = { ...normalized };
  if (screenVariants.value.length === 1) {
    element.layouts.normal = { ...normalized };
    element.layouts.wide = { ...normalized };
  }
  mainHud.replaceDraft(next);
}

function startDrag(event: PointerEvent, id: InterfaceScreenElementId): void {
  if (layoutBusy.value || event.button !== 0 || (event.target as HTMLElement).closest(".canvas-resize-handle")) {
    return;
  }
  const rect = elementRect(id);
  if (!rect) return;
  selectElement(id);
  dragState = {
    id,
    pointerId: event.pointerId,
    startX: event.clientX,
    startY: event.clientY,
    rect
  };
  (event.currentTarget as HTMLElement).setPointerCapture?.(event.pointerId);
  event.preventDefault();
}

function startResize(
  event: PointerEvent,
  id: InterfaceScreenElementId,
  handle: CanvasResizeHandle
): void {
  if (layoutBusy.value) return;
  const rect = elementRect(id);
  if (!rect) return;
  selectElement(id);
  resizeState = {
    id,
    pointerId: event.pointerId,
    startX: event.clientX,
    startY: event.clientY,
    rect,
    handle
  };
  event.preventDefault();
}

function onPointerMove(event: PointerEvent): void {
  const scale = mainHud.zoom || 1;
  if (dragState && event.pointerId === dragState.pointerId) {
    const deltaX = Math.round((event.clientX - dragState.startX) / scale);
    const deltaY = Math.round((event.clientY - dragState.startY) / scale);
    replaceRect(dragState.id, {
      ...dragState.rect,
      x: Math.max(0, Math.min(
        canvasSize.value.width - dragState.rect.width,
        dragState.rect.x + deltaX
      )),
      y: Math.max(0, Math.min(
        canvasSize.value.height - dragState.rect.height,
        dragState.rect.y + deltaY
      ))
    });
    return;
  }
  if (resizeState && event.pointerId === resizeState.pointerId) {
    const deltaX = Math.round((event.clientX - resizeState.startX) / scale);
    const deltaY = Math.round((event.clientY - resizeState.startY) / scale);
    replaceRect(resizeState.id, resizeCanvasRect(
      resizeState.rect,
      resizeState.handle,
      deltaX,
      deltaY,
      canvasSize.value,
      isLoadingScreen.value ? 1 : 16
    ));
  }
}

function finishPointerInteraction(): void {
  const changed = Boolean(dragState || resizeState);
  dragState = null;
  resizeState = null;
  if (changed) void persistPendingLayout();
}

function nudge(event: KeyboardEvent, id: InterfaceScreenElementId): void {
  if (layoutBusy.value) return;
  if (!new Set(["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown"]).has(event.key)) return;
  const rect = elementRect(id);
  if (!rect) return;
  const amount = event.shiftKey ? 10 : 1;
  const deltaX = event.key === "ArrowLeft" ? -amount : event.key === "ArrowRight" ? amount : 0;
  const deltaY = event.key === "ArrowUp" ? -amount : event.key === "ArrowDown" ? amount : 0;
  replaceRect(id, {
    ...rect,
    x: Math.max(0, Math.min(canvasSize.value.width - rect.width, rect.x + deltaX)),
    y: Math.max(0, Math.min(canvasSize.value.height - rect.height, rect.y + deltaY))
  });
  event.preventDefault();
}

function toggleVisibility(id: InterfaceScreenElementId): void {
  if (!layout.value || layoutBusy.value || !visibilityEditable(id)) return;
  selectElement(id);
  mainHud.setVisible(!mainHudElement(layout.value, id).visible);
  void persistPendingLayout();
  contextMenu.value = null;
}

function openContextMenu(event: MouseEvent, id: InterfaceScreenElementId): void {
  if (busy.value || !assetEditable(id)) return;
  selectElement(id);
  contextMenu.value = { x: event.clientX, y: event.clientY, id };
}

async function persistPendingLayout(): Promise<boolean> {
  if (!layout.value || issues.value.length || !mainHud.dirty) return Boolean(layout.value) && !issues.value.length;
  if (!await mainHud.saveDraft(workspace.replaceMainHudLayout)) return false;
  mainHud.markSaved();
  return true;
}

defineExpose({ save: persistPendingLayout });

async function chooseAsset(id: InterfaceScreenElementId): Promise<void> {
  if (busy.value || replacingElement.value || !assetEditable(id)) return;
  contextMenu.value = null;
  const session = workspace.projectSessionGeneration;
  const sourcePath = await selectMainHudAssetFile(label(id));
  if (!sourcePath || session !== workspace.projectSessionGeneration || !await persistPendingLayout() || session !== workspace.projectSessionGeneration) return;
  replacingElement.value = id;
  try {
    await workspace.putMainHudAsset(id, sourcePath);
  } finally {
    replacingElement.value = null;
  }
}

async function replaceDroppedAsset(
  id: InterfaceScreenElementId,
  sourcePath: string
): Promise<void> {
  if (busy.value || replacingElement.value || !assetEditable(id) || !await persistPendingLayout()) return;
  replacingElement.value = id;
  localError.value = "";
  try {
    await workspace.putMainHudAsset(id, sourcePath);
  } finally {
    replacingElement.value = null;
  }
}

async function resetAsset(id: InterfaceScreenElementId): Promise<void> {
  if (busy.value || replacingElement.value || !assetEditable(id) || !screenElement(id)?.asset) return;
  contextMenu.value = null;
  if (!await persistPendingLayout()) return;
  replacingElement.value = id;
  try {
    await workspace.removeMainHudAsset(id);
  } finally {
    replacingElement.value = null;
  }
}

async function saveLayout(): Promise<void> {
  if (!layout.value || !mainHud.dirty || issues.value.length || busy.value) return;
  if (await mainHud.saveDraft(workspace.replaceMainHudLayout)) mainHud.markSaved();
}

function handleDropRejection(rejection: NativeImageDropRejection): void {
  localError.value = rejection === "single-file-required"
    ? "一次只能替换一个界面元素。"
    : "只支持 PNG、JPEG 或 WebP 图片。";
}

</script>

<template>
  <section ref="root" class="interface-screen-designer" :class="{ 'interface-screen-designer--compact': compact }" :aria-busy="busy">
    <template v-for="section in compact ? ['stage', 'layers'] : ['layers', 'stage']" :key="section">
    <aside v-if="section === 'layers'" class="interface-screen-layers" :aria-label="locale.t('main-hud.interface-screen.layers')">
      <header>
        <strong>{{ locale.t(spec.labelKey) }}</strong>
        <span>{{ canvasSize.width }} × {{ canvasSize.height }}</span>
      </header>
      <div class="interface-screen-layer-list">
        <div
          v-for="entry in spec.elements"
          :key="entry.id"
          class="interface-screen-layer-row"
          :class="{ 'is-selected': selectedId === entry.id }"
        >
          <button
            class="interface-screen-layer-thumb"
            type="button"
            :aria-label="assetEditable(entry.id)
              ? `${locale.t('main-hud.interface-screen.replace')} ${label(entry.id)}`
              : `${locale.t('main-hud.interface-screen.select')} ${label(entry.id)}`"
            :disabled="busy"
            @click="assetEditable(entry.id) ? chooseAsset(entry.id) : selectElement(entry.id)"
          >
            <Type
              v-if="!assetEditable(entry.id)"
              :size="18"
              aria-hidden="true"
            />
            <ManagedImagePreviewSource
              v-else
              :request="previewRequests[entry.id]"
              :revision="revision"
              :alt="label(entry.id)"
              loading-label="正在读取素材"
              unavailable-label="素材不可用"
              error-label="素材读取失败"
              :interactive="false"
              compact
            />
          </button>
          <button class="interface-screen-layer-copy" type="button" @click="selectElement(entry.id)">
            <strong>{{ label(entry.id) }}</strong>
            <small v-if="elementRect(entry.id)">
              {{ elementRect(entry.id)?.width }} × {{ elementRect(entry.id)?.height }}
            </small>
          </button>
          <button
            v-if="visibilityEditable(entry.id)"
            class="icon-button interface-screen-layer-visibility"
            type="button"
            :aria-label="`${displayedVisible(entry.id) ? '隐藏' : '显示'}${label(entry.id)}`"
            :aria-pressed="displayedVisible(entry.id)"
            @click="toggleVisibility(entry.id)"
          >
            <Eye v-if="displayedVisible(entry.id)" :size="15" aria-hidden="true" />
            <EyeOff v-else :size="15" aria-hidden="true" />
          </button>
        </div>
      </div>
    </aside>

    <div v-else class="interface-screen-stage-column" :style="{ '--preview-stage-height': previewHeight === null ? undefined : `${previewHeight}px` }">
      <header class="interface-screen-toolbar">
        <div class="interface-screen-toolbar-context">
          <strong>{{ locale.t(spec.labelKey) }}</strong>
          <div
            v-if="screenVariants.length > 1"
            class="interface-screen-segmented"
            role="group"
            :aria-label="locale.t('main-hud.loading-screen.canvas-variant')"
          >
            <button
              v-for="variant in screenVariants"
              :key="variant"
              type="button"
              :aria-pressed="selectedVariant === variant"
              :class="{ 'is-active': selectedVariant === variant }"
              :title="locale.t(variant === 'normal'
                ? 'main-hud.loading-screen.variant.normal'
                : 'main-hud.loading-screen.variant.wide')"
              @click="mainHud.selectedVariant = variant"
            >
              <Monitor v-if="variant === 'normal'" :size="14" aria-hidden="true" />
              <Tablet v-else :size="14" aria-hidden="true" />
              {{ variant === "normal" ? "480 × 320" : "1024 × 768" }}
            </button>
          </div>
          <div
            v-if="isLoadingScreen"
            class="interface-screen-segmented"
            role="group"
            :aria-label="locale.t('main-hud.loading-screen.artwork-variant')"
          >
            <button
              type="button"
              :aria-pressed="loadingArtworkVariant === 'cn'"
              :class="{ 'is-active': loadingArtworkVariant === 'cn' }"
              @click="loadingArtworkVariant = 'cn'"
            >{{ locale.t("main-hud.loading-screen.artwork.cn") }}</button>
            <button
              type="button"
              :aria-pressed="loadingArtworkVariant === 'default'"
              :class="{ 'is-active': loadingArtworkVariant === 'default' }"
              @click="loadingArtworkVariant = 'default'"
            >{{ locale.t("main-hud.loading-screen.artwork.default") }}</button>
          </div>
        </div>
        <div class="interface-screen-zoom-controls">
          <button class="icon-button" type="button" aria-label="缩小" @click="adjustZoom(-0.05)">
            <Minus :size="16" aria-hidden="true" />
          </button>
          <button class="interface-screen-zoom" type="button" @click="resetZoom">
            {{ Math.round(mainHud.zoom * 100) }}%
          </button>
          <button class="icon-button" type="button" aria-label="放大" @click="adjustZoom(0.05)">
            <Plus :size="16" aria-hidden="true" />
          </button>
        </div>
      </header>

      <div
        :ref="element => stageScroll = element as HTMLElement | null"
        class="interface-screen-stage-scroll"
        data-wheel-interaction
        @wheel="onCanvasWheel"
      >
        <div
            class="interface-screen-stage-shell"
            :style="{
            width: `${canvasSize.width * mainHud.zoom}px`,
            height: `${canvasSize.height * mainHud.zoom}px`
          }"
        >
          <div
            :ref="element => stageCanvas = element as HTMLElement | null"
            class="interface-screen-stage"
            :style="{
              width: `${canvasSize.width}px`,
              height: `${canvasSize.height}px`,
              transform: `scale(${mainHud.zoom})`
            }"
            @pointerdown.self="contextMenu = null"
          >
            <span v-if="screenId === 'battleIntro'" class="battle-intro-heading" aria-hidden="true">胜利条件</span>
            <CountrySelectNewPagePreview
              v-if="isNewCountrySelect && layout"
              :layout="layout"
              :revision="revision"
              :scenario-import-id="scenarioImportId"
              :conquest-index="conquestIndex"
              :selected-country-id="selectedCountryId"
            />
            <VictoryResultPagePreview
              v-if="isVictoryResult"
              :layout="layout"
              :revision="revision"
            />
            <LoadingScreenPagePreview
              v-if="isLoadingScreen"
              :layout="layout"
              :variant="selectedVariant"
              :artwork-variant="loadingArtworkVariant"
              :tip-text="props.loadingPreviewText"
              :revision="revision"
            />
            <BankScreenPagePreview
              v-if="isBankScreen"
              :layout="layout"
              :revision="revision"
            />
            <MainHudGameMapPreview
              v-if="spec.mapBackdrop && previewMap && !isSpecialPreview"
              :import-id="previewMap.importId"
              :map-id="previewMap.mapId"
              :revision="revision"
            />
            <div
              v-for="entry in spec.elements"
              v-show="screenElement(entry.id)?.visible && activeInLoadingPreview(entry.id)"
              :key="entry.id"
              class="interface-screen-element"
              :class="{
                'is-selected': selectedId === entry.id,
                'is-background': entry.background,
                'has-custom-asset': Boolean(screenElement(entry.id)?.asset),
                'is-drop-target': dropTarget === entry.id,
                'default-options-audio': usesOriginalAsset(entry.id)
                  && (entry.id === 'optionsScreenMusic' || entry.id === 'optionsScreenEffects'),
                'default-options-animation': usesOriginalAsset(entry.id)
                  && entry.id === 'optionsScreenAnimation',
                'default-options-speed': usesOriginalAsset(entry.id)
                  && entry.id === 'optionsScreenSpeed',
                'default-save-auto': usesOriginalAsset(entry.id)
                  && entry.id === 'saveScreenAutoSlot',
                'default-medal-counter': usesOriginalAsset(entry.id)
                  && (entry.id === 'commanderScreenMedalCounter'
                    || entry.id === 'countrySelectMedalCounter'),
              }"
              :data-element-id="entry.id"
              :data-native-image-drop-key="assetEditable(entry.id) ? entry.id : null"
              :style="elementStyle(entry.id)"
              role="button"
              tabindex="0"
              :aria-label="label(entry.id)"
              @click.stop="selectElement(entry.id)"
              @dblclick.stop="assetEditable(entry.id) && chooseAsset(entry.id)"
              @pointerdown="startDrag($event, entry.id)"
              @keydown="nudge($event, entry.id)"
              @keyup="($event.key.startsWith('Arrow')) && persistPendingLayout()"
              @contextmenu.prevent.stop="openContextMenu($event, entry.id)"
            >
              <span v-if="displayedText[entry.id] !== undefined" class="interface-screen-live-text" :class="`text-${entry.id}`">{{displayedText[entry.id]}}</span>
              <ManagedImagePreviewSource
                v-else-if="!isSpecialPreview && assetEditable(entry.id)"
                :request="previewRequests[entry.id]"
                :revision="revision"
                :alt="label(entry.id)"
                loading-label="正在读取素材"
                unavailable-label="素材不可用"
                error-label="素材读取失败"
                :interactive="false"
                :horizontal-slice-ratio="horizontalSliceRatio(entry.id)"
                compact
              />
              <img
                v-else-if="entry.id === 'optionsScreenHighDefinition'"
                class="interface-screen-hd-label"
                :src="nativeHdLabel"
                :alt="label(entry.id)"
              />
              <span v-else class="interface-screen-new-element-marker">{{ label(entry.id) }}</span>
              <span
                v-if="entry.id === 'optionsScreenBoard' && usesOriginalAsset(entry.id)
                  && displayedVisible('optionsScreenHighDefinition')"
                class="interface-screen-options-paper-patch"
                :style="{ backgroundImage: `url(${nativeOptionsBoard})` }"
                aria-hidden="true"
              />
              <span
                v-if="!isSpecialPreview && usesOriginalAsset(entry.id)
                  && (entry.id === 'optionsScreenMusic' || entry.id === 'optionsScreenEffects')"
                class="interface-screen-options-audio-sample"
                aria-hidden="true"
              >
                <i class="interface-screen-speaker interface-screen-speaker--quiet" />
                <i class="interface-screen-audio-track"><i /></i>
                <i class="interface-screen-speaker interface-screen-speaker--loud" />
              </span>
              <span
                v-else-if="!isSpecialPreview && usesOriginalAsset(entry.id) && entry.id === 'optionsScreenAnimation'"
                class="interface-screen-options-check-sample"
                :style="{ backgroundImage: `url(${nativeOptionsBoard})` }"
                aria-hidden="true"
              />
              <span
                v-else-if="entry.id === 'optionsScreenHighDefinition'"
                class="interface-screen-options-check-sample interface-screen-options-check-sample--hd"
                :style="{ backgroundImage: `url(${nativeOptionsBoard})` }"
                aria-hidden="true"
              />
              <span
                v-else-if="!isSpecialPreview && usesOriginalAsset(entry.id) && entry.id === 'optionsScreenSpeed'"
                class="interface-screen-options-speed-sample"
                aria-hidden="true"
              >
                <b>−</b><i v-for="index in 5" :key="index" /><b>+</b>
              </span>
              <span
                v-else-if="!isSpecialPreview && usesOriginalAsset(entry.id) && entry.id === 'saveScreenAutoSlot'"
                class="interface-screen-save-auto-sample"
                aria-hidden="true"
              >
                <b>自动存档</b><i>☭</i><strong>同盟国 1</strong><span>12:36</span><small>2026/08/25</small>
              </span>
              <span
                v-else-if="!isSpecialPreview && usesOriginalAsset(entry.id)
                  && (entry.id === 'commanderScreenMedalCounter'
                    || entry.id === 'countrySelectMedalCounter')"
                class="interface-screen-medal-count"
                aria-hidden="true"
              >57</span>
              <span class="interface-screen-element-hover-label">{{ label(entry.id) }}</span>
              <CanvasResizeHandles
                v-if="selectedId === entry.id && resizable(entry.id)"
                :disabled="layoutBusy"
                @resize-start="(event, handle) => startResize(event, entry.id, handle)"
              />
            </div>
          </div>
        </div>
      </div>

      <PreviewHeightHandle v-model="previewHeight" :storage-key="`screen-${screenId}`" />
      <footer class="interface-screen-footer">
        <p :class="{ 'is-error': Boolean(errorMessage) }" aria-live="polite">
          {{ errorMessage || (mainHud.dirty
            ? locale.t('main-hud.workspace.status.dirty')
            : locale.t('main-hud.workspace.status.clean')) }}
        </p>
        <div>
          <button class="button button--quiet" type="button" :disabled="busy || !mainHud.dirty" @click="mainHud.resetDraft">
            <RotateCcw :size="16" aria-hidden="true" />
            {{ locale.t("main-hud.workspace.reset") }}
          </button>
        </div>
      </footer>
      <slot name="stage-help" />
    </div>
    </template>

    <CanvasAssetContextMenu
      v-if="contextMenu && layout"
      :x="contextMenu.x"
      :y="contextMenu.y"
      :title="label(contextMenu.id)"
      :replace-label="locale.t('main-hud.interface-screen.replace')"
      :reset-label="locale.t('main-hud.interface-screen.reset-asset')"
      :visibility-label="visibilityEditable(contextMenu.id)
        ? (screenElement(contextMenu.id)?.visible ? '隐藏元素' : '显示元素')
        : ''"
      :visible-state="screenElement(contextMenu.id)?.visible"
      :busy="busy || replacingElement !== null"
      :reset-disabled="!screenElement(contextMenu.id)?.asset"
      @replace="chooseAsset(contextMenu.id)"
      @reset="resetAsset(contextMenu.id)"
      @visibility="toggleVisibility(contextMenu.id)"
      @close="contextMenu = null"
    />
  </section>
</template>

<style scoped>
.interface-screen-live-text{display:block;width:100%;height:100%;overflow:hidden;white-space:pre-wrap;overflow-wrap:anywhere;text-align:left;color:#3e3121;font:600 11px/1.25 "Microsoft YaHei",sans-serif;pointer-events:none;}
.battle-intro-heading{position:absolute;z-index:2;left:192px;top:185px;width:96px;text-align:center;color:#3e3121;font:700 13px/1.2 "Microsoft YaHei",sans-serif;pointer-events:none;}
.text-battleIntroTitle{text-align:center;font-size:17px;font-weight:750;}
.text-battleIntroAge{text-align:center;font-size:13px;}
.text-battleIntroDescription{font-size:12px;font-weight:500;}
.text-countrySelectVictoryText{padding:3px 6px;background:rgb(245 234 204 / 94%);border-radius:3px;font-size:12px;}
.interface-screen-designer--compact{min-height:0;height:auto;grid-template-columns:minmax(0,1fr);grid-template-rows:auto auto;align-content:start;overflow:visible;}
.interface-screen-designer--compact .interface-screen-layers{width:auto;height:auto;max-height:none;grid-template-rows:auto auto;border-right:0;border-bottom:0;border-top:1px solid var(--border-subtle);}
.interface-screen-designer--compact .interface-screen-layers>header{flex-wrap:wrap;}
.interface-screen-designer--compact .interface-screen-layer-list{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(100%,240px),1fr));gap:4px;height:auto;max-height:none;overflow:visible;}
.interface-screen-designer--compact .interface-screen-layer-copy :is(strong,small){overflow:visible;text-overflow:clip;white-space:normal;overflow-wrap:anywhere;}
.interface-screen-designer--compact .interface-screen-stage-column{height:var(--preview-stage-height,440px);min-height:280px;}
</style>
