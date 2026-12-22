<script setup lang="ts">
import { Check, LoaderCircle } from "@lucide/vue";
import { computed, ref, watch } from "vue";
import { useWorkspaceStore } from "../../stores/workspace";
import { useWorkspaceLeaveGuard } from "../../composables/use-workspace-leave-guard";
import SmartNumberControl from "../ui/SmartNumberControl.vue";

const workspace = useWorkspaceStore();
const counterBonus = ref<number | string>(100);
const navyBonus = ref<number | string>(0);
const saving = ref(false);
const error = ref("");
const baseline = ref("");
const failedFingerprint = ref("");
const fingerprint = () => JSON.stringify([counterBonus.value, navyBonus.value]);
const dirty = computed(() => baseline.value !== fingerprint());
function reset(): void {
  counterBonus.value = workspace.armyDefinitions?.combatRules?.landAttackNavyReceivedBonusPercent ?? 100;
  navyBonus.value = workspace.armyDefinitions?.combatRules?.navyAgainstLandBonusPercent ?? 0;
  baseline.value = fingerprint();
  failedFingerprint.value = "";
  error.value = "";
}
watch(() => [workspace.summary?.rootPath, workspace.armyDefinitions?.combatRules] as const, (next, previous) => {
  if (!previous || next[0] !== previous[0] || !dirty.value) reset();
}, { immediate: true });
const valid = computed(() => [counterBonus.value, navyBonus.value].every(value =>
  typeof value === "number" && Number.isInteger(value) && value >= 0 && value <= 1000));
const busy = computed(() => saving.value || Boolean(workspace.busyAction) || workspace.backgroundOperationActive);
useWorkspaceLeaveGuard({
  id: "armies.global-combat-rules", moduleId: "armies", label: "全局海陆伤害设置",
  description: "全局伤害设置尚未保存", isBlocking: () => dirty.value,
  canSave: () => valid.value && !busy.value && failedFingerprint.value !== fingerprint(), isSaving: () => saving.value, save, discard: reset
});
async function save(): Promise<boolean> {
  if (!valid.value || busy.value) return false;
  if (!dirty.value) return true;
  saving.value = true;
  error.value = "";
  try {
    const snapshot = fingerprint();
    const succeeded = await workspace.setArmyCombatRules({
      landAttackNavyReceivedBonusPercent: Number(counterBonus.value),
      navyAgainstLandBonusPercent: Number(navyBonus.value)
    });
    if (!succeeded) {
      failedFingerprint.value = snapshot;
      error.value = workspace.armyDefinitionEditError || "全局伤害设置未保存";
    } else {
      failedFingerprint.value = "";
      baseline.value = snapshot;
    }
    return succeeded;
  } finally { saving.value = false; }
}
</script>

<template>
  <form class="army-global-combat" aria-labelledby="army-global-combat-title" @submit.prevent="save">
    <header class="army-global-combat-header">
      <div>
        <h3 id="army-global-combat-title">全局设置</h3>
        <p>适用于所有兵种的海陆交战。</p>
      </div>
      <button class="button button--quiet" type="submit" :disabled="busy || !valid || !dirty || !workspace.armyDefinitionEditSupported">
        <LoaderCircle v-if="saving" class="operation-spinner" :size="16" aria-hidden="true" /><Check v-else :size="16" aria-hidden="true" />应用全局设置
      </button>
    </header>
    <div class="army-global-combat-fields">
      <div class="army-global-combat-field">
        <label for="army-global-counter-bonus">陆军攻击海军的反击增伤</label>
        <SmartNumberControl
          input-id="army-global-counter-bonus"
          :model-value="counterBonus"
          :min="0" :max="1000" :step="1" value-suffix="%"
          aria-label="陆军主动攻击海军时，受到的反击额外增伤百分比"
          :disabled="busy || !workspace.armyDefinitionEditSupported"
          @update="counterBonus = Number($event)"
        />
        <output v-if="valid" for="army-global-counter-bonus army-global-navy-bonus">陆军主动攻击时受到反击：原伤害 × <strong>{{ 1 + (Number(counterBonus) + Number(navyBonus)) / 100 }}</strong></output>
      </div>
      <div class="army-global-combat-field">
        <label for="army-global-navy-bonus">海军对陆军的伤害加成</label>
        <SmartNumberControl
          input-id="army-global-navy-bonus"
          :model-value="navyBonus"
          :min="0" :max="1000" :step="1" value-suffix="%"
          aria-label="海军对陆军的额外伤害加成百分比"
          :disabled="busy || !workspace.armyDefinitionEditSupported"
          @update="navyBonus = Number($event)"
        />
        <output v-if="valid" for="army-global-navy-bonus">海军主动攻击：原伤害 × <strong>{{ 1 + Number(navyBonus) / 100 }}</strong></output>
      </div>
      <p v-if="!valid" class="form-error" role="alert">百分比必须是 0 到 1000 的整数。</p>
      <p v-if="error" class="form-error" role="alert">{{ error }}</p>
    </div>
  </form>
</template>

<style scoped>
.army-global-combat {
  min-width: 0;
  margin: 0 0 18px;
  border: 1px solid var(--border-subtle);
  border-radius: 8px;
  background: var(--surface-raised);
  color: var(--text-primary);
}
.army-global-combat-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  flex-wrap: wrap;
  gap: 10px 16px;
  padding: 12px 14px;
  border-bottom: 1px solid var(--border-subtle);
}
.army-global-combat-header > div { min-width: 0; }
.army-global-combat h3 { margin: 0; font-size: 0.82rem; }
.army-global-combat-header p { margin: 4px 0 0; color: var(--text-muted); font-size: 0.7rem; line-height: 1.5; }
.army-global-combat-header .button { flex: 0 0 auto; min-height: 34px; padding: 6px 10px; font-size: 0.72rem; }
.army-global-combat-fields {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(min(100%, 260px), 1fr));
  gap: 16px;
  padding: 14px;
}
.army-global-combat-field { display: grid; align-content: start; gap: 8px; min-width: 0; }
.army-global-combat label { color: var(--text-secondary); font-size: 0.72rem; line-height: 1.5; }
.army-global-combat output { color: var(--text-muted); font-size: 0.68rem; line-height: 1.6; overflow-wrap: anywhere; }
.army-global-combat output strong { color: var(--text-secondary); font-variant-numeric: tabular-nums; }
.army-global-combat .form-error { grid-column: 1 / -1; margin: 0; color: var(--danger); font-size: 0.72rem; line-height: 1.5; overflow-wrap: anywhere; }
</style>
