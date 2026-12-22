<script setup lang="ts">
import { Check, Eye, EyeOff, Image, Minus, Plus, Type } from "@lucide/vue";
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import {
  useNativeImageDropTargets,
  type NativeImageDropRejection
} from "../../composables/use-native-image-drop-targets";
import { useCanvasViewportZoom } from "../../composables/use-canvas-viewport-zoom";
import PreviewHeightHandle from '../common/PreviewHeightHandle.vue';
import {
  resizeCanvasRect,
  type CanvasResizeHandle,
  type CanvasRect
} from "../../features/canvas-resize";
import {
  selectMainMenuBackgroundFile,
  selectMainMenuElementFile,
  selectMainMenuTitleFile
} from "../../services/native-dialog";
import { useLocaleStore } from "../../stores/locale";
import { useWorkspaceStore } from "../../stores/workspace";
import type {
  CampaignCardAtlasImagePreviewPayload,
  CanonicalMainMenuLayout,
  MainMenuBackgroundImagePreviewPayload,
  MainMenuElementId,
  MainMenuPreviewSprite,
  MainMenuTitleAtlasImagePreviewPayload,
  MainMenuTitleAtlasLocale
} from "../../types/contracts";
import ManagedImagePreviewSource from "../common/ManagedImagePreviewSource.vue";
import CanvasAssetContextMenu from "../common/CanvasAssetContextMenu.vue";
import CanvasResizeHandles from "../common/CanvasResizeHandles.vue";
import {
  CAMPAIGN_CARD_ATLASES_IMPORT_ID,
  MAIN_MENU_BACKGROUNDS_IMPORT_ID,
  MAIN_MENU_TITLE_ATLASES_IMPORT_ID
} from "./resource-presenters";

type PreviewLayer = "background" | "title";
type ElementKind = "title" | "menu-button" | "standalone-button";

interface ElementSpec {
  id: MainMenuElementId;
  labelKey: string;
  width: number;
  height: number;
  kind: ElementKind;
  renderOffsetX: number;
  renderOffsetY: number;
  sprite?: MainMenuPreviewSprite;
  labelSprite?: MainMenuPreviewSprite;
  labelX?: number;
  labelY?: number;
  labelWidth?: number;
  labelHeight?: number;
}

interface DragSession {
  id: MainMenuElementId;
  pointerId: number;
  clientX: number;
  clientY: number;
  x: number;
  y: number;
}

interface ResizeSession {
  id: MainMenuElementId;
  pointerId: number;
  clientX: number;
  clientY: number;
  rect: CanvasRect;
  handle: CanvasResizeHandle;
  scaleX: number;
  scaleY: number;
}

interface ElementGeometry extends CanvasRect {
  visible: boolean;
}

