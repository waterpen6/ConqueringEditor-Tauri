<script setup lang="ts">
import { onBeforeUnmount, onMounted, watch } from "vue";
import {
  configureManagedImagePreviewCache,
  releaseManagedImagePreviewCache
} from "../../composables/use-managed-image-preview";
import {
  clearPreloadedModuleSurfaces,
  preloadModuleSurface,
  type ModuleSurfaceKind
} from "../../composables/use-module-surface";
import { editorModuleRegistry } from "../../modules";
import {
  createBrowserFramePressureRuntime,
  FramePressureMonitor,
  supportsFramePressureMonitoring
} from "../../performance/frame-pressure-monitor";
import { usePerformanceTelemetryStore } from "../../stores/performance-telemetry";
import { useResourcePolicyStore } from "../../stores/resource-policy";
import { useShellStore } from "../../stores/shell";
import { useSystemResourcesStore } from "../../stores/system-resources";
import { useWorkspaceStore } from "../../stores/workspace";

const shell = useShellStore();
const telemetry = usePerformanceTelemetryStore();
const resourcePolicy = useResourcePolicyStore();
const systemResources = useSystemResourcesStore();
const workspace = useWorkspaceStore();
let monitor: FramePressureMonitor | null = null;
let resourceTimer: number | null = null;
let resourceMonitoringActive = false;
let preloadSequence = 0;
let preloadedRegistryRevision = -1;
let preloadedModuleId = "";
const cleanupWatches: Array<() => void> = [];
const MAX_PREDICTIVE_WORKSPACE_PRELOADS = 2;

onMounted(() => {
  const supported = supportsFramePressureMonitoring();
  telemetry.initializeRuntime({ supported, monitoring: false });
  startResourceMonitoring();
  if (supported) {
    try {
      monitor = createMonitor();
    } catch (error) {
      telemetry.reportObserverError("startup", error);
    }
  }

  cleanupWatches.push(
    watch(
      () => telemetry.monitoringRequested,
      (requested) => {
        if (requested) startMonitoring();
        else stopMonitoring();
      },
      { immediate: true }
    ),
    watch(
      () => systemResources.snapshot,
      (snapshot) => {
        if (snapshot) resourcePolicy.observeSystemResources(snapshot);
      },
      { immediate: true }
    ),
    watch(
      () => [resourcePolicy.mode, resourcePolicy.memoryPressureActive] as const,
      () => {
        syncManagedPreviewCache();
        if (resourcePolicy.mode === "performance" && !resourcePolicy.memoryPressureActive) void preloadModuleSurfaces();
        else cancelModulePreload();
      },
      { immediate: true }
    ),
    watch(
      () => resourcePolicy.releaseEpoch,
      () => {
        releaseManagedImagePreviewCache();
        clearPreloadedModuleSurfaces();
      }
    ),
    watch(
      () => resourcePolicy.systemResourceSampleIntervalMs,
      () => scheduleResourcePoll()
    ),
    watch(
      () => workspace.summary?.rootPath ?? "",
      () => scheduleResourcePoll(0)
    ),
    watch(
      () => editorModuleRegistry.revision.value,
      () => {
        if (resourcePolicy.mode === "performance") void preloadModuleSurfaces();
      }
    ),
    watch(
      () => shell.activeModuleId,
      () => {
        if (resourcePolicy.mode === "performance") void preloadModuleSurfaces();
      }
    )
  );
});

onBeforeUnmount(() => {
  for (const cleanup of cleanupWatches.splice(0)) cleanup();
  cancelModulePreload();
  stopResourceMonitoring();
  try {
    monitor?.stop();
  } catch (error) {
    telemetry.reportObserverError("stop", error);
  } finally {
    monitor = null;
  }
  shell.setAutoReduceTransparency(false);
  telemetry.resetRuntime();
});

function startResourceMonitoring(): void {
  if (resourceMonitoringActive) return;
  resourceMonitoringActive = true;
  void pollSystemResources();
  document.addEventListener("visibilitychange", onVisibilityChange);
}

function startMonitoring(): void {
  if (!monitor || telemetry.monitoring) return;
  try {
    monitor.start();
    telemetry.initializeRuntime({ supported: true, monitoring: true });
  } catch (error) {
    telemetry.initializeRuntime({ supported: true, monitoring: false });
    telemetry.reportObserverError("startup", error);
  }
}

function stopMonitoring(): void {
  try {
    monitor?.stop();
  } catch (error) {
    telemetry.reportObserverError("stop", error);
  }
  if (telemetry.supported) telemetry.initializeRuntime({ supported: true, monitoring: false });
  shell.setAutoReduceTransparency(false);
}

function createMonitor(): FramePressureMonitor {
  return new FramePressureMonitor(
    createBrowserFramePressureRuntime(),
    (reduced) => {
      shell.setAutoReduceTransparency(reduced);
      telemetry.markAutoReduction(reduced);
    },
    undefined,
    {
      onSample: ({ timestamp, durationMs }) => telemetry.recordFrame(timestamp, durationMs),
      onWindow: (observation) => telemetry.publishWindow(observation),
      onVisibilityChange: (visible) => {
        if (!visible) telemetry.invalidateCapture("visibility-hidden");
      },
      onSuspendedFrame: ({ timestamp }) =>
        telemetry.invalidateCapture("suspended-frame", timestamp),
      onError: (phase, error) => telemetry.reportObserverError(phase, error)
    }
  );
}

