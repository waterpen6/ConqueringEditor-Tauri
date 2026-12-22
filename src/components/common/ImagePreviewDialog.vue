<script setup lang="ts">
import { Minus, Plus, RotateCcw, Upload, X } from "@lucide/vue";
import { computed, nextTick, onBeforeUnmount, onMounted, ref, useId, watch } from "vue";
import { useDialogFocus } from "../../composables/use-dialog-focus";
import { useExclusiveBodyDialog } from "../../composables/use-exclusive-body-dialog";
import { useLocaleStore } from "../../stores/locale";

const props = withDefaults(defineProps<{
  src: string;
  alt: string;
  replaceable?: boolean;
  replaceBusy?: boolean;
  replaceLabel?: string;
}>(), {
  replaceable: false,
  replaceBusy: false,
  replaceLabel: ""
});

const emit = defineEmits<{
  close: [];
  replace: [];
}>();

const locale = useLocaleStore();
const backdropRef = ref<HTMLDialogElement | null>(null);
const dialogRef = ref<HTMLElement | null>(null);
const closeButtonRef = ref<HTMLButtonElement | null>(null);
const stageRef = ref<HTMLElement | null>(null);
const imageRef = ref<HTMLImageElement | null>(null);
const titleId = useId();
const { trapFocus } = useDialogFocus(dialogRef, () => closeButtonRef.value);
const scale = ref(1);
const panX = ref(0);
const panY = ref(0);
const activePointerId = ref<number | null>(null);
const zoomPercent = computed(() => Math.round(scale.value * 100));
const imageTransform = computed(() => ({
  transform: `translate3d(${panX.value}px, ${panY.value}px, 0) scale(${scale.value})`
}));
let lastPointerX = 0;
let lastPointerY = 0;
let resizeObserver: ResizeObserver | null = null;

const MIN_SCALE = 1;
const MAX_SCALE = 8;
const SCALE_STEP = 1.25;

useExclusiveBodyDialog(backdropRef);

onMounted(() => {
  backdropRef.value?.showModal();
  if (typeof ResizeObserver === "undefined" || !stageRef.value) return;
  resizeObserver = new ResizeObserver(clampPan);
  resizeObserver.observe(stageRef.value);
});

onBeforeUnmount(() => resizeObserver?.disconnect());
watch(() => props.src, resetView);

function close(): void {
  if (!props.replaceBusy) emit("close");
}

function replace(): void {
  if (!props.replaceable || props.replaceBusy) return;
  emit("replace");
}

function resetView(): void {
  activePointerId.value = null;
  scale.value = MIN_SCALE;
  panX.value = 0;
  panY.value = 0;
}

function zoomIn(): void {
  setScale(scale.value * SCALE_STEP);
}

function zoomOut(): void {
  setScale(scale.value / SCALE_STEP);
}

function onWheel(event: WheelEvent): void {
  setScale(
    scale.value * Math.exp(-event.deltaY * 0.0015),
    event.clientX,
    event.clientY
  );
}

function setScale(value: number, clientX?: number, clientY?: number): void {
  const nextScale = Math.min(MAX_SCALE, Math.max(MIN_SCALE, value));
  if (Math.abs(nextScale - scale.value) < 0.001) return;
  const previousScale = scale.value;
  const stage = stageRef.value;
  if (stage && clientX !== undefined && clientY !== undefined) {
    const bounds = stage.getBoundingClientRect();
    const pointerX = clientX - bounds.left - bounds.width / 2;
    const pointerY = clientY - bounds.top - bounds.height / 2;
    const ratio = nextScale / previousScale;
    panX.value = pointerX - (pointerX - panX.value) * ratio;
    panY.value = pointerY - (pointerY - panY.value) * ratio;
  }
  scale.value = nextScale;
  if (nextScale === MIN_SCALE) {
    panX.value = 0;
    panY.value = 0;
    return;
  }
  void nextTick(clampPan);
}

function beginPan(event: PointerEvent): void {
  if (event.button !== 0 || scale.value <= MIN_SCALE) return;
  const stage = stageRef.value;
  if (!stage) return;
  event.preventDefault();
  activePointerId.value = event.pointerId;
  lastPointerX = event.clientX;
  lastPointerY = event.clientY;
  stage.setPointerCapture(event.pointerId);
}

