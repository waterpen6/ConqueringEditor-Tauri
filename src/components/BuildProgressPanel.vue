<script setup lang="ts">
import {
  CheckCircle2,
  CircleStop,
  FolderOpen,
  LoaderCircle,
  Minus,
  RotateCcw,
  SquareTerminal,
  TriangleAlert,
  X
} from "@lucide/vue";
import { computed, ref } from "vue";
import { buildFailureDiagnosis, buildFailureLines } from '../features/build/failure-diagnosis';
import { commandErrorMessage } from "../i18n/command-error";
import { revealNativePath } from "../services/tauri-client";
import { normalizeNativePath } from "../services/native-path";
import { useBuildEnvironmentStore } from "../stores/build-environment";
import { useLocaleStore } from "../stores/locale";
import { useWorkspaceStore } from "../stores/workspace";

type BuildStageState = "pending" | "current" | "done" | "error";

interface BuildStage {
  readonly id: string;
  readonly label: string;
  readonly state: BuildStageState;
}

const workspace = useWorkspaceStore();
const buildEnvironment = useBuildEnvironmentStore();
const locale = useLocaleStore();
const rebuilding = ref(false);

const operation = computed(() => workspace.buildOperation);
const preparing = computed(() => workspace.buildPreparationActive);
const cancelPending = computed(() => workspace.backgroundCancelPending
  || (preparing.value && workspace.buildPreparationCanceled));
const canCancel = computed(() => preparing.value || Boolean(operation.value?.cancelable));
const active = computed(() => preparing.value || workspace.buildOperationActive);
const progressPercent = computed(() => {
  const current = operation.value;
  if (!current || current.total <= 0) return 0;
  return Math.min(100, Math.max(0, Math.round((current.completed / current.total) * 100)));
});
const currentAction = computed(() => operation.value
  ? locale.localizeMessage(operation.value)
  : locale.t("build-dialog.action.preparing")
);
const failureLog = computed(() => buildFailureLines(operation.value).join('\n'));
const failure = computed(() => buildFailureDiagnosis(operation.value, locale.locale.startsWith('en')));
const buildLogPath = computed(() => typeof operation.value?.errorDetails?.logPath === "string" ? operation.value.errorDetails.logPath : "");
const runtimeReportPath = computed(() => typeof operation.value?.errorDetails?.reportPath === 'string' ? operation.value.errorDetails.reportPath : '');
async function openRuntimeReport(): Promise<void> {
  try { await revealNativePath(runtimeReportPath.value); }
  catch (error) { workspace.setGlobalError(commandErrorMessage(error)); }
}
async function openBuildLog(): Promise<void> {
  try { await revealNativePath(buildLogPath.value); }
  catch (error) { workspace.setGlobalError(commandErrorMessage(error)); }
}
const phaseLabel = computed(() => {
  const phase = operation.value?.phase ?? "submitting";
  return locale.t(`deployment.build.phase.${phase}`, {}, phase);
});
const statusLabel = computed(() => locale.t(
  `build-dialog.status.${operation.value?.state ?? "queued"}`
));
const statusDescription = computed(() => locale.t(
  `build-dialog.description.${operation.value?.state ?? "queued"}`
));
const expectedOutputDirectory = computed(() => {
  if (buildEnvironment.outputDirectory) return buildEnvironment.outputDirectory;
  const root = workspace.summary?.rootPath?.replace(/[\\/]+$/u, "") ?? "";
  if (!root) return "";
  return `${root}${root.includes("\\") ? "\\" : "/"}apk-output`;
});
const artifactPath = computed(() => operation.value?.outputPath
  ?? (typeof operation.value?.errorDetails?.artifactPath === 'string' ? operation.value.errorDetails.artifactPath : expectedOutputDirectory.value));
const artifactPathIsFinal = computed(() => Boolean(operation.value?.outputPath || operation.value?.errorDetails?.artifactPath));
const stageIndex = computed(() => {
  const current = operation.value;
  if (!current) return 0;
  if (current.state === "succeeded") return 3;
  const phase = current.state === 'failed' && typeof current.errorDetails?.failedPhase === 'string'
    ? current.errorDetails.failedPhase : current.phase;
  if (current.state === "failed" && current.errorDetails?.exitCode !== undefined) return 1;
  if (["gradle"].includes(phase)) return 1;
  if (
    [
      "verifying",
      "exporting",
      "committing",
      "finalizing",
      "mumu-starting",
      "mumu-booting",
      "mumu-installing",
      "mumu-cold-start-1",
      "mumu-cold-start-2",
      "mumu-cold-start-3",
      "mumu-monitoring",
      "mumu-log-verifying"
    ].includes(phase)
  ) {
    return 2;
  }
  return 0;
});
const stages = computed<readonly BuildStage[]>(() => {
  const failed = operation.value?.state === "failed" || operation.value?.state === "canceled";
  return ["prepare", "compile", "verify", "complete"].map((id, index) => ({
    id,
    label: locale.t(`build-dialog.stage.${id}`),
    state: operation.value?.state === "succeeded" || index < stageIndex.value
      ? "done"
      : index === stageIndex.value
        ? failed ? "error" : "current"
        : "pending"
  }));
});

