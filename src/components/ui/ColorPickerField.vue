<script setup lang="ts">
import { computed } from "vue";

const props = withDefaults(defineProps<{
  modelValue: string;
  label?: string;
  disabled?: boolean;
}>(), { label: "颜色", disabled: false });
const emit = defineEmits<{ update: [value: string] }>();
const swatch = computed(() => /^#[0-9a-f]{6}$/iu.test(props.modelValue) ? props.modelValue : "#808080");
function update(event: Event): void { emit("update", (event.target as HTMLInputElement).value); }
</script>

<template>
  <label class="color-picker-field">
    <input type="color" :value="swatch" :disabled="disabled" :aria-label="label" @input="update" />
    <span class="color-picker-label">{{ label }}</span>
  </label>
</template>

<style scoped>
.color-picker-field { min-height: 42px; display: inline-flex; align-items: center; gap: 9px; cursor: pointer; }
.color-picker-label { color: var(--text-secondary); font-size: 0.76rem; }
.color-picker-field input { width: 32px; height: 32px; padding: 0; overflow: hidden; border: 1px solid rgb(255 255 255 / 32%); border-radius: 6px; background: transparent; box-shadow: inset 0 0 0 1px rgb(0 0 0 / 16%); cursor: pointer; }
.color-picker-field input::-webkit-color-swatch-wrapper { padding: 0; }
.color-picker-field input::-webkit-color-swatch { border: 0; }
.color-picker-field input::-moz-color-swatch { border: 0; }
.color-picker-field input:focus-visible { outline: 2px solid var(--focus-ring, var(--accent)); outline-offset: 2px; }
</style>
