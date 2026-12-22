<script setup lang="ts">
import {
  FolderPlus,
  Image as ImageIcon,
  Palette,
  RotateCcw,
  Save,
  X
} from "@lucide/vue";
import {
  computed,
  nextTick,
  onBeforeUnmount,
  onMounted,
  ref,
  shallowRef,
  watch
} from "vue";
import { useEventLocalization } from "../../composables/use-event-localization";
import { isEventDecisionEnabled } from "../../event-nodes";
import {
  useEventAssetPreview,
  type EventAssetPreviewRequest
} from "../../composables/use-event-asset-preview";
import { useEventRuntimePreview } from "../../composables/use-event-runtime-preview";
import { useWorkspaceLeaveGuard } from "../../composables/use-workspace-leave-guard";
import {
  cloneEventPopupLayout,
  createDefaultEventPopupLayout,
  EVENT_POPUP_BOARD_HEIGHT,
  EVENT_POPUP_BOARD_WIDTH,
  eventPopupRegionRegistry,
  moveEventPopupRegion,
  replaceEventPopupRegion,
  resizeEventPopupRegion,
  type EventPopupModeKey,
  type EventPopupRegionContribution,
  type EventPopupRegionKey,
  type EventPopupResizeHandle
} from "../../event-popup";
import type {
  CanonicalEventPopupLayout,
  CanonicalEventDefinition,
  EventAssetSummary,
  EventPopupChoiceFillMode,
  EventPopupChoiceStyle,
  EventPopupConfirmMode,
  EventPopupConfirmStyle,
  EventPopupRegion
} from "../../types/contracts";
import SmartNumberControl from "../ui/SmartNumberControl.vue";
import ColorPickerField from "../ui/ColorPickerField.vue";
import ConfirmDialog from "../ui/ConfirmDialog.vue";
import CanvasAssetContextMenu from "../common/CanvasAssetContextMenu.vue";
import EventPopupAssetImage from "./EventPopupAssetImage.vue";

const props = defineProps<{
  open: boolean;
  layout?: CanonicalEventPopupLayout | null;
  previewEvent?: CanonicalEventDefinition | null;
  assets: readonly EventAssetSummary[];
  busy: boolean;
  disabled: boolean;
  importId?: string;
  revision?: number;
  error?: string;
  importAsset?: () => Promise<string | null>;
  persist: (layout: CanonicalEventPopupLayout) => Promise<boolean>;
}>();
const { t, text } = useEventLocalization();

const emit = defineEmits<{
  (event: "close"): void;
  (event: "save", layout: CanonicalEventPopupLayout): void;
}>();

const resizeHandles: readonly EventPopupResizeHandle[] = [
  "n",
  "ne",
  "e",
  "se",
  "s",
  "sw",
  "w",
  "nw"
];
const dialog = ref<HTMLElement | null>(null);
const closeButton = ref<HTMLButtonElement | null>(null);
const popupStage = ref<HTMLElement | null>(null);
const stageMeta = ref<HTMLElement | null>(null);
const boardViewport = ref<HTMLElement | null>(null);
const draft = shallowRef<CanonicalEventPopupLayout | null>(null);
const baseline = ref("");
const mode = ref<EventPopupModeKey>("withImage");
const selectedRegionKey = ref<EventPopupRegionKey>("title");
const discardPending = ref(false);
const importPending = ref(false);
const localError = ref("");
const boardScale = ref(1);
const boardViewportStyle = computed(() => ({
  width: `${Math.round(EVENT_POPUP_BOARD_WIDTH * boardScale.value)}px`,
  height: `${Math.round(EVENT_POPUP_BOARD_HEIGHT * boardScale.value)}px`
}));
const elementContextMenu = shallowRef<{
  x: number;
  y: number;
  region: EventPopupRegionKey;
} | null>(null);
let resizeObserver: ResizeObserver | null = null;
const elementRegionKeys: readonly EventPopupRegionKey[] = [
  "image",
  "title",
  "body",
  "effect",
  "choices",
  "confirm"
];

interface PointerInteraction {
  pointerId: number;
  type: "move" | "resize";
  handle: EventPopupResizeHandle | null;
  startX: number;
  startY: number;
  scaleX: number;
  scaleY: number;
  region: EventPopupRegion;
}

