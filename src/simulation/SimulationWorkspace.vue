<script setup lang="ts">
import {
  Activity,
  Boxes,
  CircleAlert,
  Cpu,
  FlaskConical,
  FolderCog,
  FolderOpen,
  Gauge,
  MonitorSmartphone,
  Play,
  RefreshCw,
  RotateCcw,
  Server,
  SquareStop,
  TimerReset
} from "@lucide/vue";
import { computed, onMounted, ref, watch } from "vue";
import { useScenarioDisplayAliases } from "../composables/use-scenario-display-aliases";
import {
  scenarioDisplayIdentity,
  type ScenarioDisplaySource
} from "../features/scenario-display/model";
import { isTauriRuntime } from "../services/tauri-client";
import { useLocaleStore } from "../stores/locale";
import { useWorkspaceStore } from "../stores/workspace";
import type {
  EngineAvailability,
  EngineChoicePolicy,
  SimulationRunMonitor
} from "./contracts";
import SimulationAnalysis from "./SimulationAnalysis.vue";
import MumuSetupDialog from "./MumuSetupDialog.vue";
import { useSimulationStore } from "./store";
import ScenarioThumbnail from "../components/common/ScenarioThumbnail.vue";
import VisualResourceSelect from "../components/ui/VisualResourceSelect.vue";

const workspace = useWorkspaceStore();
const locale = useLocaleStore();
const simulation = useSimulationStore();
const { aliases } = useScenarioDisplayAliases(() => workspace.summary?.rootPath);
const runtimeEntries = computed(() => workspace.scenarioRuntimeIdentity?.entries ?? []);
const scenarioOptions = computed(() => workspace.scenarioResources.map((scenario) => {
  const identity = displayIdentity(scenario);
  return {
    value: scenario.resourceId,
    label: identity.displayName,
    description: `${identity.xmlFileName} · ${scenario.mode === "battle" ? "战役" : "征服"}`
  };
}));
const selectedScenarioResource = computed(() =>
  scenarioFor(simulation.selectedScenarioResourceId)
);
const selectedScenarioArtifact = computed(() => {
  const resource = selectedScenarioResource.value;
  return resource ? workspace.findScenarioArtifactByPath(resource.artifactPath) ?? null : null;
});
const scenarioArtifactLoadAttempts = new Set<string>();
const mumuSetupOpen = ref(false);
const choicePolicyMessageKeys = {
  seededRandom: "simulation.choice.seeded-random",
  firstAvailable: "simulation.choice.first-available",
  engineDefault: "simulation.choice.engine-default"
} satisfies Record<EngineChoicePolicy, string>;

const engineAvailability = computed<EngineAvailability | "unknown">(
  () => simulation.engineStatus?.availability ?? "unknown"
);
const engineStatusLabel = computed(() =>
  locale.t(`simulation.engine.${engineAvailability.value}`)
);
const engineDetail = computed(() => locale.t("simulation.engine.mumu-count", {
  ready: simulation.usableMumuDevices.length,
  selected: simulation.selectedMumuDevices.length
}));
const jobStatusLabel = computed(() => locale.t(
  simulation.restoring ? "simulation.monitor.restoring" : `simulation.monitor.${simulation.jobState}`
));
const headerStatusLabel = computed(() =>
  simulation.monitorVisible ? jobStatusLabel.value : engineStatusLabel.value
);
const headerStatusTone = computed(() =>
  simulation.monitorVisible
    ? (simulation.running ? "running" : simulation.jobState)
    : engineAvailability.value
);
const totalRuns = computed(() => simulation.accepted?.runCount ?? simulation.runCount);
const successRate = computed(() => {
  const settled = simulation.finishedRuns;
  return settled > 0 ? `${Math.round((simulation.completedRuns / settled) * 100)}%` : "-";
});
const displayedResultDirectory = computed(() => displayResultDirectory(simulation.resultDirectory));
const canStart = computed(() => Boolean(
  simulation.engineReady &&
  simulation.mumuConfigured &&
  simulation.selectedScenarioResourceId &&
  !workspace.busyAction &&
  !simulation.running &&
  validRootSeed(simulation.rootSeed) &&
  simulation.selectedMumuDevices.length >= simulation.concurrency
));
const workerSlots = computed(() => {
  const count = simulation.accepted?.concurrency ?? simulation.concurrency;
  const allRuns = Object.values(simulation.runs);
  return Array.from({ length: count }, (_, workerIndex) => ({
    workerIndex,
    run: latestWorkerRun(allRuns, workerIndex),
    device: simulation.deviceRuntimeStates[workerIndex]
  }));
});
const pipelineProgress = computed(() => {
  const value = simulation.pipeline;
  return value && value.total > 0 ? Math.min(1, value.completed / value.total) : 0;
});

