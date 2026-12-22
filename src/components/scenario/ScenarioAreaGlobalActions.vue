<script setup lang="ts">
import {
  Building2,
  Eye,
  FlagOff,
  Lock,
  Route,
  ShieldOff,
  Trash2,
  Unlock
} from "@lucide/vue";
import { computed, ref } from "vue";
import { useWorkspaceStore } from "../../stores/workspace";
import type {
  CanonicalScenario,
  ScenarioAreaBatchOperation,
  ScenarioAreaEnableState
} from "../../types/contracts";
import ConfirmDialog from "../ui/ConfirmDialog.vue";

type PendingAction = {
  title: string;
  description: string;
  confirmLabel: string;
  danger: boolean;
  operation: ScenarioAreaBatchOperation;
};

const props = defineProps<{
  scenario: CanonicalScenario;
  scenarioImportId: string;
  areaEnableState: ScenarioAreaEnableState | null;
  blockedEdgeCount: number;
  showBlockedEdges: boolean;
  objectEditable: boolean;
  countryEditable: boolean;
  enableEditable: boolean;
  disabled: boolean;
}>();

const emit = defineEmits<{
  applied: [operation: ScenarioAreaBatchOperation];
  "restore-passability": [];
  "toggle-blocked": [];
}>();

const workspace = useWorkspaceStore();
const pending = ref<PendingAction | null>(null);
const submitting = ref(false);
const feedback = ref("");
const armyCount = computed(() => Object.values(props.scenario.areas)
  .reduce((count, area) => count + area.armies.length, 0));
const buildingCount = computed(() => Object.values(props.scenario.areas)
  .filter((area) => area.construction.kind !== "none").length);
const installationCount = computed(() => Object.values(props.scenario.areas)
  .filter((area) => area.installation !== "none").length);
const ownedAreaCount = computed(() => Object.values(props.scenario.areas)
  .filter((area) => Boolean(area.countryId)).length);
const disabledAreaCount = computed(() => props.areaEnableState?.enabledAreas
  .filter((enabled) => !enabled).length ?? 0);
const allAreaCount = computed(() => props.areaEnableState?.areaCount ?? 0);
const controlsDisabled = computed(() => props.disabled || submitting.value);
const canNeutralize = computed(() => props.countryEditable && armyCount.value === 0);

function request(
  title: string,
  description: string,
  confirmLabel: string,
  operation: PendingAction["operation"],
  danger = true
): void {
  if (controlsDisabled.value) return;
  feedback.value = "";
  pending.value = { title, description, confirmLabel, danger, operation };
}

async function confirm(): Promise<void> {
  const action = pending.value;
  if (!action || submitting.value) return;
  submitting.value = true;
  feedback.value = "";
  try {
    const accepted = await workspace.applyScenarioAreaBatch(
      action.operation,
      props.scenarioImportId
    );
    if (!accepted) {
      feedback.value = workspace.scenarioEditError
        || workspace.scenarioRuleMessageFor("tax")?.message
        || "全图操作未完成。";
      return;
    }
    pending.value = null;
    feedback.value = `${action.title}已完成。`;
    emit("applied", action.operation);
  } finally {
    submitting.value = false;
  }
}
</script>

