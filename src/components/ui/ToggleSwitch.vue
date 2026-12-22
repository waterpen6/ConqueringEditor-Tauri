<script setup lang="ts">
withDefaults(defineProps<{
  modelValue: boolean;
  disabled?: boolean;
  label?: string;
  onLabel?: string;
  offLabel?: string;
}>(), {
  disabled: false,
  onLabel: "开启",
  offLabel: "关闭"
});

const emit = defineEmits<{ update: [value: boolean] }>();
</script>

<template>
  <label class="toggle-switch" :class="{ 'is-on': modelValue, 'is-disabled': disabled }">
    <input
      type="checkbox"
      role="switch"
      :checked="modelValue"
      :disabled="disabled"
      @change="emit('update', ($event.target as HTMLInputElement).checked)"
    />
    <span class="toggle-switch-track" aria-hidden="true"><span /></span>
    <span class="toggle-switch-label">{{ label || (modelValue ? onLabel : offLabel) }}</span>
  </label>
</template>

<style scoped>
.toggle-switch {
  min-height: 40px;
  display: inline-flex;
  align-items: center;
  gap: 9px;
  cursor: pointer;
  user-select: none;
}

.toggle-switch input {
  position: absolute;
  width: 1px;
  height: 1px;
  opacity: 0;
}

.toggle-switch-track {
  width: 44px;
  height: 26px;
  flex: 0 0 auto;
  display: flex;
  align-items: center;
  padding: 3px;
  border: 1px solid var(--border-subtle);
  border-radius: 999px;
  background: color-mix(in srgb, var(--text-muted) 28%, var(--surface-raised));
  transition: background 180ms ease, border-color 180ms ease;
}

.toggle-switch-track > span {
  width: 18px;
  height: 18px;
  border-radius: 50%;
  background: var(--on-accent);
  box-shadow: var(--shadow-contact);
  transform: translateX(0);
  transition: transform 180ms ease;
}

.toggle-switch.is-on .toggle-switch-track {
  border-color: color-mix(in srgb, var(--accent) 82%, transparent);
  background: var(--accent);
}

.toggle-switch.is-on .toggle-switch-track > span { transform: translateX(18px); }
.toggle-switch input:focus-visible + .toggle-switch-track { outline: 2px solid var(--focus-ring, var(--accent)); outline-offset: 2px; }
.toggle-switch.is-disabled { opacity: 0.48; cursor: default; }
.toggle-switch-label { color: var(--text-secondary); font-size: 0.76rem; font-weight: 650; }

@media (prefers-reduced-motion: reduce) {
  .toggle-switch-track,
  .toggle-switch-track > span { transition: none; }
}
</style>