function displayIdentity(scenario: ScenarioDisplaySource) {
  return scenarioDisplayIdentity(scenario, runtimeEntries.value, aliases.value);
}

function scenarioFor(resourceId: string) {
  return workspace.scenarioResources.find((scenario) => scenario.resourceId === resourceId) ?? null;
}

async function ensureSelectedScenarioArtifact(): Promise<void> {
  const resource = selectedScenarioResource.value;
  const attemptKey = [
    workspace.summary?.rootPath ?? "",
    workspace.summary?.revision ?? 0,
    resource?.resourceId ?? ""
  ].join("\u0000");
  if (
    !resource
    || selectedScenarioArtifact.value
    || scenarioArtifactLoadAttempts.has(attemptKey)
    || workspace.busyAction
    || workspace.backgroundOperationActive
    || !isTauriRuntime()
  ) return;
  scenarioArtifactLoadAttempts.add(attemptKey);
  await workspace.loadScenarioResource(resource.resourceId, false);
}

async function probeMumuEnvironment(): Promise<void> {
  if (!simulation.mumuConfigured) return;
  const available = await simulation.probe();
  if (
    !available
    && simulation.engineStatus?.availability === "failed"
  ) {
    mumuSetupOpen.value = true;
  }
}

watch(
  () => [simulation.runCount, simulation.selectedMumuTargetIds.length] as const,
  () => {
    if (simulation.concurrency > simulation.maxConcurrency) {
      simulation.concurrency = simulation.maxConcurrency;
    }
  }
);

watch(
  () => [
    simulation.selectedScenarioResourceId,
    workspace.busyAction,
    workspace.backgroundOperationActive
  ] as const,
  () => void ensureSelectedScenarioArtifact(),
  { immediate: true }
);

onMounted(() => {
  simulation.initializeSelection();
  void simulation.restore().finally(() => {
    void probeMumuEnvironment();
  });
});

function openMumuSetup(): void {
  simulation.clearMumuConfigurationError();
  mumuSetupOpen.value = true;
}

function closeMumuSetup(): void {
  mumuSetupOpen.value = false;
}

function latestWorkerRun(
  runs: readonly SimulationRunMonitor[],
  workerIndex: number
): SimulationRunMonitor | undefined {
  return runs
    .filter((run) => run.workerIndex === workerIndex)
    .sort((left, right) => right.runIndex - left.runIndex)[0];
}

function runStatus(run?: SimulationRunMonitor): string {
  if (!run) return locale.t("simulation.monitor.waiting");
  if (run.state !== "running") return locale.t(`simulation.monitor.${run.state}`);
  if (run.round !== undefined) {
    return locale.t("simulation.monitor.round", { round: run.round });
  }
  return locale.t(`simulation.monitor.${run.state}`);
}

function formatDuration(milliseconds?: number): string {
  if (milliseconds === undefined) return "";
  if (milliseconds < 1000) return `${milliseconds} ms`;
  return `${(milliseconds / 1000).toFixed(milliseconds < 10_000 ? 1 : 0)} s`;
}

function displayResultDirectory(path: string): string {
  if (path.startsWith("\\\\?\\UNC\\")) return `\\\\${path.slice(8)}`;
  return path.startsWith("\\\\?\\") ? path.slice(4) : path;
}

function validRootSeed(value: string): boolean {
  const normalized = value.trim();
  if (!/^\d{1,20}$/.test(normalized)) return false;
  try {
    return BigInt(normalized) <= 18_446_744_073_709_551_615n;
  } catch {
    return false;
  }
}
</script>

