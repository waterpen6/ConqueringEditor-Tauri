import { computed, ref, shallowRef } from "vue";
import { defineStore } from "pinia";
import type { FrameWindowObservation } from "../performance/frame-pressure-monitor";

export const PERFORMANCE_CAPTURE_WARMUP_MS = 10_000;
export const PERFORMANCE_CAPTURE_DURATION_MS = 60_000;
export const PERFORMANCE_TARGET_P95_MS = 16.7;
const PERFORMANCE_LONG_FRAME_MS = 100;
const MAX_CAPTURE_SAMPLES = 60_000;

export type PerformanceCaptureStatus =
  | "idle"
  | "warming"
  | "measuring"
  | "complete"
  | "invalid";

export type PerformanceCaptureInvalidReason =
  | "visibility-hidden"
  | "suspended-frame"
  | "observer-error";

export interface PerformanceCaptureContext {
  readonly activeModuleId: string;
  readonly projectRevision: number | null;
  readonly viewportZoom: number;
  readonly visibleChunkCount: number;
  readonly viewportWidth: number;
  readonly viewportHeight: number;
  readonly devicePixelRatio: number;
  readonly userReducedTransparency: boolean;
  readonly autoReducedTransparency: boolean;
}

export interface PerformanceFrameMetrics {
  readonly sampleCount: number;
  readonly averageMs: number;
  readonly p95Ms: number;
  readonly maximumMs: number;
  readonly estimatedFps: number;
  readonly framesOverBudget: number;
  readonly framesOverBudgetPercent: number;
  readonly longFrames: number;
}

export interface PerformanceCaptureReport {
  readonly schemaVersion: "performance-capture/v1";
  readonly captureId: string;
  readonly startedAtUnixMs: number;
  readonly completedAtUnixMs: number;
  readonly warmupDurationMs: number;
  readonly requiredMeasurementDurationMs: number;
  readonly capturedMeasurementDurationMs: number;
  readonly targetP95Ms: number;
  readonly valid: boolean;
  readonly passed: boolean;
  readonly invalidReason?: PerformanceCaptureInvalidReason;
  readonly autoReductionOccurred: boolean;
  readonly context: PerformanceCaptureContext;
  readonly metrics: PerformanceFrameMetrics | null;
}

interface ActiveCapture {
  readonly captureId: string;
  readonly startedAtUnixMs: number;
  readonly startedAtFrameTimestamp: number;
  readonly warmupEndsAtFrameTimestamp: number;
  readonly context: PerformanceCaptureContext;
  measurementStartedAtFrameTimestamp: number | null;
  measurementEndsAtFrameTimestamp: number | null;
  autoReductionOccurred: boolean;
}

