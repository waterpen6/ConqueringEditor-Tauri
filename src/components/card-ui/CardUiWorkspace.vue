<script setup lang="ts">
import '../../styles/resource-layout-workspace.css';
import PreviewHeightHandle from '../common/PreviewHeightHandle.vue';
import { resourceDisplayNames } from '../../features/gameplay/resource-display';
import GameplayResourceStripPreview from '../gameplay/GameplayResourceStripPreview.vue';
import ResourceDisplaySettings from '../gameplay/ResourceDisplaySettings.vue';
import GameplayCardDescriptionPreview from '../gameplay/GameplayCardDescriptionPreview.vue';
import type { ResourceDisplayId } from '../../types/gameplay-rules';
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
  CARD_UI_ELEMENT_IDS,
  CARD_UI_ELEMENT_SLOT,
  CARD_UI_STAT_IDS,
  CARD_UI_WIDTH,
  CARD_UI_HEIGHT,
  CARD_UI_IMPORT_ID,
  CARD_UI_ZOOM_STEP,
  cardUiElementLabelKey,
  type CardUiElementId,
  type CardUiSelection,
  type CardUiStatId,
  validateCardUiLayoutDraft
} from "../../features/card-ui/model";
import {
  resizeCanvasRect,
  type CanvasResizeHandle,
  type CanvasRect
} from "../../features/canvas-resize";
import CanvasAssetContextMenu from "../common/CanvasAssetContextMenu.vue";
import CanvasResizeHandles from "../common/CanvasResizeHandles.vue";
import ManagedImagePreviewSource from "../common/ManagedImagePreviewSource.vue";
import CardUiBitmapText from "./CardUiBitmapText.vue";
import { selectCardUiAssetFile } from "../../services/native-dialog";
import { useLocaleStore } from "../../stores/locale";
import { useCardUiStore } from "../../stores/card-ui";
import { useWorkspaceStore } from "../../stores/workspace";
import type { CardUiImagePreviewPayload } from "../../types/contracts";

const props = withDefaults(defineProps<{ hostModuleId?: string }>(), {
  hostModuleId: "card-ui"
});
const workspace = useWorkspaceStore();
const cardUi = useCardUiStore();
const locale = useLocaleStore();
const workspaceRoot = ref<HTMLElement | null>(null);
const board = ref<HTMLElement | null>(null);
const stageScroll = ref<HTMLElement | null>(null);
const previewHeight = ref<number | null>(null);
const dragging = ref(false);
const gamePreview = ref(false);
const resourceDisplaySelection = ref<ResourceDisplayId | null>(null);
const resourceCardIndex = ref(0);
function selectResourceDisplay(id: ResourceDisplayId, cardIndex = 0): void {
  gamePreview.value = false;
  resourceDisplaySelection.value = id;
  resourceCardIndex.value = cardIndex;
}
const replacingElement = ref<CardUiElementId | null>(null);
const contextMenu = ref<{ x: number; y: number; id: CardUiElementId } | null>(null);
const hoveredElementId = ref<CardUiElementId | null>(null);
const dropMessage = ref("");
const detachHost = cardUi.attachHost();
const imageAlphaCache = new WeakMap<HTMLImageElement, {
  src: string;
  width: number;
  height: number;
  alpha: Uint8ClampedArray;
}>();
let dragState: {
  pointerId: number;
  startX: number;
  startY: number;
  selection: CardUiSelection;
  layout: NonNullable<typeof cardUi.draft>;
} | null = null;
let resizeState: {
  pointerId: number;
  startX: number;
  startY: number;
  id: CardUiElementId;
  rect: CanvasRect;
  handle: CanvasResizeHandle;
} | null = null;

const CARD_UI_GAME_PRESENTATION_HEIGHT = 360;
const CARD_UI_ORIGINAL_RUNTIME_WIDTH = 568;
const CARD_PREVIEW_VALUES = [
  { attack: "1-6", hp: "7", movement: "2", price: "75", industry: "0" },
  { attack: "1-7", hp: "9", movement: "3", price: "140", industry: "50" },
  { attack: "1-9", hp: "5", movement: "2", price: "125", industry: "40" },
  { attack: "2-10", hp: "3", movement: "2", price: "240", industry: "70" },
  { attack: "2-9", hp: "11", movement: "2", price: "220", industry: "80" }
] as const;
const CARD_UI_LAYER_ELEMENT_IDS = CARD_UI_ELEMENT_IDS.filter((id) => id !== "cardSlot");