<template>
  <section
    class="simulation-workspace"
    :aria-labelledby="simulation.mumuConfigured ? 'simulation-title' : 'simulation-mumu-setup-title'"
  >
    <MumuSetupDialog
      v-if="!simulation.mumuConfigured"
      :configured="false"
      inline
    />
    <template v-else>
      <header class="simulation-header glass-panel">
      <div class="simulation-heading">
        <span class="simulation-heading-icon" aria-hidden="true"><FlaskConical :size="22" /></span>
        <div>
          <p class="eyebrow">AUTOMATED WARGAME LAB</p>
          <h1 id="simulation-title">{{ locale.t("simulation.header.title") }}</h1>
        </div>
      </div>
      <span class="simulation-engine-pill" :class="`simulation-engine-pill--${headerStatusTone}`" role="status">
        <span aria-hidden="true" />{{ headerStatusLabel }}
      </span>
      </header>

      <div class="simulation-scroll">
      <div v-if="simulation.errorMessage" class="simulation-error" role="alert">
        <CircleAlert :size="18" aria-hidden="true" />
        <div><strong>{{ locale.t("simulation.error.label") }}</strong><span>{{ simulation.errorMessage }}</span></div>
      </div>

      <template v-if="!simulation.monitorVisible">
      <section class="simulation-engine-band" aria-labelledby="simulation-engine-title">
        <div class="simulation-section-heading">
          <Server :size="19" aria-hidden="true" />
          <div>
            <h2 id="simulation-engine-title">{{ engineStatusLabel }}</h2>
            <p>{{ engineDetail }}</p>
          </div>
        </div>
        <div class="simulation-engine-actions">
          <button class="icon-button simulation-mumu-setup-button"
            type="button" :disabled="simulation.running || simulation.mumuConfiguring"
            :aria-label="locale.t('simulation.mumu-setup.open')"
            :title="locale.t('simulation.mumu-setup.open')" @click="openMumuSetup">
            <FolderCog :size="18" aria-hidden="true" />
          </button>
          <button class="icon-button simulation-probe-button" type="button"
            :disabled="simulation.probing || simulation.running"
            :aria-label="locale.t('simulation.engine.refresh')" :title="locale.t('simulation.engine.refresh')"
            @click="probeMumuEnvironment">
            <RefreshCw :size="18" :class="{ 'is-spinning': simulation.probing }" />
          </button>
        </div>
      </section>

      <div v-if="!simulation.engineReady" class="simulation-notice" role="status">
        <CircleAlert :size="18" aria-hidden="true" />
        <span>{{ simulation.engineStatus?.diagnostics.join(" ") || locale.t("simulation.blocked.engine") }}</span>
      </div>

      <section class="simulation-device-section" aria-labelledby="simulation-device-title">
        <div class="simulation-section-heading">
          <MonitorSmartphone :size="19" aria-hidden="true" />
          <h2 id="simulation-device-title">{{ locale.t("simulation.devices.title") }}</h2>
        </div>
        <div class="simulation-device-grid">
          <button v-for="device in simulation.engineStatus?.devices ?? []" :key="device.targetId" type="button"
            class="simulation-device" :class="{
              'is-selected': simulation.selectedMumuTargetIds.includes(device.targetId),
              'is-unavailable': device.state === 'unavailable'
            }" :disabled="simulation.running || device.state === 'unavailable'"
            :aria-pressed="simulation.selectedMumuTargetIds.includes(device.targetId)"
            @click="simulation.toggleMumuTarget(device.targetId)">
            <span class="simulation-device-indicator" aria-hidden="true" />
            <span><strong>{{ device.name }}</strong><small>#{{ device.instanceIndex }} · {{ locale.t(`simulation.devices.${device.state}`) }}</small></span>
          </button>
          <p v-if="!(simulation.engineStatus?.devices.length)">{{ locale.t("simulation.devices.empty") }}</p>
        </div>
      </section>

      <section class="simulation-config" aria-labelledby="simulation-config-title">
        <div class="simulation-section-heading"><Gauge :size="19" aria-hidden="true" /><h2 id="simulation-config-title">{{ locale.t("simulation.config.title") }}</h2></div>
        <div class="simulation-config-grid">
          <div class="simulation-field simulation-field--scenario">
            <span>{{ locale.t("simulation.config.scenario") }}</span>
            <VisualResourceSelect
              v-model="simulation.selectedScenarioResourceId"
              :options="scenarioOptions"
              :ariaLabel="locale.t('simulation.config.scenario')"
              :placeholder="locale.t('simulation.config.scenario-empty')"
              :disabled="simulation.running || !workspace.scenarioResources.length"
            >
              <template #visual="{ option }">
                <ScenarioThumbnail
                  v-if="option && scenarioFor(option.value)"
                  :request="displayIdentity(scenarioFor(option.value)!).thumbnailRequest"
                  :revision="workspace.summary?.revision"
                  :alt="`${option.label} 剧本缩略图`"
                />
              </template>
            </VisualResourceSelect>
          </div>
          <label class="simulation-field"><span>{{ locale.t("simulation.config.runs") }}</span><input v-model.number="simulation.runCount" type="number" min="1" max="10000" step="1" :disabled="simulation.running" /></label>
          <label class="simulation-field"><span>{{ locale.t("simulation.config.concurrency") }}</span><input v-model.number="simulation.concurrency" type="number" min="1" :max="simulation.maxConcurrency" step="1" :disabled="simulation.running" aria-describedby="simulation-memory-advice" /></label>
          <label class="simulation-field"><span>{{ locale.t("simulation.config.rounds") }}</span><input v-model.number="simulation.maxRounds" type="number" min="1" max="100000" step="10" :disabled="simulation.running" /></label>
          <label class="simulation-field"><span>{{ locale.t("simulation.config.seed") }}</span><input v-model="simulation.rootSeed" type="text" inputmode="numeric" pattern="[0-9]+" maxlength="20" spellcheck="false" :disabled="simulation.running" /></label>
          <label class="simulation-field"><span>{{ locale.t("simulation.config.timeout") }}</span><input v-model.number="simulation.runTimeoutSeconds" type="number" min="5" max="86400" step="5" :disabled="simulation.running" /></label>
          <label class="simulation-field"><span>{{ locale.t("simulation.config.heartbeat") }}</span><input v-model.number="simulation.heartbeatTimeoutSeconds" type="number" min="2" :max="simulation.runTimeoutSeconds" step="1" :disabled="simulation.running" /></label>
          <fieldset class="simulation-choice-field">
            <legend>{{ locale.t("simulation.config.choice-policy") }}</legend>
            <div class="simulation-segmented">
              <button v-for="policy in (['seededRandom', 'firstAvailable', 'engineDefault'] as const)" :key="policy"
                type="button" :class="{ 'is-active': simulation.choicePolicy === policy }"
                :aria-pressed="simulation.choicePolicy === policy" :disabled="simulation.running"
                @click="simulation.choicePolicy = policy">{{ locale.t(choicePolicyMessageKeys[policy]) }}</button>
            </div>
          </fieldset>
        </div>
        <p id="simulation-memory-advice">{{ locale.t("simulation.config.memory-advice") }}</p>
        <div class="simulation-config-actions">
          <button class="button button--primary" type="button" :disabled="!canStart" @click="simulation.start">
            <Play :size="18" aria-hidden="true" />{{ simulation.starting ? locale.t("simulation.action.starting") : locale.t("simulation.action.start") }}
          </button>
        </div>
      </section>
      </template>

      <template v-else>
      <section class="simulation-monitor" aria-labelledby="simulation-monitor-title">
        <header class="simulation-monitor-header">
          <div class="simulation-section-heading"><Activity :size="19" aria-hidden="true" /><div><h2 id="simulation-monitor-title">{{ locale.t("simulation.monitor.title") }}</h2><p>{{ jobStatusLabel }}</p></div></div>
          <div class="simulation-monitor-actions">
            <div class="simulation-monitor-summary">
              <span v-if="simulation.recoveredAfterRestart" class="simulation-recovery-pill" role="status">
                <RotateCcw :size="14" aria-hidden="true" />{{ locale.t("simulation.monitor.recovered") }}
              </span>
              <strong>{{ locale.t("simulation.monitor.progress", { finished: simulation.finishedRuns, total: totalRuns }) }}</strong>
            </div>
            <div class="simulation-monitor-controls">
              <button v-if="simulation.running" class="button button--quiet simulation-stop-button" type="button"
                :disabled="simulation.starting || simulation.canceling || !simulation.activeJobId" @click="simulation.cancel">
                <SquareStop :size="18" aria-hidden="true" />{{ simulation.canceling ? locale.t("simulation.action.canceling") : locale.t("simulation.action.cancel") }}
              </button>
              <template v-else-if="simulation.terminal">
                <button class="button button--quiet" type="button" @click="simulation.returnToSetup">
                  <RotateCcw :size="18" aria-hidden="true" />{{ locale.t("simulation.action.back-to-engine") }}
                </button>
                <button class="button button--primary" type="button" :disabled="!canStart" @click="simulation.start">
                  <Play :size="18" aria-hidden="true" />{{ locale.t("simulation.action.run-again") }}
                </button>
              </template>
            </div>
          </div>
        </header>

        <div v-if="simulation.pipeline" class="simulation-pipeline" role="status">
          <div><Boxes :size="17" /><span>{{ simulation.pipeline.message }}</span><code v-if="simulation.pipeline.buildFingerprint">{{ simulation.pipeline.buildFingerprint.slice(0, 12) }}</code></div>
          <div class="simulation-pipeline-progress"><span :style="{ width: `${pipelineProgress * 100}%` }" /></div>
        </div>

        <div class="simulation-progress" role="progressbar" :aria-valuenow="Math.round(simulation.progress * 100)" aria-valuemin="0" aria-valuemax="100"><span :style="{ width: `${simulation.progress * 100}%` }" /></div>
        <div class="simulation-metrics" :aria-label="locale.t('simulation.monitor.metrics-label')">
          <article><span>{{ locale.t("simulation.monitor.completed") }}</span><strong>{{ simulation.completedRuns }}</strong></article>
          <article><span>{{ locale.t("simulation.monitor.failed-count") }}</span><strong>{{ simulation.failedRuns }}</strong></article>
          <article><span>{{ locale.t("simulation.monitor.canceled-count") }}</span><strong>{{ simulation.canceledRuns }}</strong></article>
          <article><span>{{ locale.t("simulation.monitor.active") }}</span><strong>{{ simulation.activeRuns.length }}</strong></article>
        </div>
        <div class="simulation-instance-grid">
          <article v-for="slot in workerSlots" :key="slot.workerIndex" class="simulation-instance" :class="`simulation-instance--${slot.run?.state ?? 'queued'}`" :title="slot.run?.message || slot.device?.message || runStatus(slot.run)">
            <header><Cpu :size="17" aria-hidden="true" /><strong>{{ slot.device?.name || locale.t("simulation.monitor.instance", { index: slot.workerIndex + 1 }) }}</strong><span v-if="slot.run">#{{ slot.run.runIndex + 1 }}</span></header>
            <p>{{ runStatus(slot.run) }}</p><small>{{ slot.device?.state || formatDuration(slot.run?.elapsedMs) }}</small>
          </article>
        </div>
      </section>

      <section class="simulation-results" aria-labelledby="simulation-results-title">
        <div class="simulation-section-heading"><TimerReset :size="19" aria-hidden="true" /><h2 id="simulation-results-title">{{ locale.t("simulation.results.title") }}</h2></div>
        <div class="simulation-result-grid">
          <article><span>{{ locale.t("simulation.results.runs") }}</span><strong>{{ simulation.finishedRuns }}</strong><small>/ {{ totalRuns }}</small></article>
          <article><span>{{ locale.t("simulation.results.success-rate") }}</span><strong>{{ successRate }}</strong></article>
          <article><span>{{ locale.t("simulation.results.engine-events") }}</span><strong>{{ simulation.recentEngineEventCount }}</strong><small>{{ locale.t("simulation.results.live-window") }}</small></article>
        </div>
        <div v-if="simulation.resultDirectory" class="simulation-output-path"><FolderOpen :size="17" aria-hidden="true" /><span>{{ locale.t("simulation.monitor.output") }}</span><code :title="displayedResultDirectory">{{ displayedResultDirectory }}</code></div>
      </section>

      <SimulationAnalysis
        :analysis="simulation.analysis"
        :scenario-resource="selectedScenarioResource"
        :scenario-artifact="selectedScenarioArtifact"
      />
      </template>
      </div>
    </template>
  </section>
  <MumuSetupDialog
    v-if="simulation.mumuConfigured && mumuSetupOpen"
    :configured="simulation.mumuConfigured"
    @close="closeMumuSetup"
  />
</template>

<style src="./styles.css"></style>