async function openArtifactLocation(): Promise<void> {
  if (!artifactPath.value) return;
  try {
    await revealNativePath(artifactPath.value);
  } catch (error) {
    workspace.setGlobalError(commandErrorMessage(error));
  }
}

async function rebuildWithLatestResources(): Promise<void> {
  if (rebuilding.value || active.value) return;
  rebuilding.value = true;
  try {
    await workspace.rebuildRemakeApkWithLatestResources();
  } finally {
    rebuilding.value = false;
  }
}
</script>

<template>
  <div class="build-dialog-content">
    <header class="build-dialog-header">
      <div
        class="build-dialog-status-mark"
        :class="`is-${operation?.state ?? 'queued'}`"
        aria-hidden="true"
      >
        <LoaderCircle v-if="active" class="operation-spinner" :size="28" />
        <CheckCircle2 v-else-if="operation?.state === 'succeeded'" :size="28" />
        <CircleStop v-else-if="operation?.state === 'canceled'" :size="28" />
        <TriangleAlert v-else :size="28" />
      </div>
      <div class="build-dialog-heading">
        <p class="eyebrow">{{ locale.t("build-dialog.eyebrow") }}</p>
        <h2 id="global-loading-title">{{ !active && operation?.state === 'succeeded'
          ? (locale.locale.startsWith('en') ? 'Build succeeded' : '构建成功') : locale.t("build-dialog.title") }}</h2>
        <p id="global-loading-description">{{ statusDescription }}</p>
      </div>
      <button
        class="icon-button build-dialog-dismiss"
        type="button"
        :aria-label="locale.t('build-dialog.hide')"
        :title="locale.t('build-dialog.hide')"
        @click="workspace.hideBuildDialog"
      >
        <X :size="19" aria-hidden="true" />
      </button>
    </header>

    <ol class="build-dialog-stages" :aria-label="locale.t('build-dialog.stages')">
      <li
        v-for="(stage, index) in stages"
        :key="stage.id"
        :class="`is-${stage.state}`"
        :aria-current="stage.state === 'current' ? 'step' : undefined"
      >
        <span class="build-stage-index" aria-hidden="true">
          <CheckCircle2 v-if="stage.state === 'done'" :size="16" />
          <TriangleAlert v-else-if="stage.state === 'error'" :size="16" />
          <span v-else>{{ index + 1 }}</span>
        </span>
        <span>{{ stage.label }}</span>
      </li>
    </ol>

    <section class="build-current-action" aria-labelledby="build-current-action-title">
      <header>
        <SquareTerminal :size="19" aria-hidden="true" />
        <div>
          <span id="build-current-action-title">{{ locale.t("build-dialog.current-action") }}</span>
          <strong>{{ phaseLabel }}</strong>
        </div>
        <span class="build-state-badge" :class="`is-${operation?.state ?? 'queued'}`">
          {{ statusLabel }}
        </span>
      </header>
      <p>{{ currentAction }}</p>
      <div
        class="build-dialog-meter"
        role="progressbar"
        aria-valuemin="0"
        aria-valuemax="100"
        :aria-valuenow="progressPercent"
        :aria-valuetext="locale.t('loading.progress.determinate', { percent: progressPercent })"
      >
        <span :style="{ width: `${progressPercent}%` }" />
      </div>
      <div class="build-dialog-progress-caption">
        <span>{{ operation?.errorCode || operation?.operationId }}</span>
        <strong>{{ progressPercent }}%</strong>
      </div>
    </section>

    <section v-if="failure" class="build-failure-summary" role="alert" aria-labelledby="build-failure-title">
      <strong id="build-failure-title">{{failure.title}}</strong>
      <p class="build-failure-cause">{{failure.cause}}</p>
      <span>{{locale.locale.startsWith('en') ? 'Suggested steps' : '建议处理'}}</span>
      <ol><li v-for="step in failure.steps" :key="step">{{step}}</li></ol>
      <button v-if="runtimeReportPath" type="button" class="button button--quiet" @click="openRuntimeReport"><FolderOpen :size="16"/>{{locale.locale.startsWith('en') ? 'Open runtime report location' : '打开运行诊断报告位置'}}</button>
      <p v-if="operation?.errorDetails?.logIssue || operation?.errorDetails?.reportIssue" class="build-failure-cause">{{operation?.errorDetails?.logIssue || operation?.errorDetails?.reportIssue}}</p>
    </section>
    <details v-if="failureLog" class="build-failure-log">
      <summary>{{locale.locale.startsWith('en') ? 'Technical error details' : '展开原始错误详情'}}</summary>
      <pre>{{ failureLog }}</pre>
    </details>
    <div v-if="buildLogPath" class="build-artifact-location">
      <SquareTerminal :size="20" /><div><span>详细构建日志</span><code>{{ buildLogPath }}</code>
        <p v-if="operation?.errorDetails?.logIssue">{{ operation.errorDetails.logIssue }}</p>
      </div><button class="button button--quiet" type="button" @click="openBuildLog">打开日志位置</button>
    </div>

    <section class="build-artifact-location" aria-labelledby="build-artifact-location-title">
      <FolderOpen :size="20" aria-hidden="true" />
      <div>
        <span id="build-artifact-location-title">
          {{ locale.t(artifactPathIsFinal
            ? "build-dialog.artifact-file"
            : "build-dialog.artifact-directory") }}
        </span>
        <code>{{ artifactPath ? normalizeNativePath(artifactPath) : locale.t("build-dialog.artifact-pending") }}</code>
      </div>
      <button
        v-if="artifactPath"
        class="button button--quiet"
        type="button"
        @click="openArtifactLocation"
      >
        <FolderOpen :size="17" aria-hidden="true" />
        {{ locale.t("build-dialog.open-location") }}
      </button>
    </section>

    <span class="visually-hidden" role="status" aria-live="polite" aria-atomic="true">
      {{ statusLabel }}。{{ currentAction }}。{{ progressPercent }}%
    </span>

    <footer class="build-dialog-actions">
      <template v-if="active">
        <button class="button button--quiet" type="button" @click="workspace.hideBuildDialog">
          <Minus :size="17" aria-hidden="true" />
          {{ locale.t("build-dialog.hide") }}
        </button>
        <button
          class="button button--danger"
          type="button"
          :disabled="cancelPending || !canCancel"
          :aria-busy="cancelPending"
          @click="workspace.cancelBackgroundOperation"
        >
          <CircleStop :size="17" aria-hidden="true" />
          {{ locale.t(cancelPending
            ? "build-dialog.canceling"
            : "build-dialog.cancel") }}
        </button>
      </template>
      <template v-else>
        <button class="button button--quiet" type="button" @click="workspace.hideBuildDialog">
          {{ locale.t("build-dialog.close") }}
        </button>
        <button
          class="button button--primary"
          type="button"
          :disabled="rebuilding"
          :aria-busy="rebuilding"
          @click="rebuildWithLatestResources"
        >
          <LoaderCircle v-if="rebuilding" class="operation-spinner" :size="17" aria-hidden="true" />
          <RotateCcw v-else :size="17" aria-hidden="true" />
          {{ locale.t("build-dialog.rebuild") }}
        </button>
      </template>
    </footer>
  </div>
