<script setup lang="ts">
import { computed, reactive, ref, watch } from "vue";
import {
  AlertTriangle,
  CircleDollarSign,
  Factory,
  LoaderCircle,
  RotateCcw,
  Save
} from "@lucide/vue";
import { useWorkspaceLeaveGuard } from "../../composables/use-workspace-leave-guard";
import { useScenarioRuleContext } from "../../scenario-rules";
import type { CanonicalScenarioMaintenanceRules } from "../../types/contracts";
import SmartNumberControl from "../ui/SmartNumberControl.vue";
import ToggleSwitch from "../ui/ToggleSwitch.vue";

const context = useScenarioRuleContext();
const workspaceModuleId = context.hostModuleId;
const namespace = computed(() => `scenario.rule.${context.mode.value}.maintenance`);
const idPrefix = computed(() => `scenario-maintenance-${context.scenario.value.id}`);
const moneyTitleId = computed(() => `${idPrefix.value}-money-title`);
const industryTitleId = computed(() => `${idPrefix.value}-industry-title`);
const baseline = ref("");
const conflict = ref(false);
const draft = reactive<CanonicalScenarioMaintenanceRules>({
  moneyEnabled: false,
  moneyRate: 10,
  industryEnabled: false,
  industryRate: 10
});

const authoritativeFingerprint = computed(() => fingerprint(context.scenario.value.maintenance));
const draftFingerprint = computed(() => fingerprint(draft));
const dirty = computed(() => baseline.value !== draftFingerprint.value);
useWorkspaceLeaveGuard({
  id: `${workspaceModuleId}.scenario-maintenance-draft`,
  moduleId: workspaceModuleId,
  label: "Scenario maintenance rule draft",
  labelKey: `${workspaceModuleId}.scenario.workspace.unsaved.maintenance-title`,
  description: "Maintenance rule changes have not been written to the scenario working copy.",
  descriptionKey: `${workspaceModuleId}.scenario.workspace.unsaved.maintenance-description`,
  isBlocking: () => dirty.value,
  save: apply,
  discard: reload
});
const busy = computed(() => context.busyAction.value === "set-scenario-maintenance");
const supported = computed(() => context.isCapabilitySupported("scenario-maintenance-edit"));
const disabled = computed(() => context.commandBusy.value || !supported.value || conflict.value);
const active = computed(() => draft.moneyEnabled || draft.industryEnabled);
const rateInvalid = computed(
  () => !validRate(draft.moneyRate) || !validRate(draft.industryRate)
);
const errorText = computed(() => {
  const error = context.errorFor("maintenance");
  return error ? context.localizeMessage(error) : "";
});