const interaction = shallowRef<PointerInteraction | null>(null);
const regionContributions = computed(() => {
  void eventPopupRegionRegistry.revision.value;
  return eventPopupRegionRegistry.list();
});
const selectedContribution = computed(
  () => eventPopupRegionRegistry.get(selectedRegionKey.value) ?? null
);
const selectedRegion = computed(
  () => selectedContribution.value ? displayRegion(selectedContribution.value) : null
);
const popupAssets = computed(() =>
  props.assets.filter((asset) => asset.kind === "popup-image")
);
const popupAssetPaths = computed(() =>
  new Set(popupAssets.value.map((asset) => asset.relativePath))
);
const backgroundAsset = computed(() => popupAssets.value.find(
  (asset) => asset.relativePath === draft.value?.background
) ?? null);
const backgroundPreviewRequest = computed<EventAssetPreviewRequest | null>(() => {
  const asset = backgroundAsset.value;
  if (!props.open || !asset || !props.importId) return null;
  return {
    payload: { importId: props.importId, relativePath: asset.relativePath },
    kind: asset.kind
  };
});
const { url: backgroundPreviewUrl } = useEventAssetPreview(
  backgroundPreviewRequest,
  () => props.revision
);
const confirmAsset = computed(() => popupAssets.value.find(
  (asset) => asset.relativePath === draft.value?.confirmStyle.asset
) ?? null);
const confirmPreviewRequest = computed<EventAssetPreviewRequest | null>(() => {
  const asset = confirmAsset.value;
  if (!props.open || !asset || !props.importId) return null;
  return {
    payload: { importId: props.importId, relativePath: asset.relativePath },
    kind: asset.kind
  };
});
const { url: confirmPreviewUrl } = useEventAssetPreview(
  confirmPreviewRequest,
  () => props.revision
);
const previewHasImages = computed(() => Boolean(props.previewEvent?.notice.images.length));
const previewImageAsset = computed(() => eventAsset(
  props.previewEvent?.notice.images[0]?.attributes.src ?? ""
));
const previewImageRequest = computed<EventAssetPreviewRequest | null>(() => {
  const asset = previewImageAsset.value;
  if (!props.open || !asset || !props.importId) return null;
  return {
    payload: { importId: props.importId, relativePath: asset.relativePath },
    kind: asset.kind
  };
});
const { url: previewImageUrl } = useEventAssetPreview(
  previewImageRequest,
  () => props.revision
);
const eventPopupBackgroundAsset = computed(() => eventAsset(
  props.previewEvent?.notice.attributes.popupBackground ?? ""
));
const eventPopupBackgroundRequest = computed<EventAssetPreviewRequest | null>(() => {
  const asset = eventPopupBackgroundAsset.value;
  if (!props.open || !asset || !props.importId) return null;
  return {
    payload: { importId: props.importId, relativePath: asset.relativePath },
    kind: asset.kind
  };
});
const { url: eventPopupBackgroundUrl } = useEventAssetPreview(
  eventPopupBackgroundRequest,
  () => props.revision
);
const runtimeBoardRequest = computed(() =>
  props.open && props.importId
    ? { importId: props.importId, kind: "popup-background" as const }
    : null
);
const {
  url: runtimeBoardUrl,
  status: runtimeBoardStatus,
  error: runtimeBoardError
} = useEventRuntimePreview(runtimeBoardRequest, () => props.revision);
const runtimeConfirmRequest = computed(() =>
  props.open && props.importId && draft.value?.confirmStyle.mode === "original"
    ? { importId: props.importId, kind: "confirm-button" as const }
    : null
);
const {
  url: runtimeConfirmUrl,
  error: runtimeConfirmError
} = useEventRuntimePreview(runtimeConfirmRequest, () => props.revision);
const boardBackgroundUrl = computed(() =>
  eventPopupBackgroundUrl.value || backgroundPreviewUrl.value || runtimeBoardUrl.value
);
const previewTitle = computed(() => {
  const value = props.previewEvent?.notice.attributes.title?.trim()
    || props.previewEvent?.attributes.name?.trim()
    || t("popup.preview.default-title", {}, "战区事件");
  return value.startsWith("【") && value.endsWith("】") ? value.slice(1, -1) : value;
});
const previewBody = computed(() =>
  props.previewEvent?.notice.attributes.body?.trim()
  || props.previewEvent?.notice.attributes.text?.trim()
  || props.previewEvent?.attributes.description?.trim()
  || t("popup.preview.empty-body", {}, "当前事件尚未填写正文。")
);
const previewEffect = computed(() => props.previewEvent?.notice.attributes.effect?.trim() ?? "");
const previewIsDecision = computed(() => props.previewEvent
  ? isEventDecisionEnabled(props.previewEvent)
  : false);
const previewChoices = computed(() => (props.previewEvent?.choices ?? []).flatMap((choice) => {
  const label = choice.attributes.text?.trim()
    || choice.attributes.name?.trim()
    || choice.attributes.id?.trim()
    || "";
  const description = choice.attributes.description?.trim() ?? "";
  return label ? [{ label, description }] : [];
}));
const designerChoices = computed(() => previewChoices.value.length
  ? previewChoices.value
  : [
      {
        label: t("popup.preview.choice-primary", {}, "选中选项"),
        description: t("popup.preview.choice-primary-description", {}, "当前焦点与选中样式")
      },
      {
        label: t("popup.preview.choice-secondary", {}, "普通选项"),
        description: t("popup.preview.choice-secondary-description", {}, "未选中样式")
      }
    ]
);
const previewImageFit = computed(() =>
  props.previewEvent?.notice.images[0]?.attributes.fit === "cover" ? "cover" : "contain"
);
const runtimePreviewError = computed(() => {
  const issue = runtimeBoardError.value || runtimeConfirmError.value;
  return issue instanceof Error ? issue.message : issue ? String(issue) : "";
});
const dirty = computed(() =>
  draft.value !== null && JSON.stringify(draft.value) !== baseline.value
);
useWorkspaceLeaveGuard({
  id: "events.popup-layout-draft",
  moduleId: "events",
  label: "Event popup layout draft",
  labelKey: "events.unsaved.popup.title",
  description: "Popup layout changes have not been written to the event working copy.",
  descriptionKey: "events.unsaved.popup.description",
  isBlocking: () => props.open && dirty.value,
  savePriority: -20,
  save: saveLayout,
  discard: discardForWorkspaceLeave
});
const confirmAssetMissing = computed(() =>
  Boolean(
    draft.value?.confirmStyle.mode === "image"
      && draft.value.confirmStyle.asset
      && !popupAssetPaths.value.has(draft.value.confirmStyle.asset)
  )
);
const choiceAssetMissing = computed(() =>
  Boolean(
    draft.value?.choiceStyle.fillMode === "image"
      && draft.value.choiceStyle.asset
      && !popupAssetPaths.value.has(draft.value.choiceStyle.asset)
  )
);
const selectedElementAsset = computed(() =>
  selectedRegionKey.value && draft.value
    ? draft.value.elementAssets[selectedRegionKey.value]
    : ""
);
const selectedElementAssetMissing = computed(() =>
  Boolean(selectedElementAsset.value && !popupAssetPaths.value.has(selectedElementAsset.value))
);
const elementAssetMissing = computed(() =>
  Boolean(draft.value && Object.values(draft.value.elementAssets).some(
    (asset) => asset && !popupAssetPaths.value.has(asset)
  ))
);
const draftError = computed(() => {
  if (draft.value?.choiceStyle.fillMode === "image" && !draft.value.choiceStyle.asset) {
    return t("popup.choice-style.image-required", {}, "图片填充模式必须选择或上传选项背景图片。");
  }
  return draft.value?.confirmStyle.mode === "image" && !draft.value.confirmStyle.asset
    ? t("popup.confirm.image-required", {}, "图片确认模式必须选择或导入按钮图片。")
    : "";
});
const saveBlocked = computed(() =>
  props.busy || props.disabled || !dirty.value || !draft.value || Boolean(draftError.value)
);

