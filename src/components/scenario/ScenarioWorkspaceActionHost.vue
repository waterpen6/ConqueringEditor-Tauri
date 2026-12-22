<script setup lang="ts">
import { computed, markRaw, shallowRef, watch, type Component } from "vue";
import { AlertTriangle, LoaderCircle, RotateCcw } from "@lucide/vue";
import {
  extensionRuntimeDiagnostics,
  runtimeErrorMessage
} from "../../extension-diagnostics";
import {
  scenarioWorkspaceActionRegistry,
  type ScenarioWorkspaceActionContribution
} from "../../scenario-workspace-actions";
import { useBlockingLoadingOverlay } from "../../composables/use-blocking-loading-overlay";
import { useLocaleStore } from "../../stores/locale";
import type { ScenarioMode } from "../../types/contracts";

interface LoadedAction {
  contribution: ScenarioWorkspaceActionContribution;
  component: Component | null;
  loading: boolean;
  error: string;
  loadId: number;
}

const props = withDefaults(defineProps<{
  mode: ScenarioMode;
  variant?: "full" | "create-only";
}>(), {
  variant: "full"
});
const locale = useLocaleStore();
const loadedActions = shallowRef<readonly LoadedAction[]>([]);
const actionsLoading = computed(() => loadedActions.value.some((entry) => entry.loading));
let nextLoadId = 0;
useBlockingLoadingOverlay(actionsLoading);

watch(
  [() => props.mode, scenarioWorkspaceActionRegistry.revision],
  synchronizeActions,
  { immediate: true }
);

function synchronizeActions(): void {
  const previous = new Map(
    loadedActions.value.map((entry) => [entry.contribution.id, entry] as const)
  );
  const pending: LoadedAction[] = [];
  const next = scenarioWorkspaceActionRegistry.list(props.mode).map((contribution) => {
    const existing = previous.get(contribution.id);
    if (existing?.contribution === contribution) return existing;
    const entry: LoadedAction = {
      contribution,
      component: null,
      loading: true,
      error: "",
      loadId: ++nextLoadId
    };
    pending.push(entry);
    return entry;
  });
  loadedActions.value = next;
  pending.forEach((entry) => void loadAction(entry));
}

async function loadAction(entry: LoadedAction): Promise<void> {
  try {
    const component = await entry.contribution.component();
    if (!component) throw new Error("组件加载器没有返回 Vue 组件。");
    updateAction(entry, {
      ...entry,
      component: markRaw(component),
      loading: false,
      error: ""
    });
  } catch (error) {
    if (currentActionIndex(entry) < 0) return;
    const message = runtimeErrorMessage(error, "组件加载器执行失败。");
    extensionRuntimeDiagnostics.report({
      ownerId: scenarioWorkspaceActionRegistry.ownerOf(
        entry.contribution.mode,
        entry.contribution.id
      ) ?? "unknown-owner",
      contributionId: `${entry.contribution.mode}:${entry.contribution.id}`,
      phase: "scenario-workspace-action-load",
      reason: "failure",
      message
    });
    updateAction(entry, {
      ...entry,
      component: null,
      loading: false,
      error: message
    });
  }
}

function updateAction(expected: LoadedAction, replacement: LoadedAction): void {
  const index = currentActionIndex(expected);
  if (index < 0) return;
  const next = loadedActions.value.slice();
  next[index] = replacement;
  loadedActions.value = next;
}

function currentActionIndex(expected: LoadedAction): number {
  const index = loadedActions.value.findIndex(
    (entry) =>
      entry.loadId === expected.loadId
      && entry.contribution === expected.contribution
  );
  if (index < 0) return -1;
  if (
    scenarioWorkspaceActionRegistry.get(
      expected.contribution.mode,
      expected.contribution.id
    ) !== expected.contribution
  ) {
    return -1;
  }
  return index;
}

function retry(entry: LoadedAction): void {
  const replacement: LoadedAction = {
    ...entry,
    component: null,
    loading: true,
    error: "",
    loadId: ++nextLoadId
  };
  const index = loadedActions.value.indexOf(entry);
  if (index < 0) return;
  const next = loadedActions.value.slice();
  next[index] = replacement;
  loadedActions.value = next;
  void loadAction(replacement);
}

function t(
  key: string,
  params: Readonly<Record<string, string | number>>,
  fallback: string
): string {
  const module = props.mode === "conquest" ? "conquest" : "campaign";
  return locale.t(`${module}.scenario.workspace.action-host.${key}`, params, fallback);
}

function label(contribution: ScenarioWorkspaceActionContribution): string {
  return contribution.labelKey
    ? locale.t(contribution.labelKey, {}, contribution.label)
    : contribution.label;
}

function loadingLabel(contribution: ScenarioWorkspaceActionContribution): string {
  const name = label(contribution);
  return t("loading", { name }, `正在加载${name}`);
}

function failureLabel(contribution: ScenarioWorkspaceActionContribution): string {
  const name = label(contribution);
  return t("failed", { name }, `${name}加载失败`);
}
</script>

<template>
  <div v-if="loadedActions.length" class="scenario-workspace-action-host">
    <div
      v-for="entry in loadedActions"
      :key="`${entry.contribution.mode}:${entry.contribution.id}`"
      class="scenario-workspace-action-contribution"
      :aria-label="label(entry.contribution)"
    >
      <component
        :is="entry.component"
        v-if="entry.component"
        :key="entry.loadId"
        :mode="mode"
        :variant="entry.contribution.id === 'lifecycle' ? variant : undefined"
      />
      <div
        v-else-if="entry.error"
        class="scenario-workspace-action-state scenario-workspace-action-state--error"
        role="alert"
      >
        <AlertTriangle :size="17" aria-hidden="true" />
        <span :title="entry.error">
          {{ failureLabel(entry.contribution) }}：{{ entry.error }}
        </span>
        <button
          class="icon-button"
          type="button"
          :aria-label="t('retry', {}, '重试加载')"
          :title="t('retry', {}, '重试加载')"
          @click="retry(entry)"
        ><RotateCcw :size="16" aria-hidden="true" /></button>
      </div>
      <div v-else class="scenario-workspace-action-state" role="status" aria-live="polite">
        <LoaderCircle class="operation-spinner" :size="17" aria-hidden="true" />
        <span>{{ loadingLabel(entry.contribution) }}</span>
      </div>
    </div>
  </div>
</template>
