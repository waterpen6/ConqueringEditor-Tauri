<script setup lang="ts">
import { mainHudElement } from "../../features/main-hud/model";
import type {
  CanonicalMainHudLayout,
  InterfaceScreenElementId,
  MainHudImagePreviewPayload
} from "../../types/contracts";
import ManagedImagePreviewSource from "../common/ManagedImagePreviewSource.vue";

const props = defineProps<{
  layout?: CanonicalMainHudLayout | null;
  revision?: number;
}>();

const nativeRects = Object.freeze({
  bankScreenBackground: { x: 0, y: 0, width: 640, height: 360 },
  bankScreenTitle: { x: 291, y: 79, width: 54, height: 22 },
  bankScreenMoney20: { x: 165, y: 123, width: 110, height: 35 },
  bankScreenMoney100: { x: 363, y: 123, width: 110, height: 35 },
  bankScreenIndustrial10: { x: 165, y: 179, width: 110, height: 35 },
  bankScreenIndustrial50: { x: 363, y: 179, width: 110, height: 35 },
  bankScreenAssetCounter: { x: 0, y: 0, width: 114, height: 33 },
  bankScreenMedalCounter: { x: 41, y: 334, width: 79, height: 26 },
  bankScreenMedalAdd: { x: 121, y: 332, width: 36, height: 28 },
  bankScreenTip: { x: 220, y: 241, width: 200, height: 21 },
  bankScreenBack: { x: 0, y: 326, width: 36, height: 34 }
} as const);

type BankScreenElementId = keyof typeof nativeRects;

const layerOrder = Object.freeze([
  "bankScreenBackground",
  "bankScreenTitle",
  "bankScreenMoney20",
  "bankScreenMoney100",
  "bankScreenIndustrial10",
  "bankScreenIndustrial50",
  "bankScreenAssetCounter",
  "bankScreenMedalCounter",
  "bankScreenMedalAdd",
  "bankScreenTip",
  "bankScreenBack"
] as const satisfies readonly BankScreenElementId[]);

function element(id: BankScreenElementId) {
  return props.layout ? mainHudElement(props.layout, id) : null;
}

function rect(id: BankScreenElementId): Record<string, string> {
  const value = element(id)?.layouts.normal ?? nativeRects[id];
  return {
    left: `${value.x}px`,
    top: `${value.y}px`,
    width: `${value.width}px`,
    height: `${value.height}px`
  };
}

function isVisible(id: BankScreenElementId): boolean {
  return element(id)?.visible ?? true;
}

function usesOriginal(id: BankScreenElementId): boolean {
  return !element(id)?.asset;
}

function request(id: InterfaceScreenElementId): MainHudImagePreviewPayload {
  return {
    resourceId: "project-main-hud",
    selector: { element: id, variant: "normal" }
  };
}
</script>

<template>
  <div class="bank-screen-page-preview" aria-hidden="true">
    <div
      v-for="id in layerOrder"
      v-show="isVisible(id)"
      :key="id"
      class="bank-screen-page-preview__layer"
      :class="`is-${id}`"
      :data-bank-element="id"
      :style="rect(id)"
    >
      <ManagedImagePreviewSource
        class="bank-screen-page-preview__source"
        :request="request(id)"
        :revision="props.revision"
        alt=""
        loading-label=""
        unavailable-label=""
        error-label=""
        compact
        :interactive="false"
      />

      <template v-if="usesOriginal(id)">
        <span v-if="id === 'bankScreenAssetCounter'" class="bank-screen-page-preview__assets">
          <b>300</b><b>200</b>
        </span>
        <span v-else-if="id === 'bankScreenMedalCounter'" class="bank-screen-page-preview__medals">50</span>
        <span v-else-if="id === 'bankScreenTip'" class="bank-screen-page-preview__tip">
          每场战役只有一次贷款的机会。
        </span>
      </template>
    </div>
  </div>
</template>

<style scoped>
.bank-screen-page-preview {
  position: absolute;
  inset: 0;
  overflow: hidden;
  pointer-events: none;
  background: #141a1b;
  color: #f1e7cf;
  font-family: "Microsoft YaHei", "SimSun", serif;
  image-rendering: pixelated;
}

.bank-screen-page-preview__layer {
  position: absolute;
  overflow: hidden;
}

.bank-screen-page-preview__layer.is-bankScreenBackground { z-index: 0; }
.bank-screen-page-preview__layer.is-bankScreenTitle { z-index: 2; }
.bank-screen-page-preview__layer.is-bankScreenMoney20,
.bank-screen-page-preview__layer.is-bankScreenMoney100,
.bank-screen-page-preview__layer.is-bankScreenIndustrial10,
.bank-screen-page-preview__layer.is-bankScreenIndustrial50 { z-index: 3; }
.bank-screen-page-preview__layer.is-bankScreenAssetCounter,
.bank-screen-page-preview__layer.is-bankScreenMedalCounter,
.bank-screen-page-preview__layer.is-bankScreenTip { z-index: 4; }
.bank-screen-page-preview__layer.is-bankScreenMedalAdd,
.bank-screen-page-preview__layer.is-bankScreenBack { z-index: 5; }

.bank-screen-page-preview__source,
.bank-screen-page-preview__layer :deep(.managed-image-preview) {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  min-height: 0;
  border: 0;
  border-radius: 0;
  background: transparent;
}

.bank-screen-page-preview__layer :deep(.managed-image-preview:not([data-status="ready"])) {
  opacity: 0;
}

.bank-screen-page-preview__layer :deep(img) {
  width: 100%;
  height: 100%;
  object-fit: fill;
  image-rendering: pixelated;
}

.bank-screen-page-preview__assets {
  position: absolute;
  z-index: 2;
  inset: 0;
  color: #201a12;
  font-family: Georgia, "SimSun", serif;
  font-size: 18px;
  font-weight: 800;
  line-height: 29px;
  text-shadow: 1px 1px 0 rgba(255, 240, 190, 0.55);
}

.bank-screen-page-preview__assets b {
  position: absolute;
  top: 0;
  letter-spacing: 0;
}

.bank-screen-page-preview__assets b:first-child { left: 17px; }
.bank-screen-page-preview__assets b:last-child { left: 69px; }

.bank-screen-page-preview__medals {
  position: absolute;
  z-index: 2;
  left: 31px;
  top: 1px;
  color: #17130d;
  font-family: Georgia, "SimSun", serif;
  font-size: 18px;
  font-weight: 800;
  line-height: 25px;
  letter-spacing: 0;
  text-shadow: 1px 1px 0 rgba(255, 240, 190, 0.55);
}

.bank-screen-page-preview__tip {
  position: absolute;
  z-index: 2;
  inset: 0;
  display: grid;
  place-items: center;
  overflow: hidden;
  color: #f4f0e8;
  font-size: 13.5px;
  font-weight: 500;
  line-height: 21px;
  letter-spacing: 0;
  text-align: center;
  text-shadow: 1px 1px 1px #17120d;
  transform: translate(0.5px, -1px);
  white-space: nowrap;
}
</style>
