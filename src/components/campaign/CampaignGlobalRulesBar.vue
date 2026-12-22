<script setup lang="ts">
import { CircleDollarSign, Factory } from "@lucide/vue";
import { computed, ref } from "vue";
import { useLocaleStore } from "../../stores/locale";
import { useWorkspaceStore } from "../../stores/workspace";
import type { CanonicalScenarioGlobalRules, ScenarioMode } from "../../types/contracts";
import ToggleSwitch from "../ui/ToggleSwitch.vue";

const props = defineProps<{ mode: ScenarioMode }>();

const fallbackRules: CanonicalScenarioGlobalRules = Object.freeze({
  worldWrap: false,
  maintenanceMoneyEnabled: false,
  maintenanceMoneyRate: 10,
  maintenanceIndustryEnabled: false,
  maintenanceIndustryRate: 10
});

const workspace = useWorkspaceStore();
const locale = useLocaleStore();
const actionError = ref("");
const optimisticRules = ref<CanonicalScenarioGlobalRules | null>(null);
const pending = ref(false);
const rules = computed(() => props.mode === "battle"
  ? workspace.battlePresentation?.globalRules ?? fallbackRules
  : workspace.conquestList?.globalRules ?? fallbackRules
);
const visibleRules = computed(() => optimisticRules.value ?? rules.value);
const maintenanceEnabled = computed(() =>
  visibleRules.value.maintenanceMoneyEnabled
  || visibleRules.value.maintenanceIndustryEnabled
);
const maintenancePartiallyEnabled = computed(() =>
  visibleRules.value.maintenanceMoneyEnabled
  !== visibleRules.value.maintenanceIndustryEnabled
);
const unsupported = computed(() => props.mode === "battle"
  ? !workspace.battlePresentation?.initialized || !workspace.battlePresentationEditSupported
  : !workspace.conquestList?.initialized
);
const error = computed(() => actionError.value || (props.mode === "battle"
  && workspace.battlePresentationEditMessage
  ? locale.localizeMessage(workspace.battlePresentationEditMessage)
  : ""));

async function patchRules(patch: Partial<CanonicalScenarioGlobalRules>): Promise<void> {
  if (unsupported.value || pending.value || workspace.busyAction) return;
  actionError.value = "";
  const next = { ...visibleRules.value, ...patch };
  optimisticRules.value = next;
  pending.value = true;
  try {
    const changed = props.mode === "battle"
      ? await workspace.replaceBattleGlobalRules(next)
      : await workspace.replaceConquestGlobalRules(next);
    if (!changed) {
      actionError.value = workspace.errorMessage || `${props.mode === "battle" ? "战役" : "征服"}全局规则保存失败。`;
    }
  } finally {
    optimisticRules.value = null;
    pending.value = false;
  }
}

function toggleGlobalMaintenance(enabled: boolean): void {
  void patchRules({
    maintenanceMoneyEnabled: enabled,
    maintenanceIndustryEnabled: enabled
  });
}

function updateRate(
  field: "maintenanceMoneyRate" | "maintenanceIndustryRate",
  event: Event
): void {
  const input = event.currentTarget as HTMLInputElement;
  const value = Number.parseInt(input.value, 10);
  if (!Number.isInteger(value)) {
    input.value = String(visibleRules.value[field]);
    return;
  }
  const rate = Math.max(0, Math.min(100, value));
  void patchRules(field === "maintenanceMoneyRate"
    ? { maintenanceMoneyRate: rate }
    : { maintenanceIndustryRate: rate });
}
</script>

<template>
  <section
    class="campaign-global-rules"
    :aria-label="`${props.mode === 'battle' ? '战役' : '征服'}全局规则`"
    :aria-busy="pending"
  >
    <header>
      <span>
        <strong>全局维护费</strong>
        <small>剧本专属设置优先生效</small>
      </span>
      <ToggleSwitch
        :model-value="maintenanceEnabled"
        :disabled="unsupported"
        :label="maintenancePartiallyEnabled ? '部分开启' : maintenanceEnabled ? '已开启' : '已关闭'"
        @update="toggleGlobalMaintenance"
      />
    </header>
    <div
      class="campaign-global-rule-groups"
    >
      <div class="campaign-global-rule-group" :class="{ 'is-active': visibleRules.maintenanceMoneyEnabled }">
        <span class="campaign-global-rule-label">
          <CircleDollarSign :size="17" aria-hidden="true" />
          <span><strong>资金维护</strong><small>{{ visibleRules.maintenanceMoneyEnabled ? '已启用' : '已关闭' }}</small></span>
        </span>
        <label>
          <span class="visually-hidden">全局资金维护费率</span>
          <input
            type="number"
            min="0"
            max="100"
            step="1"
            :value="visibleRules.maintenanceMoneyRate"
            :disabled="unsupported || !maintenanceEnabled"
            @change="updateRate('maintenanceMoneyRate', $event)"
          />
          <span>%</span>
        </label>
      </div>
      <div class="campaign-global-rule-group" :class="{ 'is-active': visibleRules.maintenanceIndustryEnabled }">
        <span class="campaign-global-rule-label">
          <Factory :size="17" aria-hidden="true" />
          <span><strong>工业维护</strong><small>{{ visibleRules.maintenanceIndustryEnabled ? '已启用' : '已关闭' }}</small></span>
        </span>
        <label>
          <span class="visually-hidden">全局工业维护费率</span>
          <input
            type="number"
            min="0"
            max="100"
            step="1"
            :value="visibleRules.maintenanceIndustryRate"
            :disabled="unsupported || !maintenanceEnabled"
            @change="updateRate('maintenanceIndustryRate', $event)"
          />
          <span>%</span>
        </label>
      </div>
    </div>
    <p v-if="error" role="alert">{{ error }}</p>
  </section>
</template>