watch(
  [() => props.open, () => props.layout],
  ([open], previous) => {
    if (!open) {
      resizeObserver?.disconnect();
      draft.value = null;
      baseline.value = "";
      interaction.value = null;
      elementContextMenu.value = null;
      return;
    }
    const opening = !previous || previous[0] !== true;
    if (!opening && draft.value) return;
    loadSourceLayout();
    void nextTick(() => {
      updateBoardScale();
      if (resizeObserver && popupStage.value) resizeObserver.observe(popupStage.value);
      closeButton.value?.focus();
    });
  },
  { immediate: true }
);

onMounted(() => {
  window.addEventListener("keydown", onWindowKeydown);
  window.addEventListener("pointermove", onPointerMove);
  window.addEventListener("pointerup", endPointerInteraction);
  window.addEventListener("pointercancel", endPointerInteraction);
  window.addEventListener("resize", updateBoardScale);
  if (typeof ResizeObserver !== "undefined") {
    resizeObserver = new ResizeObserver(updateBoardScale);
    if (popupStage.value) resizeObserver.observe(popupStage.value);
  }
});

onBeforeUnmount(() => {
  window.removeEventListener("keydown", onWindowKeydown);
  window.removeEventListener("pointermove", onPointerMove);
  window.removeEventListener("pointerup", endPointerInteraction);
  window.removeEventListener("pointercancel", endPointerInteraction);
  window.removeEventListener("resize", updateBoardScale);
  resizeObserver?.disconnect();
});

function loadSourceLayout(): void {
  const source = props.layout ?? null;
  const initial = source ? cloneEventPopupLayout(source) : createDefaultEventPopupLayout();
  draft.value = initial;
  baseline.value = JSON.stringify(initial);
  mode.value = previewHasImages.value ? "withImage" : "withoutImage";
  selectedRegionKey.value = "title";
  discardPending.value = false;
  localError.value = "";
}

function updateBoardScale(): void {
  const stage = popupStage.value;
  if (!stage) {
    boardScale.value = 1;
    return;
  }
  const style = window.getComputedStyle(stage);
  const horizontalPadding = parseFloat(style.paddingLeft) + parseFloat(style.paddingRight);
  const verticalPadding = parseFloat(style.paddingTop) + parseFloat(style.paddingBottom);
  const rowGap = parseFloat(style.rowGap) || 0;
  const availableWidth = Math.max(0, stage.clientWidth - horizontalPadding);
  const availableHeight = Math.max(
    0,
    stage.clientHeight - verticalPadding - (stageMeta.value?.offsetHeight ?? 0) - rowGap
  );
  const widthScale = availableWidth / EVENT_POPUP_BOARD_WIDTH;
  const heightScale = availableHeight > 0
    ? availableHeight / EVENT_POPUP_BOARD_HEIGHT
    : widthScale;
  const scale = Math.min(1, widthScale, heightScale);
  boardScale.value = Number.isFinite(scale) && scale > 0 ? Math.max(0.2, scale) : 1;
}

async function requestClose(): Promise<void> {
  if (props.busy) return;
  if (dirty.value) {
    await saveLayout();
    if (dirty.value) return;
  }
  emit("close");
}

function discardAndClose(): void {
  discardPending.value = false;
  emit("close");
}

function discardForWorkspaceLeave(): void {
  interaction.value = null;
  discardPending.value = false;
  importPending.value = false;
  localError.value = "";
  draft.value = null;
  baseline.value = "";
  emit("close");
}

function restoreDefaults(): void {
  if (props.busy || props.disabled) return;
  const current = draft.value;
  const defaults = createDefaultEventPopupLayout();
  draft.value = current
    ? { ...defaults, id: current.id, name: current.name, styles: current.styles }
    : defaults;
  selectedRegionKey.value = "title";
  localError.value = "";
}

async function saveLayout(): Promise<void> {
  if (saveBlocked.value || !draft.value) return;
  localError.value = "";
  const snapshot = cloneEventPopupLayout(draft.value);
  if (await props.persist(snapshot)) baseline.value = JSON.stringify(snapshot);
}

function selectRegion(region: EventPopupRegionKey): void {
  selectedRegionKey.value = region;
}

function contributionIsActive(contribution: EventPopupRegionContribution): boolean {
  return contribution.activeModes.includes(mode.value);
}

function contributionIsVisible(_contribution: EventPopupRegionContribution): boolean {
  return true;
}

function regionStyle(contribution: EventPopupRegionContribution): Record<string, string> {
  const region = displayRegion(contribution);
  if (!region) return {};
  return {
    left: `${region.x}px`,
    top: `${region.y}px`,
    width: `${region.width}px`,
    height: `${region.height}px`,
    fontSize: `${region.fontSize ?? 18}px`
  };
}

function runtimeRegionStyle(
  region: EventPopupRegionKey
): Record<string, string> {
  const value = draft.value?.layouts[mode.value][region];
  if (!value) return {};
  return {
    left: `${value.x}px`,
    top: `${value.y}px`,
    width: `${value.width}px`,
    height: `${value.height}px`,
    fontSize: `${value.fontSize ?? 18}px`
  };
}

