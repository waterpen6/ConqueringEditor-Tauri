<script setup lang="ts">
import { ChevronDown, MapPinned } from "@lucide/vue";
import { computed, ref } from "vue";
import { useEventLocalization } from "../../composables/use-event-localization";
import type { EventFieldDefinition } from "../../event-nodes";
import type {
  CanonicalEventDefinition,
  CanonicalScenario,
  CanonicalScenarioArea,
  CanonicalScenarioCountry,
  EventAttributes,
  ScenarioAreaEnableState
} from "../../types/contracts";
import SmartNumberControl from "../ui/SmartNumberControl.vue";
import ToggleSwitch from "../ui/ToggleSwitch.vue";
import CountryPickerGrid from "../ui/CountryPickerGrid.vue";
import ArmyPickerGrid from "../ui/ArmyPickerGrid.vue";
import CountryFlagThumbnail from "../common/CountryFlagThumbnail.vue";
import AreaPickerGrid from "../ui/AreaPickerGrid.vue";
import { countryDisplayName } from "../../features/countries/model";

const props = defineProps<{
  attributes: EventAttributes;
  fields: readonly EventFieldDefinition[];
  disabled?: boolean;
  countries?: readonly CanonicalScenarioCountry[];
  events?: readonly CanonicalEventDefinition[];
  currentEventId?: string;
  conditionGroups?: readonly string[];
  areas?: readonly CanonicalScenarioArea[];
  mapId?: number;
  scenario?: CanonicalScenario | null;
  areaEnableState?: ScenarioAreaEnableState | null;
}>();
const emit = defineEmits<{ update: [attributes: EventAttributes] }>();
const { t, text } = useEventLocalization();
const picker = ref<{ kind: "country" | "army" | "area" | "areas"; name: string } | null>(null);
const pickerField = computed(() => picker.value
  ? props.fields.find((field) => field.name === picker.value?.name) ?? null
  : null);
const countryOptions = computed(() => (props.countries ?? []).map((country) => ({
  id: country.id,
  label: countryDisplayName(country, "未命名国家")
})));
const eventOptions = computed(() => (props.events ?? []).map((event, index) => ({
  id: event.attributes.id ?? "",
  label: event.attributes.name || event.attributes.title || `事件 ${index + 1}`
})).filter((option) => option.id && option.id !== props.currentEventId));
const eventChoiceOptions = computed(() => choicesForEvent(
  props.attributes.eventId?.trim() || props.attributes.event?.trim() || ""
));

function choicesForEvent(eventId: string): Array<{ value: string; label: string }> {
  const event = (props.events ?? []).find((candidate) => candidate.attributes.id?.trim() === eventId);
  return event?.choices.flatMap((choice, index) => {
    const id = choice.attributes.id?.trim() ?? "";
    return id ? [{
      value: id,
      label: choice.attributes.text?.trim() || choice.attributes.name?.trim() || `选项 ${index + 1}`
    }] : [];
  }) ?? [];
}

const visibleFields = computed(() =>
  props.fields.filter((field) => {
    const condition = field.visibleWhen;
    if (!condition) return true;
    const value = props.attributes[condition.field] ?? "";
    if (condition.in !== undefined) return condition.in.includes(value);
    if (condition.equals !== undefined) return value === condition.equals;
    if (condition.notEquals !== undefined) return value !== condition.notEquals;
    return true;
  })
);

function setValue(name: string, value: string): void {
  const next = { ...props.attributes, [name]: value };
  if (name === "eventId" && next.choiceId
      && !choicesForEvent(value.trim()).some((option) => option.value === next.choiceId)) {
    delete next.choiceId;
  }
  if (name === "property" && ["active", "ai", "commanderAlive", "installation"].includes(value)) {
    next.operation = "set";
  }
  if (name === "instanceId" && value.trim() && props.fields.some((field) => field.name === "count")) {
    next.count = "1";
  }
  for (const field of props.fields) {
    if (field.maxByValue?.field !== name) continue;
    const maximum = resolveMaximum(field, next);
    const current = Number(next[field.name]);
    if (maximum !== undefined && Number.isFinite(current) && current > maximum) {
      next[field.name] = String(maximum);
    }
  }
  emit("update", next);
}

function optionsFor(field: EventFieldDefinition): readonly { value: string; label: string; labelKey?: string }[] {
  const options = field.options ?? [];
  if (field.name !== "operation") return options;
  const property = props.attributes.property ?? "";
  if (["active", "ai", "commanderAlive", "installation"].includes(property)) {
    return options.filter((option) => option.value === "set");
  }
  if (property === "cards") {
    return options.map((option) => option.value === "add"
      ? { ...option, label: "合并卡片", labelKey: undefined }
      : option);
  }
  return options;
}

function resolveMaximum(field: EventFieldDefinition, attributes = props.attributes): number | undefined {
  const rule = field.maxByValue;
  if (!rule) return field.max;
  return rule.values[attributes[rule.field] ?? ""] ?? field.max;
}

