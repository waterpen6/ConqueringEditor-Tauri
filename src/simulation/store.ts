import { computed, ref, shallowRef, watch } from "vue";
import { defineStore, storeToRefs } from "pinia";
import { useMumuSettingsStore } from "../stores/mumu-settings";
import { isTauriRuntime } from "../services/tauri-client";
import { useWorkspaceStore } from "../stores/workspace";
import { useBuildEnvironmentStore } from "../stores/build-environment";
import {
  emptySimulationAnalysis,
  SimulationAnalyticsAccumulator,
  type SimulationAnalysisSnapshot
} from "./analytics";
import type {
  EngineChoicePolicy,
  SimulationAccepted,
  SimulationDeviceRuntimeState,
  SimulationEngineStatus,
  SimulationEvent,
  SimulationJobState,
  SimulationPipelineState,
  SimulationRunMonitor
} from "./contracts";
import {
  cancelSimulation as cancelSimulationCommand,
  probeSimulationEngine,
  resumeSimulation as resumeSimulationCommand,
  startSimulation as startSimulationCommand
} from "./tauri";

const MAX_RECENT_ENGINE_EVENTS = 160;
const ANALYSIS_REFRESH_MS = 750;
const ERROR_NOTICE_DURATION_MS = 5_000;
const RUN_MONITOR_RETENTION_FACTOR = 2;
const MIN_RUN_MONITOR_RETENTION = 32;

