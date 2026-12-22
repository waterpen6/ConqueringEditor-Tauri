<script setup lang="ts">
import { Activity, Cpu, Gauge, HardDrive, MemoryStick, TriangleAlert } from "@lucide/vue";
import { computed } from "vue";
import { useLocaleStore } from "../../stores/locale";
import { usePerformanceTelemetryStore } from "../../stores/performance-telemetry";
import { useShellStore } from "../../stores/shell";
import { useSystemResourcesStore } from "../../stores/system-resources";
import { useWorkspaceStore } from "../../stores/workspace";

const telemetry = usePerformanceTelemetryStore();
const resources = useSystemResourcesStore();
const shell = useShellStore();
const workspace = useWorkspaceStore();
const locale = useLocaleStore();

const snapshot = computed(() => resources.snapshot);
const cpuPercent = computed(() => clampPercent(snapshot.value?.processCpuPercent));
const memoryPercent = computed(() => percentage(
  snapshot.value?.systemMemoryUsedBytes,
  snapshot.value?.systemMemoryTotalBytes
));
const p95Label = computed(() => {
  const p95 = telemetry.latestWindow?.p95Ms;
  return p95 === undefined
    ? locale.t("performance.value.none")
    : `${formatNumber(p95, 1)} ms`;
});
const resourceLabel = computed(() => {
  if (!snapshot.value) return locale.t("performance.resources.collecting");
  return locale.t("performance.resources.status-detail", {
    cpu: formatNumber(cpuPercent.value, 1),
    processPhysicalMemory: formatBytes(snapshot.value.processPhysicalMemoryBytes),
    workingSet: formatBytes(snapshot.value.processWorkingSetBytes),
    systemMemoryUsed: formatBytes(snapshot.value.systemMemoryUsedBytes),
    systemMemoryTotal: formatBytes(snapshot.value.systemMemoryTotalBytes),
    projectSize: formatBytes(snapshot.value.projectDirectoryPhysicalBytes),
    p95: p95Label.value
  });
});

function openDiagnostics(): void {
  if (
    workspace.mapResourceDialogMode
    && (workspace.busyAction || workspace.backgroundOperationActive)
  ) return;
  shell.closeCommandPalette();
  shell.closeGlobalSearch();
  shell.closeTransientPanels();
  workspace.closeMapResourceDialog();
  telemetry.openOverlay();
}

function formatNumber(value: number, maximumFractionDigits = 0): string {
  return new Intl.NumberFormat(locale.locale, { maximumFractionDigits }).format(value);
}

function formatBytes(value: number | null | undefined): string {
  if (value === null || value === undefined || !Number.isFinite(value) || value < 0) {
    return locale.t("performance.value.none");
  }
  const units = ["B", "KB", "MB", "GB", "TB"];
  let scaled = value;
  let unitIndex = 0;
  while (scaled >= 1024 && unitIndex < units.length - 1) {
    scaled /= 1024;
    unitIndex += 1;
  }
  const digits = scaled >= 100 || unitIndex === 0 ? 0 : scaled >= 10 ? 1 : 2;
  return `${formatNumber(scaled, digits)} ${units[unitIndex]}`;
}

function percentage(value: number | undefined, total: number | undefined): number {
  if (value === undefined || total === undefined || total <= 0) return 0;
  return clampPercent(value / total * 100);
}

function clampPercent(value: number | undefined): number {
  if (value === undefined || !Number.isFinite(value)) return 0;
  return Math.min(100, Math.max(0, value));
}
</script>

<template>
  <button
    class="status-item status-item--performance"
    :class="{
      'is-reduced': shell.autoReduceTransparency,
      'is-unavailable': !telemetry.supported && !resources.available
    }"
    type="button"
    :disabled="Boolean(
      workspace.mapResourceDialogMode
      && (workspace.busyAction || workspace.backgroundOperationActive)
    )"
    :aria-label="resourceLabel"
    :aria-pressed="telemetry.overlayOpen"
    :title="resourceLabel"
    @click="openDiagnostics"
  >
    <span class="performance-resource-metric performance-resource-metric--cpu">
      <Cpu :size="15" aria-hidden="true" />
      <span class="performance-resource-copy">
        <small>CPU</small>
        <strong>{{ snapshot ? `${formatNumber(cpuPercent, 1)}%` : locale.t("performance.value.none") }}</strong>
      </span>
      <span class="performance-resource-meter" aria-hidden="true">
        <span :style="{ width: `${cpuPercent}%` }" />
      </span>
    </span>

    <span class="performance-resource-metric performance-resource-metric--memory">
      <MemoryStick :size="15" aria-hidden="true" />
      <span class="performance-resource-copy">
        <small>{{ locale.t("performance.resources.memory-short") }}</small>
        <strong>{{ formatBytes(snapshot?.processPhysicalMemoryBytes) }}</strong>
      </span>
      <span class="performance-resource-meter" aria-hidden="true">
        <span :style="{ width: `${memoryPercent}%` }" />
      </span>
    </span>

    <span class="performance-resource-metric performance-resource-metric--disk">
      <HardDrive :size="15" aria-hidden="true" />
      <span class="performance-resource-copy">
        <small>
          {{ locale.t("performance.resources.disk-short") }}
        </small>
        <strong>{{ formatBytes(snapshot?.projectDirectoryPhysicalBytes) }}</strong>
      </span>
    </span>

    <span class="performance-resource-metric performance-resource-metric--frame">
      <TriangleAlert v-if="!telemetry.supported" :size="15" aria-hidden="true" />
      <Gauge v-else-if="shell.autoReduceTransparency" :size="15" aria-hidden="true" />
      <Activity v-else :size="15" aria-hidden="true" />
      <span class="performance-resource-copy">
        <small>P95</small>
        <strong>{{ p95Label }}</strong>
      </span>
    </span>
  </button>
</template>