function inputValue(event: Event): string {
  return (event.target as HTMLInputElement | HTMLSelectElement).value;
}

function allianceOptions(field: EventFieldDefinition): Array<{ value: string; label: string }> {
  const options = new Map<string, string>();
  for (const option of field.options ?? []) {
    options.set(option.value, text(option.labelKey, option.label));
  }
  for (const country of props.countries ?? []) {
    const alliance = country.alliance.trim().toLocaleLowerCase();
    if (!alliance || alliance === "-1") continue;
    if (!field.allowNeutralAlliance && ["n", "d", "0"].includes(alliance)) continue;
    if (!options.has(alliance)) options.set(alliance, `阵营 ${alliance.toLocaleUpperCase()}`);
  }
  if (field.allowKeepAlliance && !options.has("-1")) options.set("-1", "保持不变");
  return [...options].map(([value, label]) => ({ value, label }));
}

function bitEnabled(field: EventFieldDefinition, bit: string): boolean {
  return (Number(props.attributes[field.name] ?? 0) & Number(bit)) !== 0;
}

function toggleBit(field: EventFieldDefinition, bit: string): void {
  const mask = Number(props.attributes[field.name] ?? 0);
  const value = Number(bit);
  setValue(field.name, String((mask & value) !== 0 ? mask & ~value : mask | value));
}

function pickerValue(field: EventFieldDefinition): string {
  return props.attributes[field.name] ?? "";
}

function selectValue(field: EventFieldDefinition): string {
  const value = props.attributes[field.name] ?? "";
  if (props.attributes.type === "randomSpawnArmy" && props.attributes[field.name] === undefined) {
    if (field.name === "candidateOwner") return "army";
    if (field.name === "spawnOwner") return "keep";
  }
  
  if (!value && props.attributes.type === "incomeModifier" && field.name === "property") {
    return "money";
  }
  return value;
}

function closePicker(): void {
  picker.value = null;
}

function openPicker(kind: "country" | "army" | "area" | "areas", name: string): void {
  picker.value = { kind, name };
}

function confirmPicker(value: string): void {
  const current = picker.value;
  if (!current) return;
  setValue(current.name, value);
  closePicker();
}
</script>

