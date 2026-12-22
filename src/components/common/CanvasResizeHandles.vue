<script setup lang="ts">
import type { CanvasResizeHandle } from "../../features/canvas-resize";

withDefaults(defineProps<{
  disabled?: boolean;
  scale?: number;
}>(), { scale: 1 });

const emit = defineEmits<{
  resizeStart: [event: PointerEvent, handle: CanvasResizeHandle];
}>();

const handles: readonly CanvasResizeHandle[] = ["n", "ne", "e", "se", "s", "sw", "w", "nw"];
</script>

<template>
  <span class="canvas-resize-handles" aria-hidden="true"
    :style="{'--canvas-handle-size':12/Math.max(.01,scale)+'px','--canvas-handle-half':6/Math.max(.01,scale)+'px'}">
    <span
      v-for="handle in handles"
      :key="handle"
      class="canvas-resize-handle"
      :class="`canvas-resize-handle--${handle}`"
      @pointerdown.stop.prevent="!disabled && emit('resizeStart', $event, handle)"
    />
  </span>
</template>

<style scoped>
.canvas-resize-handles {
  position: absolute;
  z-index: 40;
  inset: 0;
  overflow: visible;
  pointer-events: none;
}

.canvas-resize-handle {
  position: absolute;
  width: var(--canvas-handle-size);
  height: var(--canvas-handle-size);
  border: 2px solid var(--canvas-text);
  border-radius: 1px;
  background: var(--selection-guide);
  box-shadow: 0 0 0 1px color-mix(in srgb, var(--canvas-surface) 88%, transparent);
  pointer-events: auto;
}

.canvas-resize-handle--n { top: calc(-1 * var(--canvas-handle-half)); left: calc(50% - var(--canvas-handle-half)); cursor: ns-resize; }
.canvas-resize-handle--ne { top: calc(-1 * var(--canvas-handle-half)); right: calc(-1 * var(--canvas-handle-half)); cursor: nesw-resize; }
.canvas-resize-handle--e { top: calc(50% - var(--canvas-handle-half)); right: calc(-1 * var(--canvas-handle-half)); cursor: ew-resize; }
.canvas-resize-handle--se { right: calc(-1 * var(--canvas-handle-half)); bottom: calc(-1 * var(--canvas-handle-half)); cursor: nwse-resize; }
.canvas-resize-handle--s { bottom: calc(-1 * var(--canvas-handle-half)); left: calc(50% - var(--canvas-handle-half)); cursor: ns-resize; }
.canvas-resize-handle--sw { bottom: calc(-1 * var(--canvas-handle-half)); left: calc(-1 * var(--canvas-handle-half)); cursor: nesw-resize; }
.canvas-resize-handle--w { top: calc(50% - var(--canvas-handle-half)); left: calc(-1 * var(--canvas-handle-half)); cursor: ew-resize; }
.canvas-resize-handle--nw { top: calc(-1 * var(--canvas-handle-half)); left: calc(-1 * var(--canvas-handle-half)); cursor: nwse-resize; }
</style>
