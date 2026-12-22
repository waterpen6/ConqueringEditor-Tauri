<script setup lang="ts">
import { mainHudElement } from "../../features/main-hud/model";
import { useLocaleStore } from "../../stores/locale";
import type {
  CanonicalMainHudLayout,
  InterfaceScreenElementId,
  MainHudImagePreviewPayload,
  VictoryResultPreviewDecoration
} from "../../types/contracts";
import ManagedImagePreviewSource from "../common/ManagedImagePreviewSource.vue";

const props = defineProps<{
  layout?: CanonicalMainHudLayout | null;
  revision?: number;
}>();

const nativeRects = Object.freeze({
  victoryResultBackground: { x: 0, y: 0, width: 640, height: 360 },
  victoryResultBoard: { x: 257, y: 0, width: 383, height: 306 },
  victoryResultCommander: { x: 0, y: 6, width: 241, height: 354 },
  victoryResultRankStars: { x: 413, y: 141, width: 69, height: 21 },
  victoryResultMedal: { x: 541, y: 142, width: 18, height: 87 },
  victoryResultBack: { x: 0, y: 326, width: 36, height: 34 },
  victoryResultNext: { x: 604, y: 326, width: 36, height: 34 },
  victoryResultRestart: { x: 265, y: 315, width: 110, height: 38 }
} as const);

const nativeDecorationRects = Object.freeze({
  victoryResultRoundLabel: { x: 354, y: 51, width: 73, height: 24 },
  victoryResultRatingLabel: { x: 411, y: 113, width: 70, height: 22 },
  victoryResultMedalsLabel: { x: 354, y: 206, width: 100, height: 25 },
  victoryResultRankBadge: { x: 325, y: 134, width: 36, height: 31 },
  victoryResultCommanderMedal: { x: 60, y: 208, width: 42, height: 67 }
} as const);

type VictoryResultElementId = keyof typeof nativeRects;

const locale = useLocaleStore();
const previewStars = 3;
const previewDecorations = Object.freeze([
  { id: "victoryResultRoundLabel", fallback: "回合数" },
  { id: "victoryResultRatingLabel", fallback: "评级" },
  { id: "victoryResultMedalsLabel", fallback: "获得勋章" },
  { id: "victoryResultRankBadge", fallback: "♛" },
  { id: "victoryResultCommanderMedal", fallback: "" }
] satisfies ReadonlyArray<{ id: VictoryResultPreviewDecoration; fallback: string }>);
const previewControls = Object.freeze([
  { id: "victoryResultBack", labelKey: "main-hud.victory-result.control.back" },
  { id: "victoryResultNext", labelKey: "main-hud.victory-result.control.next" },
  { id: "victoryResultRestart", labelKey: "main-hud.victory-result.control.restart" }
] as const);

function rect(id: InterfaceScreenElementId): Record<string, string> {
  const value = props.layout
    ? mainHudElement(props.layout, id).layouts.normal
    : nativeRects[id as VictoryResultElementId];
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
    selector: { element: id, variant: "normal" }
  };
}

function decorationRequest(decoration: VictoryResultPreviewDecoration): MainHudImagePreviewPayload {
  return {
    resourceId: "project-main-hud",
    selector: { decoration }
  };
}

function decorationRect(decoration: VictoryResultPreviewDecoration): Record<string, string> {
  const value = nativeDecorationRects[decoration];
  return {
    left: `${value.x}px`,
    top: `${value.y}px`,
    width: `${value.width}px`,
    height: `${value.height}px`
  };
}

function controlFallback(id: VictoryResultElementId): string {
  if (id === "victoryResultBack") return "\u2190";
  if (id === "victoryResultNext") return "\u2192";
  return locale.t("main-hud.victory-result.control.restart");
}
</script>