export const usePerformanceTelemetryStore = defineStore("performance-telemetry", () => {
  const supported = ref(false);
  const monitoring = ref(false);
  const monitoringDemand = ref(0);
  const overlayOpen = ref(false);
  const latestWindow = shallowRef<Readonly<FrameWindowObservation> | null>(null);
  const captureStatus = ref<PerformanceCaptureStatus>("idle");
  const captureProgress = ref(0);
  const latestReport = shallowRef<Readonly<PerformanceCaptureReport> | null>(null);
  const runtimeError = ref("");
  const captureSamples: number[] = [];
  let activeCapture: ActiveCapture | null = null;
  let captureSequence = 0;

  const captureActive = computed(
    () => captureStatus.value === "warming" || captureStatus.value === "measuring"
  );
  const monitoringRequested = computed(() => monitoringDemand.value > 0);

  function requestMonitoring(): void {
    monitoringDemand.value += 1;
  }

  function releaseMonitoring(): void {
    monitoringDemand.value = Math.max(0, monitoringDemand.value - 1);
  }

  function initializeRuntime(value: { supported: boolean; monitoring: boolean }): void {
    supported.value = value.supported;
    monitoring.value = value.monitoring;
    runtimeError.value = "";
  }

  function publishWindow(observation: FrameWindowObservation): void {
    latestWindow.value = Object.freeze({ ...observation });
  }

  function recordFrame(timestamp: number, durationMs: number): void {
    const capture = activeCapture;
    if (!capture || !Number.isFinite(timestamp) || !Number.isFinite(durationMs) || durationMs <= 0) {
      return;
    }

    if (captureStatus.value === "warming") {
      const elapsed = timestamp - capture.startedAtFrameTimestamp;
      captureProgress.value = clampUnit(elapsed / PERFORMANCE_CAPTURE_WARMUP_MS);
      if (timestamp < capture.warmupEndsAtFrameTimestamp) return;

      capture.measurementStartedAtFrameTimestamp = timestamp;
      capture.measurementEndsAtFrameTimestamp = timestamp + PERFORMANCE_CAPTURE_DURATION_MS;
      captureSamples.length = 0;
      captureStatus.value = "measuring";
      captureProgress.value = 0;
      return;
    }

    if (
      captureStatus.value !== "measuring"
      || capture.measurementStartedAtFrameTimestamp === null
      || capture.measurementEndsAtFrameTimestamp === null
    ) {
      return;
    }

    if (timestamp <= capture.measurementEndsAtFrameTimestamp) {
      if (captureSamples.length >= MAX_CAPTURE_SAMPLES) {
        invalidateCapture("observer-error", timestamp);
        runtimeError.value = "performance.runtime.error.sample-limit";
        return;
      }
      captureSamples.push(durationMs);
    }

    const measurementElapsed = timestamp - capture.measurementStartedAtFrameTimestamp;
    captureProgress.value = clampUnit(measurementElapsed / PERFORMANCE_CAPTURE_DURATION_MS);
    if (timestamp >= capture.measurementEndsAtFrameTimestamp) finalizeCapture(timestamp);
  }

  function startCapture(context: PerformanceCaptureContext, frameTimestamp: number): boolean {
    if (!supported.value || !monitoring.value || captureActive.value) return false;
    if (!Number.isFinite(frameTimestamp)) return false;

    const normalizedContext = freezeContext(context);
    captureSequence = captureSequence >= Number.MAX_SAFE_INTEGER ? 1 : captureSequence + 1;
    const startedAtUnixMs = Date.now();
    activeCapture = {
      captureId: `${startedAtUnixMs}-${captureSequence}`,
      startedAtUnixMs,
      startedAtFrameTimestamp: frameTimestamp,
      warmupEndsAtFrameTimestamp: frameTimestamp + PERFORMANCE_CAPTURE_WARMUP_MS,
      context: normalizedContext,
      measurementStartedAtFrameTimestamp: null,
      measurementEndsAtFrameTimestamp: null,
      autoReductionOccurred: normalizedContext.autoReducedTransparency
    };
    captureSamples.length = 0;
    latestReport.value = null;
    runtimeError.value = "";
    captureStatus.value = "warming";
    captureProgress.value = 0;
    return true;
  }

  function cancelCapture(): void {
    if (!captureActive.value) return;
    clearCapture("idle");
  }

  function invalidateCapture(
    reason: PerformanceCaptureInvalidReason,
    frameTimestamp = currentFrameTimestamp()
  ): void {
    const capture = activeCapture;
    if (!capture || !captureActive.value) return;
    latestReport.value = createReport(capture, frameTimestamp, false, reason);
    clearCapture("invalid", false);
  }

  function markAutoReduction(reduced: boolean): void {
    if (reduced && activeCapture) activeCapture.autoReductionOccurred = true;
  }

  function reportObserverError(_phase: string, _error: unknown): void {
    runtimeError.value = "performance.runtime.error.observer";
    invalidateCapture("observer-error");
  }

  function openOverlay(): void {
    overlayOpen.value = true;
  }

  function closeOverlay(): void {
    overlayOpen.value = false;
  }

  function toggleOverlay(): void {
    overlayOpen.value = !overlayOpen.value;
  }

  function resetRuntime(): void {
    monitoringDemand.value = 0;
    supported.value = false;
    monitoring.value = false;
    overlayOpen.value = false;
    latestWindow.value = null;
    latestReport.value = null;
    runtimeError.value = "";
    clearCapture("idle");
  }

  function finalizeCapture(frameTimestamp: number): void {
    const capture = activeCapture;
    if (!capture) return;
    latestReport.value = createReport(capture, frameTimestamp, true);
    clearCapture("complete", false);
  }

  function createReport(
    capture: ActiveCapture,
    completedAtFrameTimestamp: number,
    valid: boolean,
    invalidReason?: PerformanceCaptureInvalidReason
  ): Readonly<PerformanceCaptureReport> {
    const measurementStartedAt = capture.measurementStartedAtFrameTimestamp;
    const capturedMeasurementDurationMs = measurementStartedAt === null
      ? 0
      : Math.max(0, completedAtFrameTimestamp - measurementStartedAt);
    const metrics = captureSamples.length > 0 ? calculateMetrics(captureSamples) : null;
    const passed = Boolean(
      valid
      && metrics
      && metrics.p95Ms <= PERFORMANCE_TARGET_P95_MS
      && metrics.longFrames === 0
      && capturedMeasurementDurationMs >= PERFORMANCE_CAPTURE_DURATION_MS
    );
    return Object.freeze({
      schemaVersion: "performance-capture/v1",
      captureId: capture.captureId,
      startedAtUnixMs: capture.startedAtUnixMs,
      completedAtUnixMs: Date.now(),
      warmupDurationMs: PERFORMANCE_CAPTURE_WARMUP_MS,
      requiredMeasurementDurationMs: PERFORMANCE_CAPTURE_DURATION_MS,
      capturedMeasurementDurationMs: roundMetric(capturedMeasurementDurationMs),
      targetP95Ms: PERFORMANCE_TARGET_P95_MS,
      valid,
      passed,
      ...(invalidReason ? { invalidReason } : {}),
      autoReductionOccurred: capture.autoReductionOccurred,
      context: capture.context,
      metrics
    });
  }

  function clearCapture(status: PerformanceCaptureStatus, clearReport = true): void {
    activeCapture = null;
    captureSamples.length = 0;
    captureStatus.value = status;
    captureProgress.value = 0;
    if (clearReport) latestReport.value = null;
  }

  return {
    cancelCapture,
    captureActive,
    captureProgress,
    captureStatus,
    closeOverlay,
    initializeRuntime,
    invalidateCapture,
    latestReport,
    latestWindow,
    markAutoReduction,
    monitoring,
    monitoringRequested,
    openOverlay,
    overlayOpen,
    publishWindow,
    requestMonitoring,
    releaseMonitoring,
    recordFrame,
    reportObserverError,
    resetRuntime,
    runtimeError,
    startCapture,
    supported,
    toggleOverlay
  };
});