function previewChoiceStyle(selected: boolean): Record<string, string> {
  const style = draft.value?.choiceStyle;
  if (!style) return {};
  return {
    backgroundColor: selected ? style.selectedBackground : style.background,
    borderColor: selected ? style.selectedBorder : style.border,
    color: selected ? style.selectedText : style.text
  };
}

function confirmButtonStyle(): Record<string, string> {
  const style = draft.value?.confirmStyle;
  if (!style) return {};
  const image = style.mode === "image" ? confirmPreviewUrl.value : runtimeConfirmUrl.value;
  return {
    ...runtimeRegionStyle("confirm"),
    ...(image ? { backgroundImage: `url(${image})` } : {}),
    ...(style.mode === "custom"
      ? { backgroundColor: style.background, borderColor: style.border, color: style.icon }
      : {})
  };
}

function eventAsset(relativePath: string): EventAssetSummary | null {
  if (!relativePath) return null;
  const normalized = relativePath.replace(/\\/gu, "/").toLowerCase();
  return props.assets.find((asset) =>
    asset.kind !== "media-audio"
    && asset.kind !== "popup-layout"
    && asset.relativePath.replace(/\\/gu, "/").toLowerCase() === normalized
  ) ?? null;
}

function displayRegion(contribution: EventPopupRegionContribution): EventPopupRegion | null {
  const layout = draft.value?.layouts[mode.value];
  if (!layout) return null;
  return layout[contribution.region];
}

function regionAriaLabel(contribution: EventPopupRegionContribution): string {
  const region = displayRegion(contribution);
  const label = contributionLabel(contribution);
  if (!region) return label;
  return t(
    "popup.region-aria",
    {
      label,
      x: region.x,
      y: region.y,
      width: region.width,
      height: region.height
    },
    `${label}，X ${region.x}，Y ${region.y}，宽 ${region.width}，高 ${region.height}`
  );
}

function contributionLabel(contribution: EventPopupRegionContribution): string {
  return text(contribution.labelKey, contribution.label);
}

function contributionDescription(contribution: EventPopupRegionContribution): string {
  return text(contribution.descriptionKey, contribution.description);
}

function contributionKind(contribution: EventPopupRegionContribution): string {
  return t(`popup.region-kind.${contribution.kind}`, {}, contribution.kind);
}

function applySelectedRegion(region: EventPopupRegion): void {
  if (!draft.value) return;
  draft.value = replaceEventPopupRegion(
    draft.value,
    mode.value,
    selectedRegionKey.value,
    region
  );
}

function setRegionNumber(
  field: "x" | "y" | "width" | "height" | "fontSize",
  raw: string
): void {
  const current = selectedRegion.value;
  const value = Number(raw);
  if (!current || !Number.isFinite(value)) return;
  applySelectedRegion({ ...current, [field]: value });
}

function startPointerInteraction(
  event: PointerEvent,
  contribution: EventPopupRegionContribution,
  type: "move" | "resize",
  handle: EventPopupResizeHandle | null = null
): void {
  if (props.busy || props.disabled || !draft.value || event.button !== 0) return;
  const viewport = boardViewport.value;
  const region = displayRegion(contribution);
  if (!viewport) return;
  if (!region) return;
  const rect = viewport.getBoundingClientRect();
  if (rect.width <= 0 || rect.height <= 0) return;
  event.preventDefault();
  elementContextMenu.value = null;
  selectedRegionKey.value = contribution.region;
  interaction.value = {
    pointerId: event.pointerId,
    type,
    handle,
    startX: event.clientX,
    startY: event.clientY,
    scaleX: EVENT_POPUP_BOARD_WIDTH / rect.width,
    scaleY: EVENT_POPUP_BOARD_HEIGHT / rect.height,
    region: { ...region }
  };
}

function onPointerMove(event: PointerEvent): void {
  const active = interaction.value;
  if (!active || event.pointerId !== active.pointerId) return;
  const deltaX = (event.clientX - active.startX) * active.scaleX;
  const deltaY = (event.clientY - active.startY) * active.scaleY;
  applySelectedRegion(
    active.type === "move"
      ? moveEventPopupRegion(active.region, deltaX, deltaY)
      : resizeEventPopupRegion(active.region, active.handle ?? "se", deltaX, deltaY)
  );
}

function endPointerInteraction(event: PointerEvent): void {
  if (interaction.value?.pointerId === event.pointerId) interaction.value = null;
}

function onRegionKeydown(event: KeyboardEvent): void {
  const current = selectedRegion.value;
  if (!current || props.busy || props.disabled) return;
  const step = event.shiftKey ? 10 : 1;
  const delta = {
    ArrowLeft: [-step, 0],
    ArrowRight: [step, 0],
    ArrowUp: [0, -step],
    ArrowDown: [0, step]
  }[event.key] as [number, number] | undefined;
  if (!delta) return;
  event.preventDefault();
  applySelectedRegion(
    event.altKey
      ? resizeEventPopupRegion(current, "se", delta[0], delta[1])
      : moveEventPopupRegion(current, delta[0], delta[1])
  );
}

function updateChoiceColor(
  field: keyof Omit<EventPopupChoiceStyle, "fillMode" | "asset">,
  value: string
): void {
  if (!draft.value) return;
  draft.value = {
    ...draft.value,
    migratedFrom: null,
    choiceStyle: {
      ...draft.value.choiceStyle,
      [field]: value.toLowerCase()
    }
  };
}

