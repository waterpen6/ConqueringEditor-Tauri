<script setup lang="ts">
import { X } from "@lucide/vue";
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import { useLocaleStore } from "../../stores/locale";
import { useWorkspaceStore } from "../../stores/workspace";
import type {
  CanonicalBattlePresentation,
  CanonicalScenario,
  ScenarioAreaEnableState
} from "../../types/contracts";
import CampaignVictoryConditionsForm from "./CampaignVictoryConditionsForm.vue";

defineProps<{
  battle: CanonicalBattlePresentation;
  scenario: CanonicalScenario | null;
  areaEnableState?: ScenarioAreaEnableState | null;
}>();
const emit = defineEmits<{
  close: [];
  saved: [];
}>();

const workspace = useWorkspaceStore();
const locale = useLocaleStore();
const dialog = ref<HTMLDialogElement | null>(null);
const anyBusy = computed(() => Boolean(workspace.busyAction));
const errorMessage = computed(() => {
  return workspace.battlePresentationEditMessage
    ? locale.localizeMessage(workspace.battlePresentationEditMessage)
    : "";
});

onMounted(() => dialog.value?.showModal());

onBeforeUnmount(() => {
  if (dialog.value?.open) dialog.value.close();
});

function close(): void {
  if (dialog.value?.open) {
    dialog.value.close();
    return;
  }
  emit("close");
}
</script>

<template>
  <Teleport to="body">
    <dialog
      ref="dialog"
      class="campaign-victory-dialog solid-surface"
      aria-labelledby="campaign-victory-dialog-title"
      @cancel.prevent="close"
      @close="emit('close')"
    >
      <header class="campaign-victory-dialog__header">
        <div>
          <span class="eyebrow">战役页面 · 第一弹窗</span>
          <h2 id="campaign-victory-dialog-title">战役胜利条件</h2>
          <p>编辑游戏实际显示与判定的胜利目标、重大胜利目标和公共界面素材。</p>
        </div>
        <button class="icon-button" type="button" aria-label="关闭战役胜利条件" title="关闭" @click="close">
          <X :size="18" aria-hidden="true" />
        </button>
      </header>
      <CampaignVictoryConditionsForm
        :battle="battle"
        :scenario="scenario"
        :area-enable-state="areaEnableState"
        :busy="anyBusy || !workspace.battlePresentationEditSupported"
        :error="errorMessage"
        show-cancel
        @cancel="close"
      />
    </dialog>
  </Teleport>
</template>

<style scoped>
.campaign-victory-dialog {
  width: min(1180px, calc(100vw - 28px));
  max-width: none;
  max-height: calc(100vh - 28px);
  padding: 0;
  overflow: auto;
  border: 1px solid var(--border-strong);
  border-radius: 6px;
  color: var(--text-primary);
  background: var(--surface-solid);
  box-shadow: var(--shadow-modal);
}

.campaign-victory-dialog::backdrop {
  background: var(--overlay-backdrop);
}

.campaign-victory-dialog__header {
  display: flex;
  align-items: start;
  justify-content: space-between;
  gap: 16px;
  padding: 15px 16px 12px;
  border-bottom: 1px solid var(--border-subtle);
  background: var(--surface-raised);
}

.campaign-victory-dialog__header > div {
  min-width: 0;
  display: grid;
  gap: 3px;
}

.campaign-victory-dialog__header .eyebrow {
  margin: 0;
  color: var(--accent);
  font-size: 0.64rem;
}

.campaign-victory-dialog__header h2,
.campaign-victory-dialog__header p {
  margin: 0;
}

.campaign-victory-dialog__header h2 {
  font-size: 1rem;
}

.campaign-victory-dialog__header p {
  color: var(--text-muted);
  font-size: 0.7rem;
}

@media (max-width: 520px) {
  .campaign-victory-dialog {
    width: calc(100vw - 12px);
    max-height: calc(100vh - 12px);
  }
}
</style>
