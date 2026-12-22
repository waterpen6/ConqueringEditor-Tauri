<script setup lang="ts">
import { computed, onBeforeUnmount, reactive, ref, watch } from "vue";
import { CircleDollarSign, Factory } from "@lucide/vue";
import { useWorkspaceLeaveGuard } from "../../composables/use-workspace-leave-guard";
import { scenarioAreaIncomeBreakdown } from "../../features/scenario-economy/model";
import { activeResourceBuilding } from "../../features/gameplay/scenario-buildings";
import type { ViewportArea } from "../../services/viewport-patch";
import { useLocaleStore } from "../../stores/locale";
import { useWorkspaceStore } from "../../stores/workspace";
import type {
  AreaType,
  CanonicalScenario,
  MapEconomyBatchOperation,
  ScenarioMode
} from "../../types/contracts";
import SmartNumberControl from "../ui/SmartNumberControl.vue";

type EconomyTarget = "scenario" | "global";

const props = defineProps<{
  hostModuleId: string;
  mode: ScenarioMode;
  scenarioImportId: string;
  mapImportId: string;
  scenario: CanonicalScenario;
  mapArea: ViewportArea;
  scenarioEditable: boolean;
  globalEditable: boolean;
  initialScope?: EconomyTarget;
}>();

const emit = defineEmits<{
  "area-type-change": [value: AreaType];
  "scope-change": [value: EconomyTarget];
}>();

const workspace = useWorkspaceStore();
const locale = useLocaleStore();
const target = ref<EconomyTarget>(props.initialScope ?? "scenario");
watch(target, value => emit('scope-change', value), { immediate: true });
const draft = reactive<{ areaType: AreaType; tax: number; industry: number }>({
  areaType: "normal",
  tax: 0,
  industry: 0
});
const baseline = ref("");
const autosaving = ref(false);
const saveState = ref<"saved" | "pending" | "failed">("saved");
const lastFailedFingerprint = ref("");
const localError = ref("");
let autosaveTimer: ReturnType<typeof setTimeout> | null = null;
let saveSequence = 0;
let pendingSaves = 0;
const sharedValues = computed(() => workspace.mapAreaDisplayProperties(props.mapImportId, props.scenario.mapId)[props.mapArea.id] ?? props.mapArea);

const selectedOverride = computed(
  () => props.scenario.taxRules.overrides[String(props.mapArea.id)] ?? null
);
const activeScenarioOverride = computed(() =>
  props.scenario.taxRules.mode === "independent" ? selectedOverride.value : null
);
const authoritativeValues = computed(() => {
  if (target.value === "global") {
    return {
      areaType: sharedValues.value.areaType,
      tax: sharedValues.value.tax,
      industry: sharedValues.value.industry
    };
  }
  return {
    areaType: activeScenarioOverride.value?.areaType ?? sharedValues.value.areaType,
    tax: activeScenarioOverride.value?.tax ?? sharedValues.value.tax,
    industry: activeScenarioOverride.value?.industry ?? sharedValues.value.industry
  };
});
const scenarioArea = computed(() =>
  props.scenario.areas[String(props.mapArea.id)] ?? null
);
const incomeConstruction = computed(() => activeResourceBuilding(workspace.gameplayRules,
  workspace.gameplayRules?.scenarios?.find(value => value.file === props.scenario.fileName), props.mapArea.id)
  ? null : scenarioArea.value?.construction);
const moneyBreakdown = computed(() =>
  scenarioAreaIncomeBreakdown("money", draft.areaType, draft.tax, incomeConstruction.value, workspace.gameplayRules?.constructionRules)
);
const industryBreakdown = computed(() =>
  scenarioAreaIncomeBreakdown("industry", draft.areaType, draft.industry, incomeConstruction.value, workspace.gameplayRules?.constructionRules)
);
const authoritativeFingerprint = computed(
  () => `${authoritativeValues.value.areaType}:${authoritativeValues.value.tax}:${authoritativeValues.value.industry}`
);
const draftFingerprint = computed(() => `${draft.areaType}:${draft.tax}:${draft.industry}`);
const dirty = computed(() => baseline.value !== draftFingerprint.value);
const invalid = computed(() => !validIncome(draft.tax) || !validIncome(draft.industry));
const targetEditable = computed(() =>
  target.value === "scenario" ? props.scenarioEditable : props.globalEditable
);
const controlsDisabled = computed(() =>
  !targetEditable.value || (Boolean(workspace.busyAction) && !autosaving.value)
);
const remoteError = computed(() => {
  if (localError.value) return localError.value;
  const message = workspace.scenarioRuleMessageFor("tax");
  return message ? locale.localizeMessage(message) : "";
});
const prefix = computed(() => `${props.mode === "conquest" ? "conquest" : "campaign"}.scenario`);