</template>

<style scoped>
.build-failure-summary{display:grid;grid-template-columns:minmax(0,1fr);gap:10px;min-width:0;margin:16px var(--build-content-inset) 0;padding:17px 18px;border:1px solid color-mix(in srgb,var(--danger) 45%,var(--border-subtle));border-radius:var(--radius-control);background:var(--surface-inset);overflow-wrap:anywhere;}
.build-failure-summary>strong{font-size:15px;color:var(--danger);}
.build-failure-summary>span{font-size:12px;font-weight:700;color:var(--text-secondary);}
.build-failure-cause{margin:0;color:var(--text-primary);font-size:13px;line-height:1.65;white-space:pre-wrap;overflow-wrap:anywhere;user-select:text;}
.build-failure-summary ol{margin:0;padding-left:20px;font-size:12px;line-height:1.7;color:var(--text-secondary);}
.build-failure-summary li+li{margin-top:6px;}
.build-failure-summary button{justify-self:start;}
.build-failure-log{min-width:0;margin:16px var(--build-content-inset) 0;border:1px solid var(--border-subtle);border-radius:var(--radius-control);background:var(--surface-inset);}
.build-failure-log summary{padding:12px 18px;color:var(--text-secondary);font-size:12px;cursor:pointer;overflow-wrap:anywhere;}
.build-failure-log pre{max-height:260px;margin:0;padding:0 18px 16px;overflow:auto;white-space:pre-wrap;overflow-wrap:anywhere;font-family:var(--font-mono);font-size:12px;line-height:1.6;user-select:text;}
</style>