const project = computed(() => workspace.cardUi);
const layout = computed(() => cardUi.draft);
const busy = computed(() => workspace.busyAction?.includes("card-ui") ?? false);
const saveBusy = computed(() => workspace.busyAction === "replace-card-ui-layout");
const layoutBusy = computed(() => Boolean(workspace.busyAction) && !(saveBusy.value && cardUi.saving));
const draftIssues = computed(() => layout.value ? validateCardUiLayoutDraft(layout.value) : []);
useWorkspaceLeaveGuard({
  id: "card-ui.layout-draft",
  moduleId: props.hostModuleId,
  label: "Card UI layout draft",
  labelKey: "card-ui.workspace.unsaved.title",
  description: "Card layout changes have not been written to the controlled working copy.",
  descriptionKey: "card-ui.workspace.unsaved.description",
  isBlocking: () => cardUi.dirty,
  save: persistPendingLayout,
  saveWhileEditing: true,
  canSave: () => Boolean(layout.value) && !draftIssues.value.length,
  discard: () => cardUi.resetDraft()
});
const localizedError = computed(() =>
  dropMessage.value
  || (workspace.cardUiEditMessage ? locale.localizeMessage(workspace.cardUiEditMessage) : "")
);
const previewRevision = computed(() => workspace.summary?.revision);
const gamePresentationScaleY = computed(() =>
  gamePreview.value ? CARD_UI_GAME_PRESENTATION_HEIGHT / CARD_UI_HEIGHT : 1
);
const originalCardRuntimeScaleX = computed(() =>
  gamePreview.value && project.value?.initialized === false
    ? CARD_UI_WIDTH / CARD_UI_ORIGINAL_RUNTIME_WIDTH
    : 1
);
const {
  changeZoom,
  fitCanvas: fitBoard,
  onWheel: onCanvasWheel,
  resetZoom
} = useCanvasViewportZoom({
  viewport: stageScroll,
  canvas: board,
  contentWidth: () => CARD_UI_WIDTH,
  contentHeight: () => CARD_UI_HEIGHT * gamePresentationScaleY.value,
  zoom: () => cardUi.zoom,
  setZoom: cardUi.setZoom,
  zoomStep: CARD_UI_ZOOM_STEP,
  fitPadding: 16,
  maximumFitZoom: 1
});
const technologyPreviewRequest = computed<CardUiImagePreviewPayload | null>(() =>
  project.value
    ? {
        resourceId: CARD_UI_IMPORT_ID,
        selector: { decoration: "technology" }
      }
    : null
);
const technologyRequirementPreviewRequest = computed<CardUiImagePreviewPayload | null>(() =>
  project.value
    ? {
        resourceId: CARD_UI_IMPORT_ID,
        selector: { decoration: "technologyRequirement" }
      }
    : null
);
const medalPreviewRequest = computed<CardUiImagePreviewPayload | null>(() =>
  project.value
    ? {
        resourceId: CARD_UI_IMPORT_ID,
        selector: { decoration: "medal" }
      }
    : null
);
const medalAddPreviewRequest = computed<CardUiImagePreviewPayload | null>(() =>
  project.value
    ? {
        resourceId: CARD_UI_IMPORT_ID,
        selector: { decoration: "medalAdd" }
      }
    : null
);
const numericFontPreviewRequest = computed<CardUiImagePreviewPayload | null>(() =>
  project.value
    ? {
        resourceId: CARD_UI_IMPORT_ID,
        selector: { decoration: "numericFont" }
      }
    : null
);
const elementPreviewRequests = computed(() => {
  const requests = {} as Record<CardUiElementId, CardUiImagePreviewPayload | null>;
  for (const id of CARD_UI_ELEMENT_IDS) {
    const slot = CARD_UI_ELEMENT_SLOT[id];
    requests[id] = project.value
      ? {
          resourceId: CARD_UI_IMPORT_ID,
          selector: { slot }
        }
      : null;
  }
  return requests;
});
const canvasElementPreviewRequests = elementPreviewRequests;

const { activeKey: dropTarget } = useNativeImageDropTargets<CardUiElementId>({
  root: workspaceRoot,
  disabled: () => busy.value || replacingElement.value !== null,
  onDrop: replaceDroppedElementAsset,
  onRejected: handleDropRejection,
  onError: (error) => {
    dropMessage.value = error instanceof Error ? error.message : String(error);
  }
});

watch([project, () => workspace.displayHistoryEpoch], ([value]) => cardUi.synchronize(value, workspace.displayHistoryEpoch), { immediate: true });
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

watch(() => Boolean(project.value), () => void nextTick(fitBoard));
watch(gamePreview, () => void nextTick(fitBoard));

function label(selection: CardUiSelection): string {
  return selection.kind === "element"
    ? locale.t(cardUiElementLabelKey(selection.id))
    : selection.kind === "stat"
      ? locale.t(`card-ui.stat.${selection.id}`)
      : locale.t("card-ui.title.title");
}

function select(selection: CardUiSelection): void {
  resourceDisplaySelection.value = null;
  cardUi.select(selection);
}

function toggleElementVisibility(id: CardUiElementId): void {
  const element = layout.value?.elements[id];
  if (!element || layoutBusy.value) return;
  cardUi.select({ kind: "element", id });
  cardUi.patchElement(id, { visible: !element.visible });
  contextMenu.value = null;
}

async function replaceElementAsset(event: MouseEvent, id: CardUiElementId): Promise<void> {
  event.stopPropagation();
  await chooseElementAsset(id);
}

async function chooseElementAsset(id: CardUiElementId): Promise<void> {
  if (busy.value || replacingElement.value) return;
  contextMenu.value = null;
  const slot = CARD_UI_ELEMENT_SLOT[id];
  const sourcePath = await selectCardUiAssetFile(locale.t(cardUiElementLabelKey(id)));
  if (!sourcePath || !await persistPendingLayout()) return;
  replacingElement.value = id;
  try {
    await workspace.putCardUiAsset(slot, sourcePath);
  } finally {
    replacingElement.value = null;
  }
}

async function removeElementAsset(id: CardUiElementId): Promise<void> {
  if (busy.value || replacingElement.value || !layout.value?.elements[id].asset) {
    return;
  }
  contextMenu.value = null;
  if (!await persistPendingLayout()) return;
  replacingElement.value = id;
  try {
    await workspace.removeCardUiAsset(CARD_UI_ELEMENT_SLOT[id]);
  } finally {
    replacingElement.value = null;
  }
}

