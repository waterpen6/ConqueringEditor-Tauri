<script setup lang="ts">
import { computed } from "vue";
import type { CountryFieldContribution } from "../../country-fields";
import { useLocaleStore } from "../../stores/locale";
import { LEGACY_COUNTRY_DEFEAT_RULES } from "../../features/countries/model";
import HelpTip from "../ui/HelpTip.vue";
import SmartNumberControl from "../ui/SmartNumberControl.vue";
import ToggleSwitch from "../ui/ToggleSwitch.vue";

const props = defineProps<{
  contribution: CountryFieldContribution;
  modelValue: string;
  controlMode?: string;
  disabled: boolean;
  error?: string;
}>();

const emit = defineEmits<{ update: [value: string] }>();
const locale = useLocaleStore();

const inputId = computed(() => `country-field-${props.contribution.id}`);
const label = computed(() =>
  props.contribution.labelKey
    ? locale.t(props.contribution.labelKey, {}, props.contribution.label)
    : props.contribution.label
);
const description = computed(() =>
  props.contribution.descriptionKey
    ? locale.t(props.contribution.descriptionKey, {}, props.contribution.description)
    : props.contribution.description
);
const describedBy = computed(() => {
  const ids: string[] = [];
  if (props.contribution.readOnly) ids.push(`${inputId.value}-lock`);
  if (props.error) ids.push(`${inputId.value}-error`);
  return ids.length > 0 ? ids.join(" ") : undefined;
});
const options = computed(() => {
  const values = [...(props.contribution.options ?? [])];
  if (
    props.contribution.editor === "select" &&
    props.modelValue &&
    !values.some((option) => option.value === props.modelValue)
  ) {
    const legacyDefeatLabel = props.contribution.field === "defeated"
      && Object.hasOwn(LEGACY_COUNTRY_DEFEAT_RULES, props.modelValue)
      ? (locale.locale === "en-US"
        ? (["none", "never"].includes(props.modelValue) ? "Never automatically defeated" : "No areas, including sea")
        : LEGACY_COUNTRY_DEFEAT_RULES[props.modelValue])
      : undefined;
    values.unshift({ value: props.modelValue, label: legacyDefeatLabel ?? props.modelValue });
  }
  return values;
});
const isSwitch = computed(() =>
  props.contribution.id === "ai"
  && props.contribution.options?.length === 2
);
const switchValue = computed(() => props.modelValue === "1");

function optionLabel(option: { label: string; labelKey?: string }): string {
  return option.labelKey ? locale.t(option.labelKey, {}, option.label) : option.label;
}

function update(event: Event): void {
  emit("update", (event.target as HTMLInputElement | HTMLSelectElement).value);
}

function updateNumber(value: string): void {
  emit("update", value);
}

function updateSwitch(value: boolean): void {
  emit("update", value ? "1" : "0");
}
</script>

<template>
  <div v-if="!contribution.readOnly" class="country-field">
    <div class="country-field-heading">
      <label class="country-field-label" :for="inputId">{{ label }}</label>
      <HelpTip :text="description" />
    </div>
    <ToggleSwitch
      v-if="isSwitch"
      :model-value="switchValue"
      :disabled="disabled || contribution.readOnly"
      :on-label="optionLabel(options[1] ?? { label: '开启' })"
      :off-label="optionLabel(options[0] ?? { label: '关闭' })"
      @update="updateSwitch"
    />
    <select
      v-else-if="contribution.editor === 'select'"
      :id="inputId"
      :value="modelValue"
      :disabled="disabled || contribution.readOnly"
      :aria-invalid="error ? 'true' : undefined"
      :aria-describedby="describedBy"
      @change="update"
    >
      <option v-for="option in options" :key="option.value" :value="option.value">
        {{ optionLabel(option) }}
      </option>
    </select>
    <SmartNumberControl
      v-else-if="contribution.editor === 'number'"
      :model-value="modelValue"
      :min="contribution.min ?? 0"
      :max="contribution.max ?? 100"
      :step="contribution.step ?? 1"
      :optional="!contribution.required"
      :disabled="disabled || contribution.readOnly"
      :input-id="inputId"
      :aria-label="label"
      @update="updateNumber"
    />
    <input
      v-else
      :id="inputId"
      type="text"
      :value="modelValue"
      :readonly="contribution.readOnly"
      :disabled="disabled"
      :maxlength="contribution.maxBytes"
      :min="contribution.min"
      :max="contribution.max"
      :step="contribution.step"
      :aria-invalid="error ? 'true' : undefined"
      :aria-describedby="describedBy"
      @input="update"
    />
    <span v-if="error" :id="`${inputId}-error`" class="country-field-error" role="alert">
      {{ error }}
    </span>
    <button v-if="isSwitch && controlMode !== 'fixed'" class="button button--quiet" type="button"
      :disabled="disabled || contribution.readOnly" @click="emit('update', modelValue)">
      {{ locale.locale === 'en-US' ? 'Apply this controller to every turn' : '每回合按此控制方生效' }}
    </button>
  </div>
</template>
