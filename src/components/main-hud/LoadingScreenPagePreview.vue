<script setup lang="ts">
import { computed } from "vue";
import { mainHudElement } from "../../features/main-hud/model";
import type {
  CanonicalMainHudLayout,
  InterfaceScreenElementId,
  MainHudImagePreviewPayload,
  MainHudVariantId
} from "../../types/contracts";
import ManagedImagePreviewSource from "../common/ManagedImagePreviewSource.vue";

const props = defineProps<{
  layout?: CanonicalMainHudLayout | null;
  variant: MainHudVariantId;
  artworkVariant: "default" | "cn";
  tipText?: string;
  revision?: number;
}>();

const nativeRects = Object.freeze({
  loadingScreenBackground: {
    normal: { x: 0, y: 0, width: 480, height: 320 },
    wide: { x: 0, y: 0, width: 1024, height: 768 }
  },
  loadingScreenTitleDefault: {
    normal: { x: 0, y: 0, width: 214, height: 59 },
    wide: { x: 0, y: 0, width: 428, height: 118 }
  },
  loadingScreenTitleCn: {
    normal: { x: 0, y: 0, width: 214, height: 59 },
    wide: { x: 0, y: 0, width: 428, height: 118 }
  },
  loadingScreenIndicatorDefault: {
    normal: { x: 394, y: 300, width: 78, height: 11 },
    wide: { x: 850, y: 730, width: 156, height: 22 }
  },
  loadingScreenIndicatorCn: {
    normal: { x: 394, y: 300, width: 78, height: 11 },
    wide: { x: 850, y: 730, width: 156, height: 22 }
  },
  loadingScreenTip: {
    normal: { x: 30, y: 150, width: 420, height: 90 },
    wide: { x: 50, y: 370, width: 924, height: 180 }
  }
} as const satisfies Readonly<Record<
  | "loadingScreenBackground"
  | "loadingScreenTitleDefault"
  | "loadingScreenTitleCn"
  | "loadingScreenIndicatorDefault"
  | "loadingScreenIndicatorCn"
  | "loadingScreenTip",
  Readonly<Record<MainHudVariantId, { x: number; y: number; width: number; height: number }>>
>>);

const titleElement = computed<InterfaceScreenElementId>(() =>
  props.artworkVariant === "cn" ? "loadingScreenTitleCn" : "loadingScreenTitleDefault"
);
const indicatorElement = computed<InterfaceScreenElementId>(() =>
  props.artworkVariant === "cn"
    ? "loadingScreenIndicatorCn"
    : "loadingScreenIndicatorDefault"
);
const fallbackTip = computed(() => props.tipText ?? (
  props.artworkVariant === "cn"
    ? "在城市、工业区、机场和港口可以为受伤部队补给。"
    : "Units can recover in cities, industrial zones, airports and ports."
));

function rect(id: InterfaceScreenElementId): Record<string, string> {
  const value = props.layout
    ? mainHudElement(props.layout, id).layouts[props.variant]
    : nativeRects[id as keyof typeof nativeRects][props.variant];
  return {
    left: `${value.x}px`,
    top: `${value.y}px`,
    width: `${value.width}px`,
    height: `${value.height}px`
  };
}

function isVisible(id: InterfaceScreenElementId): boolean {
  return props.layout ? mainHudElement(props.layout, id).visible : true;
}

function request(id: InterfaceScreenElementId): MainHudImagePreviewPayload {
  return {
    resourceId: "project-main-hud",
    selector: { element: id, variant: props.variant }
  };
}
</script>

