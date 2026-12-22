<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { Plus, RotateCcw, Save } from "@lucide/vue";
import {
  createScenarioArmyDraftFromPreset,
  normalizeScenarioArmyPreset,
  placeableScenarioArmyTypes,
  refreshScenarioArmyPresetFromDefinition,
  resolveScenarioArmyDefinition,
  scenarioArmyCardOptions,
  scenarioArmyPresetCardEnabled,
  setScenarioArmyPresetCard,
  type AvailableScenarioArmyType,
  type ScenarioArmyPreset
} from "../../features/scenario-army-presets";
import {
  MAX_AREA_ARMIES,
  cloneScenarioAreaObjectState
} from "../../features/scenario-objects/model";
import { useOptionalScenarioEditorContext } from "../../scenario-editors";
import { useLocaleStore } from "../../stores/locale";
import { useScenarioArmyPresetStore } from "../../stores/scenario-army-presets";
import { useWorkspaceStore } from "../../stores/workspace";
import type { ScenarioMode } from "../../types/contracts";
import { countryDisplayName, countryRuntimeResourceKey } from "../../features/countries/model";
import { useArmyDisplayNames } from "../../composables/use-army-display-names";
import { useArmyVisualDefinition } from "../../composables/use-army-visual-definition";
import ArmyDefinitionThumbnail from "../common/ArmyDefinitionThumbnail.vue";
import SmartNumberControl from "../ui/SmartNumberControl.vue";
import VisualResourceSelect from "../ui/VisualResourceSelect.vue";

type NullablePresetField = "hp" | "maxHp" | "movement" | "minAttack" | "maxAttack";

const props = defineProps<{
  mode?: ScenarioMode;
  countryId?: string;
  disabled?: boolean;
  confirmMode?: boolean;
  confirmLabel?: string;
}>();

const emit = defineEmits<{
  confirm: [preset: ScenarioArmyPreset];
}>();

const context = useOptionalScenarioEditorContext();
const workspace = useWorkspaceStore();
const { displayArmyName } = useArmyDisplayNames();
const locale = useLocaleStore();
const presetStore = useScenarioArmyPresetStore();
presetStore.initialize();

const working = ref<ScenarioArmyPreset>({ ...presetStore.preset });
const { definition: inheritedDefinition } = useArmyVisualDefinition(() => countryId.value, () => working.value.unitType);
const inheritedStats = computed(() => {
  const definition = inheritedDefinition.value;
  return {
    hp: working.value.maxHp ?? definition?.strength,
    maxHp: definition?.strength,
    movement: definition?.movement,
    minAttack: definition?.minAttack,
    maxAttack: definition?.maxAttack
  };
});
const feedback = ref("");
const mode = computed(() => props.mode ?? context?.mode.value ?? "conquest");
const prefix = computed(() => `scenario.editor.${mode.value}.army-preset`);
const countryId = computed(() => props.countryId ?? context?.area.value.countryId ?? "");
const state = computed(() => context?.state.value ?? null);
const disabled = computed(() => props.disabled ?? context?.disabled.value ?? false);
const availableTypes = computed(() =>
  placeableScenarioArmyTypes(workspace.armyDefinitions, countryId.value)
);
const cards = computed(() =>
  scenarioArmyCardOptions(workspace.cardDefinitions, countryId.value, availableTypes.value, workspace.armyDefinitions?.runtimeProfile)
);
const armyTypeOptions = computed(() => availableTypes.value.map((item) => ({
  value: item.armyType,
  label: displayArmyName(item.definition),
  description: `${sourceCountryLabel(item.sourceCountryId)} · ${item.armyType}`
})));
const canUsePreset = computed(() =>
  !disabled.value
  && Boolean(countryId.value)
  && availableTypes.value.some((candidate) => candidate.armyType === working.value.unitType)
);
const addDisabled = computed(() =>
  !canUsePreset.value || !state.value || state.value.armies.length >= (context?.unitCapacity?.value ?? MAX_AREA_ARMIES)
);

watch(
  [countryId, () => workspace.armyDefinitions, () => workspace.cardDefinitions],
  () => ensureAvailablePreset(),
  { immediate: true }
);

watch(
  () => presetStore.preset,
  (preset) => {
    working.value = { ...preset };
    ensureAvailablePreset();
  },
  { deep: false }
);

function t(
  key: string,
  params: Readonly<Record<string, string | number>> = {},
  fallback = key
): string {
  return context?.translate(`${prefix.value}.${key}`, params, fallback)
    ?? locale.t(`${prefix.value}.${key}`, params, fallback);
}

