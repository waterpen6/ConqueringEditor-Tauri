<script setup lang="ts">
import { computed } from "vue";
import { useEventRuntimePreview } from "../../composables/use-event-runtime-preview";
import type { EventAssetSummary, EventPopupStyle } from "../../types/contracts";
import EventPopupAssetImage from "./EventPopupAssetImage.vue";

const props = defineProps<{
  style: EventPopupStyle;
  assets: readonly EventAssetSummary[];
  importId?: string;
  revision?: number;
}>();

const runtimeRequest = computed(() => props.importId
  ? { importId: props.importId, kind: "popup-background" as const }
  : null);
const { url: runtimeBackgroundUrl } = useEventRuntimePreview(
  runtimeRequest,
  () => props.revision
);
const mode = computed(() => props.style.layouts.withoutImage);
const elementCount = computed(() =>
  Object.values(props.style.elementAssets).filter(Boolean).length
  + Number(props.style.choiceStyle.fillMode === "image" && Boolean(props.style.choiceStyle.asset))
);
const elementRegions = ["image", "title", "body", "effect", "choices", "confirm"] as const;

function regionStyle(region: keyof EventPopupStyle["layouts"]["withoutImage"]): Record<string, string> {
  const value = mode.value[region];
  return {
    left: `${value.x / 9.6}%`,
    top: `${value.y / 6.4}%`,
    width: `${value.width / 9.6}%`,
    height: `${value.height / 6.4}%`
  };
}

function choiceStyle(selected: boolean): Record<string, string> {
  return {
    backgroundColor: selected
      ? props.style.choiceStyle.selectedBackground
      : props.style.choiceStyle.background,
    borderColor: selected
      ? props.style.choiceStyle.selectedBorder
      : props.style.choiceStyle.border
  };
}
</script>

<template>
  <div
    class="event-popup-style-thumbnail"
    :style="runtimeBackgroundUrl ? { backgroundImage: `url(${runtimeBackgroundUrl})` } : undefined"
    aria-hidden="true"
  >
    <EventPopupAssetImage
      v-if="style.background"
      class="event-popup-style-thumbnail__board"
      :path="style.background"
      :assets="assets"
      :import-id="importId"
      :revision="revision"
    />
    <EventPopupAssetImage
      v-for="region in elementRegions"
      :key="region"
      class="event-popup-style-thumbnail__element"
      :path="style.elementAssets[region]"
      :assets="assets"
      :import-id="importId"
      :revision="revision"
      :style="regionStyle(region)"
    />
    <div class="event-popup-style-thumbnail__title" :style="regionStyle('title')">战区事件</div>
    <div class="event-popup-style-thumbnail__body" :style="regionStyle('body')"></div>
    <div class="event-popup-style-thumbnail__effect" :style="regionStyle('effect')"></div>
    <div class="event-popup-style-thumbnail__choices" :style="regionStyle('choices')">
      <span v-for="index in 2" :key="index" :style="choiceStyle(index === 1)">
        <EventPopupAssetImage
          v-if="style.choiceStyle.fillMode === 'image'"
          class="event-popup-style-thumbnail__choice-image"
          :path="style.choiceStyle.asset"
          :assets="assets"
          :import-id="importId"
          :revision="revision"
        />
      </span>
    </div>
    <span v-if="elementCount" class="event-popup-style-thumbnail__count">{{ elementCount }}</span>
  </div>
</template>