const CANVAS_WIDTH = 1136;
const CANVAS_HEIGHT = 640;
const ELEMENT_SPECS: readonly ElementSpec[] = Object.freeze([
  { id: "title", labelKey: "interface.workspace.game-preview.element.title", width: 989, height: 204, kind: "title", renderOffsetX: -4, renderOffsetY: -6 },
  { id: "campaign", labelKey: "interface.workspace.game-preview.element.campaign", width: 217, height: 81, kind: "menu-button", renderOffsetX: -4, renderOffsetY: -3, labelSprite: "campaignLabel", labelX: 36, labelY: 16, labelWidth: 162, labelHeight: 41 },
  { id: "conquest", labelKey: "interface.workspace.game-preview.element.conquest", width: 217, height: 81, kind: "menu-button", renderOffsetX: -4, renderOffsetY: -3, labelSprite: "conquestLabel", labelX: 38, labelY: 16, labelWidth: 162, labelHeight: 40 },
  { id: "tutorial", labelKey: "interface.workspace.game-preview.element.tutorial", width: 217, height: 81, kind: "menu-button", renderOffsetX: -4, renderOffsetY: -3, labelSprite: "tutorialLabel", labelX: 36, labelY: 16, labelWidth: 161, labelHeight: 41 },
  { id: "commander", labelKey: "interface.workspace.game-preview.element.commander", width: 217, height: 81, kind: "menu-button", renderOffsetX: -4, renderOffsetY: -3, labelSprite: "commanderLabel", labelX: 36, labelY: 16, labelWidth: 162, labelHeight: 41 },
  { id: "options", labelKey: "interface.workspace.game-preview.element.options", width: 217, height: 81, kind: "menu-button", renderOffsetX: -4, renderOffsetY: -3, labelSprite: "optionsLabel", labelX: 36, labelY: 16, labelWidth: 162, labelHeight: 42 },
  { id: "quitGame", labelKey: "interface.workspace.game-preview.element.quit-game", width: 217, height: 81, kind: "menu-button", renderOffsetX: -4, renderOffsetY: -3, labelSprite: "quitGameLabel", labelX: 37, labelY: 17, labelWidth: 162, labelHeight: 41 },
  { id: "moreGame", labelKey: "interface.workspace.game-preview.element.more-game", width: 121, height: 81, kind: "standalone-button", renderOffsetX: 0, renderOffsetY: -4, sprite: "moreGameButton" },
  { id: "mail", labelKey: "interface.workspace.game-preview.element.mail", width: 121, height: 81, kind: "standalone-button", renderOffsetX: 0, renderOffsetY: -3, sprite: "mailButton" }
]);
const DEFAULT_GEOMETRY: Record<MainMenuElementId, ElementGeometry> = {
  title: { x: 170, y: 36, width: 989, height: 204, visible: true },
  campaign: { x: 922, y: 196, width: 217, height: 81, visible: true },
  conquest: { x: 922, y: 270, width: 217, height: 81, visible: true },
  tutorial: { x: 922, y: 344, width: 217, height: 81, visible: true },
  commander: { x: 922, y: 418, width: 217, height: 81, visible: true },
  options: { x: 922, y: 492, width: 217, height: 81, visible: true },
  quitGame: { x: 922, y: 566, width: 217, height: 81, visible: true },
  moreGame: { x: 0, y: 574, width: 121, height: 81, visible: true },
  mail: { x: 116, y: 574, width: 121, height: 81, visible: true }
};
const SPRITES: readonly MainMenuPreviewSprite[] = Object.freeze([
  "button",
  "campaignLabel",
  "conquestLabel",
  "tutorialLabel",
  "commanderLabel",
  "optionsLabel",
  "quitGameLabel",
  "moreGameButton",
  "mailButton",
  "newGameTip"
]);