function calculateMetrics(samples: readonly number[]): Readonly<PerformanceFrameMetrics> {
  const ordered = [...samples].sort((left, right) => left - right);
  const total = ordered.reduce((sum, duration) => sum + duration, 0);
  const average = total / ordered.length;
  const p95Index = Math.max(0, Math.ceil(ordered.length * 0.95) - 1);
  const framesOverBudget = ordered.filter(
    (duration) => duration > PERFORMANCE_TARGET_P95_MS
  ).length;
  return Object.freeze({
    sampleCount: ordered.length,
    averageMs: roundMetric(average),
    
    p95Ms: ordered[p95Index] ?? 0,
    maximumMs: ordered.at(-1) ?? 0,
    estimatedFps: roundMetric(average > 0 ? 1_000 / average : 0),
    framesOverBudget,
    framesOverBudgetPercent: roundMetric((framesOverBudget / ordered.length) * 100),
    longFrames: ordered.filter((duration) => duration > PERFORMANCE_LONG_FRAME_MS).length
  });
}

function freezeContext(context: PerformanceCaptureContext): PerformanceCaptureContext {
  return Object.freeze({
    activeModuleId: String(context.activeModuleId),
    projectRevision: typeof context.projectRevision === "number"
      && Number.isSafeInteger(context.projectRevision)
      ? context.projectRevision
      : null,
    viewportZoom: finiteOrZero(context.viewportZoom),
    visibleChunkCount: nonNegativeInteger(context.visibleChunkCount),
    viewportWidth: nonNegativeInteger(context.viewportWidth),
    viewportHeight: nonNegativeInteger(context.viewportHeight),
    devicePixelRatio: finiteOrZero(context.devicePixelRatio),
    userReducedTransparency: Boolean(context.userReducedTransparency),
    autoReducedTransparency: Boolean(context.autoReducedTransparency)
  });
}

function currentFrameTimestamp(): number {
  return typeof performance === "undefined" ? 0 : performance.now();
}

function finiteOrZero(value: number): number {
  return Number.isFinite(value) ? roundMetric(value) : 0;
}

function nonNegativeInteger(value: number): number {
  return Number.isFinite(value) ? Math.max(0, Math.floor(value)) : 0;
}

function clampUnit(value: number): number {
  return Math.max(0, Math.min(1, Number.isFinite(value) ? value : 0));
}

function roundMetric(value: number): number {
  return Math.round(value * 1_000) / 1_000;
}
