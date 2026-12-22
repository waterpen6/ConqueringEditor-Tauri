<script setup lang="ts">
import { X } from "@lucide/vue";
import { ref } from "vue";
import { useDialogFocus } from "../../composables/use-dialog-focus";
import type { ScenarioArmyPreset } from "../../features/scenario-army-presets";
import type { ScenarioMode } from "../../types/contracts";
import ScenarioArmyPresetSection from "./ScenarioArmyPresetSection.vue";

defineProps<{
  mode: ScenarioMode;
  countryId: string;
  disabled: boolean;
  confirmLabel?: string;
  errorMessage?: string;
}>();

const emit = defineEmits<{
  close: [];
  confirm: [preset: ScenarioArmyPreset];
}>();

const dialog = ref<HTMLElement | null>(null);
const { trapFocus } = useDialogFocus(dialog);
</script>

<template>
  <Teleport to="body">
    <div class="scenario-army-preset-dialog-backdrop" @click.self="!disabled && emit('close')">
      <section
        ref="dialog"
        class="scenario-army-preset-dialog glass-modal"
        role="dialog"
        aria-modal="true"
        aria-label="添加部队"
        tabindex="-1"
        :aria-busy="disabled"
        @keydown="trapFocus"
        @keydown.esc.stop="!disabled && emit('close')"
      >
        <header class="scenario-army-preset-dialog__header">
          <div>
            <p class="eyebrow">添加部队</p>
          </div>
          <button
            class="icon-button"
            type="button"
            data-tooltip-disabled="true"
            :disabled="disabled"
            aria-label="关闭预设部队设置"
            @click="emit('close')"
          >
            <X :size="20" aria-hidden="true" />
          </button>
        </header>

        <div class="scenario-army-preset-dialog__body">
          <p v-if="errorMessage" class="module-leave-error" role="alert">{{ errorMessage }}</p>
          <ScenarioArmyPresetSection
            :mode="mode"
            :country-id="countryId"
            :disabled="disabled"
            :confirm-label="confirmLabel"
            confirm-mode
            @confirm="emit('confirm', $event)"
          />
        </div>
      </section>
    </div>
  </Teleport>
</template>

<style scoped>
.scenario-army-preset-dialog-backdrop {
  position: fixed;
  z-index: 260;
  inset: 0;
  display: grid;
  place-items: center;
  padding: 20px;
  background: var(--overlay-backdrop);
}

.scenario-army-preset-dialog {
  width: min(940px, 100%);
  max-height: min(760px, calc(100dvh - 40px));
  display: grid;
  grid-template-rows: auto minmax(0, 1fr);
  overflow: hidden;
  border-radius: 8px;
  box-shadow: var(--shadow-modal);
}

.scenario-army-preset-dialog__header {
  min-width: 0;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  padding: 16px 18px;
  border-bottom: 1px solid var(--border-subtle);
}

.scenario-army-preset-dialog__header > div {
  min-width: 0;
}

.scenario-army-preset-dialog__header .icon-button {
  width: 44px;
  height: 44px;
  flex: 0 0 44px;
}

.scenario-army-preset-dialog__body {
  min-height: 0;
  overflow: auto;
  padding: 0 18px 18px;
  scrollbar-gutter: stable;
}

.scenario-army-preset-dialog__body :deep(.scenario-army-preset) {
  margin-top: 0;
  border-top: 0;
}

@media (max-width: 680px) {
  .scenario-army-preset-dialog-backdrop {
    padding: 8px;
  }

  .scenario-army-preset-dialog {
    max-height: calc(100dvh - 16px);
  }

  .scenario-army-preset-dialog__header,
  .scenario-army-preset-dialog__body {
    padding-right: 12px;
    padding-left: 12px;
  }
}
</style>