const emit = defineEmits<{ error: [message: string] }>();
const workspace = useWorkspaceStore();
const locale = useLocaleStore();
const root = ref<HTMLElement | null>(null);
const viewport = ref<HTMLElement | null>(null);
const previewHeight = ref<number | null>(null);
const canvas = ref<HTMLElement | null>(null);
const previewZoom = ref(1);
const overwriteConfirmed = ref(false);
const localError = ref("");
const selectedElementId = ref<MainMenuElementId>("title");
const dragSession = ref<DragSession | null>(null);
const resizeSession = ref<ResizeSession | null>(null);
const contextMenu = ref<{ x: number; y: number; target: "background" | MainMenuElementId } | null>(null);
const geometries = ref(cloneGeometry(DEFAULT_GEOMETRY));
const {
  changeZoom,
  onWheel: onCanvasWheel,
  resetZoom
} = useCanvasViewportZoom({
  viewport,
  canvas,
  contentWidth: () => CANVAS_WIDTH,
  contentHeight: () => CANVAS_HEIGHT,
  zoom: () => previewZoom.value,
  setZoom: setPreviewZoom,
  zoomStep: 0.05,
  fitPadding: 16,
  maximumFitZoom: 1
});
const backgrounds = computed(() => workspace.mainMenuBackgrounds);
const titles = computed(() => workspace.mainMenuTitleAtlases);
const revision = computed(() => workspace.summary?.revision);
const busy = computed(() => Boolean(workspace.busyAction));
const titleLocale = computed<MainMenuTitleAtlasLocale>(() =>
  locale.locale.toLowerCase().startsWith("zh") ? "zhCn" : "default"
);
const backgroundRequest = computed<MainMenuBackgroundImagePreviewPayload | null>(() =>
  backgrounds.value?.backgrounds.some((background) => background.slot === "wide")
    ? {
        resourceId: MAIN_MENU_BACKGROUNDS_IMPORT_ID,
        selector: { slot: "wide" }
      }
    : null
);
const titleRequest = computed<MainMenuTitleAtlasImagePreviewPayload | null>(() =>
  titles.value?.atlases.some((atlas) => atlas.locale === titleLocale.value)
    ? {
        resourceId: MAIN_MENU_TITLE_ATLASES_IMPORT_ID,
        selector: { locale: titleLocale.value }
      }
    : null
);
const spriteRequests = computed(() => {
  const requests = {} as Record<MainMenuPreviewSprite, CampaignCardAtlasImagePreviewPayload | null>;
  for (const sprite of SPRITES) {
    requests[sprite] = workspace.campaignCardAtlases
      ? {
          resourceId: CAMPAIGN_CARD_ATLASES_IMPORT_ID,
          selector: { mainMenuSprite: sprite }
        }
      : null;
  }
  return requests;
});
const selectedSpec = computed<ElementSpec>(
  () => ELEMENT_SPECS.find((spec) => spec.id === selectedElementId.value) ?? ELEMENT_SPECS[0]!
);
const confirmationRequired = computed(
  () => titles.value?.complete === true && titles.value.synchronized === false
);
const titleRepairBlocked = computed(
  () => titles.value?.initialized === true
    && titles.value.missingPaths.some((path) => path.toLowerCase().endsWith(".xml"))
);
const contextSpec = computed(() => {
  const target = contextMenu.value?.target;
  return target && target !== "background"
    ? ELEMENT_SPECS.find((spec) => spec.id === target) ?? null
    : null;
});
const contextTitle = computed(() => contextMenu.value?.target === "background"
  ? "主菜单背景"
  : contextSpec.value
    ? locale.t(contextSpec.value.labelKey)
    : "主菜单素材");
const contextReplaceLabel = computed(() => {
  const target = contextMenu.value?.target;
  if (target === "background") return "替换背景素材";
  if (target === "title") return "替换标题素材";
  return contextSpec.value?.kind === "menu-button" ? "替换按钮文字素材" : "替换按钮素材";
});
const contextRemoveLabel = computed(() =>
  contextMenu.value?.target === "background" ? "" : "删除素材"
);
const contextVisibilityLabel = computed(() => {
  const target = contextMenu.value?.target;
  if (!target || target === "background") return "";
  return geometries.value[target].visible ? "隐藏元素" : "显示元素";
});
const contextVisibleState = computed(() => {
  const target = contextMenu.value?.target;
  return !target || target === "background" ? true : geometries.value[target].visible;
});

const { activeKey: dropTarget } = useNativeImageDropTargets<PreviewLayer>({
  root,
  disabled: () => busy.value,
  onDrop: replaceLayer,
  onRejected: handleDropRejection,
  onError: reportError
});

watch(
  () => titles.value?.layout,
  (layout) => {
    if (!dragSession.value && !resizeSession.value) geometries.value = geometryFromLayout(layout);
  },
  { immediate: true, deep: true }
);

watch(titles, () => {
  overwriteConfirmed.value = false;
});

onMounted(() => {
  window.addEventListener("pointermove", resizeFromPointer);
  window.addEventListener("pointerup", finishResize);
  window.addEventListener("pointercancel", finishResize);
});

onBeforeUnmount(() => {
  window.removeEventListener("pointermove", resizeFromPointer);
  window.removeEventListener("pointerup", finishResize);
  window.removeEventListener("pointercancel", finishResize);
});

function cloneGeometry(
  source: Record<MainMenuElementId, ElementGeometry>
): Record<MainMenuElementId, ElementGeometry> {
  return Object.fromEntries(
    Object.entries(source).map(([id, geometry]) => [id, { ...geometry }])
  ) as Record<MainMenuElementId, ElementGeometry>;
}

function setPreviewZoom(value: number): void {
  const stepped = Math.round(value / 0.05) * 0.05;
  previewZoom.value = Math.min(2, Math.max(0.1, Number(stepped.toFixed(2))));
}

