<script setup lang="ts">
import { ChevronDown, Plus, Trash2 } from "@lucide/vue";
import { ref } from "vue";
import { useArmyDisplayNames } from "../../composables/use-army-display-names";
import { useLocaleStore } from "../../stores/locale";
import type { CanonicalArmyMatchup } from "../../types/contracts";
import SmartNumberControl from "../ui/SmartNumberControl.vue";
import ArmyPickerGrid from "../ui/ArmyPickerGrid.vue";

const { displayArmyName } = useArmyDisplayNames();
const props = defineProps<{
  matchups: readonly CanonicalArmyMatchup[];
  disabled: boolean;
  errors: Readonly<Record<number, "target" | "attackBonus" | "damageReduction">>;
}>();

const emit = defineEmits<{
  add: [];
  remove: [index: number];
  update: [index: number, field: "target" | "attackBonus" | "damageReduction", value: string];
}>();
const locale = useLocaleStore();
const pickerIndex = ref<number | null>(null);

const matchupValidationKeys = {
  target: "armies.matchups.validation.target",
  attackBonus: "armies.matchups.validation.attack-bonus",
  damageReduction: "armies.matchups.validation.damage-reduction"
} as const;

function chooseTarget(value: string): void {
  const index = pickerIndex.value;
  if (index === null || !props.matchups[index]) return;
  emit("update", index, "target", value);
  pickerIndex.value = null;
}
</script>

<template>
  <section class="army-matchups" :aria-labelledby="'army-matchups-title'">
    <header>
      <div>
        <h3 id="army-matchups-title">{{ locale.t("armies.matchups.title") }}</h3>
        <p>{{ locale.t("armies.matchups.description") }}</p>
      </div>
      <button class="button button--quiet" type="button" :disabled="disabled" @click="emit('add')">
        <Plus :size="16" aria-hidden="true" />{{ locale.t("armies.matchups.add") }}
      </button>
    </header>

    <div
      v-if="matchups.length"
      class="army-matchup-table"
      role="table"
      data-resizable-table="armies.matchups"
      :aria-label="locale.t('armies.matchups.title')"
    >
      <div class="army-matchup-row army-matchup-row--header" role="row" data-resizable-table-header>
        <span role="columnheader">{{ locale.t("armies.matchups.target") }}</span>
        <span role="columnheader">{{ locale.t("armies.matchups.attack-bonus") }}</span>
        <span role="columnheader">{{ locale.t("armies.matchups.damage-reduction") }}</span>
        <span role="columnheader" class="visually-hidden">{{ locale.t("armies.matchups.actions") }}</span>
      </div>
      <div v-for="(matchup, index) in matchups" :key="index" class="army-matchup-row" role="row">
        <div role="cell">
          <label class="army-matchup-target-field">
            <span class="visually-hidden">{{ locale.t("armies.matchups.target-index", { index: index + 1 }) }}</span>
            <span class="army-matchup-target-control">
              <input
                type="text"
                readonly
                :value="matchup.target ? displayArmyName(matchup.target) : ''"
                placeholder="点击选择兵种"
                :disabled="disabled"
                :aria-invalid="errors[index] === 'target' ? 'true' : undefined"
                :aria-label="locale.t('armies.matchups.target-index', { index: index + 1 })"
                @click="pickerIndex = index"
                @keydown.enter.prevent="pickerIndex = index"
              />
              <button type="button" :disabled="disabled" :aria-label="`选择第 ${index + 1} 条克制的目标兵种`" @click="pickerIndex = index"><ChevronDown :size="16" aria-hidden="true" /></button>
            </span>
            <small v-if="matchup.target" class="army-matchup-target-code">代码 · {{ matchup.target }}</small>
          </label>
          <p v-if="errors[index] === 'target'" class="army-matchup-error" role="alert">
            {{ locale.t(matchupValidationKeys.target) }}
          </p>
        </div>
        <div role="cell">
          <label>
            <span class="visually-hidden">{{ locale.t("armies.matchups.attack-bonus-index", { index: index + 1 }) }}</span>
          <SmartNumberControl :model-value="matchup.attackBonus" :min="0" :max="1000" :step="0.01" value-suffix="%" :aria-label="locale.t('armies.matchups.attack-bonus-index', { index: index + 1 })" :disabled="disabled" @update="emit('update', index, 'attackBonus', $event)" />
          </label>
          <p v-if="errors[index] === 'attackBonus'" class="army-matchup-error" role="alert">
            {{ locale.t(matchupValidationKeys.attackBonus) }}
          </p>
        </div>
        <div role="cell">
          <label>
            <span class="visually-hidden">{{ locale.t("armies.matchups.damage-reduction-index", { index: index + 1 }) }}</span>
          <SmartNumberControl :model-value="matchup.damageReduction" :min="0" :max="100" :step="0.01" value-suffix="%" :aria-label="locale.t('armies.matchups.damage-reduction-index', { index: index + 1 })" :disabled="disabled" @update="emit('update', index, 'damageReduction', $event)" />
          </label>
          <p v-if="errors[index] === 'damageReduction'" class="army-matchup-error" role="alert">
            {{ locale.t(matchupValidationKeys.damageReduction) }}
          </p>
        </div>
        <div role="cell" class="army-matchup-actions">
          <span v-if="Object.keys(matchup.attributes).length" class="army-extension-count" :title="locale.t('armies.matchups.extensions-preserved')">
            +{{ Object.keys(matchup.attributes).length }}
          </span>
          <button
            class="icon-button"
            type="button"
            :disabled="disabled"
            :aria-label="locale.t('armies.matchups.remove-index', { index: index + 1 })"
            :title="locale.t('armies.matchups.remove-index', { index: index + 1 })"
            @click="emit('remove', index)"
          >
            <Trash2 :size="17" aria-hidden="true" />
          </button>
        </div>
      </div>
    </div>
    <div v-else class="army-matchups-empty">{{ locale.t("armies.matchups.empty") }}</div>
  </section>
  <ArmyPickerGrid
    v-if="pickerIndex !== null"
    :model-value="matchups[pickerIndex]?.target ?? ''"
    title="选择克制目标兵种"
    unique-army-types
    exclude-utility-army-types
    :disabled="disabled"
    @close="pickerIndex = null"
    @confirm="chooseTarget"
  />
</template>
