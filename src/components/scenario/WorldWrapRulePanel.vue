<script setup lang="ts">
import { computed } from "vue";
import {
  AlertTriangle,
  FileCode2,
  Layers3,
  LoaderCircle,
  Map as MapIcon,
  ShieldCheck
} from "@lucide/vue";
import { useScenarioRuleContext } from "../../scenario-rules";

const context = useScenarioRuleContext();
const scenario = context.scenario;
const busy = context.busy;
const namespace = computed(() => `scenario.rule.${context.mode.value}.world-wrap`);
const eligibility = computed(() => context.eligibility.value);
const enablingBlocked = computed(
  () => !context.scenario.value.worldWrap && !eligibility.value?.eligible
);
const toggleDisabled = computed(() => context.disabled.value || enablingBlocked.value);
const errorText = computed(() =>
  context.error.value ? context.localizeMessage(context.error.value) : ""
);
const reasonText = computed(() => {
  const reason = eligibility.value?.reason ?? "missing-areas-enable-reference";
  return t(`reason.${reason}`, {}, "当前场景未通过地图循环运行资格门禁。");
});

function t(
  key: string,
  params: Readonly<Record<string, string | number>> = {},
  fallback = key
): string {
  return context.translate(`${namespace.value}.${key}`, params, fallback);
}

async function onToggle(event: Event): Promise<void> {
  const input = event.currentTarget as HTMLInputElement;
  const next = input.checked;
  const accepted = await context.setWorldWrap(next);
  if (!accepted) input.checked = context.scenario.value.worldWrap;
}
</script>

<template>
  <div class="scenario-world-wrap-rule">
    <div class="scenario-world-wrap-copy">
      <p class="eyebrow">{{ t("eyebrow", {}, "运行规则") }}</p>
      <div class="scenario-world-wrap-title-row">
        <h2>{{ t("label", {}, "地图循环") }}</h2>
        <span
          class="scenario-rule-status"
          :class="scenario.worldWrap ? 'scenario-rule-status--active' : ''"
        >
          {{ scenario.worldWrap ? t("state.enabled", {}, "已启用") : t("state.disabled", {}, "未启用") }}
        </span>
      </div>
      <p>{{ t("description", {}, "配置 WC2 水平世界循环规则与运行资格") }}</p>
    </div>

    <div class="scenario-world-wrap-control">
      <label class="scenario-rule-switch">
        <input
          type="checkbox"
          role="switch"
          :checked="scenario.worldWrap"
          :disabled="toggleDisabled"
          :aria-label="t('toggle', {}, '切换地图水平循环')"
          :aria-describedby="`${scenario.id}-world-wrap-reason`"
          @change="onToggle"
        />
        <span aria-hidden="true"><span /></span>
      </label>
      <LoaderCircle v-if="busy" class="operation-spinner" :size="18" aria-hidden="true" />
    </div>

    <div class="scenario-world-wrap-evidence">
      <span><MapIcon :size="16" aria-hidden="true" />{{ t("evidence.map", { mapId: scenario.mapId }, `Map #${scenario.mapId}`) }}</span>
      <span v-if="eligibility?.areasEnable"><FileCode2 :size="16" aria-hidden="true" />{{ t("evidence.file", { fileName: eligibility.areasEnable }, `启用表 ${eligibility.areasEnable}`) }}</span>
      <span v-if="eligibility && eligibility.areaCount !== null && eligibility.enabledAreaCount !== null">
        <Layers3 :size="16" aria-hidden="true" />
        {{ t("evidence.count", { enabledCount: eligibility?.enabledAreaCount ?? 0, areaCount: eligibility?.areaCount ?? 0 }, `${eligibility?.enabledAreaCount ?? 0} / ${eligibility?.areaCount ?? 0} 地块启用`) }}
      </span>
      <span v-else><Layers3 :size="16" aria-hidden="true" />{{ t("evidence.unavailable", {}, "运行证据不完整") }}</span>
    </div>

    <div
      :id="`${scenario.id}-world-wrap-reason`"
      class="scenario-world-wrap-reason"
      :class="eligibility?.eligible ? 'scenario-world-wrap-reason--eligible' : ''"
      role="status"
      aria-live="polite"
    >
      <ShieldCheck v-if="eligibility?.eligible" :size="18" aria-hidden="true" />
      <AlertTriangle v-else :size="18" aria-hidden="true" />
      <div>
        <strong>{{ eligibility?.eligible ? t("state.eligible", {}, "资格有效") : t("state.blocked", {}, "资格阻断") }}</strong>
        <span>{{ reasonText }}</span>
      </div>
    </div>

    <div v-if="errorText" class="scenario-rule-error" role="alert" aria-live="assertive">
      <AlertTriangle :size="18" aria-hidden="true" />
      <span>{{ errorText }}</span>
    </div>
  </div>
</template>
