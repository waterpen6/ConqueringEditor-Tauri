<script setup lang="ts">
import { X } from "@lucide/vue";
import { computed, ref } from "vue";
import { useDialogFocus } from "../../composables/use-dialog-focus";
import { useArmyDisplayNames } from "../../composables/use-army-display-names";
import { useLocaleStore } from "../../stores/locale";
import type { ScenarioArmyDraft, ScenarioMode } from "../../types/contracts";
import ScenarioArmyEditor from "./ScenarioArmyEditor.vue";
import ScenarioArmyModelPreview from "./ScenarioArmyModelPreview.vue";

const { displayArmyInstanceName } = useArmyDisplayNames();
const props = defineProps<{
  army: ScenarioArmyDraft;
  index: number;
  count: number;
  mode: ScenarioMode;
  countryId: string;
  alliance: string;
  disabled: boolean;
}>();

const emit = defineEmits<{
  close: [];
  update: [army: ScenarioArmyDraft];
}>();

const locale = useLocaleStore();
const dialog = ref<HTMLElement | null>(null);
const { trapFocus } = useDialogFocus(dialog);
const prefix = computed(() => `scenario.editor.${props.mode}.armies`);
const name = computed(() => displayArmyInstanceName(props.army.unitType, props.army.displayName, props.countryId));

function t(
  key: string,
  params: Readonly<Record<string, string | number>> = {},
  fallback = key
): string {
  return locale.t(`${prefix.value}.${key}`, params, fallback);
}
</script>

<template>
  <Teleport to="body">
    <div class="scenario-army-dialog-backdrop" @click.self="emit('close')">
      <section
        ref="dialog"
        class="scenario-army-dialog glass-modal"
        role="dialog"
        aria-modal="true"
        aria-labelledby="scenario-army-dialog-title"
        aria-describedby="scenario-army-dialog-description"
        tabindex="-1"
        @keydown="trapFocus"
        @keydown.esc.stop="emit('close')"
      >
        <header class="scenario-army-dialog__header">
          <div class="scenario-army-dialog__identity">
            <span class="scenario-army-dialog__model">
              <ScenarioArmyModelPreview
                :army="army"
                :country-id="countryId"
                :alliance="alliance"
              />
            </span>
            <div>
              <p class="eyebrow">{{ t("dialog.eyebrow", {}, "单兵实例") }}</p>
              <h2 id="scenario-army-dialog-title">
                {{ t("dialog.title", { name }, `编辑${name}`) }}
              </h2>
              <p id="scenario-army-dialog-description">
                {{ t("dialog.description", { index: index + 1 }, `地块兵模第 ${index + 1} 层的实例覆盖属性`) }}
              </p>
            </div>
          </div>
          <button
            class="icon-button"
            type="button"
            data-tooltip-disabled="true"
            :aria-label="t('dialog.close', {}, '关闭单兵编辑')"
            @click="emit('close')"
          >
            <X :size="20" aria-hidden="true" />
          </button>
        </header>

        <div class="scenario-army-dialog__body">
          <ScenarioArmyEditor
            :army="army"
            :country-id="countryId"
            :index="index"
            :count="count"
            :mode="mode"
            :disabled="disabled"
            dialog-layout
            details-open
            @update="emit('update', $event)"
          />
        </div>
      </section>
    </div>
  </Teleport>
</template>

<style scoped>
.scenario-army-dialog-backdrop {
  position: fixed;
  z-index: 95;
  inset: 0;
  display: grid;
  place-items: center;
  padding: 20px;
  background: var(--overlay-backdrop);
}

.scenario-army-dialog {
  width: min(780px, 100%);
  max-height: min(820px, calc(100dvh - 40px));
  display: grid;
  grid-template-rows: auto minmax(0, 1fr);
  overflow: hidden;
  border-radius: 8px;
  box-shadow: var(--shadow-modal);
}

.scenario-army-dialog__header {
  min-width: 0;
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 16px;
  padding: 14px 16px;
  border-bottom: 1px solid var(--border-subtle);
}

.scenario-army-dialog__identity {
  min-width: 0;
  display: grid;
  grid-template-columns: 112px minmax(0, 1fr);
  align-items: center;
  gap: 14px;
}

.scenario-army-dialog__identity > div {
  min-width: 0;
}

.scenario-army-dialog__model {
  width: 112px;
  height: 92px;
  display: block;
}

.scenario-army-dialog__header h2 {
  margin: 2px 0 4px;
  font-size: 1.05rem;
}

.scenario-army-dialog__header p:last-child {
  color: var(--text-secondary);
  font-size: 0.72rem;
}

.scenario-army-dialog__header > .icon-button {
  width: 44px;
  height: 44px;
  flex: 0 0 44px;
}

.scenario-army-dialog__body {
  min-height: 0;
  overflow: auto;
  padding: 16px;
  scrollbar-gutter: stable;
}

.scenario-army-dialog__body :deep(.scenario-army-editor) {
  padding: 0;
  border: 0;
  background: transparent;
}

@media (max-width: 600px) {
  .scenario-army-dialog-backdrop {
    padding: 8px;
  }

  .scenario-army-dialog {
    max-height: calc(100dvh - 16px);
  }

  .scenario-army-dialog__identity {
    grid-template-columns: 82px minmax(0, 1fr);
  }

  .scenario-army-dialog__model {
    width: 82px;
    height: 76px;
  }

  .scenario-army-dialog__body {
    padding: 12px;
  }
}
</style>
