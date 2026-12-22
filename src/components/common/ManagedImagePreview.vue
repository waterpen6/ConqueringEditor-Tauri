<script setup lang="ts">
import { ImageOff, LoaderCircle, TriangleAlert } from "@lucide/vue";
import { computed, nextTick, onBeforeUnmount, onMounted, onUpdated, ref, watch } from "vue";
import type { ManagedImagePreviewStatus } from "../../composables/use-managed-image-preview";
import { useLocaleStore } from "../../stores/locale";
import ImagePreviewDialog from "./ImagePreviewDialog.vue";

const props = withDefaults(defineProps<{
  src: string | null;
  status: ManagedImagePreviewStatus;
  alt: string;
  loadingLabel: string;
  unavailableLabel: string;
  errorLabel: string;
  compact?: boolean;
  eager?: boolean;
  interactive?: boolean;
  replaceable?: boolean;
  replaceBusy?: boolean;
  replaceLabel?: string;
  horizontalSliceRatio?: number;
}>(), {
  compact: false,
  eager: false,
  interactive: true,
  replaceable: false,
  replaceBusy: false,
  replaceLabel: "",
  horizontalSliceRatio: 0
});

const emit = defineEmits<{
  replace: [];
  "preview-open": [];
  "preview-close": [];
}>();

const locale = useLocaleStore();
const rootRef = ref<HTMLElement | null>(null);
const slicedCanvasRef = ref<HTMLCanvasElement | null>(null);
const slicedImageRef = ref<HTMLImageElement | null>(null);
const previewOpen = ref(false);
const nestedInControl = ref(false);
let resizeObserver: ResizeObserver | null = null;
const usesHorizontalSlice = computed(() => props.horizontalSliceRatio > 0);
const canPreview = computed(() =>
  props.interactive && props.status === "ready" && Boolean(props.src)
);
const keyboardPreview = computed(() => canPreview.value && !nestedInControl.value);

onMounted(() => {
  updateControlNesting();
  syncResizeObserver();
});
watch(usesHorizontalSlice, () => void nextTick(syncResizeObserver));

function syncResizeObserver(): void {
  resizeObserver?.disconnect();
  resizeObserver = null;
  if (!usesHorizontalSlice.value || !rootRef.value) return;
  resizeObserver = new ResizeObserver(drawHorizontalSlice);
  resizeObserver.observe(rootRef.value);
  drawHorizontalSlice();
}
onUpdated(() => {
  updateControlNesting();
  if (usesHorizontalSlice.value) void nextTick(drawHorizontalSlice);
});
onBeforeUnmount(() => {
  resizeObserver?.disconnect();
  if (previewOpen.value) emit("preview-close");
});

watch(canPreview, (available) => {
  if (!available) closePreview();
});
watch(
  () => [props.src, props.status, props.horizontalSliceRatio],
  () => void nextTick(drawHorizontalSlice)
);

function openPreview(event: Event): void {
  if (!canPreview.value) return;
  event.preventDefault();
  event.stopPropagation();
  if (previewOpen.value) return;
  previewOpen.value = true;
  emit("preview-open");
}

function closePreview(): void {
  if (!previewOpen.value) return;
  previewOpen.value = false;
  emit("preview-close");
}

function updateControlNesting(): void {
  nestedInControl.value = Boolean(rootRef.value?.parentElement?.closest(
    "button, a[href], input, select, textarea, [role='button'], [role='link'], [role='menuitem'], [role='option']"
  ));
}

