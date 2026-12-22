<script setup lang="ts">
import { X } from "@lucide/vue";
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { useDialogFocus } from "../../composables/use-dialog-focus";
import {
  useEventAssetPreview,
  type EventAssetPreviewRequest
} from "../../composables/use-event-asset-preview";
import { useEventRuntimePreview } from "../../composables/use-event-runtime-preview";
import { isEventDecisionEnabled } from "../../event-nodes";
import {
  EVENT_POPUP_BOARD_HEIGHT,
  EVENT_POPUP_BOARD_WIDTH,
  type EventPopupModeKey,
  type EventPopupRegionKey
} from "../../event-popup";
import type {
  CanonicalEventDefinition,
  EventAssetSummary,
  EventPopupStyle
} from "../../types/contracts";
import EventPopupAssetImage from "./EventPopupAssetImage.vue";

const props = defineProps<{
  open: boolean;
  event: CanonicalEventDefinition;
  style: EventPopupStyle;
  assets: readonly EventAssetSummary[];
  importId?: string;
  revision?: number;
}>();
const emit = defineEmits<{ close: [] }>();

const dialog = ref<HTMLElement | null>(null);
const closeButton = ref<HTMLButtonElement | null>(null);
const previewStage = ref<HTMLElement | null>(null);
const boardViewport = ref<HTMLElement | null>(null);
const boardScale = ref(1);
const boardViewportStyle = computed(() => ({
  width: `${Math.round(EVENT_POPUP_BOARD_WIDTH * boardScale.value)}px`,
  height: `${Math.round(EVENT_POPUP_BOARD_HEIGHT * boardScale.value)}px`
}));
const { trapFocus } = useDialogFocus(dialog, () => closeButton.value);
let resizeObserver: ResizeObserver | null = null;

const imagePath = computed(() => props.event.notice.images[0]?.attributes.src ?? "");
const mode = computed<EventPopupModeKey>(() => imagePath.value ? "withImage" : "withoutImage");
const imageAsset = computed(() => eventAsset(imagePath.value));
const imageRequest = computed<EventAssetPreviewRequest | null>(() => {
  if (!props.open || !props.importId || !imageAsset.value) return null;
  return {
    payload: { importId: props.importId, relativePath: imageAsset.value.relativePath },
    kind: imageAsset.value.kind
  };
});
const { url: imageUrl, error: imageError } = useEventAssetPreview(
  imageRequest,
  () => props.revision
);
const runtimeBoardRequest = computed(() => props.open && props.importId
  ? { importId: props.importId, kind: "popup-background" as const }
  : null);
const { url: runtimeBoardUrl, error: runtimeBoardError } = useEventRuntimePreview(
  runtimeBoardRequest,
  () => props.revision
);
const runtimeConfirmRequest = computed(() =>
  props.open && props.importId && props.style.confirmStyle.mode === "original"
    ? { importId: props.importId, kind: "confirm-button" as const }
    : null
);
const { url: runtimeConfirmUrl, error: runtimeConfirmError } = useEventRuntimePreview(
  runtimeConfirmRequest,
  () => props.revision
);
const title = computed(() => {
  const value = props.event.notice.attributes.title?.trim() ?? "";
  return value.startsWith("【") && value.endsWith("】") ? value.slice(1, -1) : value;
});
const body = computed(() =>
  props.event.notice.attributes.body
  ?? props.event.notice.attributes.text
  ?? ""
);
const effect = computed(() => props.event.notice.attributes.effect ?? "");
const isDecision = computed(() => isEventDecisionEnabled(props.event));
const choices = computed(() => props.event.choices.flatMap((choice) => {
  const label = choice.attributes.text?.trim()
    || choice.attributes.name?.trim()
    || choice.attributes.id?.trim()
    || "";
  return label ? [{ label, description: choice.attributes.description?.trim() ?? "" }] : [];
}));
const previewError = computed(() => {
  const issue = imageError.value || runtimeBoardError.value || runtimeConfirmError.value;
  return issue instanceof Error ? issue.message : issue ? String(issue) : "";
});
const elementRegionKeys: readonly EventPopupRegionKey[] = [
  "image",
  "title",
  "body",
  "effect",
  "choices",
  "confirm"
];

watch(() => props.open, (open) => {
  if (!open) return;
  void nextTick(() => {
    updateBoardScale();
    if (previewStage.value) resizeObserver?.observe(previewStage.value);
    closeButton.value?.focus();
  });
});

onMounted(() => {
  window.addEventListener("resize", updateBoardScale);
  if (typeof ResizeObserver !== "undefined") {
    resizeObserver = new ResizeObserver(updateBoardScale);
    if (previewStage.value) resizeObserver.observe(previewStage.value);
  }
});

onBeforeUnmount(() => {
  window.removeEventListener("resize", updateBoardScale);
  resizeObserver?.disconnect();
});

function close(): void {
  emit("close");
}

function onKeydown(event: KeyboardEvent): void {
  trapFocus(event);
  if (event.key !== "Escape") return;
  event.preventDefault();
  event.stopPropagation();
  close();
}

function updateBoardScale(): void {
  const stage = previewStage.value;
  if (!stage) {
    boardScale.value = 1;
    return;
  }
  const style = window.getComputedStyle(stage);
  const horizontalPadding = parseFloat(style.paddingLeft) + parseFloat(style.paddingRight);
  const verticalPadding = parseFloat(style.paddingTop) + parseFloat(style.paddingBottom);
  const availableWidth = Math.max(0, stage.clientWidth - horizontalPadding);
  const availableHeight = Math.max(0, stage.clientHeight - verticalPadding);
  const scale = Math.min(
    1,
    availableWidth / EVENT_POPUP_BOARD_WIDTH,
    availableHeight / EVENT_POPUP_BOARD_HEIGHT
  );
  boardScale.value = Number.isFinite(scale) && scale > 0 ? Math.max(0.2, scale) : 1;
}

