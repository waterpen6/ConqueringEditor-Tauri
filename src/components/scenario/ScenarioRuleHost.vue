<script setup lang="ts">
import {
  computed,
  markRaw,
  readonly,
  shallowRef,
  toRef,
  watch,
  type Component
} from "vue";
import { AlertTriangle, LoaderCircle, RotateCcw } from "@lucide/vue";
import {
  provideScenarioRuleContext,
  scenarioRuleRegistry,
  type ScenarioRuleContribution
} from "../../scenario-rules";
import { useBlockingLoadingOverlay } from "../../composables/use-blocking-loading-overlay";
import { useLocaleStore } from "../../stores/locale";
import { useWorkspaceStore } from "../../stores/workspace";
import type {
  CanonicalScenario,
  CapabilityEntry,
  ScenarioMode,
  ScenarioWorldWrapEligibility
} from "../../types/contracts";
import type { ViewportArea } from "../../services/viewport-patch";

interface LoadedRule {
  contribution: ScenarioRuleContribution;
  component: Component | null;
  loading: boolean;
  error: string;
  loadId: number;
}

const props = defineProps<{
  hostModuleId: string;
  mode: ScenarioMode;
  importId: string;
  scenario: CanonicalScenario;
  eligibility: ScenarioWorldWrapEligibility | null;
  selectedMapArea: ViewportArea | null;
  capabilities: readonly CapabilityEntry[];
  ruleIds?: readonly string[];
}>();

const workspace = useWorkspaceStore();
const locale = useLocaleStore();
const loadedRules = shallowRef<readonly LoadedRule[]>([]);
const busy = computed(() => workspace.busyAction === "set-scenario-world-wrap");
const commandBusy = computed(() => {
  const action = workspace.busyAction;
  return action?.startsWith("set-scenario-") === true
    || action?.startsWith("apply-scenario-") === true;
});
const disabled = computed(
  () =>
    busy.value
    || !props.capabilities.some(
      (entry) => entry.capability === "scenario-world-wrap-edit" && entry.status === "supported"
    )
);
const error = computed(() => workspace.scenarioRuleMessage);
const rulesLoading = computed(() => loadedRules.value.some((entry) => entry.loading));
let nextLoadId = 0;
useBlockingLoadingOverlay(rulesLoading);

provideScenarioRuleContext({
  hostModuleId: props.hostModuleId,
  importId: readonly(toRef(props, "importId")),
  mode: readonly(toRef(props, "mode")),
  scenario: readonly(toRef(props, "scenario")),
  eligibility: readonly(toRef(props, "eligibility")),
  selectedMapArea: readonly(toRef(props, "selectedMapArea")),
  runtimeIdentity: readonly(toRef(workspace, "scenarioRuntimeIdentity")),
  disabled: readonly(disabled),
  busy: readonly(busy),
  error: readonly(error),
  commandBusy: readonly(commandBusy),
  busyAction: readonly(toRef(workspace, "busyAction")),
  isCapabilitySupported: (capability) => props.capabilities.some(
    (entry) => entry.capability === capability && entry.status === "supported"
  ),
  errorFor: (ruleId) => workspace.scenarioRuleMessageFor(ruleId),
  setWorldWrap: (enabled) => workspace.setScenarioWorldWrap(enabled, props.importId),
  setMaintenance: (maintenance) => workspace.setScenarioMaintenance(maintenance, props.importId),
  setTaxRules: (taxRules) => workspace.setScenarioTaxRules(taxRules, props.importId),
  translate: (key, params = {}, fallback) => locale.t(key, params, fallback),
  localizeMessage: (message) => locale.localizeMessage(message)
});

watch([() => props.mode, () => props.ruleIds, scenarioRuleRegistry.revision], synchronizeRules, {
  immediate: true
});