function ensureAvailablePreset(): void {
  if (availableTypes.value.length === 0) return;
  const resolved = resolveScenarioArmyDefinition(workspace.armyDefinitions, countryId.value, working.value.unitType);
  if (resolved && availableTypes.value.some(candidate => candidate.definition === resolved.definition)
    && resolved.armyType !== working.value.unitType) {
    working.value = { ...working.value, unitType: resolved.armyType };
  }
  const unitType = availableTypes.value.some(
    (candidate) => candidate.armyType === working.value.unitType
  )
    ? working.value.unitType
    : availableTypes.value[0]!.armyType;
  if (unitType !== working.value.unitType) {
    const refreshed = refreshScenarioArmyPresetFromDefinition(
      working.value,
      workspace.armyDefinitions,
      countryId.value,
      unitType,
      cards.value
    );
    if (refreshed) working.value = refreshed;
    return;
  }
  const cardAvailable = cards.value.some(
    (candidate) => candidate.cardId === working.value.cardId
      && candidate.relatedArmyId === working.value.unitType
  );
  if (!cardAvailable) {
    working.value = {
      ...working.value,
      cardId: cards.value.find(
        (candidate) => candidate.relatedArmyId === working.value.unitType
      )?.cardId ?? ""
    };
  }
}

function selectType(unitType: string): void {
  const refreshed = refreshScenarioArmyPresetFromDefinition(
    working.value,
    workspace.armyDefinitions,
    countryId.value,
    unitType,
    cards.value
  );
  if (refreshed) working.value = refreshed;
  feedback.value = "";
}

function armyTypeFor(value: string): AvailableScenarioArmyType | null {
  return availableTypes.value.find((candidate) => candidate.armyType === value) ?? null;
}

function sourceCountryLabel(countryId: string): string {
  if (countryId === "others") return "通用资源";
  for (const artifact of workspace.importedScenarioArtifacts) {
    const country = artifact.scenario?.countries.find((candidate) =>
      candidate.id === countryId || countryRuntimeResourceKey(candidate) === countryId
    );
    if (country) return countryDisplayName(country, countryId);
  }
  return `国家 ${countryId}`;
}

function updateLevel(value: string): void {
  working.value = normalizeScenarioArmyPreset({
    ...working.value,
    level: Number(value)
  });
  feedback.value = "";
}

function updateNullableNumber(field: NullablePresetField, raw: string): void {
  working.value = normalizeScenarioArmyPreset({
    ...working.value,
    [field]: raw === "" ? null : Number(raw)
  });
  feedback.value = "";
}

function updateCardBit(bit: 0 | 1 | 2, event: Event): void {
  working.value = {
    ...working.value,
    cards: setScenarioArmyPresetCard(
      working.value.cards,
      bit,
      (event.target as HTMLInputElement).checked
    )
  };
  feedback.value = "";
}

function refreshStats(): void {
  const refreshed = refreshScenarioArmyPresetFromDefinition(
    working.value,
    workspace.armyDefinitions,
    countryId.value,
    working.value.unitType,
    cards.value
  );
  if (!refreshed) return;
  working.value = refreshed;
  feedback.value = t("feedback.refreshed", {}, "已按当前国家兵种定义刷新");
}

function saveDefault(): void {
  if (!canUsePreset.value) return;
  presetStore.replacePreset(working.value);
  feedback.value = t("feedback.saved", {}, "预设部队已保存");
}

function saveAndAdd(): void {
  if (addDisabled.value || !context || !state.value) return;
  const preset = normalizeScenarioArmyPreset(working.value);
  const army = createScenarioArmyDraftFromPreset(
    preset,
    workspace.armyDefinitions,
    countryId.value
  );
  if (!army) return;
  presetStore.replacePreset(preset);
  const next = cloneScenarioAreaObjectState(state.value);
  next.armies.push(army);
  context.updateState(next);
  feedback.value = t(
    "feedback.added",
    { index: next.armies.length },
    `已添加到槽位 ${next.armies.length}`
  );
}

function confirmPreset(): void {
  if (!canUsePreset.value) return;
  emit("confirm", normalizeScenarioArmyPreset(working.value));
}
</script>