function openElementContextMenu(event: MouseEvent, id: CardUiElementId): void {
  if (busy.value) return;
  select({ kind: "element", id });
  contextMenu.value = { x: event.clientX, y: event.clientY, id };
}

async function replaceDroppedElementAsset(
  id: CardUiElementId,
  sourcePath: string
): Promise<void> {
  if (busy.value || replacingElement.value || !await persistPendingLayout()) return;
  replacingElement.value = id;
  dropMessage.value = "";
  try {
    await workspace.putCardUiAsset(CARD_UI_ELEMENT_SLOT[id], sourcePath);
  } finally {
    replacingElement.value = null;
  }
}

async function persistPendingLayout(): Promise<boolean> {
  if (!cardUi.dirty) return true;
  const draft = layout.value;
  if (!draft || validateCardUiLayoutDraft(draft).length) return false;
  const saved = await cardUi.saveDraft(workspace.replaceCardUiLayout);
  if (saved) cardUi.markSaved();
  return saved;
}

function handleDropRejection(reason: NativeImageDropRejection): void {
  dropMessage.value = locale.t(`common.image-drop.${reason}`);
}

function selectionKey(selection: CardUiSelection): string {
  return `${selection.kind}:${selection.id}`;
}

function isSelected(selection: CardUiSelection): boolean {
  return resourceDisplaySelection.value === null && selectionKey(cardUi.selection) === selectionKey(selection);
}

function canvasElementVisible(id: CardUiElementId): boolean {
  const draft = layout.value;
  if (!draft?.elements[id].visible) return false;
  return id !== "cardSlot" || draft.elements.cardList.visible;
}

const cardRuntimeVisible = computed(() => Boolean(
  layout.value?.elements.cardList.visible && layout.value.elements.cardSlot.visible
));

function elementStyle(id: CardUiElementId): Record<string, string> {
  const element = layout.value?.elements[id];
  if (!element) return {};
  const relative = id === "cardSlot";
  const offsetX = relative ? layout.value!.elements.cardList.x : 0;
  const offsetY = relative ? layout.value!.elements.cardList.y : 0;
  const scaleX = id === "cardList" || id === "cardSlot" || id === "description"
    ? originalCardRuntimeScaleX.value
    : 1;
  const zIndex = id === "background"
    ? 1
    : id === "description"
      ? 2
      : id === "tabs"
        ? 3
        : id === "cardList"
          ? 4
          : id === "cardSlot"
            ? 5
            : id === "resources" || id === "back" || id === "confirm"
              ? 7
              : 3;
  return {
    left: `${(offsetX + element.x) * scaleX}px`,
    top: `${offsetY + element.y}px`,
    width: `${element.width * scaleX}px`,
    height: `${element.height}px`,
    transform: `rotate(${element.rotation}deg)`,
    zIndex: String(zIndex)
  };
}

function titleStyle(): Record<string, string> {
  const value = layout.value?.title;
  const slot = layout.value?.elements.cardSlot;
  const list = layout.value?.elements.cardList;
  if (!value || !slot || !list) return {};
  return {
    left: `${list.x + slot.x + value.x}px`,
    top: `${list.y + slot.y + value.y}px`,
    width: `${value.width}px`,
    height: `${value.height}px`,
    color: runtimeColorToCss(value.color),
    fontFamily: value.fontFamily,
    fontSize: `${value.fontSize}px`,
    WebkitTextStroke: `${value.strokeWidth}px ${runtimeColorToCss(value.strokeColor)}`,
    textShadow: `${value.shadowX}px ${value.shadowY}px ${value.shadowBlur}px ${runtimeColorToCss(value.shadowColor)}`,
    zIndex: "8"
  };
}

function statStyle(id: CardUiStatId): Record<string, string> {
  const value = layout.value?.stats[id];
  const slot = layout.value?.elements.cardSlot;
  const list = layout.value?.elements.cardList;
  if (!value || !slot || !list) return {};
  const cardLeft = (list.x + slot.x) * originalCardRuntimeScaleX.value;
  const alignment = id === "price" || id === "industry" ? "-100%" : "-50%";
  return {
    left: `${cardLeft + value.x * originalCardRuntimeScaleX.value}px`,
    top: `${list.y + slot.y + value.y}px`,
    transform: `translateX(${alignment}) scaleX(${originalCardRuntimeScaleX.value})`,
    transformOrigin: alignment === "-100%" ? "right top" : "center top",
    zIndex: "8"
  };
}

function previewStatValue(id: CardUiStatId, cardIndex = 0): string {
  return (CARD_PREVIEW_VALUES[cardIndex] ?? CARD_PREVIEW_VALUES[0])[id];
}

function repeatedStatStyle(cardIndex: number, id: CardUiStatId): Record<string, string> {
  const value = layout.value?.stats[id];
  const slot = layout.value?.elements.cardSlot;
  const list = layout.value?.elements.cardList;
  if (!value || !slot || !list) return {};
  const cardLeft = (
    list.x
    + slot.x
    + cardIndex * (slot.width + 13)
  ) * originalCardRuntimeScaleX.value;
  const alignment = id === "price" || id === "industry" ? "-100%" : "-50%";
  return {
    left: `${cardLeft + value.x * originalCardRuntimeScaleX.value}px`,
    top: `${list.y + slot.y + value.y}px`,
    transform: `translateX(${alignment}) scaleX(${originalCardRuntimeScaleX.value})`,
    transformOrigin: alignment === "-100%" ? "right top" : "center top",
    zIndex: "8"
  };
}