function drawHorizontalSlice(): void {
  if (!usesHorizontalSlice.value || props.status !== "ready") return;
  const root = rootRef.value;
  const canvas = slicedCanvasRef.value;
  const image = slicedImageRef.value;
  if (!root || !canvas || !image?.complete || image.naturalWidth <= 0 || image.naturalHeight <= 0) {
    return;
  }
  const width = root.clientWidth;
  const height = root.clientHeight;
  if (width <= 0 || height <= 0) return;
  const pixelRatio = Math.max(1, window.devicePixelRatio || 1);
  canvas.width = Math.max(1, Math.round(width * pixelRatio));
  canvas.height = Math.max(1, Math.round(height * pixelRatio));
  const context = canvas.getContext("2d");
  if (!context) return;
  context.setTransform(pixelRatio, 0, 0, pixelRatio, 0, 0);
  context.clearRect(0, 0, width, height);

  const sourceWidth = image.naturalWidth;
  const sourceHeight = image.naturalHeight;
  const sourceCap = Math.min(
    Math.floor(sourceWidth / 3),
    Math.max(1, Math.round(sourceHeight * props.horizontalSliceRatio))
  );
  const destinationCap = Math.min(width * 0.5, height * sourceCap / sourceHeight);
  const sourceCenterWidth = Math.max(1, sourceWidth - sourceCap * 2);
  const destinationCenterWidth = Math.max(0, width - destinationCap * 2);
  context.drawImage(image, 0, 0, sourceCap, sourceHeight, 0, 0, destinationCap, height);
  if (destinationCenterWidth > 0) {
    context.drawImage(
      image,
      sourceCap,
      0,
      sourceCenterWidth,
      sourceHeight,
      destinationCap,
      0,
      destinationCenterWidth,
      height
    );
  }
  context.drawImage(
    image,
    sourceWidth - sourceCap,
    0,
    sourceCap,
    sourceHeight,
    width - destinationCap,
    0,
    destinationCap,
    height
  );
}

async function replace(): Promise<void> {
  closePreview();
  await nextTick();
  emit("replace");
}
</script>

<template>
  <span
    ref="rootRef"
    class="managed-image-preview"
    :class="{
      'is-compact': compact,
      'is-interactive': canPreview,
      'uses-horizontal-slice': usesHorizontalSlice
    }"
    :data-status="status"
    :role="keyboardPreview ? 'button' : undefined"
    :tabindex="keyboardPreview ? 0 : undefined"
    :aria-haspopup="keyboardPreview ? 'dialog' : undefined"
    :aria-label="keyboardPreview ? locale.t('image-preview.open', { name: alt }) : undefined"
    @click="openPreview"
    @keydown.enter="openPreview"
    @keydown.space="openPreview"
  >
    <template v-if="status === 'ready' && src">
      <template v-if="usesHorizontalSlice">
        <img
          ref="slicedImageRef"
          class="managed-image-preview__slice-source"
          :src="src"
          alt=""
          decoding="async"
          :loading="eager ? 'eager' : 'lazy'"
          draggable="false"
          @load="drawHorizontalSlice"
        />
        <canvas
          ref="slicedCanvasRef"
          class="managed-image-preview__slice-canvas"
          role="img"
          :aria-label="alt"
        />
      </template>
      <img
        v-else
        :src="src"
        :alt="alt"
        decoding="async"
        :loading="eager ? 'eager' : 'lazy'"
        draggable="false"
      />
    </template>
    <span
      v-else
      class="managed-image-preview__state"
      :role="status === 'error' ? 'alert' : 'status'"
    >
      <LoaderCircle v-if="status === 'loading'" class="is-spinning" :size="17" aria-hidden="true" />
      <TriangleAlert v-else-if="status === 'error'" :size="17" aria-hidden="true" />
      <slot v-else name="unavailable-icon">
        <ImageOff :size="17" aria-hidden="true" />
      </slot>
      <span>{{ status === "loading"
        ? loadingLabel
        : status === "error"
          ? errorLabel
          : unavailableLabel }}</span>
    </span>
    <ImagePreviewDialog
      v-if="previewOpen && src"
      :src="src"
      :alt="alt"
      :replaceable="replaceable"
      :replace-busy="replaceBusy"
      :replace-label="replaceLabel"
      @close="closePreview"
      @replace="replace"
    />
  </span>
</template>