function stopResourceMonitoring(): void {
  resourceMonitoringActive = false;
  if (resourceTimer !== null) window.clearTimeout(resourceTimer);
  resourceTimer = null;
  document.removeEventListener("visibilitychange", onVisibilityChange);
  systemResources.reset();
}

function scheduleResourcePoll(delay = resourcePolicy.systemResourceSampleIntervalMs): void {
  if (!resourceMonitoringActive) return;
  if (resourceTimer !== null) window.clearTimeout(resourceTimer);
  resourceTimer = window.setTimeout(() => {
    resourceTimer = null;
    void pollSystemResources();
  }, delay);
}

async function pollSystemResources(): Promise<void> {
  if (!resourceMonitoringActive) return;
  if (!document.hidden) {
    await systemResources.refresh(workspace.summary?.rootPath ?? "");
  }
  scheduleResourcePoll();
}

function onVisibilityChange(): void {
  if (document.hidden) return;
  scheduleResourcePoll(0);
}

function syncManagedPreviewCache(): void {
  const enabled = resourcePolicy.mode !== "economy" && !resourcePolicy.memoryPressureActive;
  configureManagedImagePreviewCache(enabled);
}

function cancelModulePreload(): void {
  preloadSequence += 1;
  preloadedRegistryRevision = -1;
  preloadedModuleId = "";
  resourcePolicy.cancelModulePreload();
  clearPreloadedModuleSurfaces();
}

async function preloadModuleSurfaces(): Promise<void> {
  const registryRevision = editorModuleRegistry.revision.value;
  const activeModuleId = shell.activeModuleId;
  if (
    resourcePolicy.mode !== "performance"
    || resourcePolicy.memoryPressureActive
    || (
      preloadedRegistryRevision === registryRevision
      && preloadedModuleId === activeModuleId
    )
  ) return;

  const sequence = ++preloadSequence;
  clearPreloadedModuleSurfaces();
  const targets = moduleSurfacePreloadTargets();
  resourcePolicy.beginModulePreload(targets.length);
  let failures = 0;
  for (const target of targets) {
    await waitForIdle();
    if (sequence !== preloadSequence || resourcePolicy.mode !== "performance" || resourcePolicy.memoryPressureActive) return;
    let succeeded = true;
    try {
      succeeded = await preloadModuleSurface(
        target.moduleId,
        target.kind,
        () => sequence === preloadSequence && resourcePolicy.mode === "performance" && !resourcePolicy.memoryPressureActive
      );
      if (!succeeded) failures += 1;
    } catch {
      succeeded = false;
      failures += 1;
    }
    if (sequence !== preloadSequence || resourcePolicy.mode !== "performance") return;
    resourcePolicy.advanceModulePreload(succeeded);
  }
  if (sequence !== preloadSequence || resourcePolicy.mode !== "performance") return;
  resourcePolicy.finishModulePreload();
  if (failures === 0) {
    preloadedRegistryRevision = registryRevision;
    preloadedModuleId = activeModuleId;
  }
}

function moduleSurfacePreloadTargets(): Array<{
  readonly moduleId: string;
  readonly kind: ModuleSurfaceKind;
}> {
  const targets: Array<{ moduleId: string; kind: ModuleSurfaceKind }> = [];
  const contributions = editorModuleRegistry.list();
  const activeModuleId = shell.activeModuleId;
  const activeContribution = editorModuleRegistry.get(activeModuleId);
  if (activeContribution?.inspector) {
    targets.push({ moduleId: activeModuleId, kind: "inspector" });
  }

  const workspaces = contributions.filter((contribution) => contribution.workspace);
  const activeIndex = workspaces.findIndex((contribution) => contribution.id === activeModuleId);
  const maximum = Math.min(
    MAX_PREDICTIVE_WORKSPACE_PRELOADS,
    activeIndex >= 0 ? Math.max(0, workspaces.length - 1) : workspaces.length
  );
  const startIndex = activeIndex >= 0 ? activeIndex + 1 : 0;
  let selectedWorkspaces = 0;
  for (
    let offset = 0;
    offset < workspaces.length && selectedWorkspaces < maximum;
    offset += 1
  ) {
    const contribution = workspaces[(startIndex + offset) % workspaces.length];
    if (!contribution || contribution.id === activeModuleId) continue;
    targets.push({ moduleId: contribution.id, kind: "workspace" });
    selectedWorkspaces += 1;
  }
  return targets;
}

function waitForIdle(): Promise<void> {
  return new Promise((resolve) => {
    if (typeof window.requestIdleCallback === "function") {
      window.requestIdleCallback(() => resolve(), { timeout: 750 });
      return;
    }
    window.setTimeout(resolve, 0);
  });
}
</script>

<template>
  <span class="visually-hidden" aria-hidden="true" />
</template>
