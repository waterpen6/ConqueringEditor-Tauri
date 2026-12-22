<script setup lang="ts">
import { computed, defineAsyncComponent, reactive, ref, watch } from "vue";
import {
  AlertTriangle,
  Layers3,
  LoaderCircle,
  Plus,
  RotateCcw,
  Save,
  TableProperties,
  Trash2
} from "@lucide/vue";
import { useWorkspaceLeaveGuard } from "../../composables/use-workspace-leave-guard";
import { useScenarioRuleContext } from "../../scenario-rules";
import { useWorkspaceStore } from "../../stores/workspace";
import type {
  AreaType,
  CanonicalScenarioTaxRules
} from "../../types/contracts";
import SmartNumberControl from "../ui/SmartNumberControl.vue";
import ToggleSwitch from "../ui/ToggleSwitch.vue";

interface TaxOverrideView {
  readonly areaType: AreaType | null;
  readonly tax: number | null;
  readonly industry: number | null;
  readonly sourceAttributes: Readonly<Record<string, string>>;
}

const context = useScenarioRuleContext();
const workspaceModuleId = context.hostModuleId;
const workspace = useWorkspaceStore();
const ScenarioTaxTableWorkspace = defineAsyncComponent(
  () => import("./ScenarioTaxTableWorkspace.vue")
);
const tableOpen = ref(false);
const namespace = computed(() => `scenario.rule.${context.mode.value}.tax`);
const selected = computed(() => context.selectedMapArea.value);
const rules = computed(() => context.scenario.value.taxRules);
const selectedOverride = computed(() => {
  const area = selected.value;
  return area ? rules.value.overrides[String(area.id)] ?? null : null;
});
const supported = computed(() => context.isCapabilitySupported("scenario-tax-edit"));
const tableAvailable = computed(
  () => supported.value && workspace.connectionMode === "tauri"
);
const rangeVerified = computed(
  () => context.isCapabilitySupported("scenario-tax-override-edit")
);
const busy = computed(() => context.busyAction.value === "set-scenario-tax-rules");
const disabled = computed(
  () => context.commandBusy.value || !supported.value || conflict.value
);
const overrideDisabled = computed(() => disabled.value || !rangeVerified.value);
const overrideCount = computed(() => Object.keys(rules.value.overrides).length);
const baseline = ref("");
const conflict = ref(false);
const draft = reactive({
  overrideType: true,
  areaType: "normal" as AreaType,
  overrideTax: true,
  tax: 0,
  overrideIndustry: true,
  industry: 0
});
const draftFingerprint = computed(() => fingerprintDraft());
const authoritativeFingerprint = computed(() => fingerprintOverride(selectedOverride.value));
const dirty = computed(
  () => selectedOverride.value !== null && baseline.value !== draftFingerprint.value
);
useWorkspaceLeaveGuard({
  id: `${workspaceModuleId}.scenario-tax-draft`,
  moduleId: workspaceModuleId,
  label: "Scenario tax override draft",
  labelKey: `${workspaceModuleId}.scenario.workspace.unsaved.tax-title`,
  description: "Area tax override changes have not been written to the scenario working copy.",
  descriptionKey: `${workspaceModuleId}.scenario.workspace.unsaved.tax-description`,
  isBlocking: () => dirty.value,
  save: applyOverride,
  discard: loadAuthoritative
});
const emptyDraft = computed(() => {
  const current = selectedOverride.value;
  return current !== null
    && !draft.overrideType
    && !draft.overrideTax
    && !draft.overrideIndustry
    && Object.keys(current.sourceAttributes).length === 0;
});
const invalidIncome = computed(
  () => selectedOverride.value !== null
    && ((draft.overrideTax && !validIncome(draft.tax))
      || (draft.overrideIndustry && !validIncome(draft.industry)))
);
const invalid = computed(() => emptyDraft.value || invalidIncome.value);
const errorText = computed(() => {
  const error = context.errorFor("tax");
  return error ? context.localizeMessage(error) : "";
});
const areaTypeOptions = computed<Array<{ value: AreaType; label: string }>>(() => [
  { value: "normal", label: t("type.normal", {}, "普通地块") },
  { value: "normal city", label: t("type.normal-city", {}, "普通城市") },
  { value: "large city", label: t("type.large-city", {}, "大型城市") },
  { value: "capital", label: t("type.capital", {}, "首都") },
  { value: "port", label: t("type.port", {}, "港口") }
]);