function movePan(event: PointerEvent): void {
  if (activePointerId.value !== event.pointerId) return;
  panX.value += event.clientX - lastPointerX;
  panY.value += event.clientY - lastPointerY;
  lastPointerX = event.clientX;
  lastPointerY = event.clientY;
  clampPan();
}

function endPan(event: PointerEvent): void {
  if (activePointerId.value !== event.pointerId) return;
  activePointerId.value = null;
  const stage = stageRef.value;
  if (stage?.hasPointerCapture(event.pointerId)) stage.releasePointerCapture(event.pointerId);
}

function clampPan(): void {
  const stage = stageRef.value;
  const image = imageRef.value;
  if (!stage || !image || scale.value <= MIN_SCALE) {
    if (scale.value <= MIN_SCALE) {
      panX.value = 0;
      panY.value = 0;
    }
    return;
  }
  const style = getComputedStyle(stage);
  const contentWidth = Math.max(
    1,
    stage.clientWidth - parseFloat(style.paddingLeft) - parseFloat(style.paddingRight)
  );
  const contentHeight = Math.max(
    1,
    stage.clientHeight - parseFloat(style.paddingTop) - parseFloat(style.paddingBottom)
  );
  const maxX = Math.max(0, (image.offsetWidth * scale.value - contentWidth) / 2);
  const maxY = Math.max(0, (image.offsetHeight * scale.value - contentHeight) / 2);
  panX.value = Math.min(maxX, Math.max(-maxX, panX.value));
  panY.value = Math.min(maxY, Math.max(-maxY, panY.value));
}
</script>

<template>
  <Teleport to="body">
    <dialog
      ref="backdropRef"
      class="image-preview-backdrop"
      :aria-labelledby="titleId"
      @cancel.prevent="close"
      @click.self="close"
    >
      <section
        ref="dialogRef"
        class="image-preview-dialog"
        :aria-busy="replaceBusy"
        tabindex="-1"
        @keydown="trapFocus"
        @keydown.esc.prevent.stop="close"
      >
        <header class="image-preview-dialog__header">
          <div class="image-preview-dialog__copy">
            <p class="eyebrow">{{ locale.t("image-preview.eyebrow") }}</p>
            <h2 :id="titleId">{{ alt || locale.t("image-preview.title") }}</h2>
          </div>
          <div class="image-preview-dialog__zoom" :aria-label="locale.t('image-preview.zoom-controls', {}, '图片缩放')">
            <button
              class="icon-button"
              type="button"
              :disabled="scale <= MIN_SCALE"
              :aria-label="locale.t('image-preview.zoom-out', {}, '缩小图片')"
              @click="zoomOut"
            >
              <Minus :size="18" aria-hidden="true" />
            </button>
            <output aria-live="polite">{{ zoomPercent }}%</output>
            <button
              class="icon-button"
              type="button"
              :disabled="scale >= MAX_SCALE"
              :aria-label="locale.t('image-preview.zoom-in', {}, '放大图片')"
              @click="zoomIn"
            >
              <Plus :size="18" aria-hidden="true" />
            </button>
            <button
              class="icon-button"
              type="button"
              :disabled="scale === MIN_SCALE && panX === 0 && panY === 0"
              :aria-label="locale.t('image-preview.reset-view', {}, '还原图片视图')"
              @click="resetView"
            >
              <RotateCcw :size="17" aria-hidden="true" />
            </button>
          </div>
          <button
            ref="closeButtonRef"
            class="icon-button"
            type="button"
            :disabled="replaceBusy"
            :aria-label="locale.t('image-preview.close')"
            @click="close"
          >
            <X :size="19" aria-hidden="true" />
          </button>
        </header>

        <div
          ref="stageRef"
          class="image-preview-dialog__stage"
          :class="{ 'is-zoomed': scale > MIN_SCALE, 'is-dragging': activePointerId !== null }"
          data-wheel-interaction="image-preview"
          @wheel.prevent.stop="onWheel"
          @pointerdown="beginPan"
          @pointermove="movePan"
          @pointerup="endPan"
          @pointercancel="endPan"
          @dblclick="resetView"
        >
          <img
            ref="imageRef"
            :src="src"
            :alt="alt"
            :style="imageTransform"
            decoding="async"
            draggable="false"
            @load="resetView"
          />
        </div>

        <footer v-if="replaceable" class="image-preview-dialog__footer">
          <button
            class="button button--primary"
            type="button"
            :disabled="replaceBusy"
            :aria-busy="replaceBusy"
            @click="replace"
          >
            <Upload :size="17" aria-hidden="true" />
            {{ replaceBusy
              ? locale.t("image-preview.replacing")
              : replaceLabel || locale.t("image-preview.replace") }}
          </button>
        </footer>
      </section>
    </dialog>
  </Teleport>