function geometryFromLayout(
  layout: CanonicalMainMenuLayout | null | undefined
): Record<MainMenuElementId, ElementGeometry> {
  const next = cloneGeometry(DEFAULT_GEOMETRY);
  for (const element of layout?.elements ?? []) {
    if (element.id in next) next[element.id] = {
      x: element.x,
      y: element.y,
      width: element.width,
      height: element.height,
      visible: element.visible
    };
  }
  return next;
}

function elementStyle(spec: ElementSpec): Record<string, string> {
  const geometry = geometries.value[spec.id];
  const left = spec.id === "title"
    ? geometry.x - DEFAULT_GEOMETRY.title.x + spec.renderOffsetX
    : geometry.x + spec.renderOffsetX;
  const top = spec.id === "title"
    ? geometry.y - DEFAULT_GEOMETRY.title.y + spec.renderOffsetY
    : geometry.y + spec.renderOffsetY;
  return {
    left: `${left}px`,
    top: `${top}px`,
    width: `${geometry.width}px`,
    height: `${geometry.height}px`
  };
}

function buttonLabelStyle(spec: ElementSpec): Record<string, string> {
  const geometry = geometries.value[spec.id];
  return {
    left: `${((spec.labelX ?? 0) / spec.width) * geometry.width}px`,
    top: `${((spec.labelY ?? 0) / spec.height) * geometry.height}px`,
    width: `${((spec.labelWidth ?? 0) / spec.width) * geometry.width}px`,
    height: `${((spec.labelHeight ?? 0) / spec.height) * geometry.height}px`
  };
}

function newTipStyle(spec: ElementSpec): Record<string, string> {
  const geometry = geometries.value[spec.id];
  return {
    left: `${(68 / spec.width) * geometry.width}px`,
    top: `${(-4 / spec.height) * geometry.height}px`,
    width: `${(38 / spec.width) * geometry.width}px`,
    height: `${(16 / spec.height) * geometry.height}px`
  };
}

function selectElement(id: MainMenuElementId): void {
  selectedElementId.value = id;
  root.value
    ?.querySelector<HTMLElement>(`[data-interface-element-id="${id}"]`)
    ?.scrollIntoView({ block: "nearest", inline: "nearest" });
}

