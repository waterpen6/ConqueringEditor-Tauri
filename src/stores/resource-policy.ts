import { computed, ref } from "vue";
import { defineStore } from "pinia";
import {
  CUSTOM_MEMORY_LIMIT_STEP_BYTES,
  DEFAULT_CUSTOM_MEMORY_LIMIT_BYTES,
  MIN_CUSTOM_MEMORY_LIMIT_BYTES,
  clampCustomMemoryLimit,
  hiddenResourceReleaseDelayMs as resolveHiddenResourceReleaseDelayMs,
  isResourceMode,
  nextMemoryPressureState,
  nextSystemMemoryPressureState,
  mapTextureCacheBudgetBytes,
  performanceMemoryLimitBytes,
  resourceSampleIntervalMs,
  type ResourceMode
} from "../performance/resource-policy-model";
import type { SystemResourceSnapshot } from "../types/contracts";

const STORAGE_KEY = "conquering-editor.resource-policy.v1";
const STORAGE_VERSION = 3;
const VERSION_1_DEFAULT_CUSTOM_MEMORY_LIMIT_BYTES = 1_536 * 1024 * 1024;
const VERSION_2_DEFAULT_CUSTOM_MEMORY_LIMIT_BYTES = 768 * 1024 * 1024;
const RELEASE_COOLDOWN_MS = 15_000;

type ResourceReleaseReason = "mode-change" | "memory-limit";
type ModulePreloadStatus = "idle" | "running" | "ready" | "partial";

interface StoredResourcePolicy {
  readonly version: number;
  readonly mode: ResourceMode;
  readonly customMemoryLimitBytes: number;
}

