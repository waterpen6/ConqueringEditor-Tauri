<script setup lang="ts">
import { computed } from "vue";
import type { CanonicalScenarioCountry } from "../../types/contracts";
import ColorPickerField from "../ui/ColorPickerField.vue";
import SmartNumberControl from "../ui/SmartNumberControl.vue";

const props = defineProps<{
  country: CanonicalScenarioCountry;
  disabled?: boolean;
}>();

const emit = defineEmits<{
  color: [value: string];
  alpha: [value: string];
}>();

const color = computed(() => `#${[
  props.country.red,
  props.country.green,
  props.country.blue
].map((channel) => Math.max(0, Math.min(255, Number(channel) || 0))
  .toString(16)
  .padStart(2, "0")).join("")}`);
</script>

<template>
  <div class="country-appearance-control">
    <ColorPickerField
      :model-value="color"
      label="地图颜色"
      :disabled="disabled"
      @update="emit('color', $event)"
    />
    <label>
      <span>颜色深浅</span>
      <SmartNumberControl
        :model-value="country.alpha"
        :min="0"
        :max="255"
        :step="1"
        variant="range"
        :disabled="disabled"
        @update="emit('alpha', $event)"
      />
    </label>
  </div>
</template>

<style scoped>
.country-appearance-control {
  min-width: 0;
  display: grid;
  gap: 8px;
}

.country-appearance-control label > span {
  color: var(--text-secondary);
  font-size: 0.72rem;
  font-weight: 700;
}

.country-appearance-control label {
  min-width: 0;
  display: grid;
  gap: 6px;
}
</style>
