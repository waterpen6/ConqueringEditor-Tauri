<script setup lang="ts">
import { init, type ECharts } from "echarts/core";
import type { EChartsOption } from "echarts";
import {
  nextTick,
  onActivated,
  onBeforeUnmount,
  onDeactivated,
  onMounted,
  ref,
  watch
} from "vue";
import { useResourcePolicyStore } from "../stores/resource-policy";
import { ensureEChartFeatures, type EChartFeature } from "./echarts-features";

const props = withDefaults(defineProps<{
  option: EChartsOption;
  accessibleLabel: string;
  features: readonly EChartFeature[];
  height?: number;
  fill?: boolean;
}>(), {
  height: 320,
  fill: false
});

const chartHost = ref<HTMLDivElement | null>(null);
const resourcePolicy = useResourcePolicyStore();
let chart: ECharts | undefined;
let resizeObserver: ResizeObserver | undefined;
let hiddenReleaseTimer: number | null = null;
let active = true;
let setupVersion = 0;

onMounted(() => {
  void ensureChart();
});

onActivated(() => {
  active = true;
  cancelHiddenRelease();
  void ensureChart();
});

onDeactivated(() => {
  active = false;
  scheduleHiddenRelease();
});

watch(
  () => props.option,
  () => void nextTick(render),
);

watch(
  () => props.features.join(","),
  () => {
    disposeChart();
    void ensureChart();
  }
);

onBeforeUnmount(() => {
  active = false;
  cancelHiddenRelease();
  disposeChart();
});

watch(
  () => [
    resourcePolicy.mode,
    resourcePolicy.memoryPressureActive,
    resourcePolicy.releaseEpoch
  ] as const,
  () => {
    if (!active) scheduleHiddenRelease();
  }
);

function scheduleHiddenRelease(): void {
  cancelHiddenRelease();
  const delay = resourcePolicy.hiddenResourceReleaseDelayMs;
  if (delay === 0) {
    disposeChart();
    return;
  }
  hiddenReleaseTimer = window.setTimeout(() => {
    hiddenReleaseTimer = null;
    if (!active) disposeChart();
  }, delay);
}

function cancelHiddenRelease(): void {
  if (hiddenReleaseTimer === null) return;
  window.clearTimeout(hiddenReleaseTimer);
  hiddenReleaseTimer = null;
}

async function ensureChart(): Promise<void> {
  if (!active || chart || !chartHost.value) return;
  const version = ++setupVersion;
  try {
    await ensureEChartFeatures(props.features);
  } catch (error) {
    console.error("Unable to load the requested ECharts features", error);
    return;
  }
  if (version !== setupVersion || !active || chart || !chartHost.value) return;
  chart = init(chartHost.value, undefined, { renderer: "canvas" });
  render();
  resizeObserver = new ResizeObserver(() => chart?.resize());
  resizeObserver.observe(chartHost.value);
}

function disposeChart(): void {
  setupVersion += 1;
  resizeObserver?.disconnect();
  resizeObserver = undefined;
  chart?.dispose();
  chart = undefined;
}

function render(): void {
  chart?.setOption(props.option, { notMerge: true, lazyUpdate: true });
}
</script>

<template>
  <div
    class="simulation-echart"
    :class="{ 'simulation-echart--fill': fill }"
    role="img"
    :aria-label="accessibleLabel"
    :style="fill ? undefined : { height: `${height}px` }"
  >
    <div ref="chartHost" aria-hidden="true" />
  </div>
</template>