<template>
  <div
    class="loading-screen-page-preview"
    :class="{ 'is-wide': props.variant === 'wide' }"
    aria-hidden="true"
  >
    <div
      v-if="isVisible('loadingScreenBackground')"
      class="loading-screen-page-preview__background"
      :style="rect('loadingScreenBackground')"
    >
      <span />
      <ManagedImagePreviewSource
        :request="request('loadingScreenBackground')"
        :revision="props.revision"
        alt=""
        loading-label=""
        unavailable-label=""
        error-label=""
        compact
        :interactive="false"
      />
    </div>

    <div
      v-if="isVisible(titleElement)"
      class="loading-screen-page-preview__title"
      :style="rect(titleElement)"
    >
      <span class="loading-screen-page-preview__title-fallback">{{ props.artworkVariant === "cn" ? "世界征服者 2" : "WORLD CONQUEROR 2" }}</span>
      <ManagedImagePreviewSource
        :request="request(titleElement)"
        :revision="props.revision"
        alt=""
        loading-label=""
        unavailable-label=""
        error-label=""
        compact
        :interactive="false"
      />
    </div>

    <div
      v-if="isVisible(indicatorElement)"
      class="loading-screen-page-preview__indicator"
      :style="rect(indicatorElement)"
    >
      <span class="loading-screen-page-preview__indicator-fallback">{{ props.artworkVariant === "cn" ? "加载中" : "LOADING" }}</span>
      <ManagedImagePreviewSource
        :request="request(indicatorElement)"
        :revision="props.revision"
        alt=""
        loading-label=""
        unavailable-label=""
        error-label=""
        compact
        :interactive="false"
      />
    </div>

    <p
      v-if="isVisible('loadingScreenTip')"
      class="loading-screen-page-preview__tip"
      :style="rect('loadingScreenTip')"
    >{{ fallbackTip }}</p>
  </div>
</template>

<style scoped>
.loading-screen-page-preview {
  position: absolute;
  inset: 0;
  overflow: hidden;
  pointer-events: none;
  background: #000;
  color: #f0f0f0;
  font-family: Arial, "Microsoft YaHei", sans-serif;
  image-rendering: auto;
}

.loading-screen-page-preview__background,
.loading-screen-page-preview__title,
.loading-screen-page-preview__indicator,
.loading-screen-page-preview__tip {
  position: absolute;
  margin: 0;
  overflow: hidden;
}

.loading-screen-page-preview__background {
  z-index: 0;
  background: #000;
}

.loading-screen-page-preview__background > span {
  position: absolute;
  inset: 0;
  background: #000;
}

.loading-screen-page-preview__title {
  z-index: 1;
  display: grid;
  place-items: center;
}

.loading-screen-page-preview__title-fallback {
  color: #d7d7d7;
  font-family: Georgia, "Times New Roman", serif;
  font-size: 19px;
  font-weight: 700;
  text-align: center;
}

.loading-screen-page-preview.is-wide .loading-screen-page-preview__title-fallback {
  font-size: 38px;
}

.loading-screen-page-preview__indicator {
  z-index: 2;
  display: grid;
  place-items: center;
}

.loading-screen-page-preview__indicator-fallback {
  color: #e7e7e7;
  font-size: 8px;
  font-weight: 700;
  line-height: 1;
  white-space: nowrap;
}

.loading-screen-page-preview.is-wide .loading-screen-page-preview__indicator-fallback {
  font-size: 16px;
}

.loading-screen-page-preview__tip {
  z-index: 3;
  color: #f1f1f1;
  font-size: 14px;
  line-height: 1.42;
  letter-spacing: 0;
  white-space: pre-wrap;
  text-shadow: 0 1px 1px #000;
}

.loading-screen-page-preview.is-wide .loading-screen-page-preview__tip {
  font-size: 28px;
}

.loading-screen-page-preview :deep(.managed-image-preview) {
  position: absolute;
  z-index: 2;
  inset: 0;
  width: 100%;
  height: 100%;
  min-height: 0;
  padding: 0;
  border: 0;
  border-radius: 0;
  background: transparent;
}

.loading-screen-page-preview :deep(.managed-image-preview:not([data-status="ready"])) {
  opacity: 0;
}

.loading-screen-page-preview :deep(img) {
  width: 100%;
  height: 100%;
  object-fit: fill;
}

:deep(.loading-screen-page-preview__title:has(.managed-image-preview[data-status="ready"]) > .loading-screen-page-preview__title-fallback),
:deep(.loading-screen-page-preview__indicator:has(.managed-image-preview[data-status="ready"]) > .loading-screen-page-preview__indicator-fallback) {
  visibility: hidden;
}
</style>