function updateChoiceFillMode(fillMode: EventPopupChoiceFillMode): void {
  if (!draft.value || draft.value.choiceStyle.fillMode === fillMode) return;
  draft.value = {
    ...draft.value,
    migratedFrom: null,
    choiceStyle: {
      ...draft.value.choiceStyle,
      fillMode,
      asset: fillMode === "image" ? draft.value.choiceStyle.asset : ""
    }
  };
}

function updateChoiceAsset(event: Event): void {
  if (!draft.value) return;
  draft.value = {
    ...draft.value,
    migratedFrom: null,
    choiceStyle: {
      ...draft.value.choiceStyle,
      asset: (event.target as HTMLSelectElement).value
    }
  };
}

function updateConfirmColor(field: keyof EventPopupConfirmStyle, value: string): void {
  if (!draft.value) return;
  draft.value = {
    ...draft.value,
    migratedFrom: null,
    confirmStyle: {
      ...draft.value.confirmStyle,
      [field]: value.toLowerCase()
    }
  };
}

function updateElementAsset(event: Event): void {
  if (!draft.value) return;
  draft.value = {
    ...draft.value,
    migratedFrom: null,
    elementAssets: {
      ...draft.value.elementAssets,
      [selectedRegionKey.value]: (event.target as HTMLSelectElement).value
    }
  };
}

function openElementContextMenu(
  event: MouseEvent,
  contribution: EventPopupRegionContribution
): void {
  if (!contributionIsActive(contribution)) return;
  selectRegion(contribution.region);
  elementContextMenu.value = {
    x: event.clientX,
    y: event.clientY,
    region: contribution.region
  };
}

function resetElementAsset(region = selectedRegionKey.value): void {
  if (!draft.value || props.busy || props.disabled) return;
  draft.value = {
    ...draft.value,
    migratedFrom: null,
    elementAssets: { ...draft.value.elementAssets, [region]: "" }
  };
  elementContextMenu.value = null;
}

function updateConfirmMode(event: Event): void {
  if (!draft.value) return;
  const nextMode = (event.target as HTMLSelectElement).value as EventPopupConfirmMode;
  draft.value = {
    ...draft.value,
    migratedFrom: null,
    confirmStyle: {
      ...draft.value.confirmStyle,
      mode: nextMode,
      asset: nextMode === "image" ? draft.value.confirmStyle.asset : ""
    }
  };
}

function updateConfirmAsset(event: Event): void {
  if (!draft.value) return;
  draft.value = {
    ...draft.value,
    migratedFrom: null,
    confirmStyle: {
      ...draft.value.confirmStyle,
      asset: (event.target as HTMLSelectElement).value
    }
  };
}

async function importPopupAsset(
  target: "choice" | "confirm" | "element",
  region = selectedRegionKey.value
): Promise<void> {
  if (!props.importAsset || props.busy || props.disabled || importPending.value || !draft.value) return;
  importPending.value = true;
  localError.value = "";
  try {
    const path = await props.importAsset();
    if (!path || !draft.value) return;
    if (target === "choice") {
      draft.value = {
        ...draft.value,
        migratedFrom: null,
        choiceStyle: { ...draft.value.choiceStyle, fillMode: "image", asset: path }
      };
    } else if (target === "confirm") {
      draft.value = {
        ...draft.value,
        migratedFrom: null,
        confirmStyle: { ...draft.value.confirmStyle, mode: "image", asset: path }
      };
    } else {
      draft.value = {
        ...draft.value,
        migratedFrom: null,
        elementAssets: { ...draft.value.elementAssets, [region]: path }
      };
    }
  } catch (error) {
    localError.value = error instanceof Error ? error.message : String(error);
  } finally {
    importPending.value = false;
    elementContextMenu.value = null;
  }
}

function onWindowKeydown(event: KeyboardEvent): void {
  if (!props.open) return;
  if (event.key === "Escape") {
    event.preventDefault();
    if (discardPending.value) {
      discardPending.value = false;
      return;
    }
    requestClose();
    return;
  }
  if (event.key !== "Tab" || !dialog.value) return;
  const focusable = [...dialog.value.querySelectorAll<HTMLElement>(
    'button:not([disabled]), input:not([disabled]), select:not([disabled]), [tabindex="0"]'
  )].filter((element) => element.offsetParent !== null);
  if (focusable.length === 0) return;
  const first = focusable[0]!;
  const last = focusable[focusable.length - 1]!;
  if (event.shiftKey && document.activeElement === first) {
    event.preventDefault();
    last.focus();
  } else if (!event.shiftKey && document.activeElement === last) {
    event.preventDefault();
    first.focus();
  }
}
</script>