function technologyRequirementStyle(): Record<string, string> {
  const slot = layout.value?.elements.cardSlot;
  const list = layout.value?.elements.cardList;
  if (!slot || !list) return {};
  const size = 40;
  return {
    left: `${(list.x + slot.x + 3 * (slot.width + 13) + 50 - size / 2) * originalCardRuntimeScaleX.value}px`,
    top: `${list.y + slot.y + 75 - size / 2}px`,
    width: `${size * originalCardRuntimeScaleX.value}px`,
    height: `${size}px`
  };
}

function disabledRuntimeCardStyle(): Record<string, string> {
  const slot = layout.value?.elements.cardSlot;
  const list = layout.value?.elements.cardList;
  if (!slot || !list) return {};
  return {
    left: `${(list.x + slot.x + 3 * (slot.width + 13)) * originalCardRuntimeScaleX.value}px`,
    top: `${list.y + slot.y}px`,
    width: `${slot.width * originalCardRuntimeScaleX.value}px`,
    height: `${slot.height}px`
  };
}

function medalStyle(): Record<string, string> {
  return {
    left: `${36 * originalCardRuntimeScaleX.value}px`,
    top: "297px",
    width: `${70 * originalCardRuntimeScaleX.value}px`,
    height: "23px"
  };
}

function medalValueStyle(): Record<string, string> {
  return {
    left: `${58 * originalCardRuntimeScaleX.value}px`,
    top: "299px",
    width: `${38 * originalCardRuntimeScaleX.value}px`
  };
}

function medalAddStyle(): Record<string, string> {
  return {
    left: `${100 * originalCardRuntimeScaleX.value}px`,
    top: "295px",
    width: `${38 * originalCardRuntimeScaleX.value}px`,
    height: "25px"
  };
}

function runtimeColorToCss(value: string): string {
  const match = /^#([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i.exec(value);
  return match ? `#${match[3]}${match[2]}${match[1]}` : value;
}

function imageAlphaAt(image: HTMLImageElement, x: number, y: number): number {
  if (!image.complete || image.naturalWidth <= 0 || image.naturalHeight <= 0) return 255;
  let cached = imageAlphaCache.get(image);
  if (!cached || cached.src !== image.currentSrc) {
    const alphaCanvas = document.createElement("canvas");
    alphaCanvas.width = image.naturalWidth;
    alphaCanvas.height = image.naturalHeight;
    const context = alphaCanvas.getContext("2d", { willReadFrequently: true });
    if (!context) return 255;
    try {
      context.drawImage(image, 0, 0);
      cached = {
        src: image.currentSrc,
        width: image.naturalWidth,
        height: image.naturalHeight,
        alpha: context.getImageData(0, 0, image.naturalWidth, image.naturalHeight).data
      };
      imageAlphaCache.set(image, cached);
    } catch {
      
      return 255;
    }
  }
  const pixelX = Math.min(cached.width - 1, Math.max(0, Math.floor(x * cached.width)));
  const pixelY = Math.min(cached.height - 1, Math.max(0, Math.floor(y * cached.height)));
  return cached.alpha[(pixelY * cached.width + pixelX) * 4 + 3] ?? 0;
}

function elementAtPointer(event: PointerEvent | MouseEvent): CardUiElementId | null {
  const stage = board.value;
  if (!stage) return null;
  const candidates = Array.from(
    stage.querySelectorAll<HTMLButtonElement>(".card-ui-canvas-element")
  )
    .filter((element) => element.dataset.nativeImageDropKey !== "cardSlot")
    .map((element, index) => ({
      element,
      index,
      selected: isSelected({
        kind: "element",
        id: element.dataset.nativeImageDropKey as CardUiElementId
      }),
      zIndex: Number.parseFloat(getComputedStyle(element).zIndex) || 0
    }))
    .sort((left, right) =>
      Number(right.selected) - Number(left.selected)
      || right.zIndex - left.zIndex
      || right.index - left.index
    );

  for (const { element } of candidates) {
    const rect = element.getBoundingClientRect();
    if (
      rect.width <= 0
      || rect.height <= 0
      || event.clientX < rect.left
      || event.clientX > rect.right
      || event.clientY < rect.top
      || event.clientY > rect.bottom
    ) {
      continue;
    }
    const image = element.querySelector<HTMLImageElement>(".card-ui-canvas-preview img");
    if (image) {
      const localX = (event.clientX - rect.left) / rect.width;
      const localY = (event.clientY - rect.top) / rect.height;
      if (imageAlphaAt(image, localX, localY) <= 8) continue;
    }
    const id = element.dataset.nativeImageDropKey as CardUiElementId | undefined;
    if (id) return id;
  }
  return null;
}

function beginCanvasDrag(event: PointerEvent): void {
  if (
    !layout.value
    || event.button !== 0
    || busy.value
    || (event.target as Element).closest(".canvas-resize-handle, .card-ui-canvas-title, .card-ui-canvas-stat")
  ) {
    return;
  }
  const id = elementAtPointer(event);
  if (!id) return;
  select({ kind: "element", id });
  dragState = {
    pointerId: event.pointerId,
    startX: event.clientX,
    startY: event.clientY,
    selection: { kind: "element", id },
    layout: structuredClone(layout.value)
  };
  dragging.value = true;
  board.value?.setPointerCapture(event.pointerId);
  event.preventDefault();
  event.stopPropagation();
}

