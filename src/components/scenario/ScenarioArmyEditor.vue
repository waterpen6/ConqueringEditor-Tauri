<script setup lang="ts">
import { computed } from "vue";
import { ArrowDown, ArrowUp, RotateCcw, Trash2 } from "@lucide/vue";
import { useArmyDisplayNames } from "../../composables/use-army-display-names";
import { MAX_ARMY_DISPLAY_NAME_LENGTH, maximumArmyMorale } from "../../features/scenario-objects/model";
import { scenarioArmyPresetCardEnabled, setScenarioArmyPresetCard } from "../../features/scenario-army-presets";
import { useLocaleStore } from "../../stores/locale";
import { useArmyVisualDefinition } from '../../composables/use-army-visual-definition';
import { useWorkspaceStore } from '../../stores/workspace';
import GeneralPortraitThumbnail from '../common/GeneralPortraitThumbnail.vue';
import VisualResourceSelect from '../ui/VisualResourceSelect.vue';
import type { ScenarioArmyDraft, ScenarioMode } from "../../types/contracts";

const { displayArmyInstanceName, displayArmyName } = useArmyDisplayNames();
const props = withDefaults(defineProps<{
  army: ScenarioArmyDraft;
  countryId: string;
  index: number;
  count: number;
  mode: ScenarioMode;
  disabled: boolean;
  dialogLayout?: boolean;
  detailsOpen?: boolean;
}>(), {
  dialogLayout: false,
  detailsOpen: false
});

const locale = useLocaleStore();
const workspace = useWorkspaceStore();
const commander = computed(() => Boolean(props.army.cards & 8));
const fuxingHp = computed(() => workspace.armyDefinitions?.runtimeProfile === 'fuxing-v1');
const legacyHp = computed(() => fuxingHp.value && !props.army.absoluteHp && props.army.maxHp === null && props.army.strength === null);
const moraleOptions = computed(() => {
  const maximum = maximumArmyMorale(workspace.armyDefinitions?.runtimeProfile);
  const names: Record<number, string> = { 0: "正常", 1: "低落", 2: "高昂", 9: "征募中", 12: "战略部署" };
  const options = Array.from({ length: maximum + 1 }, (_, value) => ({
    value, label: names[value] ? `${value} · ${names[value]}` : `状态 ${value}`
  }));
  if (props.army.morale !== null && props.army.morale > maximum) {
    options.push({ value: props.army.morale, label: `原有状态 ${props.army.morale}` });
  }
  return options;
});
const portraitOptions = computed(() => {
  const options = (workspace.generalPortraits?.portraits ?? []).filter(portrait => portrait.resolvedFileName)
    .map(portrait => ({ value: portrait.name,
      label: workspace.commanderDefinitions?.commanders.find(definition => definition.name === portrait.name)?.sourceAttributes?.displayName || portrait.name }));
  const selected = props.army.commanderPortrait;
  if (selected && !options.some(option => option.value === selected)) {
    options.unshift({ value: selected, label: `${selected}（头像暂不可用）` });
  }
  return [{ value: '', label: '不显示头像' }, ...options];
});
function updateCommander(event: Event): void {
  if (props.disabled) return;
  const enabled = (event.target as HTMLInputElement).checked;
  update('cards', enabled ? props.army.cards | 8 : props.army.cards & ~8);
}
const { definition: inheritedDefinition } = useArmyVisualDefinition(() => props.countryId, () => props.army.unitType);
const inheritedStats=computed(()=>{
  const definition = inheritedDefinition.value;
  const minimum=props.army.minAttack??definition?.minAttack;
  return {strength:definition?.strength,hp:props.army.maxHp??props.army.strength??definition?.strength,
    maxHp:props.army.strength??definition?.strength,
    movement:definition?.movement,minAttack:definition?.minAttack,
    maxAttack:minimum===undefined?definition?.maxAttack:Math.max(minimum,definition?.maxAttack??minimum)};
});
const prefix = computed(() => `scenario.editor.${props.mode}.armies`);