<template>
  <div class="victory-result-page-preview" aria-hidden="true">
    <div
      v-if="isVisible('victoryResultBackground')"
      class="victory-result-page-preview-background"
      :style="rect('victoryResultBackground')"
    >
      <span class="victory-result-background-fallback" />
      <ManagedImagePreviewSource
        :request="request('victoryResultBackground')"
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
      v-if="isVisible('victoryResultCommander')"
      class="victory-result-page-preview-commander"
      :style="rect('victoryResultCommander')"
    >
      <span class="victory-result-commander-fallback">指挥官</span>
      <ManagedImagePreviewSource
        :request="request('victoryResultCommander')"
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
      v-if="isVisible('victoryResultBoard')"
      class="victory-result-page-preview-board"
      :style="rect('victoryResultBoard')"
    >
      <span class="victory-result-board-fallback" />
      <ManagedImagePreviewSource
        :request="request('victoryResultBoard')"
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
      v-for="decoration in previewDecorations"
      :key="decoration.id"
      class="victory-result-page-preview-decoration"
      :class="`is-${decoration.id}`"
      :style="decorationRect(decoration.id)"
    >
      <span class="victory-result-decoration-fallback">{{ decoration.fallback }}</span>
      <ManagedImagePreviewSource
        :request="decorationRequest(decoration.id)"
        :revision="props.revision"
        alt=""
        loading-label=""
        unavailable-label=""
        error-label=""
        compact
        :interactive="false"
      />
    </div>

    <span class="victory-result-value victory-result-value--turn">1</span>
    <span class="victory-result-value victory-result-value--random">80</span>
    <span class="victory-result-value victory-result-value--campaign">3</span>

    <div
      v-if="isVisible('victoryResultRankStars')"
      class="victory-result-page-preview-stars"
      :style="rect('victoryResultRankStars')"
    >
      <ManagedImagePreviewSource
        class="victory-result-layer-source"
        :request="request('victoryResultRankStars')"
        :revision="props.revision"
        alt=""
        loading-label=""
        unavailable-label=""
        error-label=""
        compact
        :interactive="false"
      />
      <span class="victory-result-stars-fallback">
        <b v-for="star in previewStars" :key="star">★</b>
      </span>
    </div>

    <div
      v-if="isVisible('victoryResultMedal')"
      class="victory-result-page-preview-medal"
      :style="rect('victoryResultMedal')"
    >
      <ManagedImagePreviewSource
        class="victory-result-layer-source"
        :request="request('victoryResultMedal')"
        :revision="props.revision"
        alt=""
        loading-label=""
        unavailable-label=""
        error-label=""
        compact
        :interactive="false"
      />
      <span class="victory-result-medals-fallback">
        <b>★</b>
        <b>★</b>
      </span>
    </div>

    <div
      v-for="control in previewControls"
      v-show="isVisible(control.id)"
      :key="control.id"
      class="victory-result-page-preview-control"
      :class="`is-${control.id}`"
      :style="rect(control.id)"
    >
      <ManagedImagePreviewSource
        class="victory-result-layer-source"
        :request="request(control.id)"
        :revision="props.revision"
        alt=""
        loading-label=""
        unavailable-label=""
        error-label=""
        compact
        :interactive="false"
      />
      <span class="victory-result-control-fallback">{{ controlFallback(control.id) }}</span>
    </div>
  </div>
</template>

<style scoped>
.victory-result-page-preview {
  position: absolute;
  inset: 0;
  overflow: hidden;
  pointer-events: none;
  background: #2b170f;
  color: #382313;
  font-family: "Microsoft YaHei", "SimSun", serif;
  image-rendering: pixelated;
}

.victory-result-page-preview-background,
.victory-result-page-preview-commander,
.victory-result-page-preview-board,
.victory-result-page-preview-stars,
.victory-result-page-preview-medal,
.victory-result-page-preview-decoration,
.victory-result-page-preview-control {
  position: absolute;
  overflow: hidden;
}

.victory-result-page-preview-background {
  z-index: 0;
  background: #5b3325;
}

.victory-result-background-fallback {
  position: absolute;
  inset: 0;
  background-color: #5b3325;
  background-image:
    repeating-linear-gradient(0deg, rgba(35, 18, 12, 0.18) 0 2px, transparent 2px 9px),
    repeating-linear-gradient(90deg, rgba(213, 157, 91, 0.08) 0 1px, transparent 1px 13px);
}

.victory-result-page-preview-background :deep(.managed-image-preview),
.victory-result-page-preview-commander :deep(.managed-image-preview),
.victory-result-page-preview-board :deep(.managed-image-preview),
.victory-result-page-preview-stars :deep(.managed-image-preview),
.victory-result-page-preview-medal :deep(.managed-image-preview),
.victory-result-page-preview-decoration :deep(.managed-image-preview),
.victory-result-page-preview-control :deep(.managed-image-preview) {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  min-height: 0;
  border: 0;
  border-radius: 0;
  background: transparent;
  z-index: 2;
}

.victory-result-page-preview-background :deep(.managed-image-preview:not([data-status="ready"])),
.victory-result-page-preview-commander :deep(.managed-image-preview:not([data-status="ready"])),
.victory-result-page-preview-board :deep(.managed-image-preview:not([data-status="ready"])),
.victory-result-page-preview-stars :deep(.managed-image-preview:not([data-status="ready"])),
.victory-result-page-preview-medal :deep(.managed-image-preview:not([data-status="ready"])),
.victory-result-page-preview-decoration :deep(.managed-image-preview:not([data-status="ready"])),
.victory-result-page-preview-control :deep(.managed-image-preview:not([data-status="ready"])) {
  opacity: 0;
}

.victory-result-page-preview :deep(img) {
  width: 100%;
  height: 100%;
  object-fit: fill;
  image-rendering: pixelated;
}