export const useResourcePolicyStore = defineStore("resource-policy", () => {
  const stored = readStoredPolicy();
  const mode = ref<ResourceMode>(stored.mode);
  const customMemoryLimitBytes = ref(stored.customMemoryLimitBytes);
  const processPhysicalMemoryBytes = ref(0);
  const systemMemoryTotalBytes = ref(0);
  const systemMemoryAvailableBytes = ref<number | null>(null);
  const memoryPressureActive = ref(false);
  const releaseEpoch = ref(0);
  const releaseCount = ref(0);
  const lastReleaseReason = ref<ResourceReleaseReason | null>(null);
  const modulePreloadStatus = ref<ModulePreloadStatus>("idle");
  const modulePreloadCompleted = ref(0);
  const modulePreloadTotal = ref(0);
  const modulePreloadFailures = ref(0);
  let lastReleaseAt = Number.NEGATIVE_INFINITY;

  const minimumCustomMemoryLimitBytes = computed(() =>
    systemMemoryTotalBytes.value > 0
      ? Math.min(MIN_CUSTOM_MEMORY_LIMIT_BYTES, systemMemoryTotalBytes.value)
      : MIN_CUSTOM_MEMORY_LIMIT_BYTES
  );
  const maximumCustomMemoryLimitBytes = computed(() =>
    systemMemoryTotalBytes.value > 0 ? systemMemoryTotalBytes.value : 0
  );
  const effectiveMemoryLimitBytes = computed(() =>
    mode.value === "custom" ? customMemoryLimitBytes.value
      : mode.value === "performance" ? performanceMemoryLimitBytes(
        systemMemoryTotalBytes.value,
        systemMemoryAvailableBytes.value
      ) : null
  );
  const performanceTextureBudgetBytes = computed(() =>
    mapTextureCacheBudgetBytes(systemMemoryTotalBytes.value, systemMemoryAvailableBytes.value)
  );
  const memoryUsageRatio = computed(() => {
    const limit = effectiveMemoryLimitBytes.value;
    if (!limit || processPhysicalMemoryBytes.value <= 0) return 0;
    return Math.max(0, processPhysicalMemoryBytes.value / limit);
  });
  const hiddenResourceReleaseDelayMs = computed(() =>
    resolveHiddenResourceReleaseDelayMs(mode.value, memoryPressureActive.value)
  );
  const systemResourceSampleIntervalMs = computed(() =>
    resourceSampleIntervalMs(mode.value, memoryPressureActive.value)
  );

  function setMode(nextMode: ResourceMode): void {
    if (mode.value === nextMode) return;
    mode.value = nextMode;
    memoryPressureActive.value = false;
    persist();
    if (nextMode === "economy") requestRelease("mode-change", Date.now(), true);
    if (nextMode !== "economy") evaluateMemoryPressure(Date.now());
  }

  function setCustomMemoryLimit(nextBytes: number): void {
    const normalized = clampCustomMemoryLimit(nextBytes, systemMemoryTotalBytes.value);
    if (normalized === customMemoryLimitBytes.value) return;
    customMemoryLimitBytes.value = normalized;
    persist();
    if (mode.value === "custom") evaluateMemoryPressure(Date.now());
  }

  function observeSystemResources(snapshot: SystemResourceSnapshot): void {
    processPhysicalMemoryBytes.value = validBytes(snapshot.processPhysicalMemoryBytes)
      ? snapshot.processPhysicalMemoryBytes
      : 0;
    systemMemoryTotalBytes.value = validBytes(snapshot.systemMemoryTotalBytes)
      ? snapshot.systemMemoryTotalBytes
      : 0;
    systemMemoryAvailableBytes.value = systemMemoryTotalBytes.value > 0
      && Number.isSafeInteger(snapshot.systemMemoryUsedBytes)
      && snapshot.systemMemoryUsedBytes >= 0
      && snapshot.systemMemoryUsedBytes <= systemMemoryTotalBytes.value
      ? systemMemoryTotalBytes.value - snapshot.systemMemoryUsedBytes
      : null;
    if (systemMemoryTotalBytes.value > 0) {
      const normalized = clampCustomMemoryLimit(
        customMemoryLimitBytes.value,
        systemMemoryTotalBytes.value
      );
      if (normalized !== customMemoryLimitBytes.value) {
        customMemoryLimitBytes.value = normalized;
        persist();
      }
    }
    evaluateMemoryPressure(Date.now());
  }

  function evaluateMemoryPressure(now: number): void {
    const next = nextMemoryPressureState(
      memoryPressureActive.value,
      mode.value,
      processPhysicalMemoryBytes.value,
      effectiveMemoryLimitBytes.value ?? customMemoryLimitBytes.value
    ) || (mode.value !== "economy" && nextSystemMemoryPressureState(
      memoryPressureActive.value,
      systemMemoryTotalBytes.value,
      systemMemoryAvailableBytes.value
    ));
    memoryPressureActive.value = next;
    if (next) requestRelease("memory-limit", now);
  }

  function requestRelease(
    reason: ResourceReleaseReason,
    now: number,
    bypassCooldown = false
  ): void {
    if (!bypassCooldown && now - lastReleaseAt < RELEASE_COOLDOWN_MS) return;
    lastReleaseAt = now;
    lastReleaseReason.value = reason;
    releaseCount.value += 1;
    releaseEpoch.value += 1;
  }

  function beginModulePreload(total: number): void {
    modulePreloadStatus.value = "running";
    modulePreloadCompleted.value = 0;
    modulePreloadTotal.value = Math.max(0, Math.floor(total));
    modulePreloadFailures.value = 0;
  }

  function advanceModulePreload(succeeded: boolean): void {
    modulePreloadCompleted.value = Math.min(
      modulePreloadTotal.value,
      modulePreloadCompleted.value + 1
    );
    if (!succeeded) modulePreloadFailures.value += 1;
  }

  function finishModulePreload(): void {
    modulePreloadStatus.value = modulePreloadFailures.value > 0 ? "partial" : "ready";
  }

  function cancelModulePreload(): void {
    if (modulePreloadStatus.value === "running") modulePreloadStatus.value = "idle";
  }

  function persist(): void {
    if (typeof localStorage === "undefined") return;
    const value: StoredResourcePolicy = {
      version: STORAGE_VERSION,
      mode: mode.value,
      customMemoryLimitBytes: customMemoryLimitBytes.value
    };
    try {
      localStorage.setItem(STORAGE_KEY, JSON.stringify(value));
    } catch {
      
    }
  }

  return {
    mode,
    customMemoryLimitBytes,
    processPhysicalMemoryBytes,
    systemMemoryTotalBytes,
    systemMemoryAvailableBytes,
    performanceTextureBudgetBytes,
    memoryPressureActive,
    releaseEpoch,
    releaseCount,
    lastReleaseReason,
    modulePreloadStatus,
    modulePreloadCompleted,
    modulePreloadTotal,
    modulePreloadFailures,
    minimumCustomMemoryLimitBytes,
    maximumCustomMemoryLimitBytes,
    memoryLimitStepBytes: CUSTOM_MEMORY_LIMIT_STEP_BYTES,
    effectiveMemoryLimitBytes,
    memoryUsageRatio,
    hiddenResourceReleaseDelayMs,
    systemResourceSampleIntervalMs,
    setMode,
    setCustomMemoryLimit,
    observeSystemResources,
    beginModulePreload,
    advanceModulePreload,
    finishModulePreload,
    cancelModulePreload
  };
});

function readStoredPolicy(): StoredResourcePolicy {
  const fallback: StoredResourcePolicy = {
    version: STORAGE_VERSION,
    mode: "performance",
    customMemoryLimitBytes: DEFAULT_CUSTOM_MEMORY_LIMIT_BYTES
  };
  if (typeof localStorage === "undefined") return fallback;
  try {
    const parsed = JSON.parse(localStorage.getItem(STORAGE_KEY) ?? "null") as Partial<StoredResourcePolicy> | null;
    if (
      !parsed
      || (parsed.version !== 1 && parsed.version !== 2 && parsed.version !== STORAGE_VERSION)
      || !isResourceMode(parsed.mode)
    ) return fallback;
    const storedLimit = Number(parsed.customMemoryLimitBytes);
    return {
      version: STORAGE_VERSION,
      mode: parsed.mode,
      customMemoryLimitBytes: (
        (parsed.version === 1 && storedLimit === VERSION_1_DEFAULT_CUSTOM_MEMORY_LIMIT_BYTES)
        || (parsed.version === 2 && storedLimit === VERSION_2_DEFAULT_CUSTOM_MEMORY_LIMIT_BYTES)
      )
        ? DEFAULT_CUSTOM_MEMORY_LIMIT_BYTES
        : clampCustomMemoryLimit(storedLimit, 0)
    };
  } catch {
    return fallback;
  }
}

function validBytes(value: number): boolean {
  return Number.isSafeInteger(value) && value > 0;
}