<template>
  <div class="event-schema-fields">
    <label v-for="field in visibleFields" :key="field.name" class="field">
      <span>{{ text(field.labelKey, field.label) }}</span>
      <button
        v-if="field.picker === 'country'"
        class="visual-select"
        type="button"
        :disabled="disabled"
        @click="openPicker('country', field.name)"
      >
        <CountryFlagThumbnail v-if="pickerValue(field)" :country-id="pickerValue(field)" />
        <span v-else class="visual-select-empty">旗</span>
        <strong>{{ countryOptions.find((option) => option.id === pickerValue(field))?.label || "选择国家" }}</strong>
        <span aria-hidden="true">⌄</span>
      </button>
      <button
        v-else-if="field.picker === 'army'"
        class="visual-select"
        type="button"
        :disabled="disabled"
        @click="openPicker('army', field.name)"
      >
        <span class="visual-select-empty">兵</span>
        <strong>{{ pickerValue(field) || "选择兵种" }}</strong>
        <span aria-hidden="true">⌄</span>
      </button>
      <select
        v-else-if="field.picker === 'alliance'"
        :value="attributes[field.name] ?? ''"
        :disabled="disabled"
        @change="setValue(field.name, inputValue($event))"
      >
        <option v-if="field.required && !(attributes[field.name] ?? '')" value="" disabled>请选择</option>
        <option v-for="option in allianceOptions(field)" :key="option.value" :value="option.value">{{ option.label }}</option>
      </select>
      <select
        v-else-if="field.picker === 'event'"
        :value="attributes[field.name] ?? ''"
        :disabled="disabled"
        @change="setValue(field.name, inputValue($event))"
      >
        <option v-if="field.required && !(attributes[field.name] ?? '')" value="" disabled>请选择</option>
        <option v-else-if="!field.required" value="">{{ t("common.unset", {}, "不指定") }}</option>
        <option v-for="option in eventOptions" :key="option.id" :value="option.id">{{ option.label }}</option>
      </select>
      <select
        v-else-if="field.picker === 'event-choice'"
        :value="attributes[field.name] ?? ''"
        :disabled="disabled || !attributes.eventId"
        @change="setValue(field.name, inputValue($event))"
      >
        <option v-if="!(attributes[field.name] ?? '')" value="" disabled>{{ attributes.eventId ? "请选择" : "先选择事件" }}</option>
        <option v-for="option in eventChoiceOptions" :key="option.value" :value="option.value">{{ option.label }}</option>
      </select>
      <select
        v-else-if="field.picker === 'condition-group'"
        :value="attributes[field.name] ?? ''"
        :disabled="disabled"
        @change="setValue(field.name, inputValue($event))"
      >
        <option value="">根条件组</option>
        <option v-for="groupId in conditionGroups ?? []" :key="groupId" :value="groupId">{{ groupId }}</option>
      </select>
      <button
        v-else-if="field.picker === 'area' || field.picker === 'areas'"
        class="visual-select"
        type="button"
        :disabled="disabled"
        @click="openPicker(field.picker, field.name)"
      >
        <span class="event-area-select-icon"><MapPinned :size="20" aria-hidden="true" /></span>
        <strong>{{ pickerValue(field) === "-1"
          ? "自动选择首个兼容己方地块"
          : pickerValue(field)
            ? (field.picker === 'area' ? `地块 ${pickerValue(field)}` : `已选 ${pickerValue(field).split(',').filter(Boolean).length} 块`)
            : "在地图上选择" }}</strong>
        <ChevronDown :size="17" aria-hidden="true" />
      </button>
      <select
        v-else-if="field.kind === 'select'"
        :value="selectValue(field)"
        :disabled="disabled"
        @change="setValue(field.name, inputValue($event))"
      >
        <option v-if="!field.required" value="">{{ t("common.unset", {}, "未设置") }}</option>
        <option v-for="option in optionsFor(field)" :key="option.value" :value="option.value">
          {{ text(option.labelKey, option.label) }}
        </option>
      </select>
      <ToggleSwitch
        v-else-if="field.kind === 'boolean'"
        :model-value="attributes[field.name] === '1' || attributes[field.name] === 'true'"
        :label="attributes[field.name] === '1' || attributes[field.name] === 'true' ? t('common.enabled', {}, '启用') : t('common.disabled', {}, '停用')"
        :disabled="disabled"
        @update="setValue(field.name, $event ? '1' : '0')"
      />
      <div v-else-if="field.kind === 'bitmask'" class="event-bitmask" role="group" :aria-label="text(field.labelKey, field.label)">
        <button v-for="option in field.options" :key="option.value" type="button" :class="{ 'is-active': bitEnabled(field, option.value) }" :aria-pressed="bitEnabled(field, option.value)" :disabled="disabled" @click="toggleBit(field, option.value)">{{ text(option.labelKey, option.label) }}</button>
      </div>
      <SmartNumberControl
        v-else-if="field.kind === 'number'"
        :model-value="attributes[field.name] ?? ''"
        :min="field.min"
        :max="resolveMaximum(field)"
        :step="field.step"
        :disabled="disabled"
        :optional="!field.required"
        :value-suffix="field.name.includes('round') ? ' 回合' : undefined"
        @update="setValue(field.name, $event)"
      />
      <input
        v-else
        type="text"
        :value="attributes[field.name] ?? ''"
        :min="field.min"
        :max="resolveMaximum(field)"
        :step="field.step"
        :maxlength="field.maxLength"
        :required="field.required"
        :placeholder="field.placeholder ? text(field.placeholderKey, field.placeholder) : undefined"
        :disabled="disabled"
        @input="setValue(field.name, inputValue($event))"
      />
    </label>
  </div>
  <CountryPickerGrid
    v-if="picker?.kind === 'country'"
    :model-value="attributes[picker.name] ?? ''"
    :options="countryOptions"
    :allow-empty="!pickerField?.required"
    title="选择国家"
    :disabled="disabled"
    @close="closePicker"
    @confirm="confirmPicker"
  />
  <ArmyPickerGrid
    v-if="picker?.kind === 'army'"
    :model-value="attributes[picker.name] ?? ''"
    :country-id="attributes.country ?? ''"
    :disabled="disabled"
    @close="closePicker"
    @confirm="confirmPicker"
  />
  <AreaPickerGrid
    v-if="picker?.kind === 'area' || picker?.kind === 'areas'"
    :model-value="attributes[picker.name] ?? ''"
    :areas="areas ?? []"
    :countries="countries ?? []"
    :map-id="mapId"
    :scenario="scenario"
    :area-enable-state="areaEnableState"
    :multiple="picker?.kind === 'areas'"
    :allow-all-areas="pickerField?.allowAllAreas"
    :disabled="disabled"
    @close="closePicker"
    @confirm="confirmPicker"
  />
</template>

<style scoped>
.event-area-select-icon {
  width: 42px;
  height: 32px;
  display: grid;
  place-items: center;
  border: 1px solid var(--border-subtle);
  border-radius: 5px;
  background: var(--surface-inset);
  color: var(--accent-strong);
}
.event-bitmask { display: flex; flex-wrap: wrap; gap: 6px; }
.event-bitmask button { min-height: 36px; padding: 0 10px; border: 1px solid var(--border-subtle); border-radius: 6px; color: var(--text-secondary); background: var(--surface-solid); cursor: pointer; }
.event-bitmask button.is-active { border-color: var(--accent); color: var(--text-primary); background: var(--accent-soft); }
.event-bitmask button:focus-visible { outline: 2px solid var(--accent); outline-offset: 1px; }
</style>
