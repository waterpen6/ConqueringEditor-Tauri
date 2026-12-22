<script setup lang="ts">
import { computed } from "vue";
import type { CardFieldContribution } from "../../card-fields";
import { useLocaleStore } from "../../stores/locale";
import HelpTip from "../ui/HelpTip.vue";
import SmartNumberControl from "../ui/SmartNumberControl.vue";

const props = defineProps<{
  contribution: CardFieldContribution;
  modelValue: string;
  disabled: boolean;
  error?: string;
}>();
const emit = defineEmits<{ update: [value: string] }>();
const locale = useLocaleStore();
const inputId = computed(() => `card-field-${props.contribution.id}`);
const label = computed(() => props.contribution.labelKey
  ? locale.t(props.contribution.labelKey, {}, props.contribution.label)
  : props.contribution.label);
const description = computed(() => props.contribution.descriptionKey
  ? locale.t(props.contribution.descriptionKey, {}, props.contribution.description)
  : props.contribution.description);
const describedBy = computed(() => props.error ? `${inputId.value}-error` : undefined);
const options = computed(() => {
  const values = [...(props.contribution.options ?? [])];
  if (props.contribution.editor === "select" && props.modelValue &&
      !values.some((option) => option.value === props.modelValue)) {
    values.unshift({ value: props.modelValue, label: props.modelValue });
  }
  return values;
});
function optionLabel(option: { label: string; labelKey?: string }): string {
  return option.labelKey ? locale.t(option.labelKey, {}, option.label) : option.label;
}
function update(event: Event): void {
  emit("update", (event.target as HTMLInputElement | HTMLSelectElement | HTMLTextAreaElement).value);
}

function updateNumber(value: string): void { emit("update", value); }
</script>

<template>
  <div class="card-field" :class="{ 'has-error': error }">
    <div class="card-field-heading"><label class="card-field-label" :for="inputId">{{ label }}</label><HelpTip :text="description" /></div>
    <select v-if="contribution.editor === 'select'" :id="inputId" :value="modelValue"
      :disabled="disabled" :aria-invalid="error ? 'true' : undefined"
      :aria-describedby="describedBy" @change="update">
      <option v-for="option in options" :key="option.value" :value="option.value">{{ optionLabel(option) }}</option>
    </select>
    <SmartNumberControl v-else-if="contribution.editor === 'number'" :model-value="modelValue"
      :min="contribution.min ?? 0" :max="contribution.max ?? 100" :step="contribution.step ?? 1"
      :optional="!contribution.required" :disabled="disabled" :input-id="inputId" :aria-label="label"
      @update="updateNumber" />
    <textarea v-else-if="contribution.editor === 'textarea'" :id="inputId" :value="modelValue"
      :disabled="disabled" rows="4" maxlength="4096" :aria-invalid="error ? 'true' : undefined"
      :aria-describedby="describedBy" @input="update" />
    <input v-else :id="inputId" :type="contribution.editor" :value="modelValue"
      :disabled="disabled" :required="contribution.required" :min="contribution.min"
      :max="contribution.max" :step="contribution.step" :aria-invalid="error ? 'true' : undefined"
      :aria-describedby="describedBy" @input="update" />
    <span v-if="error" :id="`${inputId}-error`" class="card-field-error" role="alert">{{ error }}</span>
  </div>
</template>