.victory-result-page-preview-commander {
  z-index: 3;
}

.victory-result-commander-fallback {
  position: absolute;
  inset: 0;
  display: grid;
  place-items: center;
  background: rgba(54, 29, 20, 0.18);
  color: transparent;
}

.victory-result-page-preview-board {
  z-index: 2;
  background: transparent;
}

.victory-result-board-fallback {
  position: absolute;
  inset: 0;
  border: 2px solid rgba(104, 65, 30, 0.85);
  background: #d3b77b;
  box-shadow: inset 0 0 0 3px rgba(240, 214, 148, 0.48);
}

.victory-result-page-preview-decoration {
  z-index: 4;
}

.victory-result-page-preview-decoration.is-victoryResultCommanderMedal {
  z-index: 5;
}

.victory-result-decoration-fallback {
  position: absolute;
  z-index: 1;
  inset: 0;
  display: grid;
  place-items: center;
  color: #382313;
  font-size: 17px;
  font-weight: 800;
  line-height: 1;
  white-space: nowrap;
  text-shadow: 1px 1px rgba(255, 232, 171, 0.45);
}

.victory-result-value {
  position: absolute;
  z-index: 5;
  min-width: 24px;
  color: #17100a;
  font-family: "SimSun", "Microsoft YaHei", serif;
  font-size: 20px;
  font-weight: 700;
  line-height: 24px;
  letter-spacing: 0;
  white-space: nowrap;
}

.victory-result-value--turn { left: 505px; top: 51px; }
.victory-result-value--random { left: 563px; top: 143px; }
.victory-result-value--campaign { left: 563px; top: 204px; }

.victory-result-page-preview-stars {
  z-index: 4;
  display: flex;
  align-items: center;
  justify-content: center;
}

.victory-result-page-preview-medal {
  z-index: 4;
  display: grid;
  place-items: center;
}

.victory-result-medals-fallback {
  position: absolute;
  inset: 0;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: space-around;
  padding: 4px 0;
}

.victory-result-medals-fallback b {
  display: grid;
  width: 26px;
  height: 34px;
  place-items: center;
  border: 2px solid #7a451d;
  border-radius: 50%;
  background: #d9a93a;
  color: #fff0a0;
  font-family: Georgia, serif;
  font-size: 16px;
  box-shadow: 0 2px 0 #5b3015;
}

.victory-result-page-preview-control {
  z-index: 6;
  display: grid;
  place-items: center;
}

.victory-result-control-fallback {
  position: absolute;
  inset: 0;
  display: grid;
  place-items: center;
  border: 2px solid rgba(82, 40, 17, 0.8);
  background: #6e3a20;
  color: #f6dc92;
  font-family: "VT323", "Courier New", monospace;
  font-size: 17px;
  text-shadow: 1px 1px 0 #3b1c0c;
}

.victory-result-page-preview-control.is-victoryResultNext .victory-result-control-fallback {
  background: #536a2e;
}

.victory-result-page-preview-control.is-victoryResultRestart .victory-result-control-fallback {
  background: #8b3e29;
}

.victory-result-page-preview-control :deep(img) {
  object-fit: fill;
}

.victory-result-layer-source {
  position: absolute;
  inset: 0;
}

.victory-result-stars-fallback {
  position: absolute;
  inset: 0;
  display: flex;
  align-items: center;
}

.victory-result-stars-fallback b {
  display: grid;
  flex: 1 1 0;
  min-width: 0;
  min-height: 0;
  place-items: center;
  color: #e6bb45;
  font-size: 20px;
  text-shadow: 1px 1px 0 #6f421c;
}

.victory-result-stars-fallback,
.victory-result-medals-fallback,
.victory-result-control-fallback {
  z-index: 1;
}

:deep(.victory-result-page-preview-background:has(> .managed-image-preview[data-status="ready"]) > .victory-result-background-fallback),
:deep(.victory-result-page-preview-commander:has(> .managed-image-preview[data-status="ready"]) > .victory-result-commander-fallback),
:deep(.victory-result-page-preview-board:has(> .managed-image-preview[data-status="ready"]) > .victory-result-board-fallback),
:deep(.victory-result-page-preview-stars:has(> .managed-image-preview[data-status="ready"]) > .victory-result-stars-fallback),
:deep(.victory-result-page-preview-medal:has(> .managed-image-preview[data-status="ready"]) > .victory-result-medals-fallback),
:deep(.victory-result-page-preview-decoration:has(> .managed-image-preview[data-status="ready"]) > .victory-result-decoration-fallback),
:deep(.victory-result-page-preview-control:has(> .managed-image-preview[data-status="ready"]) > .victory-result-control-fallback) {
  display: none;
}
</style>
