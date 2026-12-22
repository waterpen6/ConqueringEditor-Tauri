<script setup lang="ts">
defineProps<{ label: string; disabled?: boolean; tooltipDisabled?: boolean }>();
defineEmits<{ click: [] }>();
</script>

<template>
  <button
    class="icon-button"
    type="button"
    :aria-label="label"
    :data-tooltip-disabled="tooltipDisabled ? 'true' : undefined"
    :disabled="disabled"
    @click="$emit('click')"
  >
    <slot />
  </button>
</template>