</template>

<style scoped>
.image-preview-backdrop {
  position: fixed;
  z-index: 340;
  inset: 0;
  width: 100vw;
  height: 100dvh;
  max-width: none;
  max-height: none;
  margin: 0;
  border: 0;
  box-sizing: border-box;
  color: var(--text-primary);
  display: grid;
  place-items: center;
  padding: 16px;
  background: var(--overlay-backdrop);
}
.image-preview-backdrop:not([open]) { display: none; }
.image-preview-backdrop::backdrop { background: transparent; }

.image-preview-dialog {
  width: min(1100px, calc(100vw - 32px));
  max-height: calc(100vh - 32px);
  display: grid;
  grid-template-rows: auto minmax(0, 1fr) auto;
  overflow: hidden;
  border: 1px solid var(--border-strong);
  border-radius: 8px;
  background: var(--surface-solid);
  box-shadow: var(--shadow-floating);
}

.image-preview-dialog__header {
  min-width: 0;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  padding: 14px 16px;
  border-bottom: 1px solid var(--border-subtle);
}

.image-preview-dialog__copy {
  min-width: 0;
  flex: 1 1 auto;
}

.image-preview-dialog__header h2 {
  margin: 2px 0 0;
  overflow: hidden;
  color: var(--text-primary);
  font-size: 1rem;
  line-height: 1.4;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.image-preview-dialog__stage {
  min-height: min(64vh, 560px);
  display: grid;
  place-items: center;
  overflow: hidden;
  padding: 18px;
  background: var(--surface-inset);
  overscroll-behavior: contain;
  touch-action: none;
}

.image-preview-dialog__stage.is-zoomed {
  cursor: grab;
}

.image-preview-dialog__stage.is-dragging {
  cursor: grabbing;
}

.image-preview-dialog__stage img {
  width: auto;
  height: auto;
  max-width: 100%;
  max-height: min(72vh, 760px);
  display: block;
  object-fit: contain;
  transform-origin: center;
  transition: transform 120ms ease-out;
  user-select: none;
  will-change: transform;
}

.image-preview-dialog__stage.is-dragging img {
  transition: none;
}

.image-preview-dialog__zoom {
  min-width: 0;
  display: flex;
  flex: 0 0 auto;
  align-items: center;
  gap: 4px;
}

.image-preview-dialog__zoom .icon-button {
  width: 40px;
  height: 40px;
}

.image-preview-dialog__zoom output {
  width: 52px;
  color: var(--text-secondary);
  font-size: 0.6875rem;
  font-variant-numeric: tabular-nums;
  text-align: center;
}

.image-preview-dialog__footer {
  display: flex;
  justify-content: flex-end;
  padding: 12px 16px;
  border-top: 1px solid var(--border-subtle);
}

@media (max-width: 640px) {
  .image-preview-backdrop {
    padding: 8px;
  }

  .image-preview-dialog {
    width: calc(100vw - 16px);
    max-height: calc(100vh - 16px);
  }

  .image-preview-dialog__stage {
    min-height: 52vh;
    padding: 10px;
  }

  .image-preview-dialog__header {
    align-items: stretch;
    flex-wrap: wrap;
  }

  .image-preview-dialog__copy {
    flex-basis: calc(100% - 48px);
  }

  .image-preview-dialog__zoom {
    order: 3;
    width: 100%;
    justify-content: center;
  }

  .image-preview-dialog__footer .button {
    width: 100%;
  }
}

</style>