useWorkspaceLeaveGuard({
  id: `${props.hostModuleId}.scenario-tax-draft`,
  moduleId: props.hostModuleId,
  label: "Scenario area economy draft",
  labelKey: `${props.hostModuleId}.scenario.workspace.unsaved.tax-title`,
  description: "Area income changes have not been written to the working copy.",
  descriptionKey: `${props.hostModuleId}.scenario.workspace.unsaved.tax-description`,
  isBlocking: () => dirty.value,
  save: () => persist(true),
  saveWhileEditing: true,
  canSave: () => !invalid.value && targetEditable.value && !workspace.busyAction,
  discard: loadAuthoritative
});

watch(
  [() => props.scenarioImportId, () => props.mapImportId, () => props.scenario.id, () => props.mapArea.id],
  loadAuthoritative,
  { immediate: true }
);

watch(authoritativeFingerprint, (next) => {
  if (next === draftFingerprint.value || !dirty.value) loadAuthoritative();
});

watch(
  () => [props.scenarioEditable, props.globalEditable] as const,
  ([scenarioEditable, globalEditable]) => {
    if (target.value === "scenario" && !scenarioEditable && globalEditable) {
      target.value = "global";
      loadAuthoritative();
    } else if (target.value === "global" && !globalEditable && scenarioEditable) {
      target.value = "scenario";
      loadAuthoritative();
    }
  },
  { immediate: true }
);

watch(
  () => workspace.busyAction,
  (action) => {
    if (!action && dirty.value) scheduleAutosave();
  }
);

onBeforeUnmount(clearAutosaveTimer);

function t(
  key: string,
  params: Readonly<Record<string, string | number>> = {},
  fallback = key
): string {
  return locale.t(`${prefix.value}.${key}`, params, fallback);
}

function validIncome(value: number): boolean {
  return Number.isInteger(value) && value >= -9999 && value <= 9999;
}

function signedIncome(value: number): string {
  return value >= 0 ? `+${value}` : String(value);
}

function loadAuthoritative(): void {
  clearAutosaveTimer();
  draft.areaType = authoritativeValues.value.areaType;
  emit("area-type-change", draft.areaType);
  draft.tax = authoritativeValues.value.tax;
  draft.industry = authoritativeValues.value.industry;
  baseline.value = authoritativeFingerprint.value;
  lastFailedFingerprint.value = "";
  localError.value = "";
  saveState.value = "saved";
}

function setAreaType(value: AreaType): void {
  draft.areaType = value;
  emit("area-type-change", value);
  markChanged();
}

function updateTax(value: string | number): void {
  draft.tax = Number(value);
  markChanged();
}

function updateIndustry(value: string | number): void {
  draft.industry = Number(value);
  markChanged();
}

function markChanged(): void {
  if (draftFingerprint.value !== lastFailedFingerprint.value) {
    lastFailedFingerprint.value = "";
    localError.value = "";
  }
  if (invalid.value) {
    saveState.value = "failed";
    return;
  }
  scheduleAutosave();
}

function clearAutosaveTimer(): void {
  if (autosaveTimer === null) return;
  clearTimeout(autosaveTimer);
  autosaveTimer = null;
}

function scheduleAutosave(): void {
  clearAutosaveTimer();
  if (!dirty.value || invalid.value || controlsDisabled.value) return;
  if (draftFingerprint.value === lastFailedFingerprint.value) return;
  saveState.value = "pending";
  void persist(false);
}

function selectTarget(next: EconomyTarget): void {
  if (next === target.value || !submit()) return;
  target.value = next;
  loadAuthoritative();
}