export const useSimulationStore = defineStore("simulation", () => {
  const workspace = useWorkspaceStore();
  const buildEnvironment = useBuildEnvironmentStore();
  const engineStatus = shallowRef<SimulationEngineStatus | null>(null);
  const probing = ref(false);
  const restoring = ref(false);
  const starting = ref(false);
  const canceling = ref(false);
  const mumuSettings = useMumuSettingsStore();
  const { installDirectory: mumuInstallDirectory, configuring: mumuConfiguring,
    error: mumuConfigurationError } = storeToRefs(mumuSettings);
  let probeGeneration = 0;
  watch([() => workspace.projectSessionGeneration, () => workspace.summary?.rootPath, mumuInstallDirectory], () => {
    probeGeneration += 1;
    probing.value = false;
    engineStatus.value = null;
    selectedMumuTargetIds.value = [];
  }, { flush: "sync" });
  const selectedMumuTargetIds = ref<string[]>([]);
  const selectedScenarioResourceId = ref("");
  const runCount = ref(100);
  const concurrency = ref(1);
  const maxRounds = ref(300);
  const rootSeed = ref("20260809");
  const runTimeoutSeconds = ref(300);
  const heartbeatTimeoutSeconds = ref(30);
  const choicePolicy = ref<EngineChoicePolicy>("seededRandom");
  const activeJobId = ref<string | null>(null);
  const monitorVisible = ref(false);
  const recoveredAfterRestart = ref(false);
  const accepted = shallowRef<SimulationAccepted | null>(null);
  const jobState = ref<SimulationJobState | "idle" | "queued" | "running">("idle");
  const completedRuns = ref(0);
  const failedRuns = ref(0);
  const canceledRuns = ref(0);
  const resultDirectory = ref("");
  const runs = shallowRef<Readonly<Record<number, SimulationRunMonitor>>>({});
  const recentEngineEventCount = ref(0);
  const pipeline = shallowRef<SimulationPipelineState | null>(null);
  const deviceRuntimeStates = shallowRef<
    Readonly<Record<number, SimulationDeviceRuntimeState>>
  >({});
  const analysis = shallowRef<SimulationAnalysisSnapshot>(emptySimulationAnalysis());
  const errorMessage = ref("");
  let terminalErrorMessage = false;
  watch(errorMessage, (message, _previous, onCleanup) => {
    if (!message || terminalErrorMessage) return;
    const timer = setTimeout(() => {
      if (!terminalErrorMessage) errorMessage.value = "";
    }, ERROR_NOTICE_DURATION_MS);
    onCleanup(() => clearTimeout(timer));
  });
  let analytics = new SimulationAnalyticsAccumulator();
  const runMonitors = new Map<number, SimulationRunMonitor>();
  let analysisTimer: ReturnType<typeof setTimeout> | undefined;
  let lastAnalysisRefreshAt = 0;
  let restoreAttempted = false;
  let lastEventSequence = 0;

  function clearErrorMessage(): void {
    terminalErrorMessage = false;
    errorMessage.value = "";
  }

  const running = computed(
    () => jobState.value === "queued" || jobState.value === "running" || starting.value || restoring.value
  );
  const terminal = computed(() =>
    jobState.value === "succeeded"
      || jobState.value === "partial"
      || jobState.value === "failed"
      || jobState.value === "canceled"
  );
  const finishedRuns = computed(
    () => completedRuns.value + failedRuns.value + canceledRuns.value
  );
  const progress = computed(() => {
    const total = accepted.value?.runCount ?? runCount.value;
    return total > 0 ? Math.min(1, finishedRuns.value / total) : 0;
  });
  const activeRuns = computed(() =>
    Object.values(runs.value)
      .filter((run) => run.state === "running")
      .sort((left, right) => (left.workerIndex ?? 0) - (right.workerIndex ?? 0))
  );
  const engineReady = computed(
    () => engineStatus.value?.backend === "mumu" &&
      engineStatus.value.availability === "ready"
  );
  const mumuConfigured = computed(() => Boolean(mumuInstallDirectory.value));
  const usableMumuDevices = computed(() =>
    (engineStatus.value?.backend === "mumu" ? engineStatus.value.devices : [])
      .filter((device) => device.state !== "unavailable")
  );
  const selectedMumuDevices = computed(() => {
    const selected = new Set(selectedMumuTargetIds.value);
    return usableMumuDevices.value.filter((device) => selected.has(device.targetId));
  });
  const maxConcurrency = computed(() =>
    Math.max(1, Math.min(32, runCount.value, selectedMumuDevices.value.length))
  );

  function initializeSelection(): void {
    if (
      selectedScenarioResourceId.value &&
      workspace.scenarioResources.some(
        (resource) => resource.resourceId === selectedScenarioResourceId.value
      )
    ) return;
    const active = workspace.scenarioResources.find(
      (resource) => resource.fileName === workspace.summary?.activeScenario
    );
    selectedScenarioResourceId.value =
      active?.resourceId ?? workspace.scenarioResources[0]?.resourceId ?? "";
  }

  async function probe(): Promise<boolean> {
    if (probing.value || mumuConfiguring.value || running.value) return false;
    initializeSelection();
    clearErrorMessage();
    if (!mumuConfigured.value) {
      engineStatus.value = null;
      return false;
    }
    if (!isTauriRuntime()) {
      engineStatus.value = {
        protocol: "editor-simulation/v1",
        expectedEngineProtocol: "remake-sim/v1",
        backend: "mumu",
        availability: "missing",
        suggestedParallelism: 1,
        devices: [],
        diagnostics: ["浏览器预览不能访问 MuMu，请在 Tauri 桌面端使用推演模块。"]
      };
      return false;
    }
    const root = workspace.summary?.rootPath;
    if (!root) return false;
    const generation = ++probeGeneration;
    const isCurrent = () => generation === probeGeneration && workspace.summary?.rootPath === root;
    probing.value = true;
    try {
      const result = await probeSimulationEngine({
        backend: "mumu",
        mumuInstallDirectory: mumuInstallDirectory.value
      });
      if (!isCurrent()) return false;
      engineStatus.value = result.value;
      selectDetectedMumuDevices(result.value);
      concurrency.value = Math.min(Math.max(1, maxConcurrency.value), runCount.value);
      return result.value.availability !== "failed";
    } catch (error) {
      if (!isCurrent()) return false;
      errorMessage.value = describeError(error);
      return false;
    } finally {
      if (isCurrent()) probing.value = false;
    }
  }

  async function configureMumuInstallDirectory(candidate: string): Promise<boolean> {
    if (mumuConfiguring.value || running.value) return false;
    if (!await mumuSettings.configure(candidate)) return false;
    await probe();
    return true;
  }

  function clearMumuConfigurationError(): void {
    mumuConfigurationError.value = "";
  }

  function selectDetectedMumuDevices(status: SimulationEngineStatus): void {
    const usable = status.devices.filter((device) => device.state !== "unavailable");
    const validIds = new Set(usable.map((device) => device.targetId));
    const retained = selectedMumuTargetIds.value.filter((id) => validIds.has(id));
    selectedMumuTargetIds.value = retained.length > 0
      ? retained
      : usable.map((device) => device.targetId);
  }

  function toggleMumuTarget(targetId: string): void {
    if (running.value) return;
    const selected = new Set(selectedMumuTargetIds.value);
    if (selected.has(targetId)) selected.delete(targetId);
    else selected.add(targetId);
    selectedMumuTargetIds.value = [...selected];
    concurrency.value = Math.min(concurrency.value, maxConcurrency.value);
  }

  async function start(): Promise<void> {
    if (running.value) return;
    const revision = workspace.summary?.revision;
    if (revision === undefined || !selectedScenarioResourceId.value) return;
    clearErrorMessage();
    const environmentRoot = buildEnvironment.inspection?.rootPath
      || buildEnvironment.selectedRootPath
      || workspace.summary?.rootPath;
    if (!environmentRoot) {
      errorMessage.value = "请先在编辑器构建区配置本地构建环境，沙盘推演将复用该环境。";
      return;
    }
    normalizeInputs();
    resetRunState();
    monitorVisible.value = true;
    starting.value = true;
    jobState.value = "queued";
    const started = startSimulationCommand(
      revision,
      {
        backend: "mumu",
        environmentRoot,
        mumuInstallDirectory: mumuInstallDirectory.value,
        mumuTargetIds: selectedMumuTargetIds.value,
        scenarioResourceId: selectedScenarioResourceId.value,
        runCount: runCount.value,
        concurrency: concurrency.value,
        maxRounds: maxRounds.value,
        rootSeed: rootSeed.value.trim(),
        runTimeoutSeconds: runTimeoutSeconds.value,
        heartbeatTimeoutSeconds: heartbeatTimeoutSeconds.value,
        choicePolicy: choicePolicy.value
      },
      handleEvent
    );
    activeJobId.value = started.jobId;
    try {
      const result = await started.accepted;
      accepted.value = result.value;
    } catch (error) {
      activeJobId.value = null;
      jobState.value = "failed";
      terminalErrorMessage = true;
      errorMessage.value = describeError(error);
    } finally {
      starting.value = false;
    }
  }

  async function restore(): Promise<void> {
    if (restoreAttempted || restoring.value || !isTauriRuntime()) return;
    restoreAttempted = true;
    restoring.value = true;
    clearErrorMessage();
    try {
      const result = await resumeSimulationCommand(lastEventSequence, handleEvent);
      const attachment = result.value;
      if (!attachment) return;
      accepted.value = attachment.accepted;
      recoveredAfterRestart.value = attachment.recoveredAfterRestart;
      if (jobState.value === "queued" || jobState.value === "running") {
        activeJobId.value = attachment.accepted.jobId;
      }
    } catch (error) {
      restoreAttempted = false;
      activeJobId.value = null;
      jobState.value = "idle";
      resetRunState();
      errorMessage.value = describeError(error);
    } finally {
      restoring.value = false;
    }
  }

  async function cancel(): Promise<void> {
    const revision = workspace.summary?.revision;
    const jobId = activeJobId.value;
    if (revision === undefined || !jobId || canceling.value) return;
    canceling.value = true;
    clearErrorMessage();
    try {
      const result = await cancelSimulationCommand(revision, jobId);
      if (!result.value) {
        errorMessage.value = "推演作业已经结束，取消请求未命中活动实例。";
      }
    } catch (error) {
      errorMessage.value = describeError(error);
    } finally {
      canceling.value = false;
    }
  }

  function returnToSetup(): void {
    if (running.value) return;
    clearErrorMessage();
    monitorVisible.value = false;
  }

  function handleEvent(event: SimulationEvent): void {
    if (activeJobId.value && event.jobId !== activeJobId.value) return;
    if (event.sequence <= lastEventSequence) return;
    lastEventSequence = event.sequence;
    monitorVisible.value = true;
    switch (event.type) {
      case "jobQueued":
        activeJobId.value = event.jobId;
        jobState.value = "queued";
        return;
      case "pipelineProgress":
        pipeline.value = {
          stage: event.stage,
          completed: event.completed,
          total: event.total,
          message: event.message,
          buildFingerprint: event.buildFingerprint,
          apkSha256: event.apkSha256,
          cacheHit: event.cacheHit
        };
        return;
      case "recoverySnapshot":
        completedRuns.value = event.completedRuns;
        failedRuns.value = event.failedRuns;
        canceledRuns.value = event.canceledRuns;
        return;
      case "deviceState":
        deviceRuntimeStates.value = {
          ...deviceRuntimeStates.value,
          [event.workerIndex]: {
            workerIndex: event.workerIndex,
            targetId: event.targetId,
            name: event.name,
            state: event.state,
            message: event.message
          }
        };
        return;
      case "runStarted":
        jobState.value = "running";
        updateRun(event.runIndex, {
          runId: event.runId,
          runIndex: event.runIndex,
          workerIndex: event.workerIndex,
          seed: event.seed,
          state: "running"
        });
        return;
      case "engineEvent": {
        const current = runMonitors.get(event.runIndex);
        const round = event.event.round ?? current?.round;
        if (current && round !== current.round) {
          updateRun(event.runIndex, {
            runId: event.event.runId,
            runIndex: event.runIndex,
            workerIndex: current?.workerIndex,
            seed: current?.seed,
            state: "running",
            round
          });
        }
        recentEngineEventCount.value = Math.min(
          MAX_RECENT_ENGINE_EVENTS,
          recentEngineEventCount.value + 1
        );
        analytics.accept(event.event);
        return;
      }
      case "runFinished":
        if (event.state === "succeeded") analytics.finalizeRun(event.runId);
        else analytics.discardRun(event.runId);
        updateRun(event.runIndex, {
          ...(runMonitors.get(event.runIndex) ?? { runId: event.runId, runIndex: event.runIndex }),
          state: event.state,
          elapsedMs: event.elapsedMs,
          errorCode: event.errorCode,
          message: event.message
        });
        incrementRunCount(event.state);
        if (
          (event.state === "failed" || event.state === "partial")
          && event.message
          && !errorMessage.value
        ) {
          errorMessage.value = event.errorCode
            ? `${event.message}（${event.errorCode}）`
            : event.message;
        }
        scheduleAnalysisRefresh();
        return;
      case "jobFinished":
        jobState.value = event.state;
        completedRuns.value = event.completedRuns;
        failedRuns.value = event.failedRuns;
        canceledRuns.value = event.canceledRuns;
        resultDirectory.value = event.resultDirectory;
        activeJobId.value = null;
        terminalErrorMessage = event.state === "failed" || event.state === "partial";
        if (event.state === "failed" && !errorMessage.value) {
          errorMessage.value = "推演未产生有效结果，请检查批次错误和构建流水线信息。";
        }
        scheduleAnalysisRefresh(true);
        analytics.finishJob();
    }
  }

  function scheduleAnalysisRefresh(immediate = false): void {
    const elapsed = performance.now() - lastAnalysisRefreshAt;
    if (!immediate && analysisTimer !== undefined) return;
    if (immediate || elapsed >= ANALYSIS_REFRESH_MS) {
      if (analysisTimer !== undefined) clearTimeout(analysisTimer);
      analysisTimer = undefined;
      refreshAnalysis();
      return;
    }
    analysisTimer = setTimeout(() => {
      analysisTimer = undefined;
      refreshAnalysis();
    }, ANALYSIS_REFRESH_MS - elapsed);
  }

  function refreshAnalysis(): void {
    lastAnalysisRefreshAt = performance.now();
    analysis.value = analytics.snapshot();
  }

  function updateRun(runIndex: number, run: SimulationRunMonitor): void {
    runMonitors.set(runIndex, Object.freeze(run));
    const retention = Math.max(
      MIN_RUN_MONITOR_RETENTION,
      (accepted.value?.concurrency ?? concurrency.value) * RUN_MONITOR_RETENTION_FACTOR
    );
    for (const [index, monitor] of runMonitors) {
      if (index <= runIndex - retention && monitor.state !== "running") runMonitors.delete(index);
    }
    runs.value = Object.fromEntries(runMonitors);
  }

  function incrementRunCount(state: SimulationJobState): void {
    if (state === "succeeded") completedRuns.value += 1;
    else if (state === "canceled") canceledRuns.value += 1;
    else failedRuns.value += 1;
  }

  function resetRunState(): void {
    if (analysisTimer !== undefined) clearTimeout(analysisTimer);
    analysisTimer = undefined;
    analytics = new SimulationAnalyticsAccumulator();
    lastAnalysisRefreshAt = 0;
    lastEventSequence = 0;
    recoveredAfterRestart.value = false;
    analysis.value = emptySimulationAnalysis();
    accepted.value = null;
    completedRuns.value = 0;
    failedRuns.value = 0;
    canceledRuns.value = 0;
    resultDirectory.value = "";
    runs.value = {};
    runMonitors.clear();
    recentEngineEventCount.value = 0;
    pipeline.value = null;
    deviceRuntimeStates.value = {};
  }

  function normalizeInputs(): void {
    runCount.value = clampInteger(runCount.value, 1, 10_000);
    concurrency.value = clampInteger(concurrency.value, 1, maxConcurrency.value);
    maxRounds.value = clampInteger(maxRounds.value, 1, 100_000);
    runTimeoutSeconds.value = clampInteger(runTimeoutSeconds.value, 5, 86_400);
    heartbeatTimeoutSeconds.value = clampInteger(
      heartbeatTimeoutSeconds.value,
      2,
      runTimeoutSeconds.value
    );
  }

  return {
    accepted,
    activeJobId,
    activeRuns,
    analysis,
    cancel,
    canceledRuns,
    canceling,
    choicePolicy,
    clearMumuConfigurationError,
    completedRuns,
    configureMumuInstallDirectory,
    concurrency,
    deviceRuntimeStates,
    engineReady,
    engineStatus,
    errorMessage,
    failedRuns,
    finishedRuns,
    heartbeatTimeoutSeconds,
    initializeSelection,
    jobState,
    maxConcurrency,
    maxRounds,
    mumuConfigurationError,
    mumuConfigured,
    mumuConfiguring,
    mumuInstallDirectory,
    monitorVisible,
    pipeline,
    probe,
    probing,
    progress,
    recentEngineEventCount,
    resultDirectory,
    recoveredAfterRestart,
    returnToSetup,
    restore,
    restoring,
    rootSeed,
    runCount,
    runTimeoutSeconds,
    running,
    runs,
    selectedMumuDevices,
    selectedMumuTargetIds,
    selectedScenarioResourceId,
    start,
    starting,
    terminal,
    toggleMumuTarget,
    usableMumuDevices
  };
});

function clampInteger(value: number, minimum: number, maximum: number): number {
  const normalized = Number.isFinite(value) ? Math.round(value) : minimum;
  return Math.max(minimum, Math.min(maximum, normalized));
}

function describeError(error: unknown): string {
  if (typeof error === "string") return error;
  if (error && typeof error === "object" && "message" in error) {
    const message = (error as { message?: unknown }).message;
    if (typeof message === "string") return message;
  }
  return String(error);
}