function moveCanvasPointer(event: PointerEvent): void {
  if (dragState) {
    drag(event);
    return;
  }
  hoveredElementId.value = elementAtPointer(event);
}

function leaveCanvas(): void {
  if (!dragState) hoveredElementId.value = null;
}

function openCanvasContextMenu(event: MouseEvent): void {
  const directId = (event.target as Element)
    .closest<HTMLElement>(".card-ui-canvas-element")
    ?.dataset.nativeImageDropKey as CardUiElementId | undefined;
  const id = event.clientX === 0 && event.clientY === 0
    ? directId
    : elementAtPointer(event);
  if (!id || id === "cardSlot") return;
  openElementContextMenu(event, id);
  event.preventDefault();
  event.stopPropagation();
}

function beginDrag(event: PointerEvent, selection: CardUiSelection): void {
  if (!layout.value || event.button !== 0 || layoutBusy.value) return;
  select(selection);
  dragState = {
    pointerId: event.pointerId,
    startX: event.clientX,
    startY: event.clientY,
    selection,
    layout: structuredClone(layout.value)
  };
  dragging.value = true;
  (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
  event.preventDefault();
}

function drag(event: PointerEvent): void {
  if (!dragState || event.pointerId !== dragState.pointerId) return;
  const scale = cardUi.zoom;
  const deltaX = Math.round((event.clientX - dragState.startX) / scale);
  const deltaY = Math.round((event.clientY - dragState.startY) / scale);
  cardUi.replaceDraft(dragState.layout);
  cardUi.moveSelection(deltaX, deltaY);
}

function endDrag(event: PointerEvent): void {
  if (!dragState || event.pointerId !== dragState.pointerId) return;
  dragState = null;
  dragging.value = false;
}

function beginResize(
  event: PointerEvent,
  id: CardUiElementId,
  handle: CanvasResizeHandle
): void {
  const element = layout.value?.elements[id];
  if (!element || layoutBusy.value || gamePreview.value || event.button !== 0) return;
  select({ kind: "element", id });
  resizeState = {
    pointerId: event.pointerId,
    startX: event.clientX,
    startY: event.clientY,
    id,
    rect: { x: element.x, y: element.y, width: element.width, height: element.height },
    handle
  };
  dragging.value = true;
}

function resizeFromPointer(event: PointerEvent): void {
  const active = resizeState;
  if (!active || event.pointerId !== active.pointerId || !layout.value) return;
  const parent = active.id === "cardSlot" ? layout.value.elements.cardList : null;
  const next = resizeCanvasRect(
    active.rect,
    active.handle,
    (event.clientX - active.startX) / cardUi.zoom,
    (event.clientY - active.startY) / cardUi.zoom,
    parent
      ? { width: parent.width, height: parent.height }
      : { width: CARD_UI_WIDTH, height: CARD_UI_HEIGHT }
  );
  cardUi.patchElement(active.id, next);
  event.preventDefault();
}

function finishResize(event: PointerEvent): void {
  if (resizeState?.pointerId !== event.pointerId) return;
  resizeState = null;
  dragging.value = false;
}

function onBoardKeydown(event: KeyboardEvent): void {
  const directions: Record<string, readonly [number, number]> = {
    ArrowLeft: [-1, 0],
    ArrowRight: [1, 0],
    ArrowUp: [0, -1],
    ArrowDown: [0, 1]
  };
  const direction = directions[event.key];
  if (!direction || layoutBusy.value) return;
  const step = event.shiftKey ? 10 : 1;
  cardUi.moveSelection(direction[0] * step, direction[1] * step);
  event.preventDefault();
}

async function saveLayout(): Promise<void> {
  if (!layout.value || !cardUi.dirty || busy.value || draftIssues.value.length) return;
  if (await cardUi.saveDraft(workspace.replaceCardUiLayout)) cardUi.markSaved();
}

</script>

<template>
  <section
    ref="workspaceRoot"
    class="card-ui-workspace resource-layout-workspace solid-surface"
    :aria-busy="busy"
    aria-labelledby="card-ui-workspace-title"
  >
    <header class="card-ui-workspace-header">
      <div>
        <p class="eyebrow">{{ locale.t("card-ui.workspace.eyebrow") }}</p>
        <h1 id="card-ui-workspace-title">{{ locale.t("card-ui.workspace.title") }}</h1>
        <p>{{ locale.t("card-ui.workspace.summary") }}</p>
      </div>
      <span v-if="project" class="card-ui-state-badge" :class="{ 'is-projected': !project.initialized }">
        {{ locale.t(project.initialized ? "card-ui.workspace.initialized" : "card-ui.workspace.projected") }}
      </span>
    </header>

    <div v-if="!project || !layout" class="card-ui-empty-state">
      <AlertTriangle :size="32" aria-hidden="true" />
      <strong>{{ locale.t("card-ui.workspace.empty-title") }}</strong>
      <span>{{ locale.t("card-ui.workspace.empty-description") }}</span>
    </div>

    <template v-else>
      <div class="card-ui-layout">
        <aside class="card-ui-layer-panel" :aria-label="locale.t('card-ui.workspace.layers')">
          <h2><Layers3 :size="17" aria-hidden="true" />{{ locale.t("card-ui.workspace.layers") }}</h2>
          <section>
            <h3>{{ locale.t("card-ui.workspace.elements") }}</h3>
            <div
              v-for="id in CARD_UI_LAYER_ELEMENT_IDS"
              :key="id"
              class="card-ui-layer-row"
              :class="{ 'is-selected': isSelected({ kind: 'element', id }) }"
              @contextmenu.prevent.stop="openElementContextMenu($event, id)"
            >
              <button
                class="card-ui-layer-thumbnail"
                :class="{ 'is-drop-target': dropTarget === id }"
                type="button"
                :data-native-image-drop-key="id"
                :disabled="busy || Boolean(replacingElement)"
                :aria-busy="replacingElement === id"
                :aria-label="`${locale.t(cardUiElementLabelKey(id))}：点击替换图片`"
                @click="replaceElementAsset($event, id)"
              >
                <ManagedImagePreviewSource
                  v-if="elementPreviewRequests[id]"
                  :request="elementPreviewRequests[id]"
                  :revision="previewRevision"
                  alt=""
                  :loading-label="locale.t('card-ui.preview.loading')"
                  :unavailable-label="locale.t('card-ui.preview.unavailable')"
                  :error-label="locale.t('card-ui.preview.failed')"
                  :interactive="false"
                  compact
                />
                <span v-else class="card-ui-layer-mark" aria-hidden="true" />
              </button>
              <button
                class="card-ui-layer-select"
                type="button"
                :aria-pressed="isSelected({ kind: 'element', id })"
                @click="select({ kind: 'element', id })"
              >{{ locale.t(cardUiElementLabelKey(id)) }}</button>
              <button
                class="card-ui-layer-visibility"
                type="button"
                :aria-label="`${layout.elements[id].visible ? '隐藏' : '显示'}${locale.t(cardUiElementLabelKey(id))}`"
                :aria-pressed="layout.elements[id].visible"
                @click="toggleElementVisibility(id)"
              >
                <Eye v-if="layout.elements[id].visible" :size="16" aria-hidden="true" />
                <EyeOff v-else :size="16" aria-hidden="true" />
              </button>
            </div>
          </section>
          <section>
            <h3>{{ locale.t("card-ui.workspace.typography") }}</h3>
            <button
              v-for="id in CARD_UI_STAT_IDS"
              :key="id"
              type="button"
              :class="{ 'is-selected': isSelected({ kind: 'stat', id }) }"
              :aria-pressed="isSelected({ kind: 'stat', id })"
              @click="select({ kind: 'stat', id })"
            >
              <span class="card-ui-stat-mark" aria-hidden="true">#</span>
              <span>{{ locale.t(`card-ui.stat.${id}`) }}</span>
            </button>
          </section>
        </aside>

        <div class="card-ui-stage" :style="{ '--preview-stage-height': previewHeight === null ? undefined : `${previewHeight}px` }">
          <div class="card-ui-stage-toolbar">
            <span><MousePointer2 :size="15" aria-hidden="true" />{{ resourceDisplaySelection ? resourceDisplayNames[resourceDisplaySelection] : label(cardUi.selection) }}</span>
            <div>
              <button
                class="card-ui-preview-toggle"
                type="button"
                :class="{ 'is-active': gamePreview }"
                :aria-pressed="gamePreview"
                @click="gamePreview = !gamePreview"
              >
                <Eye :size="16" aria-hidden="true" />
                <span>{{ locale.t(gamePreview ? "card-ui.workspace.edit-mode" : "card-ui.workspace.preview-mode") }}</span>
              </button>
              <button type="button" :aria-label="locale.t('card-ui.workspace.zoom-out')" @click="changeZoom(-0.1)"><Minus :size="16" aria-hidden="true" /></button>
              <button type="button" :aria-label="locale.t('card-ui.workspace.zoom-reset')" @click="resetZoom">{{ Math.round(cardUi.zoom * 100) }}%</button>
              <button type="button" :aria-label="locale.t('card-ui.workspace.zoom-in')" @click="changeZoom(0.1)"><Plus :size="16" aria-hidden="true" /></button>
            </div>
          </div>
          <div
            ref="stageScroll"
            class="card-ui-stage-scroll"
            data-wheel-interaction
            @wheel="onCanvasWheel"
          >
            <div
              class="card-ui-board-frame"
              :style="{
                width: `${CARD_UI_WIDTH * cardUi.zoom}px`,
                height: `${CARD_UI_HEIGHT * gamePresentationScaleY * cardUi.zoom}px`
              }"
            >
              <div
                ref="board"
                class="card-ui-board"
                :class="{
                  'is-dragging': dragging,
                  'is-game-preview': gamePreview
                }"
                :style="{ transform: `scale(${cardUi.zoom}, ${cardUi.zoom * gamePresentationScaleY})` }"
                tabindex="0"
                role="group"
                :aria-label="locale.t('card-ui.workspace.canvas')"
                @keydown="onBoardKeydown"
                @pointerdown.capture="beginCanvasDrag"
                @pointermove="moveCanvasPointer"
                @pointerleave="leaveCanvas"
                @pointerup="endDrag"
                @pointercancel="endDrag"
                @contextmenu.capture="openCanvasContextMenu"
              >
                <button
                  v-for="id in CARD_UI_ELEMENT_IDS"
                  :key="id"
                  class="card-ui-canvas-element"
                  :class="[
                    `is-${id}`,
                    {
                      'is-selected': isSelected({ kind: 'element', id }),
                      'is-hovered': hoveredElementId === id,
                      'has-preview': Boolean(canvasElementPreviewRequests[id]),
                      'has-custom-asset': Boolean(layout.elements[id].asset),
                      'is-hidden': !canvasElementVisible(id),
                      'is-drop-target': dropTarget === id
                    }
                  ]"
                  :style="elementStyle(id)"
                  type="button"
                  :data-native-image-drop-key="id"
                  :aria-label="locale.t(cardUiElementLabelKey(id))"
                >
                  <ManagedImagePreviewSource
                    v-if="canvasElementPreviewRequests[id]"
                    class="card-ui-canvas-preview"
                    :request="canvasElementPreviewRequests[id]"
                    :revision="previewRevision"
                    :alt="locale.t('card-ui.preview.element-alt', { element: locale.t(cardUiElementLabelKey(id)) })"
                    :loading-label="locale.t('card-ui.preview.loading')"
                    :unavailable-label="locale.t('card-ui.preview.unavailable')"
                    :error-label="locale.t('card-ui.preview.failed')"
                    :interactive="false"
                    compact
                  />
                  <span
                    v-if="id === 'resources' && !layout.elements.resources.asset"
                    class="card-ui-runtime-resource-values"
                    aria-hidden="true"
                  >
                    <span class="card-ui-runtime-resource-number is-money">
                      <CardUiBitmapText
                        text="300"
                        :font-size="12"
                        color="#0f2632"
                        :request="numericFontPreviewRequest"
                        :revision="previewRevision"
                      />
                    </span>
                    <span class="card-ui-runtime-resource-number is-industry">
                      <CardUiBitmapText
                        text="200"
                        :font-size="12"
                        color="#0f2632"
                        :request="numericFontPreviewRequest"
                        :revision="previewRevision"
                      />
                    </span>
                  </span>
                  <CanvasResizeHandles
                    v-if="isSelected({ kind: 'element', id }) && !gamePreview"
                    :disabled="layoutBusy"
                    @resize-start="(event, handle) => beginResize(event, id, handle)"
                  />
                </button>
                <div v-if="canvasElementVisible('resources')"
                  :style="{ ...elementStyle('resources'), position: 'absolute', zIndex: '9', pointerEvents: 'none' }">
                  <GameplayResourceStripPreview mode="stock" display-id="cardStock" :module-id="hostModuleId" :paper="!layout.elements.resources.asset" :show-all="!gamePreview" :interactive="gamePreview" :editable="!gamePreview" :selected="resourceDisplaySelection==='cardStock'" :zoom="cardUi.zoom" @select="selectResourceDisplay"/>
                </div>
                <template v-if="cardRuntimeVisible">
                  <div v-for="(_, index) in CARD_PREVIEW_VALUES" :key="'resource-cost-'+index"
                    :style="{position:'absolute',left:((layout.elements.cardList.x+layout.elements.cardSlot.x+index*(layout.elements.cardSlot.width+13))*originalCardRuntimeScaleX)+'px',top:(layout.elements.cardList.y+layout.elements.cardSlot.y)+'px',zIndex:'9',pointerEvents:'none'}">
                    <GameplayResourceStripPreview mode="cost" :module-id="hostModuleId" :card-id="index" :base-money="CARD_PREVIEW_VALUES[index]?.price" :base-industry="CARD_PREVIEW_VALUES[index]?.industry" :show-all="!gamePreview" :scale="layout.elements.cardSlot.width/100" :zoom="cardUi.zoom" :editable="!gamePreview" :interactive="gamePreview" :selected="resourceDisplaySelection==='cardCosts' && resourceCardIndex===index" @select="selectResourceDisplay($event,index)"/>
                  </div>
                </template>
                <div v-if="canvasElementVisible('description') && !gamePreview && (resourceDisplaySelection === 'cardTitle' || resourceDisplaySelection === 'cardBody')" :style="{...elementStyle('description'),left:'calc('+elementStyle('description').left+' + '+18*originalCardRuntimeScaleX+'px)',top:(layout.elements.description.y+14)+'px',position:'absolute',zIndex:'10',pointerEvents:'none'}">
                  <GameplayCardDescriptionPreview v-for="id in (['cardTitle','cardBody'] as const)" :key="id" :id="id" :module-id="hostModuleId" :editable="!gamePreview" :selected="resourceDisplaySelection===id" :zoom="cardUi.zoom" @select="selectResourceDisplay"/>
                </div>
                <ManagedImagePreviewSource
                  v-show="cardRuntimeVisible"
                  class="card-ui-runtime-technology"
                  :request="technologyPreviewRequest"
                  :revision="previewRevision"
                  alt=""
                  :loading-label="locale.t('card-ui.preview.loading')"
                  :unavailable-label="locale.t('card-ui.preview.unavailable')"
                  :error-label="locale.t('card-ui.preview.failed')"
                  :interactive="false"
                  compact
                />
                <ManagedImagePreviewSource
                  v-show="cardRuntimeVisible"
                  class="card-ui-runtime-technology-requirement"
                  :style="technologyRequirementStyle()"
                  :request="technologyRequirementPreviewRequest"
                  :revision="previewRevision"
                  alt=""
                  :loading-label="locale.t('card-ui.preview.loading')"
                  :unavailable-label="locale.t('card-ui.preview.unavailable')"
                  :error-label="locale.t('card-ui.preview.failed')"
                  :interactive="false"
                  compact
                />
                <span
                  v-show="cardRuntimeVisible"
                  class="card-ui-runtime-disabled-card"
                  :style="disabledRuntimeCardStyle()"
                  aria-hidden="true"
                />
                <ManagedImagePreviewSource
                  class="card-ui-runtime-medal"
                  :style="medalStyle()"
                  :request="medalPreviewRequest"
                  :revision="previewRevision"
                  alt=""
                  :loading-label="locale.t('card-ui.preview.loading')"
                  :unavailable-label="locale.t('card-ui.preview.unavailable')"
                  :error-label="locale.t('card-ui.preview.failed')"
                  :interactive="false"
                  compact
                />
                <span class="card-ui-runtime-medal-value" :style="medalValueStyle()" aria-hidden="true">
                  <CardUiBitmapText
                    text="50"
                    :font-size="12"
                    color="#0f2632"
                    :request="numericFontPreviewRequest"
                    :revision="previewRevision"
                  />
                </span>
                <ManagedImagePreviewSource
                  class="card-ui-runtime-medal-add"
                  :style="medalAddStyle()"
                  :request="medalAddPreviewRequest"
                  :revision="previewRevision"
                  alt=""
                  :loading-label="locale.t('card-ui.preview.loading')"
                  :unavailable-label="locale.t('card-ui.preview.unavailable')"
                  :error-label="locale.t('card-ui.preview.failed')"
                  :interactive="false"
                  compact
                />
                <button v-show="cardRuntimeVisible" class="card-ui-canvas-title" :class="{ 'is-selected': isSelected({ kind: 'title', id: 'title' }) }" :style="titleStyle()" type="button" :aria-label="locale.t('card-ui.title.title')" @pointerdown="beginDrag($event, { kind: 'title', id: 'title' })" @pointermove="drag" @pointerup="endDrag" @pointercancel="endDrag" />
                <button v-for="id in CARD_UI_STAT_IDS" v-show="cardRuntimeVisible" :key="id" class="card-ui-canvas-stat" :class="{ 'is-selected': isSelected({ kind: 'stat', id }) }" :style="statStyle(id)" type="button" :aria-label="`${locale.t(`card-ui.stat.${id}`)} ${previewStatValue(id)}`" @pointerdown="beginDrag($event, { kind: 'stat', id })" @pointermove="drag" @pointerup="endDrag" @pointercancel="endDrag">
                  <CardUiBitmapText
                    :text="previewStatValue(id)"
                    :font-size="layout.stats[id].fontSize"
                    :color="runtimeColorToCss(layout.stats[id].color)"
                    :request="numericFontPreviewRequest"
                    :revision="previewRevision"
                  />
                </button>
                <template v-if="cardRuntimeVisible">
                  <template v-for="(_, offsetIndex) in CARD_PREVIEW_VALUES.slice(1)" :key="offsetIndex">
                  <span
                    v-for="id in CARD_UI_STAT_IDS"
                    :key="`${offsetIndex + 1}:${id}`"
                    class="card-ui-runtime-card-stat"
                    :style="repeatedStatStyle(offsetIndex + 1, id)"
                    aria-hidden="true"
                  >
                    <CardUiBitmapText
                      :text="previewStatValue(id, offsetIndex + 1)"
                      :font-size="layout.stats[id].fontSize"
                      :color="runtimeColorToCss(layout.stats[id].color)"
                      :request="numericFontPreviewRequest"
                      :revision="previewRevision"
                    />
                  </span>
                  </template>
                </template>
              </div>
            </div>
          </div>
          <p v-if="draftIssues.length" class="card-ui-workspace-error" role="alert">
            {{ locale.t("card-ui.workspace.error.invalid-layout", { count: draftIssues.length, field: draftIssues[0]?.field ?? 'layout' }) }}
          </p>
          <PreviewHeightHandle v-model="previewHeight" storage-key="cards" />
        </div>
        <ResourceDisplaySettings :module-id="hostModuleId" :ids="['cardStock','cardCosts','cardTitle','cardBody']" :selected="resourceDisplaySelection" @select="selectResourceDisplay"/>
      </div>

      <footer class="card-ui-workspace-footer">
        <div aria-live="polite">
          <span v-if="localizedError" class="card-ui-workspace-error" role="alert">{{ localizedError }}</span>
          <span v-else-if="cardUi.saveSucceeded">{{ locale.t("card-ui.workspace.status.saved") }}</span>
          <span v-else>{{ locale.t(cardUi.dirty ? "card-ui.workspace.status.dirty" : "card-ui.workspace.status.clean") }}</span>
        </div>
        <div>
          <button class="button button--quiet" type="button" :disabled="!cardUi.dirty || busy" @click="cardUi.resetDraft"><RotateCcw :size="17" aria-hidden="true" />{{ locale.t("card-ui.workspace.reset") }}</button>
        </div>
      </footer>
    </template>
    <CanvasAssetContextMenu
      v-if="contextMenu && layout"
      :x="contextMenu.x"
      :y="contextMenu.y"
      :title="locale.t(cardUiElementLabelKey(contextMenu.id))"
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