<template>
  <section class="scenario-area-global-actions" aria-labelledby="scenario-area-global-actions-title">
    <header>
      <div>
        <p class="eyebrow">全图操作</p>
        <h3 id="scenario-area-global-actions-title">批量调整地块</h3>
      </div>
      <span>{{ allAreaCount }} 个地块</span>
    </header>

    <div class="scenario-area-global-actions__grid">
      <button
        class="button button--quiet"
        type="button"
        :disabled="controlsDisabled || !objectEditable || armyCount === 0"
        @click="request('移除所有部队', `将从全图移除 ${armyCount} 支部队。此操作可撤销。`, '全部移除', { type: 'clearArmies' })"
      >
        <Trash2 :size="17" aria-hidden="true" />移除所有部队
      </button>
      <button
        class="button button--quiet"
        type="button"
        :disabled="controlsDisabled || !objectEditable || buildingCount === 0"
        @click="request('移除所有建筑', `将清除 ${buildingCount} 个地块上的建筑，设施保持不变。此操作可撤销。`, '全部移除', { type: 'clearBuildings' })"
      >
        <Building2 :size="17" aria-hidden="true" />移除所有建筑
      </button>
      <button
        class="button button--quiet"
        type="button"
        :disabled="controlsDisabled || !objectEditable || installationCount === 0"
        @click="request('移除全部设施', `将清除 ${installationCount} 个地块上的设施，建筑保持不变。此操作可撤销。`, '全部移除', { type: 'clearInstallations' })"
      >
        <ShieldOff :size="17" aria-hidden="true" />移除全部设施
      </button>
      <button
        class="button button--quiet"
        type="button"
        :disabled="controlsDisabled || !enableEditable || disabledAreaCount === 0"
        @click="request('开放所有地块', `将开放当前关闭的 ${disabledAreaCount} 个地块。`, '全部开放', { type: 'setEnabled', enabled: true }, false)"
      >
        <Unlock :size="17" aria-hidden="true" />开放所有地块
      </button>
      <button
        class="button button--quiet"
        type="button"
        :disabled="controlsDisabled || blockedEdgeCount === 0"
        @click="emit('restore-passability')"
      >
        <Route :size="17" aria-hidden="true" />恢复所有地块通行
      </button>
      <button
        class="button button--quiet"
        type="button"
        :class="{ 'is-active': showBlockedEdges }"
        :disabled="controlsDisabled || blockedEdgeCount === 0"
        :aria-pressed="showBlockedEdges"
        @click="emit('toggle-blocked')"
      >
        <Eye :size="17" aria-hidden="true" />{{ showBlockedEdges ? '隐藏阻断地块' : '显示所有阻断地块' }}
      </button>
      <button
        class="button button--quiet"
        type="button"
        :disabled="controlsDisabled || !enableEditable || disabledAreaCount === allAreaCount"
        aria-label="关闭所有地块"
        @click="request('关闭所有地块', `将关闭全图 ${allAreaCount} 个地块。`, '全部关闭', { type: 'setEnabled', enabled: false })"
      >
        <Lock :size="17" aria-hidden="true" />关闭所有地块
      </button>
      <button
        class="button button--quiet"
        type="button"
        :disabled="controlsDisabled || !canNeutralize || ownedAreaCount === 0"
        :aria-label="armyCount > 0 ? '所有地块中立不可用：请先移除所有部队' : '所有地块中立'"
        @click="request('所有地块设为中立', `仅清除 ${ownedAreaCount} 个地块的国家归属，不删除国家资料、建筑或设施。`, '设为中立', { type: 'clearOwnership' })"
      >
        <FlagOff :size="17" aria-hidden="true" />所有地块中立
      </button>
    </div>

    <p v-if="armyCount > 0" class="scenario-area-global-actions__note">
      全图中立会保留国家资料，但驻军依赖地块归属；请先移除所有部队。
    </p>
    <p v-if="feedback" class="scenario-area-global-actions__feedback" role="status">{{ feedback }}</p>
  </section>

  <ConfirmDialog
    v-if="pending"
    :title="pending.title"
    :description="pending.description"
    :confirm-label="pending.confirmLabel"
    :busy="submitting"
    :danger="pending.danger"
    @close="!submitting && (pending = null)"
    @confirm="confirm"
  />
</template>

<style scoped>
.scenario-area-global-actions {
  min-width: 0;
  display: grid;
  gap: 14px;
  margin: 0 22px 24px;
  padding-top: 10px;
}

.scenario-area-global-actions > header {
  min-width: 0;
  display: flex;
  align-items: flex-end;
  justify-content: space-between;
  gap: 12px;
}

.scenario-area-global-actions h3 {
  margin-top: 3px;
  font-size: 0.9375rem;
}

.scenario-area-global-actions > header > span,
.scenario-area-global-actions__note,
.scenario-area-global-actions__feedback,
.scenario-area-global-actions__error {
  color: var(--text-muted);
  font-size: 0.6875rem;
  line-height: 1.5;
}

.scenario-area-global-actions__grid {
  min-width: 0;
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 8px;
}

.scenario-area-global-actions__grid .button {
  min-width: 0;
  justify-content: flex-start;
}

.scenario-area-global-actions__note,
.scenario-area-global-actions__feedback {
  margin: 0;
  overflow-wrap: anywhere;
}

.scenario-area-global-actions__feedback {
  color: var(--success);
}

@media (max-width: 410px) {
  .scenario-area-global-actions__grid {
    grid-template-columns: minmax(0, 1fr);
  }

}
</style>