async function persist(force: boolean): Promise<boolean> {
  clearAutosaveTimer();
  if (!dirty.value) return true;
  if (invalid.value || !targetEditable.value || workspace.busyAction) {
    return false;
  }
  const fingerprint = draftFingerprint.value;
  if (!force && fingerprint === lastFailedFingerprint.value) return false;
  const values = { ...draft };
  const previousBaseline = baseline.value;
  const request = ++saveSequence;
  const requestTarget = target.value;
  const epoch = workspace.displayHistoryEpoch;
  const currentRequest = () => request === saveSequence && requestTarget === target.value && epoch === workspace.displayHistoryEpoch;
  baseline.value = fingerprint;
  pendingSaves += 1;
  autosaving.value = true;
  localError.value = "";
  saveState.value = "pending";
  try {
    const accepted = requestTarget === "scenario"
      ? await saveScenarioValues(values)
      : await saveGlobalValues(values);
    if (!accepted) {
      if (!currentRequest()) return false;
      baseline.value = previousBaseline;
      Object.assign(draft, values);
      lastFailedFingerprint.value = fingerprint;
      localError.value = remoteError.value
        || t("editor.economy.save-failed", {}, "收入写回失败");
      saveState.value = "failed";
      return false;
    }
    if (currentRequest()) {
      lastFailedFingerprint.value = "";
      saveState.value = "saved";
    }
    return true;
  } catch (error) {
    if (!currentRequest()) return false;
    baseline.value = previousBaseline;
    Object.assign(draft, values);
    lastFailedFingerprint.value = fingerprint;
    localError.value = error instanceof Error
      ? error.message
      : t("editor.economy.save-failed", {}, "收入写回失败");
    saveState.value = "failed";
    return false;
  } finally {
    pendingSaves -= 1;
    autosaving.value = pendingSaves > 0;
  }
}

async function saveScenarioValues(values: Readonly<typeof draft>): Promise<boolean> {
  return workspace.applyScenarioTaxBatch(props.scenarioImportId, props.scenario.id,
    props.mapImportId, props.scenario.mapId, { type: "areaIds", areaIds: [props.mapArea.id] }, {
      type: "patch", areaType: { action: "set", value: values.areaType },
      tax: { action: "set", value: values.tax }, industry: { action: "set", value: values.industry }
    });
}

async function saveGlobalValues(values: Readonly<typeof draft>): Promise<boolean> {
  const operation: MapEconomyBatchOperation = {
    type: "patch",
    areaType: { action: "set", value: values.areaType },
    tax: { action: "set", value: values.tax },
    industry: { action: "set", value: values.industry }
  };
  return workspace.applyMapEconomyBatch(
    props.scenarioImportId,
    props.scenario.id,
    props.mapImportId,
    props.scenario.mapId,
    { type: "areaIds", areaIds: [props.mapArea.id] },
    operation
  );
}

function submit(): boolean { void persist(true); return !dirty.value; }
defineExpose({ discard: loadAuthoritative, flush: () => persist(true), submit, setAreaType });
</script>

<template>
  <section class="scenario-area-economy">

    <div class="scenario-area-economy__targets" role="group" :aria-label="t('editor.economy.scope', {}, '收入设置范围')">
      <button
        type="button"
        :class="{ 'is-active': target === 'scenario' }"
        :aria-pressed="target === 'scenario'"
        :disabled="!scenarioEditable"
        @click="selectTarget('scenario')"
      >{{ t("editor.economy.scenario", {}, "剧本设置") }}</button>
      <button
        type="button"
        :class="{ 'is-active': target === 'global' }"
        :aria-pressed="target === 'global'"
        :disabled="!globalEditable"
        @click="selectTarget('global')"
      >{{ t("editor.economy.global", {}, "全局设置") }}</button>
    </div>
    <p class="scenario-area-economy__scope-note">
      {{ target === "scenario"
        ? t("editor.economy.scenario-note", {}, "仅修改当前剧本中的地块收入覆盖")
        : t("editor.economy.global-note", {}, "修改共享地图值，会影响引用该地图的剧本") }}
    </p>

    <div class="scenario-area-economy__fields">
      <label>
        <span><CircleDollarSign :size="16" aria-hidden="true" />{{ t("editor.economy.tax", {}, "基础金钱收入") }}</span>
        <SmartNumberControl
          :model-value="draft.tax"
          :min="-9999"
          :max="9999"
          :step="1"
          live
          :disabled="controlsDisabled"
          @update="updateTax"
        />
      </label>
      <label>
        <span><Factory :size="16" aria-hidden="true" />{{ t("editor.economy.industry", {}, "基础工业收入") }}</span>
        <SmartNumberControl
          :model-value="draft.industry"
          :min="-9999"
          :max="9999"
          :step="1"
          live
          :disabled="controlsDisabled"
          @update="updateIndustry"
        />
      </label>
    </div>

    <div class="scenario-area-economy__breakdown" aria-label="当前地块最终收入">
      <article>
        <header><span>金钱</span><strong>{{ moneyBreakdown.total }}</strong></header>
        <dl>
          <div><dt>基础收入</dt><dd>{{ moneyBreakdown.base }}</dd></div>
          <div><dt>地块收入</dt><dd>{{ signedIncome(moneyBreakdown.area) }}</dd></div>
          <div><dt>建筑收入</dt><dd>{{ signedIncome(moneyBreakdown.building) }}</dd></div>
        </dl>
      </article>
      <article>
        <header><span>工业</span><strong>{{ industryBreakdown.total }}</strong></header>
        <dl>
          <div><dt>基础收入</dt><dd>{{ industryBreakdown.base }}</dd></div>
          <div><dt>地块收入</dt><dd>{{ signedIncome(industryBreakdown.area) }}</dd></div>
          <div><dt>建筑收入</dt><dd>{{ signedIncome(industryBreakdown.building) }}</dd></div>
        </dl>
      </article>
    </div>

    <p v-if="invalid" class="scenario-area-economy__error" role="alert">
      {{ t("editor.economy.invalid", {}, "地块收入和工业收入必须是 -9999 到 9999 的整数。") }}
    </p>
    <p v-else-if="remoteError && saveState === 'failed'" class="scenario-area-economy__error" role="alert">
      {{ remoteError }}
    </p>
    <p v-else-if="!targetEditable" class="scenario-area-economy__error" role="status">
      {{ target === "scenario"
        ? t("editor.economy.scenario-unsupported", {}, "当前剧本不支持独立收入覆盖。")
        : t("editor.economy.global-unsupported", {}, "当前共享地图不支持地块经济编辑。") }}
    </p>
  </section>