function synchronizeRules(): void {
  const previous = new Map(
    loadedRules.value.map((entry) => [entry.contribution.id, entry] as const)
  );
  const pending: LoadedRule[] = [];
  const allowedRuleIds = props.ruleIds ? new Set(props.ruleIds) : null;
  const next = scenarioRuleRegistry
    .list(props.mode)
    .filter((contribution) => !allowedRuleIds || allowedRuleIds.has(contribution.id))
    .map((contribution) => {
      const existing = previous.get(contribution.id);
      if (existing?.contribution === contribution) return existing;
      const entry: LoadedRule = {
        contribution,
        component: null,
        loading: true,
        error: "",
        loadId: ++nextLoadId
      };
      pending.push(entry);
      return entry;
    });
  loadedRules.value = next;
  pending.forEach((entry) => void loadRule(entry));
}

async function loadRule(entry: LoadedRule): Promise<void> {
  try {
    const component = await entry.contribution.component();
    if (!component) throw new Error("组件加载器没有返回 Vue 组件。");
    updateRule(entry, { ...entry, component: markRaw(component), loading: false, error: "" });
  } catch (error) {
    updateRule(entry, {
      ...entry,
      component: null,
      loading: false,
      error: error instanceof Error ? error.message : String(error)
    });
  }
}

function updateRule(expected: LoadedRule, replacement: LoadedRule): void {
  const index = loadedRules.value.findIndex(
    (entry) => entry.loadId === expected.loadId && entry.contribution === expected.contribution
  );
  if (index < 0) return;
  if (
    scenarioRuleRegistry.get(expected.contribution.mode, expected.contribution.id)
    !== expected.contribution
  ) {
    return;
  }
  const next = loadedRules.value.slice();
  next[index] = replacement;
  loadedRules.value = next;
}

function retryRule(entry: LoadedRule): void {
  const replacement = { ...entry, component: null, loading: true, error: "", loadId: ++nextLoadId };
  const index = loadedRules.value.indexOf(entry);
  if (index < 0) return;
  const next = loadedRules.value.slice();
  next[index] = replacement;
  loadedRules.value = next;
  void loadRule(replacement);
}

function label(contribution: ScenarioRuleContribution): string {
  return contribution.labelKey
    ? locale.t(contribution.labelKey, {}, contribution.label)
    : contribution.label;
}

function hostText(
  contribution: ScenarioRuleContribution,
  key: string,
  fallback: string
): string {
  const namespace = `scenario.rule.${contribution.mode}.${contribution.id}`;
  return locale.t(`${namespace}.${key}`, { name: label(contribution) }, fallback);
}
</script>

<template>
  <section class="scenario-rule-host" :aria-busy="commandBusy">
    <section
      v-for="entry in loadedRules"
      :key="`${entry.contribution.mode}:${entry.contribution.id}`"
      class="scenario-rule-contribution"
      :aria-label="label(entry.contribution)"
    >
      <component :is="entry.component" v-if="entry.component" :key="entry.loadId" />
      <div v-else-if="entry.error" class="scenario-rule-load-state scenario-rule-load-state--error" role="alert">
        <AlertTriangle :size="18" aria-hidden="true" />
        <div>
          <strong>{{ hostText(entry.contribution, "host.failed", `${label(entry.contribution)}加载失败`) }}</strong>
          <span>{{ entry.error }}</span>
        </div>
        <button class="button button--quiet" type="button" @click="retryRule(entry)">
          <RotateCcw :size="16" aria-hidden="true" />
          {{ hostText(entry.contribution, "host.retry", "重试") }}
        </button>
      </div>
      <div v-else class="scenario-rule-load-state" role="status" aria-live="polite">
        <LoaderCircle class="operation-spinner" :size="18" aria-hidden="true" />
        <span>{{ hostText(entry.contribution, "host.loading", `正在加载${label(entry.contribution)}`) }}</span>
      </div>
    </section>
    <div v-if="loadedRules.length === 0" class="scenario-rule-load-state" role="status">
      {{ locale.t(`scenario.rule.${mode}.world-wrap.host.empty`, {}, "当前剧本没有已注册的运行规则。") }}
    </div>
  </section>
</template>
