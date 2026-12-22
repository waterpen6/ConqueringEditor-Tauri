<script setup lang="ts">
import { AlertTriangle, LoaderCircle, RotateCcw } from "@lucide/vue";
import { computed, markRaw, onBeforeUnmount, ref, shallowRef, watch, type Component } from "vue";
import { interfacePanelRegistry } from "../../interface-panels";
import { useBlockingLoadingOverlay } from "../../composables/use-blocking-loading-overlay";
import { useLocaleStore } from "../../stores/locale";

const props = defineProps<{ panelId: string }>();
const emit = defineEmits<{ error: [message: string] }>();
const locale = useLocaleStore();
const loadedComponent = shallowRef<Component | null>(null);
const loadError = ref("");
const loading = ref(false);
const retryRevision = ref(0);
const componentRevision = ref(0);
let requestRevision = 0;
useBlockingLoadingOverlay(loading);

const panel = computed(() => {
  void interfacePanelRegistry.revision.value;
  return interfacePanelRegistry.get(props.panelId);
});
const generation = computed(() => {
  void interfacePanelRegistry.revision.value;
  return interfacePanelRegistry.getGeneration(props.panelId);
});

watch(
  [panel, generation, retryRevision],
  async ([candidate]) => {
    const requestId = ++requestRevision;
    loadedComponent.value = null;
    loadError.value = "";
    loading.value = Boolean(candidate);
    if (!candidate) return;
    const expectedGeneration = interfacePanelRegistry.getGeneration(candidate.id);
    try {
      const component = await candidate.component();
      if (!isCurrent(requestId, candidate.id, expectedGeneration)) return;
      loadedComponent.value = markRaw(component);
      componentRevision.value += 1;
    } catch (error) {
      if (!isCurrent(requestId, candidate.id, expectedGeneration)) return;
      loadError.value = error instanceof Error ? error.message : String(error);
    } finally {
      if (isCurrent(requestId, candidate.id, expectedGeneration)) loading.value = false;
    }
  },
  { immediate: true }
);

onBeforeUnmount(() => {
  requestRevision += 1;
});

function panelLabel(): string {
  const current = panel.value;
  if (!current) return props.panelId;
  return current.labelKey ? locale.t(current.labelKey, {}, current.label) : current.label;
}

function retry(): void {
  retryRevision.value += 1;
}

function forwardError(message: unknown): void {
  emit("error", typeof message === "string" ? message : String(message ?? ""));
}

function isCurrent(requestId: number, id: string, expectedGeneration: symbol | undefined): boolean {
  return requestRevision === requestId
    && props.panelId === id
    && interfacePanelRegistry.getGeneration(id) === expectedGeneration;
}
</script>

<template>
  <component
    :is="loadedComponent"
    v-if="loadedComponent"
    :key="componentRevision"
    v-bind="panel?.componentProps ?? {}"
    @error="forwardError"
  />

  <section
    v-else-if="loadError"
    class="interface-resource-pane interface-panel-load-state"
    role="alert"
  >
    <AlertTriangle :size="24" aria-hidden="true" />
    <strong>{{ locale.t("interface.workspace.panel.load-failed", { panel: panelLabel() }) }}</strong>
    <span>{{ loadError }}</span>
    <button class="button button--quiet" type="button" @click="retry">
      <RotateCcw :size="17" aria-hidden="true" />
      {{ locale.t("interface.workspace.panel.retry") }}
    </button>
  </section>

  <section
    v-else
    class="interface-resource-pane interface-panel-load-state"
    role="status"
    aria-live="polite"
    :aria-busy="loading"
  >
    <LoaderCircle v-if="loading" class="operation-spinner" :size="24" aria-hidden="true" />
    <span>
      {{
        loading
          ? locale.t("interface.workspace.panel.loading", { panel: panelLabel() })
          : locale.t("interface.workspace.panel.unavailable", { panel: panelLabel() })
      }}
    </span>
  </section>
</template>