const emit = defineEmits<{
  update: [army: ScenarioArmyDraft];
  remove: [];
  move: [direction: -1 | 1];
}>();

type NullableNumberField =
  | "strength"
  | "hp"
  | "maxHp"
  | "movement"
  | "minAttack"
  | "maxAttack";

const numericFields: ReadonlyArray<{
  key: NullableNumberField;
  labelKey: string;
  fallback: string;
  maximum: number;
}> = [
  { key: "strength", labelKey: "field.strength", fallback: "兵力", maximum: 9999 },
  { key: "hp", labelKey: "field.hp", fallback: "当前 HP", maximum: 9999 },
  { key: "maxHp", labelKey: "field.max-hp", fallback: "最大 HP", maximum: 9999 },
  { key: "movement", labelKey: "field.movement", fallback: "移动力", maximum: 99 },
  { key: "minAttack", labelKey: "field.min-attack", fallback: "最小攻击", maximum: 9999 },
  { key: "maxAttack", labelKey: "field.max-attack", fallback: "最大攻击", maximum: 9999 }
];
const tactics = [
  { bit: 0, label: '攻击 Buff（突击）' },
  { bit: 1, label: '防御 Buff（固守）' },
  { bit: 2, label: '运输' }
] as const;
function updateTactic(bit: 0 | 1 | 2, event: Event): void {
  if (props.disabled) return;
  update('cards', setScenarioArmyPresetCard(props.army.cards, bit, (event.target as HTMLInputElement).checked));
}

function t(
  key: string,
  params: Readonly<Record<string, string | number>> = {},
  fallback = key
): string {
  return locale.t(`${prefix.value}.${key}`, params, fallback);
}

function update<K extends keyof ScenarioArmyDraft>(field: K, value: ScenarioArmyDraft[K]): void {
  emit("update", { ...props.army, [field]: value });
}

const hasStatOverrides = computed(() => numericFields.some(field => props.army[field.key] !== null));
function restoreInheritedStats(): void {
  if (props.disabled) return;
  emit("update", { ...props.army, strength: null, hp: null, maxHp: null, movement: null, minAttack: null, maxAttack: null });
}

function updateDisplayName(event: Event): void {
  const input = event.target as HTMLInputElement;
  const value = Array.from(input.value).slice(0, MAX_ARMY_DISPLAY_NAME_LENGTH).join("");
  if (input.value !== value) input.value = value;
  update("displayName", value.trim() ? value : null);
}

function normalizeDisplayName(event: Event): void {
  const input = event.target as HTMLInputElement;
  const value = input.value.trim();
  input.value = value;
  update("displayName", value || null);
}

function updateBoundedLevel(event: Event): void {
  const input = event.target as HTMLInputElement;
  if (input.value === "" || !Number.isFinite(input.valueAsNumber)) {
    input.value = String(props.army.level);
    return;
  }
  const value = Math.min(4, Math.max(0, Math.trunc(input.valueAsNumber)));
  input.value = String(value);
  update("level", value);
}

function fieldMinimum(field: NullableNumberField): number {
  if (field === "hp") return 1;
  if (field === "maxHp" && props.army.hp !== null) return props.army.hp;
  if (field === "strength" && props.army.maxHp === null && props.army.hp !== null) {
    return props.army.hp;
  }
  if (field === "maxAttack" && props.army.minAttack !== null) return props.army.minAttack;
  return 0;
}

function fieldMaximum(field: NullableNumberField, maximum: number): number {
  if (field === "hp") {
    const effectiveMaximum = props.army.maxHp ?? props.army.strength;
    if (effectiveMaximum !== null && effectiveMaximum > 0) {
      return Math.min(maximum, effectiveMaximum);
    }
  }
  if (field === "minAttack" && props.army.maxAttack !== null) {
    return Math.min(maximum, props.army.maxAttack);
  }
  return maximum;
}