<template>
  <section
    class="scenario-army-preset"
    :aria-label="confirmMode ? '部队配置' : undefined"
    :aria-labelledby="confirmMode ? undefined : `scenario-${mode}-army-preset-title`"
  >
    <header>
      <div>
        <h3 v-if="!confirmMode" :id="`scenario-${mode}-army-preset-title`">
          {{ t("label", {}, "预设部队") }}
        </h3>
        <p>{{ t("status", { type: displayArmyName(working.unitType, countryId) }, `当前：${displayArmyName(working.unitType, countryId)}`) }}</p>
      </div>
      <button
        class="button button--quiet"
        type="button"
        :disabled="!canUsePreset"
        @click="refreshStats"
      ><RotateCcw :size="17" aria-hidden="true" />{{ t("refresh", {}, "从定义刷新") }}</button>
    </header>

    <div v-if="availableTypes.length" class="scenario-army-preset-grid">
      <div class="field">
        <span>{{ t("field.unit-type", {}, "兵种") }}</span>
        <VisualResourceSelect
          :model-value="working.unitType"
          :options="armyTypeOptions"
          :ariaLabel="t('field.unit-type', {}, '兵种')"
          :disabled="disabled"
          @update:model-value="selectType"
        >
          <template #visual="{ option, selected }">
            <ArmyDefinitionThumbnail
              v-if="option && armyTypeFor(option.value)"
              :country-id="armyTypeFor(option.value)!.sourceCountryId"
              :definition="armyTypeFor(option.value)!.definition"
              :eager="selected"
            />
          </template>
        </VisualResourceSelect>
      </div>
      <label class="field">
        <span>{{ t("field.level", {}, "等级") }}</span>
        <SmartNumberControl :model-value="working.level" :min="0" :max="4" :step="1" :disabled="disabled" @update="updateLevel" />
      </label>
    </div>
    <div v-else class="scenario-army-preset-empty" role="status">
      {{ countryId ? t("empty.definitions", {}, "当前国家与通用组没有可用兵种定义") : t("empty.country", {}, "设置地块所属国家后可配置预设") }}
    </div>

    <template v-if="availableTypes.length">
      <div class="scenario-army-preset-stats">
        <label class="field">
          <span>{{ t("field.hp", {}, "当前 HP") }}</span>
          <SmartNumberControl :model-value="working.hp ?? ''" :min="1" :max="9999" :step="1" :default-value="inheritedStats.hp" optional :disabled="disabled" @update="updateNullableNumber('hp', $event)" />
        </label>
        <label class="field">
          <span>{{ t("field.max-hp", {}, "最大 HP") }}</span>
          <SmartNumberControl :model-value="working.maxHp ?? ''" :min="0" :max="9999" :step="1" :default-value="inheritedStats.maxHp" optional :disabled="disabled" @update="updateNullableNumber('maxHp', $event)" />
        </label>
        <label class="field">
          <span>{{ t("field.movement", {}, "移动力") }}</span>
          <SmartNumberControl :model-value="working.movement ?? ''" :min="0" :max="99" :step="1" :default-value="inheritedStats.movement" optional :disabled="disabled" @update="updateNullableNumber('movement', $event)" />
        </label>
        <label class="field">
          <span>{{ t("field.min-attack", {}, "最小攻击") }}</span>
          <SmartNumberControl :model-value="working.minAttack ?? ''" :min="0" :max="9999" :step="1" :default-value="inheritedStats.minAttack" optional :disabled="disabled" @update="updateNullableNumber('minAttack', $event)" />
        </label>
        <label class="field">
          <span>{{ t("field.max-attack", {}, "最大攻击") }}</span>
          <SmartNumberControl :model-value="working.maxAttack ?? ''" :min="0" :max="9999" :step="1" :default-value="inheritedStats.maxAttack" optional :disabled="disabled" @update="updateNullableNumber('maxAttack', $event)" />
        </label>
      </div>

      <div class="scenario-army-preset-tactics" role="group" :aria-label="t('tactics', {}, '战术卡位')">
        <label>
          <input type="checkbox" :checked="scenarioArmyPresetCardEnabled(working.cards, 0)" :disabled="disabled" @change="updateCardBit(0, $event)" />
          <span>{{ t("tactic.assault", {}, "突击") }}</span>
        </label>
        <label>
          <input type="checkbox" :checked="scenarioArmyPresetCardEnabled(working.cards, 1)" :disabled="disabled" @change="updateCardBit(1, $event)" />
          <span>{{ t("tactic.defend", {}, "固守") }}</span>
        </label>
        <label>
          <input type="checkbox" :checked="scenarioArmyPresetCardEnabled(working.cards, 2)" :disabled="disabled" @change="updateCardBit(2, $event)" />
          <span>{{ t("tactic.carrier", {}, "运输") }}</span>
        </label>
      </div>

      <footer class="scenario-army-preset-actions">
        <p aria-live="polite">{{ feedback }}</p>
        <button v-if="!confirmMode" class="button button--quiet" type="button" :disabled="!canUsePreset" @click="saveDefault">
          <Save :size="17" aria-hidden="true" />{{ t("save", {}, "保存预设") }}
        </button>
        <button v-if="!confirmMode" class="button button--primary" type="button" :disabled="addDisabled" @click="saveAndAdd">
          <Plus :size="17" aria-hidden="true" />{{ t("add", {}, "保存并添加") }}
        </button>
        <button v-else class="button button--primary" type="button" :disabled="!canUsePreset" @click="confirmPreset">
          <Save :size="17" aria-hidden="true" />{{ confirmLabel || '确定并开始放置' }}
        </button>
      </footer>
    </template>
  </section>
</template>