<template>
  <Teleport to="body">
    <div v-if="open" class="event-popup-backdrop" @mousedown.self="requestClose">
      <section
        ref="dialog"
        class="event-popup-dialog glass-modal"
        role="dialog"
        aria-modal="true"
        aria-labelledby="event-popup-title"
        :aria-busy="busy || importPending"
      >
      <header class="event-popup-header">
        <div>
          <p class="eyebrow">WC2 · 960 × 640</p>
          <h2 id="event-popup-title">{{ t("popup.title", {}, "事件弹窗设计器") }}</h2>
          <p>{{ layout?.migratedFrom ? t("popup.source.migrated", { version: layout.migratedFrom }, `v${layout.migratedFrom} 迁移草稿`) : t("popup.source.v3", {}, "v3 样式编辑") }}</p>
        </div>
        <div class="event-popup-header-actions">
          <div class="event-popup-segmented" role="group" :aria-label="t('popup.mode-aria', {}, '弹窗布局模式')">
            <button type="button" :aria-pressed="mode === 'withImage'" @click="mode = 'withImage'">{{ t("popup.mode.with-image", {}, "有图") }}</button>
            <button type="button" :aria-pressed="mode === 'withoutImage'" @click="mode = 'withoutImage'">{{ t("popup.mode.without-image", {}, "无图") }}</button>
          </div>
          <button
            ref="closeButton"
            class="icon-button"
            type="button"
            :aria-label="t('popup.close', {}, '关闭弹窗设计器')"
            :title="t('common.close', {}, '关闭')"
            :disabled="busy"
            @click="requestClose"
          ><X :size="19" /></button>
        </div>
      </header>

      <div v-if="draft" class="event-popup-main">
        <nav class="event-popup-region-nav" :aria-label="t('popup.region-nav-aria', {}, '弹窗区域')">
          <button
            v-for="contribution in regionContributions.filter(contributionIsVisible)"
            :key="contribution.region"
            type="button"
            :class="{
              'is-selected': selectedRegionKey === contribution.region,
              'is-inactive-mode': !contributionIsActive(contribution)
            }"
            :title="contributionDescription(contribution)"
            @click="selectRegion(contribution.region)"
          >
            <span>{{ contributionLabel(contribution) }}</span>
            <small>{{ contributionIsActive(contribution) ? contributionKind(contribution) : t("popup.region-inactive", {}, "当前模式保留") }}</small>
          </button>
        </nav>

        <main ref="popupStage" class="event-popup-stage">
          <div ref="stageMeta" class="event-popup-stage-meta">
            <span>{{ mode === "withImage" ? t("popup.stage.with-image", {}, "有图布局") : t("popup.stage.without-image", {}, "无图布局") }}</span>
            <span>{{ eventPopupBackgroundAsset?.relativePath || draft.background || t("popup.stage.default-background", {}, "默认运行时背景") }}</span>
          </div>
          <div ref="boardViewport" class="event-popup-board-viewport" :style="boardViewportStyle">
            <div
              class="event-popup-board"
              :class="{ 'is-runtime-loading': runtimeBoardStatus === 'loading' && !boardBackgroundUrl }"
              :style="{
                transform: `scale(${boardScale})`,
                backgroundImage: boardBackgroundUrl ? `url(${boardBackgroundUrl})` : undefined
              }"
            >
              <div class="event-popup-runtime-content" aria-hidden="true">
                <EventPopupAssetImage
                  v-for="region in elementRegionKeys"
                  :key="`asset:${region}`"
                  class="event-popup-runtime-element-asset"
                  :path="draft.elementAssets[region]"
                  :assets="assets"
                  :import-id="importId"
                  :revision="revision"
                  :style="runtimeRegionStyle(region)"
                />
                <div class="event-popup-runtime-title" :style="runtimeRegionStyle('title')">{{ previewTitle }}</div>
                <div class="event-popup-runtime-body" :style="runtimeRegionStyle('body')">{{ previewBody }}</div>
                <div v-if="previewEffect" class="event-popup-runtime-effect" :style="runtimeRegionStyle('effect')">
                  <strong>{{ t("popup.preview.effect-title", {}, "事件影响") }}</strong>
                  <span>{{ previewEffect }}</span>
                </div>
                <div v-if="mode === 'withImage'" class="event-popup-runtime-image" :style="runtimeRegionStyle('image')">
                  <img v-if="previewImageUrl" :src="previewImageUrl" alt="" :style="{ objectFit: previewImageFit }" />
                </div>
                <div class="event-popup-runtime-choices" :style="runtimeRegionStyle('choices')">
                  <div v-for="(choice, index) in designerChoices" :key="`${choice.label}:${index}`" :style="previewChoiceStyle(index === 0)">
                    <EventPopupAssetImage
                      v-if="draft.choiceStyle.fillMode === 'image'"
                      class="event-popup-runtime-choice-image"
                      :path="draft.choiceStyle.asset"
                      :assets="assets"
                      :import-id="importId"
                      :revision="revision"
                    />
                    <strong>{{ choice.label }}</strong>
                    <small v-if="choice.description">{{ choice.description }}</small>
                  </div>
                </div>
                <div
                  class="event-popup-runtime-confirm"
                  :class="[`is-${draft.confirmStyle.mode}`, { 'is-disabled': previewIsDecision }]"
                  :style="confirmButtonStyle()"
                >
                  <span v-if="draft.confirmStyle.mode === 'custom'" aria-hidden="true"></span>
                </div>
              </div>
              <div
                v-for="contribution in regionContributions.filter(contributionIsVisible)"
                :key="contribution.region"
                class="event-popup-region"
                :class="[
                  `event-popup-region--${contribution.kind}`,
                  {
                    'is-selected': selectedRegionKey === contribution.region,
                    'is-inactive-mode': !contributionIsActive(contribution)
                  }
                ]"
                :style="regionStyle(contribution)"
                role="button"
                tabindex="0"
                :aria-label="regionAriaLabel(contribution)"
                :aria-pressed="selectedRegionKey === contribution.region"
                @focus="selectRegion(contribution.region)"
                @keydown="onRegionKeydown"
                @pointerdown="startPointerInteraction($event, contribution, 'move')"
                @contextmenu.prevent.stop="openElementContextMenu($event, contribution)"
              >
                <span v-if="selectedRegionKey === contribution.region" class="event-popup-region-name">{{ contributionLabel(contribution) }}</span>
                <template v-if="selectedRegionKey === contribution.region && !disabled">
                  <button
                    v-for="handle in resizeHandles"
                    :key="handle"
                    class="event-popup-resize-handle"
                    :class="`event-popup-resize-handle--${handle}`"
                    type="button"
                    tabindex="-1"
                    aria-hidden="true"
                    @pointerdown.stop="startPointerInteraction($event, contribution, 'resize', handle)"
                  ></button>
                </template>
              </div>
            </div>
          </div>
        </main>

        <aside class="event-popup-inspector" :aria-label="t('popup.inspector-aria', {}, '弹窗区域检查器')">
          <section v-if="selectedRegion && selectedContribution" class="event-popup-inspector-section">
            <header><strong>{{ contributionLabel(selectedContribution) }}</strong><span>{{ contributionKind(selectedContribution) }}</span></header>
            <div class="event-popup-number-grid">
              <label><span>X</span><SmartNumberControl :model-value="selectedRegion.x" :min="0" :max="920" :step="1" :disabled="busy || disabled" @update="setRegionNumber('x', $event)" /></label>
              <label><span>Y</span><SmartNumberControl :model-value="selectedRegion.y" :min="0" :max="600" :step="1" :disabled="busy || disabled" @update="setRegionNumber('y', $event)" /></label>
              <label><span>{{ t("popup.field.width", {}, "宽") }}</span><SmartNumberControl :model-value="selectedRegion.width" :min="40" :max="960" :step="1" :disabled="busy || disabled" @update="setRegionNumber('width', $event)" /></label>
              <label><span>{{ t("popup.field.height", {}, "高") }}</span><SmartNumberControl :model-value="selectedRegion.height" :min="40" :max="640" :step="1" :disabled="busy || disabled" @update="setRegionNumber('height', $event)" /></label>
            </div>
            <label v-if="selectedContribution.supportsFontSize" class="event-popup-field">
              <span>{{ t("popup.field.font-size", {}, "字号") }}</span>
              <SmartNumberControl :model-value="selectedRegion.fontSize ?? 12" :min="12" :max="64" :step="1" :disabled="busy || disabled" @update="setRegionNumber('fontSize', $event)" />
            </label>
          </section>

          <section v-if="selectedRegion && selectedContribution" class="event-popup-inspector-section">
            <header><strong>{{ t("popup.element-background.title", {}, "元素背景") }}</strong><span>{{ contributionLabel(selectedContribution) }}</span></header>
            <div class="event-popup-asset-field">
              <label>
                <span>{{ t("popup.element-background.field", {}, "背景图片") }}</span>
                <select :value="selectedElementAsset" :disabled="busy || disabled" @change="updateElementAsset">
                  <option value="">{{ t("popup.element-background.none", {}, "不使用") }}</option>
                  <option v-if="selectedElementAssetMissing" :value="selectedElementAsset">{{ t("common.missing", { value: selectedElementAsset }, `缺失 · ${selectedElementAsset}`) }}</option>
                  <option v-for="asset in popupAssets" :key="asset.relativePath" :value="asset.relativePath">{{ asset.relativePath }}</option>
                </select>
              </label>
              <button class="icon-button" type="button" :aria-label="t('popup.element-background.import', {}, '导入并替换元素背景')" :title="t('popup.element-background.import-title', {}, '替换元素背景')" :disabled="busy || disabled || importPending" @click="importPopupAsset('element')"><FolderPlus :size="17" aria-hidden="true" /></button>
            </div>
            <button v-if="selectedElementAsset" class="button button--quiet event-popup-element-reset" type="button" :disabled="busy || disabled" @click="resetElementAsset()"><RotateCcw :size="16" aria-hidden="true" />{{ t("popup.element-background.reset", {}, "重置元素背景") }}</button>
          </section>

          <section class="event-popup-inspector-section">
            <header><strong>{{ t("popup.choice-style.title", {}, "选项样式") }}</strong></header>
            <div class="event-popup-choice-fill-mode" role="group" :aria-label="t('popup.choice-style.fill-mode', {}, '选项填充方式')">
              <button type="button" :aria-pressed="draft.choiceStyle.fillMode === 'color'" :disabled="busy || disabled" @click="updateChoiceFillMode('color')">
                <Palette :size="16" aria-hidden="true" />
                <span>{{ t("popup.choice-style.fill-color", {}, "纯色") }}</span>
              </button>
              <button type="button" :aria-pressed="draft.choiceStyle.fillMode === 'image'" :disabled="busy || disabled" @click="updateChoiceFillMode('image')">
                <ImageIcon :size="16" aria-hidden="true" />
                <span>{{ t("popup.choice-style.fill-image", {}, "图片填充") }}</span>
              </button>
            </div>
            <div v-if="draft.choiceStyle.fillMode === 'image'" class="event-popup-asset-field event-popup-choice-asset-field">
              <label>
                <span>{{ t("popup.choice-style.image", {}, "选项背景图片") }}</span>
                <select :value="draft.choiceStyle.asset" :disabled="busy || disabled" @change="updateChoiceAsset">
                  <option value="">{{ t("popup.choice-style.select-image", {}, "选择图片") }}</option>
                  <option v-if="choiceAssetMissing" :value="draft.choiceStyle.asset">{{ t("common.missing", { value: draft.choiceStyle.asset }, `缺失 · ${draft.choiceStyle.asset}`) }}</option>
                  <option v-for="asset in popupAssets" :key="asset.relativePath" :value="asset.relativePath">{{ asset.relativePath }}</option>
                </select>
              </label>
              <button class="icon-button" type="button" :aria-label="t('popup.choice-style.import', {}, '上传选项背景图片')" :title="t('popup.choice-style.import-title', {}, '上传背景图片')" :disabled="busy || disabled || importPending" @click="importPopupAsset('choice')"><FolderPlus :size="17" aria-hidden="true" /></button>
            </div>
            <div class="event-popup-color-grid">
              <ColorPickerField v-if="draft.choiceStyle.fillMode === 'color'" :model-value="draft.choiceStyle.background" :label="t('popup.color.background', {}, '背景')" :disabled="busy || disabled" @update="updateChoiceColor('background', $event)" />
              <ColorPickerField v-if="draft.choiceStyle.fillMode === 'color'" :model-value="draft.choiceStyle.selectedBackground" :label="t('popup.color.selected-background', {}, '选中背景')" :disabled="busy || disabled" @update="updateChoiceColor('selectedBackground', $event)" />
              <ColorPickerField :model-value="draft.choiceStyle.border" :label="t('popup.color.border', {}, '边框')" :disabled="busy || disabled" @update="updateChoiceColor('border', $event)" />
              <ColorPickerField :model-value="draft.choiceStyle.selectedBorder" :label="t('popup.color.selected-border', {}, '选中边框')" :disabled="busy || disabled" @update="updateChoiceColor('selectedBorder', $event)" />
              <ColorPickerField :model-value="draft.choiceStyle.text" :label="t('popup.color.text', {}, '文字')" :disabled="busy || disabled" @update="updateChoiceColor('text', $event)" />
              <ColorPickerField :model-value="draft.choiceStyle.selectedText" :label="t('popup.color.selected-text', {}, '选中文字')" :disabled="busy || disabled" @update="updateChoiceColor('selectedText', $event)" />
            </div>
          </section>

          <section class="event-popup-inspector-section">
            <header><strong>{{ t("popup.confirm.title", {}, "确认按钮") }}</strong></header>
            <label class="event-popup-field"><span>{{ t("popup.confirm.mode", {}, "模式") }}</span><select :value="draft.confirmStyle.mode" :disabled="busy || disabled" @change="updateConfirmMode"><option value="original">{{ t("popup.confirm.mode-original", {}, "原版") }}</option><option value="custom">{{ t("popup.confirm.mode-custom", {}, "自定义颜色") }}</option><option value="image">{{ t("popup.confirm.mode-image", {}, "界面图片") }}</option></select></label>
            <div v-if="draft.confirmStyle.mode === 'image'" class="event-popup-asset-field">
              <label><span>{{ t("popup.confirm.asset", {}, "按钮图片") }}</span><select :value="draft.confirmStyle.asset" :disabled="busy || disabled" @change="updateConfirmAsset"><option value="">{{ t("popup.confirm.asset-unset", {}, "未选择") }}</option><option v-if="confirmAssetMissing" :value="draft.confirmStyle.asset">{{ t("common.missing", { value: draft.confirmStyle.asset }, `缺失 · ${draft.confirmStyle.asset}`) }}</option><option v-for="asset in popupAssets" :key="asset.relativePath" :value="asset.relativePath">{{ asset.relativePath }}</option></select></label>
              <button class="icon-button" type="button" :aria-label="t('popup.confirm.import', {}, '导入确认按钮图片')" :title="t('popup.confirm.import-title', {}, '导入按钮图片')" :disabled="busy || disabled || importPending" @click="importPopupAsset('confirm')"><FolderPlus :size="17" /></button>
            </div>
            <span v-if="draftError" class="event-popup-field-error" role="alert">{{ draftError }}</span>
            <div v-else class="event-popup-color-grid event-popup-color-grid--confirm">
              <ColorPickerField :model-value="draft.confirmStyle.background" :label="t('popup.color.background', {}, '背景')" :disabled="busy || disabled" @update="updateConfirmColor('background', $event)" />
              <ColorPickerField :model-value="draft.confirmStyle.pressedBackground" :label="t('popup.confirm.pressed', {}, '按下')" :disabled="busy || disabled" @update="updateConfirmColor('pressedBackground', $event)" />
              <ColorPickerField :model-value="draft.confirmStyle.border" :label="t('popup.color.border', {}, '边框')" :disabled="busy || disabled" @update="updateConfirmColor('border', $event)" />
              <ColorPickerField :model-value="draft.confirmStyle.icon" :label="t('popup.confirm.icon', {}, '图标')" :disabled="busy || disabled" @update="updateConfirmColor('icon', $event)" />
            </div>
          </section>
        </aside>
      </div>

      <footer class="event-popup-footer">
        <div class="event-popup-footer-state">
          <span v-if="disabled">{{ t("common.read-only", {}, "只读") }}</span>
          <span v-if="choiceAssetMissing || confirmAssetMissing || elementAssetMissing" class="event-popup-warning">{{ t("popup.missing-references", {}, "存在缺失资源引用") }}</span>
          <span v-if="draftError || localError || error || runtimePreviewError" role="alert" class="event-popup-error">{{ draftError || localError || error || runtimePreviewError }}</span>
        </div>
        <div class="event-popup-footer-actions">
          <button class="button button--quiet" type="button" :disabled="busy || disabled" @click="restoreDefaults"><RotateCcw :size="17" />{{ t("popup.restore-defaults", {}, "恢复默认") }}</button>
        </div>
      </footer>
      </section>
    </div>
  </Teleport>
  <CanvasAssetContextMenu
    v-if="elementContextMenu"
    :x="elementContextMenu.x"
    :y="elementContextMenu.y"
    :title="t('popup.element-background.menu-title', {}, '元素素材')"
    :replace-label="t('popup.element-background.replace', {}, '替换元素背景')"
    :reset-label="t('popup.element-background.reset', {}, '重置元素背景')"
    :busy="busy || disabled || importPending"
    :reset-disabled="!draft?.elementAssets[elementContextMenu.region]"
    @replace="importPopupAsset('element', elementContextMenu.region)"
    @reset="resetElementAsset(elementContextMenu.region)"
    @close="elementContextMenu = null"
  />
  <ConfirmDialog
    v-if="discardPending"
    :title="t('popup.discard-title', {}, '放弃布局修改')"
    :description="t('popup.discard-question', {}, '放弃当前布局修改？未保存的调整不会保留。')"
    :confirm-label="t('popup.discard', {}, '放弃')"
    :cancel-label="t('popup.continue-editing', {}, '继续编辑')"
    @close="discardPending = false"
    @confirm="discardAndClose"
  />
</template>