function updateNullableNumber(
  field: NullableNumberField | "moraleUpTurn",
  minimum: number,
  maximum: number,
  event: Event
): void {
  const input = event.target as HTMLInputElement;
  if (input.value === "") {
    const next = { ...props.army, [field]: null };
    if (
      field === "maxHp" &&
      next.hp !== null &&
      next.strength !== null &&
      next.strength > 0 &&
      next.hp > next.strength
    ) {
      next.hp = next.strength;
    }
    emit("update", next);
    return;
  }
  if (!Number.isFinite(input.valueAsNumber)) {
    input.value = "";
    update(field, null);
    return;
  }
  const value = Math.min(maximum, Math.max(minimum, Math.trunc(input.valueAsNumber)));
  input.value = String(value);
  update(field, value);
}
</script>

<template>
  <article
    class="scenario-army-editor"
    :class="{ 'scenario-army-editor--dialog': dialogLayout }"
    tabindex="-1"
    :data-scenario-army-index="index"
    :aria-labelledby="dialogLayout ? undefined : `scenario-army-${index}-title`"
    :aria-label="dialogLayout ? displayArmyInstanceName(army.unitType, army.displayName, countryId) : undefined"
  >
    <header v-if="!dialogLayout">
      <div>
        <span>{{ t("slot", { index: index + 1 }, `槽位 ${index + 1}`) }}</span>
        <strong :id="`scenario-army-${index}-title`">{{ army.unitType ? displayArmyInstanceName(army.unitType, army.displayName, countryId) : t("unnamed", {}, "未命名兵种") }}</strong>
      </div>
      <div class="scenario-army-actions">
        <button
          class="icon-button"
          type="button"
          data-tooltip-disabled="true"
          :disabled="disabled || index === 0"
          :aria-label="t('action.move-up', { index: index + 1 }, `上移槽位 ${index + 1}`)"
          @click="emit('move', -1)"
        ><ArrowUp :size="17" aria-hidden="true" /></button>
        <button
          class="icon-button"
          type="button"
          data-tooltip-disabled="true"
          :disabled="disabled || index >= count - 1"
          :aria-label="t('action.move-down', { index: index + 1 }, `下移槽位 ${index + 1}`)"
          @click="emit('move', 1)"
        ><ArrowDown :size="17" aria-hidden="true" /></button>
        <button
          class="icon-button scenario-remove-button"
          type="button"
          data-tooltip-disabled="true"
          :disabled="disabled"
          :aria-label="t('action.remove', { index: index + 1 }, `删除槽位 ${index + 1}`)"
          @click="emit('remove')"
        ><Trash2 :size="17" aria-hidden="true" /></button>
      </div>
    </header>

    <div class="scenario-army-primary-fields scenario-army-primary-fields--instance">
      <label class="field scenario-army-display-name-field">
        <span>{{ t("field.display-name", {}, "兵种显示名") }}</span>
        <input
          :value="army.displayName ?? ''"
          type="text"
          :maxlength="MAX_ARMY_DISPLAY_NAME_LENGTH * 2"
          :placeholder="displayArmyName(army.unitType, countryId)"
          :title="t('field.display-name-title', { maximum: MAX_ARMY_DISPLAY_NAME_LENGTH }, `最多 ${MAX_ARMY_DISPLAY_NAME_LENGTH} 个字符；留空不覆盖通用名称`)"
          :disabled="disabled"
          @input="updateDisplayName"
          @change="normalizeDisplayName"
        />
      </label>
      <label class="field">
        <span>{{ t("field.level", {}, "等级") }}</span>
        <input
          :value="army.level"
          type="number"
          inputmode="numeric"
          min="0"
          max="4"
          step="1"
          required
          :disabled="disabled"
          @input="updateBoundedLevel"
        />
      </label>
    </div>

    <div class="scenario-army-preset-tactics" role="group" aria-label="部队 Buff 与战术卡">
      <label v-for="tactic in tactics" :key="tactic.bit">
        <input type="checkbox" :checked="scenarioArmyPresetCardEnabled(army.cards, tactic.bit)"
          :disabled="disabled" @change="updateTactic(tactic.bit, $event)" />
        <span>{{ tactic.label }}</span>
      </label>
    </div>

    <div class="scenario-army-commander-fields">
      <label class="scenario-army-commander-toggle">
        <input type="checkbox" :checked="commander" :disabled="disabled" @change="updateCommander" />
        <span>设为指挥官</span>
      </label>
      <small>可将多支部队分别设为指挥官。</small>
      <div v-if="commander" class="field">
        <span>指挥官头像</span>
        <VisualResourceSelect
          :model-value="army.commanderPortrait ?? ''"
          :options="portraitOptions"
          ariaLabel="指挥官头像"
          :disabled="disabled"
          @update:model-value="update('commanderPortrait', $event)"
        >
          <template #visual="{ option }">
            <GeneralPortraitThumbnail v-if="option?.value" :name="option.value" />
          </template>
        </VisualResourceSelect>
        <small>不指定头像时不显示；头像可在指挥官素材中添加。</small>
      </div>
    </div>

    <details class="scenario-army-details" :open="detailsOpen">
      <summary>{{ t("details", {}, "实例数值") }}</summary>
      <p>留空时随兵种定义更新；填写数值会固定这支部队的属性。清空移动力可恢复跟随兵种定义。</p>
      <button v-if="hasStatOverrides" type="button" class="button button--quiet" :disabled="disabled" @click="restoreInheritedStats">
        <RotateCcw :size="15" aria-hidden="true" />恢复兵种默认数值
      </button>
      <div class="scenario-army-stat-grid">
        <label v-for="field in numericFields" :key="field.key" class="field">
          <span>{{ field.key === 'hp' && legacyHp ? '基础 HP（随等级加成）' : t(field.labelKey, {}, field.fallback) }} · {{ army[field.key] === null ? '继承' : '固定' }}</span>
          <input
            :value="army[field.key] ?? ''"
            type="number"
            inputmode="numeric"
            :min="fieldMinimum(field.key)"
            :max="fieldMaximum(field.key, field.maximum)"
            step="1"
            :placeholder="inheritedStats[field.key]===undefined?'兵种定义未载入':String(inheritedStats[field.key])"
            :title="inheritedStats[field.key]===undefined?undefined:`继承值：${inheritedStats[field.key]}`"
            :disabled="disabled"
            @input="updateNullableNumber(field.key, fieldMinimum(field.key), fieldMaximum(field.key, field.maximum), $event)"
          />
        </label>
      </div>
      <label v-if="fuxingHp && army.maxHp === null && army.strength === null" class="field">
        <span>初始血量计算</span>
        <select :value="army.absoluteHp ? 'absolute' : 'scaled'" :disabled="disabled"
          @change="update('absoluteHp', ($event.target as HTMLSelectElement).value === 'absolute')">
          <option value="scaled">基础血量随等级和指挥官加成</option>
          <option value="absolute">填写的数值作为当前血量</option>
        </select>
      </label>
      <div class="scenario-army-stat-grid">
        <label class="field">
          <span>{{ t("field.morale", {}, "士气") }}</span>
          <select :value="army.morale ?? ''" :disabled="disabled"
            @change="update('morale', ($event.target as HTMLSelectElement).value === '' ? null : Number(($event.target as HTMLSelectElement).value))">
            <option value="">继承</option>
            <option v-for="option in moraleOptions" :key="option.value" :value="option.value">{{ option.label }}</option>
          </select>
        </label>
        <label class="field">
          <span>{{ t("field.morale-up-turn", {}, "士气回合") }}</span>
          <input :value="army.moraleUpTurn ?? ''" type="number" inputmode="numeric" min="0" max="99" step="1"
            placeholder="继承" :disabled="disabled" @input="updateNullableNumber('moraleUpTurn', 0, 99, $event)" />
        </label>
      </div>
    </details>
  </article>
</template>

<style scoped>
.scenario-army-commander-fields { display: grid; gap: 8px; margin-block: 12px; }
.scenario-army-commander-toggle { display: flex; align-items: center; gap: 8px; min-height: 36px; }
.scenario-army-commander-fields small { color: var(--text-muted); }
</style>