</template>

<style scoped>
.scenario-area-economy {
  min-width: 0;
  display: grid;
  gap: 12px;
  margin: 0 22px;
  padding: 12px 0 0;
}

.scenario-area-economy__targets {
  min-width: 0;
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  padding: 3px;
  border: 1px solid var(--border-subtle);
  border-radius: 7px;
  background: var(--surface-inset);
}

.scenario-area-economy__targets button {
  min-width: 0;
  min-height: 42px;
  border: 0;
  border-radius: 5px;
  color: var(--text-secondary);
  background: transparent;
  font: inherit;
  font-size: 0.75rem;
  font-weight: 650;
  cursor: pointer;
  transition: color var(--motion-fast) ease, background-color var(--motion-fast) ease;
}

.scenario-area-economy__targets button:not(:disabled):hover {
  color: var(--text-primary);
  background: var(--surface-hover);
}

.scenario-area-economy__targets button.is-active {
  color: var(--text-primary);
  background: var(--surface-solid);
  box-shadow: var(--shadow-contact);
}

.scenario-area-economy__targets button:focus-visible {
  outline: 2px solid var(--focus-ring);
  outline-offset: 1px;
}

.scenario-area-economy__targets button:disabled {
  cursor: not-allowed;
  opacity: 0.48;
}

.scenario-area-economy__scope-note,
.scenario-area-economy__error {
  margin: 0;
  color: var(--text-muted);
  font-size: 0.6875rem;
  line-height: 1.45;
}

.scenario-area-economy__fields,
.scenario-area-economy__breakdown {
  min-width: 0;
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 12px;
}

.scenario-area-economy__fields label {
  min-width: 0;
  display: grid;
  gap: 7px;
}

.scenario-area-economy__fields label > span {
  display: flex;
  align-items: center;
  gap: 6px;
  color: var(--text-secondary);
  font-size: 0.75rem;
  font-weight: 650;
}

.scenario-area-economy__breakdown {
  padding: 11px 0;
  border-top: 1px solid var(--border-subtle);
  border-bottom: 1px solid var(--border-subtle);
}

.scenario-area-economy__breakdown article,
.scenario-area-economy__breakdown dl {
  min-width: 0;
  display: grid;
  gap: 6px;
  margin: 0;
}

.scenario-area-economy__breakdown article + article {
  padding-left: 12px;
  border-left: 1px solid var(--border-subtle);
}

.scenario-area-economy__breakdown header,
.scenario-area-economy__breakdown dl > div {
  min-width: 0;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}

.scenario-area-economy__breakdown header span {
  color: var(--text-secondary);
  font-size: 0.75rem;
  font-weight: 700;
}

.scenario-area-economy__breakdown header strong {
  color: var(--accent-strong);
  font-size: 1rem;
  font-variant-numeric: tabular-nums;
}

.scenario-area-economy__breakdown dt,
.scenario-area-economy__breakdown dd {
  margin: 0;
  color: var(--text-muted);
  font-size: 0.6875rem;
  font-variant-numeric: tabular-nums;
}

.scenario-area-economy__error {
  color: var(--danger);
}

@container (max-width: 390px) {
  .scenario-area-economy {
    margin-inline: 16px;
  }

  .scenario-area-economy__fields,
  .scenario-area-economy__breakdown {
    grid-template-columns: minmax(0, 1fr);
  }

  .scenario-area-economy__breakdown article + article {
    padding-top: 10px;
    padding-left: 0;
    border-top: 1px solid var(--border-subtle);
    border-left: 0;
  }
}
</style>
