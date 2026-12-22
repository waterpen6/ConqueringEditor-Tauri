<script setup lang="ts">
import { AlertTriangle, LoaderCircle, RotateCcw } from "@lucide/vue";
import { nextTick, onBeforeUnmount, watch } from "vue";
import { useModuleSurface } from "../composables/use-module-surface";
import { useMapLoadingCancellation } from "../composables/use-map-loading-cancellation";
import {
  MAP_LOADING_OVERLAY_TASK
} from "../features/map-loading";
import { useLoadingOverlayStore } from "../stores/loading-overlay";
import { useLocaleStore } from "../stores/locale";
import { useShellStore } from "../stores/shell";

const shell = useShellStore();
const locale = useLocaleStore();
const loadingOverlay = useLoadingOverlayStore();
const { cancelMapLoadingToParent } = useMapLoadingCancellation();
const { componentKey, retainedComponentNames, loadedComponent, loadError, loading, missing, retry } =
  useModuleSurface("workspace");
let mapModuleLoadingTaskId: string | null = null;
let mapLoadingTransition = 0;

watch(
  [() => shell.activeModuleId, loading],
  ([moduleId, moduleLoading]) => {
    const transition = ++mapLoadingTransition;
    if (moduleId === "map" && moduleLoading) {
      if (!mapModuleLoadingTaskId) {
        mapModuleLoadingTaskId = loadingOverlay.begin({
          ...MAP_LOADING_OVERLAY_TASK,
          onCancel: cancelMapLoadingToParent
        });
      }
      return;
    }
    if (!mapModuleLoadingTaskId) return;
    void nextTick(() => {
      if (transition === mapLoadingTransition) endMapModuleLoading();
    });
  },
  { immediate: true, flush: "sync" }
);

onBeforeUnmount(endMapModuleLoading);

function endMapModuleLoading(): void {
  if (!mapModuleLoadingTaskId) return;
  loadingOverlay.end(mapModuleLoadingTaskId);
  mapModuleLoadingTaskId = null;
}

function activeModuleLabel(): string {
  const module = shell.activeModule;
  if (!module) return locale.t("module.workspace.fallback");
  return module.labelKey ? locale.t(module.labelKey, {}, module.label) : module.label;
}

function activeModuleLoadingLabel(): string {
  if (shell.activeModuleId === "events") {
    return locale.t("events.workspace.loading.title", {}, "正在加载事件资源");
  }
  return locale.t("module.load.loading", { module: activeModuleLabel() });
}
</script>

<template>
  <div class="module-host" :aria-busy="loading">
    <KeepAlive :max="1">
      <component
        :is="loadedComponent"
        v-if="loadedComponent && shell.activeModuleId === 'map'"
        :key="componentKey"
        v-bind="shell.activeModule?.workspaceProps ?? {}"
      />
    </KeepAlive>

    <KeepAlive :include="retainedComponentNames">
      <component
        :is="loadedComponent"
        v-if="loadedComponent && shell.activeModuleId !== 'map'"
        :key="componentKey"
        v-bind="shell.activeModule?.workspaceProps ?? {}"
      />
    </KeepAlive>

    <div
      v-if="!loadedComponent && (loadError || missing)"
      class="module-load-state solid-surface"
      role="alert"
    >
      <AlertTriangle :size="22" aria-hidden="true" />
      <div>
        <strong>{{ locale.t("module.load.failed") }}</strong>
        <span>{{ loadError || locale.t("module.load.unavailable", { module: shell.activeModuleId || "<empty>" }) }}</span>
      </div>
      <button class="button button--quiet" type="button" @click="retry">
        <RotateCcw :size="17" aria-hidden="true" />{{ locale.t("module.load.retry") }}
      </button>
    </div>

    <div
      v-else-if="!loadedComponent"
      class="module-load-state solid-surface"
      role="status"
      aria-live="polite"
    >
      <LoaderCircle class="operation-spinner" :size="22" aria-hidden="true" />
      <span>{{ activeModuleLoadingLabel() }}</span>
    </div>
  </div>
</template>