function startDrag(event: PointerEvent, id: MainMenuElementId): void {
  if (busy.value || event.button !== 0) return;
  const current = geometries.value[id];
  selectedElementId.value = id;
  dragSession.value = {
    id,
    pointerId: event.pointerId,
    clientX: event.clientX,
    clientY: event.clientY,
    x: current.x,
    y: current.y
  };
  (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
  event.preventDefault();
}

function moveDrag(event: PointerEvent): void {
  const drag = dragSession.value;
  const stage = canvas.value;
  if (!drag || drag.pointerId !== event.pointerId || !stage) return;
  const spec = ELEMENT_SPECS.find((candidate) => candidate.id === drag.id);
  if (!spec) return;
  const rendered = stage.getBoundingClientRect();
  const scale = rendered.width > 0 ? rendered.width / CANVAS_WIDTH : 1;
  geometries.value[drag.id] = {
    ...geometries.value[drag.id],
    x: clampPosition(drag.x + (event.clientX - drag.clientX) / scale, currentSize(drag.id).width, CANVAS_WIDTH),
    y: clampPosition(drag.y + (event.clientY - drag.clientY) / scale, currentSize(drag.id).height, CANVAS_HEIGHT)
  };
  event.preventDefault();
}

function currentSize(id: MainMenuElementId): Pick<ElementGeometry, "width" | "height"> {
  const geometry = geometries.value[id];
  return { width: geometry.width, height: geometry.height };
}

function endDrag(event: PointerEvent): void {
  const drag = dragSession.value;
  if (!drag || drag.pointerId !== event.pointerId) return;
  const target = event.currentTarget as HTMLElement;
  if (target.hasPointerCapture(event.pointerId)) target.releasePointerCapture(event.pointerId);
  dragSession.value = null;
  void persistLayout();
}

function clampPosition(value: number, size: number, boardSize: number): number {
  return Math.round(Math.min(boardSize - 24, Math.max(-(size - 24), value)));
}

function nudgeElement(event: KeyboardEvent, spec: ElementSpec): void {
  const directions: Partial<Record<string, readonly [number, number]>> = {
    ArrowLeft: [-1, 0],
    ArrowRight: [1, 0],
    ArrowUp: [0, -1],
    ArrowDown: [0, 1]
  };
  const direction = directions[event.key];
  if (!direction || busy.value) return;
  const step = event.shiftKey ? 10 : 1;
  const current = geometries.value[spec.id];
  geometries.value[spec.id] = {
    ...current,
    x: clampPosition(current.x + direction[0] * step, current.width, CANVAS_WIDTH),
    y: clampPosition(current.y + direction[1] * step, current.height, CANVAS_HEIGHT)
  };
  selectedElementId.value = spec.id;
  event.preventDefault();
}

function beginResize(event: PointerEvent, id: MainMenuElementId, handle: CanvasResizeHandle): void {
  const stage = canvas.value;
  if (!stage || busy.value || event.button !== 0) return;
  const rendered = stage.getBoundingClientRect();
  if (rendered.width <= 0 || rendered.height <= 0) return;
  const geometry = geometries.value[id];
  selectedElementId.value = id;
  resizeSession.value = {
    id,
    pointerId: event.pointerId,
    clientX: event.clientX,
    clientY: event.clientY,
    rect: { x: geometry.x, y: geometry.y, width: geometry.width, height: geometry.height },
    handle,
    scaleX: CANVAS_WIDTH / rendered.width,
    scaleY: CANVAS_HEIGHT / rendered.height
  };
}

function resizeFromPointer(event: PointerEvent): void {
  const active = resizeSession.value;
  if (!active || event.pointerId !== active.pointerId) return;
  const next = resizeCanvasRect(
    active.rect,
    active.handle,
    (event.clientX - active.clientX) * active.scaleX,
    (event.clientY - active.clientY) * active.scaleY,
    { width: CANVAS_WIDTH, height: CANVAS_HEIGHT },
    16,
    false
  );
  geometries.value[active.id] = { ...geometries.value[active.id], ...next };
  event.preventDefault();
}

function finishResize(event: PointerEvent): void {
  if (resizeSession.value?.pointerId !== event.pointerId) return;
  resizeSession.value = null;
  void persistLayout();
}

function saveNudge(event: KeyboardEvent): void {
  if (event.key.startsWith("Arrow")) void persistLayout();
}

async function persistLayout(): Promise<void> {
  if (busy.value || !workspace.mainMenuTitleAtlasEditSupported) return;
  const layout: CanonicalMainMenuLayout = {
    version: 1,
    width: CANVAS_WIDTH,
    height: CANVAS_HEIGHT,
    elements: ELEMENT_SPECS.map((spec) => ({
      id: spec.id,
      ...geometries.value[spec.id]
    }))
  };
  localError.value = "";
  emit("error", "");
  await workspace.setMainMenuLayout(layout);
}

async function chooseLayer(layer: PreviewLayer): Promise<void> {
  const sourcePath = layer === "background"
    ? await selectMainMenuBackgroundFile()
    : await selectMainMenuTitleFile();
  if (sourcePath) await replaceLayer(layer, sourcePath);
}

async function replaceLayer(layer: PreviewLayer, sourcePath: string): Promise<void> {
  localError.value = "";
  emit("error", "");
  if (layer === "background") {
    if (!workspace.mainMenuBackgroundEditSupported) return;
    await workspace.replaceMainMenuBackgrounds(sourcePath);
    return;
  }
  if (!workspace.mainMenuTitleAtlasEditSupported || titleRepairBlocked.value) return;
  if (confirmationRequired.value && !overwriteConfirmed.value) {
    reportError(locale.t("interface.workspace.game-preview.confirm-title-overwrite"));
    return;
  }
  if (await workspace.replaceMainMenuTitleAtlases(sourcePath)) {
    overwriteConfirmed.value = false;
  }
}

function openContextMenu(
  event: MouseEvent,
  target: "background" | MainMenuElementId
): void {
  if (busy.value) return;
  if (target !== "background") selectedElementId.value = target;
  contextMenu.value = { x: event.clientX, y: event.clientY, target };
}

async function replaceContextTarget(): Promise<void> {
  const target = contextMenu.value?.target;
  const spec = contextSpec.value;
  contextMenu.value = null;
  if (!target) return;
  if (target === "background") {
    await chooseLayer("background");
    return;
  }
  if (target === "title") {
    await chooseLayer("title");
    return;
  }
  if (!spec) return;
  const sourcePath = await selectMainMenuElementFile(locale.t(spec.labelKey));
  if (sourcePath && await workspace.putMainMenuElementVisual(target, sourcePath)) {
    geometries.value[target].visible = true;
    await persistLayout();
  }
}

async function deleteContextTarget(): Promise<void> {
  const target = contextMenu.value?.target;
  contextMenu.value = null;
  if (!target || target === "background") return;
  geometries.value[target].visible = false;
  await persistLayout();
}

async function toggleContextTargetVisibility(): Promise<void> {
  const target = contextMenu.value?.target;
  contextMenu.value = null;
  if (!target || target === "background") return;
  geometries.value[target].visible = !geometries.value[target].visible;
  selectedElementId.value = target;
  await persistLayout();
}

async function toggleElementVisibility(target: MainMenuElementId): Promise<void> {
  if (busy.value) return;
  geometries.value[target].visible = !geometries.value[target].visible;
  selectedElementId.value = target;
  await persistLayout();
}

async function resetContextTarget(): Promise<void> {
  const target = contextMenu.value?.target;
  contextMenu.value = null;
  if (!target) return;
  if (target === "background") {
    await workspace.restoreMainMenuBackgrounds();
    return;
  }
  if (target === "title") {
    await workspace.restoreMainMenuTitleAtlases();
    geometries.value.title.visible = true;
    await persistLayout();
    return;
  }
  await workspace.restoreMainMenuElementVisual(target);
  geometries.value[target].visible = true;
  await persistLayout();
}

function handleDropRejection(reason: NativeImageDropRejection): void {
  reportError(locale.t(`common.image-drop.${reason}`));
}

function reportError(error: unknown): void {
  localError.value = error instanceof Error ? error.message : String(error);
  emit("error", localError.value);
}
</script>

<template>
  <section
    v-if="backgrounds || titles"
    ref="root"
    class="interface-game-preview"
    :style="previewHeight === null ? undefined : { height: `${previewHeight}px`, flex: '0 0 auto' }"
    :aria-busy="busy"
    aria-labelledby="interface-game-preview-title"
  >
    <header class="interface-game-preview-header">
      <div>
        <p class="eyebrow">{{ locale.t("interface.workspace.game-preview.eyebrow") }}</p>
        <h2 id="interface-game-preview-title">{{ locale.t("interface.workspace.game-preview.title") }}</h2>
      </div>
      <div class="interface-game-preview-actions">
        <div class="interface-game-preview-zoom-controls" data-wheel-interaction>
          <button class="icon-button" type="button" aria-label="缩小" @click="changeZoom(-0.05)">
            <Minus :size="16" aria-hidden="true" />
          </button>
          <button class="interface-game-preview-zoom" type="button" aria-label="恢复自动适配" @click="resetZoom">
            {{ Math.round(previewZoom * 100) }}%
          </button>
          <button class="icon-button" type="button" aria-label="放大" @click="changeZoom(0.05)">
            <Plus :size="16" aria-hidden="true" />
          </button>
        </div>
        <span class="interface-game-preview-status">
          <Check :size="15" aria-hidden="true" />
          {{ locale.t("interface.workspace.game-preview.applied") }}
        </span>
        <button
          type="button"
          class="icon-button"
          :disabled="busy || !workspace.mainMenuBackgroundEditSupported"
          :aria-label="locale.t('interface.workspace.game-preview.replace-background')"
          @click="chooseLayer('background')"
        >
          <Image :size="17" aria-hidden="true" />
        </button>
        <button
          type="button"
          class="icon-button"
          :disabled="busy || !workspace.mainMenuTitleAtlasEditSupported || titleRepairBlocked"
          :aria-label="locale.t('interface.workspace.game-preview.replace-title')"
          @click="chooseLayer('title')"
        >
          <Type :size="17" aria-hidden="true" />
        </button>
      </div>
    </header>

    <div
      ref="viewport"
      class="interface-game-preview-viewport"
      data-wheel-interaction
      @wheel="onCanvasWheel"
    >
      <div
        class="interface-game-preview-canvas-shell"
        :style="{
          width: `${CANVAS_WIDTH * previewZoom}px`,
          height: `${CANVAS_HEIGHT * previewZoom}px`
        }"
      >
        <div
          ref="canvas"
          class="interface-game-preview-canvas"
          :style="{ transform: `scale(${previewZoom})` }"
        >
        <div
          class="interface-game-preview-background"
          :class="{ 'is-drop-target': dropTarget === 'background' }"
          data-native-image-drop-key="background"
          @contextmenu.prevent.stop="openContextMenu($event, 'background')"
        >
          <ManagedImagePreviewSource
            :request="backgroundRequest"
            :revision="revision"
            :alt="locale.t('interface.workspace.game-preview.background-alt')"
            :loading-label="locale.t('interface.workspace.background.preview.loading')"
            :unavailable-label="locale.t('interface.workspace.background.preview.unavailable')"
            :error-label="locale.t('interface.workspace.background.preview.failed')"
            :interactive="false"
          />
        </div>

        <button
          v-for="spec in ELEMENT_SPECS"
          v-show="geometries[spec.id].visible"
          :key="spec.id"
          type="button"
          class="interface-game-preview-element"
          :class="[
            `is-${spec.kind}`,
            {
              'is-selected': selectedElementId === spec.id,
              'is-dragging': dragSession?.id === spec.id,
              'is-resizing': resizeSession?.id === spec.id,
              'is-drop-target': spec.id === 'title' && dropTarget === 'title'
            }
          ]"
          :style="elementStyle(spec)"
          :aria-label="locale.t('interface.workspace.game-preview.move-element', { element: locale.t(spec.labelKey) })"
          :aria-pressed="selectedElementId === spec.id"
          :disabled="busy"
          :data-interface-element-id="spec.id"
          :data-native-image-drop-key="spec.id === 'title' ? 'title' : undefined"
          @click="selectedElementId = spec.id"
          @pointerdown="startDrag($event, spec.id)"
          @pointermove="moveDrag"
          @pointerup="endDrag"
          @pointercancel="endDrag"
          @keydown="nudgeElement($event, spec)"
          @keyup="saveNudge"
          @contextmenu.prevent.stop="openContextMenu($event, spec.id)"
        >
          <ManagedImagePreviewSource
            v-if="spec.kind === 'title'"
            :request="titleRequest"
            :revision="revision"
            :alt="locale.t('interface.workspace.game-preview.title-alt')"
            :loading-label="locale.t('interface.workspace.titles.preview.loading')"
            :unavailable-label="locale.t('interface.workspace.titles.preview.unavailable')"
            :error-label="locale.t('interface.workspace.titles.preview.failed')"
            :interactive="false"
            compact
          />
          <template v-else-if="spec.kind === 'menu-button'">
            <ManagedImagePreviewSource
              class="interface-game-preview-button-base"
              :request="spriteRequests.button"
              :revision="revision"
              :alt="locale.t(spec.labelKey)"
              :loading-label="locale.t('interface.workspace.game-preview.sprite-loading')"
              :unavailable-label="locale.t('interface.workspace.game-preview.sprite-unavailable')"
              :error-label="locale.t('interface.workspace.game-preview.sprite-failed')"
              :interactive="false"
              compact
            />
            <ManagedImagePreviewSource
              class="interface-game-preview-button-label"
              :style="buttonLabelStyle(spec)"
              :request="spec.labelSprite ? spriteRequests[spec.labelSprite] : null"
              :revision="revision"
              :alt="locale.t(spec.labelKey)"
              :loading-label="locale.t('interface.workspace.game-preview.sprite-loading')"
              :unavailable-label="locale.t('interface.workspace.game-preview.sprite-unavailable')"
              :error-label="locale.t('interface.workspace.game-preview.sprite-failed')"
              :interactive="false"
              compact
            />
          </template>
          <ManagedImagePreviewSource
            v-else
            :request="spec.sprite ? spriteRequests[spec.sprite] : null"
            :revision="revision"
            :alt="locale.t(spec.labelKey)"
            :loading-label="locale.t('interface.workspace.game-preview.sprite-loading')"
            :unavailable-label="locale.t('interface.workspace.game-preview.sprite-unavailable')"
            :error-label="locale.t('interface.workspace.game-preview.sprite-failed')"
            :interactive="false"
            compact
          />
          <ManagedImagePreviewSource
            v-if="spec.id === 'moreGame'"
            class="interface-game-preview-new-tip"
            :style="newTipStyle(spec)"
            :request="spriteRequests.newGameTip"
            :revision="revision"
            alt=""
            :loading-label="locale.t('interface.workspace.game-preview.sprite-loading')"
            :unavailable-label="locale.t('interface.workspace.game-preview.sprite-unavailable')"
            :error-label="locale.t('interface.workspace.game-preview.sprite-failed')"
            :interactive="false"
            compact
          />
          <CanvasResizeHandles
            v-if="selectedElementId === spec.id"
            :disabled="busy"
            @resize-start="(event, handle) => beginResize(event, spec.id, handle)"
          />
        </button>
        </div>
      </div>
    </div>

    <PreviewHeightHandle v-model="previewHeight" storage-key="main-menu" />
    <footer class="interface-game-preview-footer">
      <div class="interface-game-preview-element-picker" role="toolbar" :aria-label="locale.t('interface.workspace.game-preview.elements')">
        <span
          v-for="spec in ELEMENT_SPECS"
          :key="spec.id"
          class="interface-game-preview-picker-item"
          @contextmenu.prevent.stop="openContextMenu($event, spec.id)"
        >
          <button
            type="button"
            :aria-pressed="selectedElementId === spec.id"
            :class="{
              'is-active': selectedElementId === spec.id,
              'is-hidden': !geometries[spec.id].visible
            }"
            @click="selectElement(spec.id)"
          >
            {{ locale.t(spec.labelKey) }}
          </button>
          <button
            class="interface-game-preview-picker-visibility"
            type="button"
            :aria-label="`${geometries[spec.id].visible ? '隐藏' : '显示'}${locale.t(spec.labelKey)}`"
            :aria-pressed="geometries[spec.id].visible"
            @click="toggleElementVisibility(spec.id)"
          >
            <Eye v-if="geometries[spec.id].visible" :size="14" aria-hidden="true" />
            <EyeOff v-else :size="14" aria-hidden="true" />
          </button>
        </span>
      </div>
      <output class="interface-game-preview-coordinate">
        {{ locale.t(selectedSpec.labelKey) }} · X {{ geometries[selectedSpec.id].x }} · Y {{ geometries[selectedSpec.id].y }} · W {{ geometries[selectedSpec.id].width }} · H {{ geometries[selectedSpec.id].height }}
      </output>
      <label v-if="confirmationRequired" class="interface-game-preview-confirmation">
        <input v-model="overwriteConfirmed" type="checkbox" :disabled="busy || titleRepairBlocked" />
        <span>{{ locale.t("interface.workspace.titles.confirm-overwrite") }}</span>
      </label>
    </footer>
    <CanvasAssetContextMenu
      v-if="contextMenu"
      :x="contextMenu.x"
      :y="contextMenu.y"
      :title="contextTitle"
      :replace-label="contextReplaceLabel"
      :remove-label="contextRemoveLabel"
      reset-label="重置素材"
      :visibility-label="contextVisibilityLabel"
      :visible-state="contextVisibleState"
      :busy="busy"
      @replace="replaceContextTarget"
      @remove="deleteContextTarget"
      @reset="resetContextTarget"
      @visibility="toggleContextTargetVisibility"
      @close="contextMenu = null"
    />
  </section>
</template>