watch(
  () => [context.scenario.value.id, selected.value?.id] as const,
  loadAuthoritative,
  { immediate: true }
);

watch(authoritativeFingerprint, (next) => {
  if (next === draftFingerprint.value) {
    baseline.value = next;
    conflict.value = false;
  } else if (dirty.value) {
    conflict.value = true;
  } else {
    loadAuthoritative();
  }
});

function validIncome(value: number): boolean {
  return Number.isInteger(value) && value >= -9999 && value <= 9999;
}

function areaTypeLabel(value: AreaType): string {
  return areaTypeOptions.value.find((option) => option.value === value)?.label ?? value;
}

function fingerprintOverride(
  value: TaxOverrideView | null
): string {
  if (!value) return "none";
  return [
    value.areaType ?? "inherit",
    value.tax ?? "inherit",
    value.industry ?? "inherit",
    JSON.stringify(value.sourceAttributes)
  ].join(":");
}

function fingerprintDraft(): string {
  const current = selectedOverride.value;
  if (!current) return "none";
  return fingerprintOverride({
    areaType: draft.overrideType ? draft.areaType : null,
    tax: draft.overrideTax ? draft.tax : null,
    industry: draft.overrideIndustry ? draft.industry : null,
    sourceAttributes: current.sourceAttributes
  });
}

function loadAuthoritative(): void {
  const area = selected.value;
  const current = selectedOverride.value;
  draft.overrideType = current?.areaType !== null && current?.areaType !== undefined;
  draft.areaType = current?.areaType ?? area?.areaType ?? "normal";
  draft.overrideTax = current?.tax !== null && current?.tax !== undefined;
  draft.tax = current?.tax ?? area?.tax ?? 0;
  draft.overrideIndustry = current?.industry !== null && current?.industry !== undefined;
  draft.industry = current?.industry ?? area?.industry ?? 0;
  baseline.value = fingerprintOverride(current);
  conflict.value = false;
}

function cloneRules(): CanonicalScenarioTaxRules {
  return {
    mode: rules.value.mode,
    overrides: Object.fromEntries(
      Object.entries(rules.value.overrides).map(([areaId, value]) => [
        areaId,
        { ...value, sourceAttributes: { ...value.sourceAttributes } }
      ])
    )
  };
}

function t(
  key: string,
  params: Readonly<Record<string, string | number>> = {},
  fallback = key
): string {
  return context.translate(`${namespace.value}.${key}`, params, fallback);
}

async function enableIndependent(): Promise<void> {
  if (overrideDisabled.value || rules.value.mode === "independent") return;
  const next = cloneRules();
  next.mode = "independent";
  await context.setTaxRules(next);
}

async function useShared(): Promise<void> {
  if (disabled.value || (rules.value.mode === "shared" && overrideCount.value === 0)) return;
  await context.setTaxRules({ mode: "shared", overrides: {} });
}

async function addOverride(): Promise<void> {
  const area = selected.value;
  if (!area || overrideDisabled.value || selectedOverride.value) return;
  const next = cloneRules();
  next.mode = "independent";
  next.overrides[String(area.id)] = {
    areaType: area.areaType,
    tax: area.tax,
    industry: area.industry,
    sourceAttributes: {}
  };
  await context.setTaxRules(next);
}

async function removeOverride(): Promise<void> {
  const area = selected.value;
  if (!area || overrideDisabled.value || !selectedOverride.value) return;
  const next = cloneRules();
  delete next.overrides[String(area.id)];
  await context.setTaxRules(next);
}

async function applyOverride(): Promise<void> {
  const area = selected.value;
  const current = selectedOverride.value;
  if (!area || !current || overrideDisabled.value || !dirty.value || invalid.value) return;
  const next = cloneRules();
  next.overrides[String(area.id)] = {
    areaType: draft.overrideType ? draft.areaType : null,
    tax: draft.overrideTax ? draft.tax : null,
    industry: draft.overrideIndustry ? draft.industry : null,
    sourceAttributes: { ...current.sourceAttributes }
  };
  const accepted = await context.setTaxRules(next);
  if (accepted) {
    baseline.value = fingerprintDraft();
    conflict.value = false;
  }
}
</script>

