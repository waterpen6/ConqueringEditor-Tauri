<script setup lang="ts">
import { AlertTriangle, LoaderCircle, RotateCcw } from "@lucide/vue";
import { markRaw, onBeforeUnmount, ref, shallowRef, watch, type Component } from "vue";
import type { ShellSurfaceLoader } from "../shell-contributions";
import { useLocaleStore } from "../stores/locale";

const props = withDefaults(defineProps<{
  loader: ShellSurfaceLoader;
  label: string;
  componentProps?: Readonly<Record<string, unknown>>;
  compact?: boolean;
  headless?: boolean;
}>(), {
  componentProps: () => ({}),
  compact: false,
  headless: false
});

const locale = useLocaleStore();
const loadedComponent = shallowRef<Component | null>(null);
const loadError = ref("");
const loading = ref(false);
const retryRevision = ref(0);
let requestRevision = 0;

watch(
  [() => props.loader, retryRevision],
  async () => {
    const requestId = ++requestRevision;
    loading.value = true;
    loadError.value = "";
    try {
      const component = await props.loader();
      if (requestId !== requestRevision) return;
      loadedComponent.value = markRaw(component);
    } catch (error) {
      if (requestId !== requestRevision) return;
      loadedComponent.value = null;
      loadError.value = error instanceof Error ? error.message : String(error);
    } finally {
      if (requestId === requestRevision) loading.value = false;
    }
  },
  { immediate: true }
);

onBeforeUnmount(() => {
  requestRevision += 1;
});

function retry(): void {
  retryRevision.value += 1;
}
</script>

<template>
  <component
    :is="loadedComponent"
    v-if="loadedComponent"
    v-bind="componentProps"
  />
  <span
    v-else-if="headless && loadError"
    class="global-error"
    role="alert"
  >
    {{ label }}: {{ loadError }}
  </span>
  <span v-else-if="headless" class="visually-hidden" aria-hidden="true" />
  <span
    v-else-if="compact && loadError"
    class="shell-surface-error shell-surface-error--compact"
    role="alert"
    :title="loadError"
  >
    <AlertTriangle :size="15" aria-hidden="true" />
    <span class="visually-hidden">{{ label }}: {{ loadError }}</span>
  </span>
  <span
    v-else-if="compact"
    class="shell-surface-loading shell-surface-loading--compact"
    role="status"
    :aria-label="locale.t('module.load.loading', { module: label })"
  >
    <LoaderCircle class="operation-spinner" :size="14" aria-hidden="true" />
  </span>
  <div v-else-if="loadError" class="module-load-state solid-surface" role="alert">
    <AlertTriangle :size="22" aria-hidden="true" />
    <div>
      <strong>{{ locale.t("module.load.failed") }}</strong>
      <span>{{ loadError }}</span>
    </div>
    <button class="button button--quiet" type="button" @click="retry">
      <RotateCcw :size="17" aria-hidden="true" />{{ locale.t("module.load.retry") }}
    </button>
  </div>
  <div v-else class="module-load-state solid-surface" role="status" aria-live="polite">
    <LoaderCircle class="operation-spinner" :size="22" aria-hidden="true" />
    <span>{{ locale.t("module.load.loading", { module: label }) }}</span>
  </div>
</template>
