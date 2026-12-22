<script setup lang="ts">
import { computed } from "vue";
import {
  SHELL_REGION_SIZE_LIMITS,
  useShellStore,
  type ShellRegion
} from "../stores/shell";

const props = defineProps<{
  region: ShellRegion;
  label: string;
}>();

const shell = useShellStore();
const horizontal = computed(() => props.region === "toolbar" || props.region === "status");
const limit = computed(() => SHELL_REGION_SIZE_LIMITS[props.region]);
const value = computed(() => shell.regionSize(props.region));

function onKeydown(event: KeyboardEvent): void {
  if (event.key === "Home") {
    event.preventDefault();
    shell.resetRegionSize(props.region);
    return;
  }
  const delta = keyboardDelta(props.region, event.key);
  if (delta === 0) return;
  event.preventDefault();
  shell.adjustRegionSize(props.region, event.shiftKey ? delta * 4 : delta);
}

function keyboardDelta(region: ShellRegion, key: string): number {
  const step = 8;
  if (region === "navigation") {
    if (key === "ArrowRight") return step;
    if (key === "ArrowLeft") return -step;
  } else if (region === "inspector") {
    if (key === "ArrowLeft") return step;
    if (key === "ArrowRight") return -step;
  } else if (region === "toolbar") {
    if (key === "ArrowDown") return step;
    if (key === "ArrowUp") return -step;
  } else {
    if (key === "ArrowUp") return step;
    if (key === "ArrowDown") return -step;
  }
  return 0;
}
</script>

<template>
  <button
    class="shell-region-resizer"
    :class="`shell-region-resizer--${region}`"
    type="button"
    role="separator"
    :aria-label="label"
    :aria-orientation="horizontal ? 'horizontal' : 'vertical'"
    :aria-valuemin="limit.min"
    :aria-valuemax="limit.max"
    :aria-valuenow="value"
    :title="`${label}；双击恢复默认尺寸`"
    data-tooltip-disabled="true"
    @pointerdown="shell.beginRegionResize(region, $event)"
    @dblclick="shell.resetRegionSize(region)"
    @keydown="onKeydown"
  />
</template>