<template>
  <section class="scenario-tax-rule" :aria-busy="busy">
    <header class="scenario-tax-header">
      <div class="scenario-tax-copy">
        <p class="eyebrow">{{ t("eyebrow", {}, "收入规则") }}</p>
        <div class="scenario-world-wrap-title-row">
          <h2>{{ t("label", {}, "剧本收入") }}</h2>
          <span
            class="scenario-rule-status"
            :class="rules.mode === 'independent' ? 'scenario-rule-status--active' : ''"
          >
            {{ rules.mode === "independent"
              ? t("state.independent", { count: overrideCount }, `${overrideCount} 个覆盖`)
              : overrideCount > 0
                ? t("state.shared-dormant", { count: overrideCount }, `共享收入 · ${overrideCount} 个休眠覆盖`)
                : t("state.shared", {}, "使用共享收入") }}
          </span>
        </div>
        <p>{{ t("description", {}, "配置剧本独立税收与工业覆盖") }}</p>
      </div>
      <div class="scenario-tax-header-actions">
        <button
          class="button button--quiet scenario-tax-table-open"
          type="button"
          :disabled="!tableAvailable"
          :title="tableAvailable
            ? t('table.open', {}, '全图收入')
            : workspace.connectionMode === 'tauri'
              ? t('error.unsupported', {}, '当前剧本不支持税收编辑。')
              : t('table.error.preview', {}, '浏览器预览不能查询全图收入。')"
          @click="tableOpen = true"
        ><TableProperties :size="16" aria-hidden="true" />{{ t("table.open", {}, "全图收入") }}</button>
        <div class="scenario-tax-mode" role="group" :aria-label="t('label', {}, '剧本收入')">
        <button
          type="button"
          :class="{ 'is-active': rules.mode === 'shared' }"
          :disabled="disabled || (rules.mode === 'shared' && overrideCount === 0)"
          :aria-pressed="rules.mode === 'shared'"
          :title="t('mode.switch-shared', { count: overrideCount }, `恢复共享并清除 ${overrideCount} 个覆盖`)"
          @click="useShared"
        >{{ t("mode.shared", {}, "共享地图") }}</button>
        <button
          type="button"
          :class="{ 'is-active': rules.mode === 'independent' }"
          :disabled="overrideDisabled || rules.mode === 'independent'"
          :aria-pressed="rules.mode === 'independent'"
          :title="rangeVerified
            ? t('mode.switch-independent', {}, '启用剧本独立收入')
            : t('error.range-unverified', {}, '缺少地图地块范围证据；不能启用独立覆盖。')"
          @click="enableIndependent"
        >{{ t("mode.independent", {}, "剧本独立") }}</button>
        </div>
      </div>
    </header>

    <div v-if="selected" class="scenario-tax-selection">
      <div class="scenario-tax-area-title">
        <Layers3 :size="18" aria-hidden="true" />
        <strong>{{ t("selection.area", { id: selected.id }, `地块 #${selected.id}`) }}</strong>
        <span>{{ t("selection.shared", {}, "共享地图值") }}</span>
      </div>
      <dl class="scenario-tax-shared-values">
        <div><dt>{{ t("field.type", {}, "地块类型") }}</dt><dd>{{ areaTypeLabel(selected.areaType) }}</dd></div>
        <div><dt>{{ t("field.tax", {}, "税收") }}</dt><dd>{{ selected.tax }}</dd></div>
        <div><dt>{{ t("field.industry", {}, "工业") }}</dt><dd>{{ selected.industry }}</dd></div>
      </dl>

      <form
        v-if="rules.mode === 'independent' && selectedOverride"
        class="scenario-tax-override-form"
        @submit.prevent="applyOverride"
      >
        <div class="scenario-tax-field scenario-tax-field--type" role="group" :aria-label="t('field.type', {}, '地块类型')">
          <ToggleSwitch :model-value="draft.overrideType" :label="t('field.enabled', { name: t('field.type', {}, '地块类型') }, '覆盖地块类型')" :disabled="overrideDisabled" @update="draft.overrideType = $event" />
          <select
            v-model="draft.areaType"
            :disabled="overrideDisabled || !draft.overrideType"
            :aria-label="t('field.type-value', {}, '覆盖地块类型值')"
          >
            <option v-for="option in areaTypeOptions" :key="option.value" :value="option.value">
              {{ option.label }}
            </option>
          </select>
        </div>
        <div class="scenario-tax-field" role="group" :aria-label="t('field.tax', {}, '税收')">
          <ToggleSwitch :model-value="draft.overrideTax" :label="t('field.enabled', { name: t('field.tax', {}, '税收') }, '覆盖税收')" :disabled="overrideDisabled" @update="draft.overrideTax = $event" />
          <SmartNumberControl :model-value="draft.tax" :min="-9999" :max="9999" :step="1" :disabled="overrideDisabled || !draft.overrideTax" @update="draft.tax = Number($event)" />
        </div>
        <div class="scenario-tax-field" role="group" :aria-label="t('field.industry', {}, '工业')">
          <ToggleSwitch :model-value="draft.overrideIndustry" :label="t('field.enabled', { name: t('field.industry', {}, '工业') }, '覆盖工业')" :disabled="overrideDisabled" @update="draft.overrideIndustry = $event" />
          <SmartNumberControl :model-value="draft.industry" :min="-9999" :max="9999" :step="1" :disabled="overrideDisabled || !draft.overrideIndustry" @update="draft.industry = Number($event)" />
        </div>
        <div class="scenario-tax-actions">
          <button class="button button--quiet" type="button" :disabled="overrideDisabled" @click="removeOverride">
            <Trash2 :size="16" aria-hidden="true" />{{ t("remove", {}, "移除所选覆盖") }}
          </button>
          <button class="button button--quiet" type="button" :disabled="!dirty && !conflict" @click="loadAuthoritative">
            <RotateCcw :size="16" aria-hidden="true" />{{ t("reload", {}, "重新载入") }}
          </button>
        </div>
      </form>
      <button
        v-else-if="rules.mode === 'independent'"
        class="button button--quiet scenario-tax-add"
        type="button"
        :disabled="overrideDisabled"
        @click="addOverride"
      ><Plus :size="16" aria-hidden="true" />{{ t("add", {}, "覆盖所选地块") }}</button>
    </div>
    <div v-else class="scenario-tax-empty">
      <TableProperties :size="18" aria-hidden="true" />
      <span>{{ t("selection.empty", {}, "使用“全图收入”编辑各地块收入覆盖") }}</span>
    </div>

    <div v-if="!supported" class="scenario-rule-error" role="status" aria-live="polite">
      <AlertTriangle :size="18" aria-hidden="true" />
      <span>{{ t("error.unsupported", {}, "当前剧本不支持税收编辑。") }}</span>
    </div>
    <div v-else-if="!rangeVerified" class="scenario-rule-error" role="status" aria-live="polite">
      <AlertTriangle :size="18" aria-hidden="true" />
      <span>{{ t("error.range-unverified", {}, "缺少地图地块范围证据；仍可恢复共享模式，但不能编辑覆盖。") }}</span>
    </div>
    <div v-else-if="conflict" class="scenario-rule-error" role="alert" aria-live="assertive">
      <AlertTriangle :size="18" aria-hidden="true" />
      <span>{{ t("conflict", {}, "源文件已变化，请重新载入后再编辑。") }}</span>
    </div>
    <div v-else-if="emptyDraft" class="scenario-rule-error" role="alert" aria-live="assertive">
      <AlertTriangle :size="18" aria-hidden="true" />
      <span>{{ t("error.empty", {}, "空覆盖不会改变运行结果；请移除覆盖或至少启用一个字段。") }}</span>
    </div>
    <div v-else-if="invalidIncome" class="scenario-rule-error" role="alert" aria-live="assertive">
      <AlertTriangle :size="18" aria-hidden="true" />
      <span>{{ t("error.invalid", {}, "税收和工业必须是 -9999 到 9999 的整数。") }}</span>
    </div>
    <div v-if="errorText" class="scenario-rule-error" role="alert" aria-live="assertive">
      <AlertTriangle :size="18" aria-hidden="true" />
      <span>{{ errorText }}</span>
    </div>
    <Teleport to="body">
      <ScenarioTaxTableWorkspace v-if="tableOpen" @close="tableOpen = false" />
    </Teleport>
  </section>
</template>