function regionStyle(region: EventPopupRegionKey): Record<string, string> {
  const value = props.style.layouts[mode.value][region];
  return {
    left: `${value.x}px`,
    top: `${value.y}px`,
    width: `${value.width}px`,
    height: `${value.height}px`,
    fontSize: `${value.fontSize ?? 18}px`
  };
}

function choiceStyle(selected: boolean): Record<string, string> {
  const style = props.style.choiceStyle;
  return {
    backgroundColor: selected ? style.selectedBackground : style.background,
    borderColor: selected ? style.selectedBorder : style.border,
    color: selected ? style.selectedText : style.text
  };
}

function confirmStyle(): Record<string, string> {
  const style = props.style.confirmStyle;
  return {
    ...regionStyle("confirm"),
    ...(style.mode === "original" && runtimeConfirmUrl.value
      ? { backgroundImage: `url(${runtimeConfirmUrl.value})` }
      : {}),
    ...(style.mode === "custom"
      ? { backgroundColor: style.background, borderColor: style.border, color: style.icon }
      : {})
  };
}

function eventAsset(relativePath: string): EventAssetSummary | null {
  const normalized = relativePath.replace(/\\/gu, "/").toLocaleLowerCase();
  if (!normalized) return null;
  return props.assets.find((asset) =>
    asset.kind !== "media-audio"
    && asset.kind !== "popup-layout"
    && asset.relativePath.replace(/\\/gu, "/").toLocaleLowerCase() === normalized
  ) ?? null;
}
</script>

<template>
  <Teleport to="body">
    <div v-if="open" class="event-popup-preview-backdrop" @mousedown.self="close">
      <section
        ref="dialog"
        class="event-popup-preview-dialog glass-modal"
        role="dialog"
        aria-modal="true"
        aria-labelledby="event-popup-preview-title"
        @keydown="onKeydown"
      >
        <header>
          <div>
            <p class="eyebrow">{{ style.name }}</p>
            <h2 id="event-popup-preview-title">事件弹窗预览</h2>
          </div>
          <button ref="closeButton" class="icon-button" type="button" aria-label="关闭预览" title="关闭" @click="close"><X :size="19" /></button>
        </header>
        <main ref="previewStage" class="event-popup-preview-stage">
          <div ref="boardViewport" class="event-popup-board-viewport" :style="boardViewportStyle">
            <div
              class="event-popup-board"
              :style="{
                transform: `scale(${boardScale})`,
                backgroundImage: runtimeBoardUrl ? `url(${runtimeBoardUrl})` : undefined
              }"
            >
              <EventPopupAssetImage
                v-if="style.background"
                class="event-popup-preview-style-board"
                :path="style.background"
                :assets="assets"
                :import-id="importId"
                :revision="revision"
              />
              <div class="event-popup-runtime-content" aria-hidden="true">
                <EventPopupAssetImage
                  v-for="region in elementRegionKeys"
                  :key="region"
                  class="event-popup-runtime-element-asset"
                  :path="style.elementAssets[region]"
                  :assets="assets"
                  :import-id="importId"
                  :revision="revision"
                  :style="regionStyle(region)"
                />
                <div class="event-popup-runtime-title" :style="regionStyle('title')">{{ title }}</div>
                <div class="event-popup-runtime-body" :style="regionStyle('body')">{{ body }}</div>
                <div v-if="effect" class="event-popup-runtime-effect" :style="regionStyle('effect')"><strong>事件影响</strong><span>{{ effect }}</span></div>
                <div v-if="mode === 'withImage'" class="event-popup-runtime-image" :style="regionStyle('image')">
                  <img v-if="imageUrl" :src="imageUrl" alt="" :style="{ objectFit: event.notice.images[0]?.attributes.fit === 'cover' ? 'cover' : 'contain' }" />
                </div>
                <div v-if="isDecision && choices.length" class="event-popup-runtime-choices" :style="regionStyle('choices')">
                  <div v-for="(choice, index) in choices" :key="`${choice.label}:${index}`" :style="choiceStyle(false)">
                    <EventPopupAssetImage
                      v-if="style.choiceStyle.fillMode === 'image'"
                      class="event-popup-runtime-choice-image"
                      :path="style.choiceStyle.asset"
                      :assets="assets"
                      :import-id="importId"
                      :revision="revision"
                    />
                    <strong>{{ choice.label }}</strong>
                    <small v-if="choice.description">{{ choice.description }}</small>
                  </div>
                </div>
                <div class="event-popup-runtime-confirm" :class="[`is-${style.confirmStyle.mode}`, { 'is-disabled': isDecision }]" :style="confirmStyle()">
                  <EventPopupAssetImage v-if="style.confirmStyle.mode === 'image'" class="event-popup-preview-confirm-image" :path="style.confirmStyle.asset" :assets="assets" :import-id="importId" :revision="revision" />
                  <span v-else-if="style.confirmStyle.mode === 'custom'" aria-hidden="true"></span>
                </div>
              </div>
            </div>
          </div>
          <p v-if="previewError" class="event-popup-error" role="alert">{{ previewError }}</p>
        </main>
      </section>
    </div>
  </Teleport>
</template>
