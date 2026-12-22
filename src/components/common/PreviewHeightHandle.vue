<script setup lang="ts">
import { onBeforeUnmount, onDeactivated, ref, watch } from 'vue';

const props = defineProps<{ storageKey: string }>();
const height = defineModel<number | null>({ default: null });
const handle = ref<HTMLElement | null>(null);
const minimum = 280, maximum = 1600;
let drag: { pointer: number; y: number; height: number; scroll: HTMLElement | null; scrollTop: number; storageKey: string } | null = null;
const clamp = (value: number) => Math.max(minimum, Math.min(maximum, Math.round(value)));
const key = () => `conquering-editor.preview-height.${props.storageKey}`;

function persist(storageKey = key()) {
  try {
    if (height.value === null) window.localStorage.removeItem(storageKey);
    else window.localStorage.setItem(storageKey, String(height.value));
  } catch {
    
  }
}
function finish() {
  if (!drag) return;
  const { pointer, storageKey } = drag;
  drag = null;
  if (handle.value?.hasPointerCapture(pointer)) handle.value.releasePointerCapture(pointer);
  persist(storageKey);
}
watch(() => props.storageKey, () => {
  finish();
  height.value = null;
  try {
    const stored = window.localStorage.getItem(key());
    if (stored !== null && stored.trim() && Number.isFinite(Number(stored))) height.value = clamp(Number(stored));
  } catch {
    
  }
}, { immediate: true });
function begin(event: PointerEvent) {
  if (event.button !== 0 || !handle.value?.parentElement) return;
  finish();
  const parent = handle.value.parentElement;
  let scroll = parent.parentElement;
  while (scroll && !/(auto|scroll)/.test(getComputedStyle(scroll).overflowY)) scroll = scroll.parentElement;
  drag = { pointer: event.pointerId, y: event.clientY, height: parent.getBoundingClientRect().height,
    scroll, scrollTop: scroll?.scrollTop ?? 0, storageKey: key() };
  handle.value.focus({ preventScroll: true });
  handle.value.setPointerCapture(event.pointerId);
  event.preventDefault();
}
function move(event: PointerEvent) {
  if (!drag || drag.pointer !== event.pointerId) return;
  height.value = clamp(drag.height + event.clientY - drag.y + (drag.scroll?.scrollTop ?? 0) - drag.scrollTop);
}
function end(event: PointerEvent) { if (drag?.pointer === event.pointerId) finish(); }
function reset() { finish(); height.value = null; persist(); }
function adjust(event: KeyboardEvent) {
  if (event.ctrlKey || event.altKey || event.metaKey) return;
  if (event.key === 'Home') { event.preventDefault(); reset(); return; }
  if (event.key !== 'ArrowUp' && event.key !== 'ArrowDown') return;
  event.preventDefault();
  const current = height.value ?? handle.value?.parentElement?.getBoundingClientRect().height ?? minimum;
  height.value = clamp(current + (event.key === 'ArrowDown' ? 1 : -1) * (event.shiftKey ? 80 : 20));
  persist();
}
onBeforeUnmount(finish);
onDeactivated(finish);
</script>

<template>
  <div ref="handle" class="preview-height-handle" role="separator" tabindex="0" aria-orientation="horizontal"
    aria-label="调整预览区域高度" :aria-valuemin="minimum" :aria-valuemax="maximum"
    :aria-valuenow="height ?? undefined" :aria-valuetext="height === null ? '自动高度' : `${height} 像素`"
    title="上下拖动调整预览高度；方向键微调，双击或 Home 恢复自动高度"
    @pointerdown.stop="begin" @pointermove.stop="move" @pointerup.stop="end" @pointercancel.stop="end"
    @lostpointercapture="end" @keydown.stop="adjust" @dblclick.stop="reset">
    <span aria-hidden="true" />
  </div>
</template>

<style scoped>
.preview-height-handle{display:flex;align-items:center;justify-content:center;min-width:0;height:18px;flex:none;box-sizing:border-box;border-top:1px solid var(--border-subtle);background:var(--surface-raised);cursor:row-resize;touch-action:none;user-select:none;}
.preview-height-handle>span{width:48px;height:3px;border-radius:2px;background:var(--text-muted);opacity:.55;}
.preview-height-handle:hover,.preview-height-handle:focus-visible{background:var(--accent-soft);outline:2px solid var(--accent);outline-offset:-2px;}
.preview-height-handle:hover>span,.preview-height-handle:focus-visible>span{background:var(--accent);opacity:1;}
</style>