watch(
  () => context.scenario.value.id,
  () => reload(),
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

function fingerprint(value: CanonicalScenarioMaintenanceRules): string {
  return `${Number(value.moneyEnabled)}:${value.moneyRate}:${Number(value.industryEnabled)}:${value.industryRate}`;
}

function validRate(value: number): boolean {
  return Number.isInteger(value) && value >= 0 && value <= 100;
}

function loadAuthoritative(): void {
  Object.assign(draft, context.scenario.value.maintenance);
  baseline.value = authoritativeFingerprint.value;
  conflict.value = false;
}

function reload(): void {
  loadAuthoritative();
}

function t(
  key: string,
  params: Readonly<Record<string, string | number>> = {},
  fallback = key
): string {
  return context.translate(`${namespace.value}.${key}`, params, fallback);
}

async function apply(): Promise<void> {
  if (!dirty.value || disabled.value || rateInvalid.value) return;
  const submitted = { ...draft };
  const accepted = await context.setMaintenance(submitted);
  if (accepted) {
    baseline.value = fingerprint(submitted);
    conflict.value = false;
  }
}
</script>

<template>
  <form class="scenario-maintenance-rule" :aria-busy="busy" @submit.prevent="apply">
    <header class="scenario-maintenance-header">
      <div>
        <p class="eyebrow">{{ t("eyebrow", {}, "经济规则") }}</p>
        <div class="scenario-world-wrap-title-row">
          <h2>{{ t("label", {}, "维护费") }}</h2>
          <span
            class="scenario-rule-status"
            :class="active ? 'scenario-rule-status--active' : ''"
          >
            {{ dirty
              ? t("state.unsaved", {}, "待应用")
              : active
                ? t("state.active", {}, "规则生效")
                : t("state.inactive", {}, "规则关闭") }}
          </span>
        </div>
        <p>{{ t("description", {}, "配置剧本资金与工业维护费规则") }}</p>
      </div>
    </header>

    <div class="scenario-maintenance-resources">
      <section class="scenario-maintenance-resource" :aria-labelledby="moneyTitleId">
        <CircleDollarSign :size="20" aria-hidden="true" />
        <div class="scenario-maintenance-resource-copy">
          <strong :id="moneyTitleId">{{ t("resource.money", {}, "资金维护") }}</strong>
          <span>{{ t("resource.money-description", {}, "按单位价值从所属国家扣除资金") }}</span>
        </div>
        <ToggleSwitch :model-value="draft.moneyEnabled" :label="t('field.enabled', { name: t('resource.money', {}, '资金维护') }, '启用资金维护')" :disabled="disabled" @update="draft.moneyEnabled = $event" />
        <label class="scenario-maintenance-rate">
          <span>{{ t("field.rate", { name: t("resource.money", {}, "资金维护") }, "资金维护费率") }}</span>
          <SmartNumberControl :model-value="draft.moneyRate" :min="0" :max="100" :step="1" value-suffix="%" :disabled="disabled" @update="draft.moneyRate = Number($event)" />
        </label>
      </section>

      <section class="scenario-maintenance-resource" :aria-labelledby="industryTitleId">
        <Factory :size="20" aria-hidden="true" />
        <div class="scenario-maintenance-resource-copy">
          <strong :id="industryTitleId">{{ t("resource.industry", {}, "工业维护") }}</strong>
          <span>{{ t("resource.industry-description", {}, "按单位工业成本从所属国家扣除工业") }}</span>
        </div>
        <ToggleSwitch :model-value="draft.industryEnabled" :label="t('field.enabled', { name: t('resource.industry', {}, '工业维护') }, '启用工业维护')" :disabled="disabled" @update="draft.industryEnabled = $event" />
        <label class="scenario-maintenance-rate">
          <span>{{ t("field.rate", { name: t("resource.industry", {}, "工业维护") }, "工业维护费率") }}</span>
          <SmartNumberControl :model-value="draft.industryRate" :min="0" :max="100" :step="1" value-suffix="%" :disabled="disabled" @update="draft.industryRate = Number($event)" />
        </label>
      </section>
    </div>

    <div v-if="!supported" class="scenario-rule-error" role="status" aria-live="polite">
      <AlertTriangle :size="18" aria-hidden="true" />
      <span>{{ t("error.unsupported", {}, "当前剧本不支持维护费规则编辑。") }}</span>
    </div>
    <div v-else-if="conflict" class="scenario-rule-error" role="alert" aria-live="assertive">
      <AlertTriangle :size="18" aria-hidden="true" />
      <div>
        <strong>{{ t("conflict.title", {}, "源文件已变化") }}</strong>
        <span>{{ t("conflict.description", {}, "重新载入后再编辑，避免覆盖新状态。") }}</span>
      </div>
    </div>
    <div v-else-if="rateInvalid" class="scenario-rule-error" role="alert" aria-live="assertive">
      <AlertTriangle :size="18" aria-hidden="true" />
      <span>{{ t("error.rate", {}, "资金与工业维护费率必须是 0 到 100 的整数。") }}</span>
    </div>
    <div v-if="errorText" class="scenario-rule-error" role="alert" aria-live="assertive">
      <AlertTriangle :size="18" aria-hidden="true" />
      <span>{{ errorText }}</span>
    </div>

    <footer class="scenario-maintenance-actions">
      <button
        class="button button--quiet"
        type="button"
        :disabled="busy || (!dirty && !conflict)"
        @click="reload"
      >
        <RotateCcw :size="16" aria-hidden="true" />
        {{ t("reload", {}, "重新载入") }}
      </button>
    </footer>
  </form>
</template>
