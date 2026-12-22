<script setup lang="ts">
import { computed } from "vue";
import { cloneScenarioAreaObjectState } from "../../features/scenario-objects/model";
import { useScenarioEditorContext } from "../../scenario-editors";
import type { ScenarioArmyDraft } from "../../types/contracts";
import ScenarioArmyEditor from "./ScenarioArmyEditor.vue";

const context = useScenarioEditorContext();
const state = computed(() => context.state.value);
const disabled = computed(() => context.disabled.value);
const prefix = computed(() => `scenario.editor.${context.mode.value}.armies`);

function t(
  key: string,
  params: Readonly<Record<string, string | number>> = {},
  fallback = key
): string {
  return context.translate(`${prefix.value}.${key}`, params, fallback);
}

function updateArmy(index: number, army: ScenarioArmyDraft): void {
  const next = cloneScenarioAreaObjectState(state.value);
  next.armies[index] = army;
  context.updateState(next);
}

function removeArmy(index: number): void {
  const next = cloneScenarioAreaObjectState(state.value);
  next.armies.splice(index, 1);
  context.updateState(next);
}

function moveArmy(index: number, direction: -1 | 1): void {
  const target = index + direction;
  if (target < 0 || target >= state.value.armies.length) return;
  const next = cloneScenarioAreaObjectState(state.value);
  [next.armies[index], next.armies[target]] = [next.armies[target]!, next.armies[index]!];
  context.updateState(next);
}
</script>

<template>
  <section class="scenario-army-section" :aria-label="t('label', {}, '驻军')">
    <div class="scenario-army-list">
      <ScenarioArmyEditor
        v-for="(army, index) in state.armies"
        :key="army.instanceId ?? `new-${index}`"
        :army="army"
        :country-id="context.area.value.countryId"
        :index="index"
        :count="state.armies.length"
        :mode="context.mode.value"
        :disabled="disabled"
        @update="updateArmy(index, $event)"
        @remove="removeArmy(index)"
        @move="moveArmy(index, $event)"
      />
      <div v-if="state.armies.length === 0" class="scenario-army-empty">
        {{ t("empty", {}, "当前地块没有驻军") }}
      </div>
    </div>
  </section>
</template>
