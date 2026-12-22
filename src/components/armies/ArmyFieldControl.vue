<script setup lang="ts">
import { computed } from "vue";
import type { ArmyFieldContribution } from "../../army-fields";
import { useLocaleStore } from "../../stores/locale";
import HelpTip from "../ui/HelpTip.vue";
import SmartNumberControl from "../ui/SmartNumberControl.vue";

const props = defineProps<{
  contribution: ArmyFieldContribution;
  modelValue: string;
  disabled: boolean;
  error?: string;
  inheritedValue?: string | number;
  inheritedLabel?: string;
}>();

const emit = defineEmits<{ update: [value: string] }>();
const locale = useLocaleStore();

const inputId = computed(() => `army-field-${props.contribution.id}`);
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
  if (props.error) ids.push(`${inputId.value}-error`);
  return ids.join(" ");
});
const options = computed(() => {
  const values = [...(props.contribution.options ?? [])];
  if (
    props.contribution.editor === "select" &&
    props.modelValue &&
    !values.some((option) => option.value === props.modelValue)
  ) {
    values.unshift({ value: props.modelValue, label: props.modelValue });
  }
  return values;
});

function optionLabel(option: { label: string; labelKey?: string }): string {
  return option.labelKey ? locale.t(option.labelKey, {}, option.label) : option.label;
}

function resolvedOptionLabel(option: { value: string; label: string; labelKey?: string }): string {
  if (option.value !== '') return optionLabel(option);
  if (props.inheritedLabel) return props.inheritedLabel;
  const inherited = options.value.find(value => value.value === String(props.inheritedValue));
  return inherited ? `继承：${optionLabel(inherited)}` : optionLabel(option);
}

function update(event: Event): void {
  emit("update", (event.target as HTMLInputElement | HTMLSelectElement).value);
}

function updateNumber(value: string): void { emit("update", value); }
</script>

<template>
  <div class="army-field" :class="{ 'has-error': error }">
    <div class="army-field-heading"><label class="army-field-label" :for="inputId">{{ label }}</label><HelpTip :text="description" floating /></div>
    <select
      v-if="contribution.editor === 'select'"
      :id="inputId"
      :value="modelValue"
      :disabled="disabled || contribution.readOnly"
      :aria-invalid="error ? 'true' : undefined"
      :aria-describedby="describedBy"
      @change="update"
    >
      <option v-for="option in options" :key="option.value" :value="option.value">
        {{ resolvedOptionLabel(option) }}
      </option>
    </select>
    <SmartNumberControl
      v-else-if="contribution.editor === 'number'"
      :model-value="modelValue"
      :min="contribution.min ?? 0"
      :max="contribution.max ?? 100"
      :step="contribution.step ?? 1"
      :optional="!contribution.required"
      :default-value="typeof inheritedValue === 'number' ? inheritedValue : undefined"
      :disabled="disabled || contribution.readOnly"
      :input-id="inputId"
      :aria-label="label"
      @update="updateNumber"
    />
    <input
      v-else
      :id="inputId"
      :type="contribution.editor"
      :value="modelValue"
      :readonly="contribution.readOnly"
      :disabled="disabled"
      :required="contribution.required"
      :min="contribution.min"
      :max="contribution.max"
      :step="contribution.step"
      :aria-invalid="error ? 'true' : undefined"
      :aria-describedby="describedBy"
      @input="update"
    />
    <span v-if="error" :id="`${inputId}-error`" class="army-field-error" role="alert">
      {{ error }}
    </span>
  </div>
</template>
