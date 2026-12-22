<script setup lang="ts">
import { CircleCheck, CircleAlert, LoaderCircle } from "@lucide/vue";
import { computed } from "vue";
import { useWorkspaceSaveState } from "../composables/use-workspace-save-state";
import { useLocaleStore } from "../stores/locale";
import { useWorkspaceStore } from "../stores/workspace";

const workspace = useWorkspaceStore();
const locale = useLocaleStore();
const { state, error } = useWorkspaceSaveState();
const label = computed(() => locale.t(`toolbar.save-status.${state.value}`));
const description = computed(() => error.value || locale.t(`toolbar.save-status.${state.value}-description`));
</script>

<template>
  <span v-if="workspace.summary" class="status-pill workspace-save-status"
    :class="{ 'status-pill--success': state === 'saved', 'status-pill--warning': state === 'error' || state === 'pending' }"
    role="status" aria-live="polite" aria-atomic="true" :title="description">
    <CircleCheck v-if="state === 'saved'" :size="16" aria-hidden="true" />
    <LoaderCircle v-else-if="state === 'saving'" class="save-spinner" :size="16" aria-hidden="true" />
    <CircleAlert v-else :size="16" aria-hidden="true" />
    <span>{{ label }}</span>
  </span>
</template>

<style scoped>
.workspace-save-status { flex-shrink: 0; min-width: 92px; justify-content: center; }
.save-spinner { animation: save-spin 1.2s linear infinite; }
@keyframes save-spin { to { transform: rotate(360deg); } }
@media (prefers-reduced-motion: reduce) { .save-spinner { animation: none; } }
</style>
