<script setup lang="ts">
import { AlertTriangle, LoaderCircle, RotateCcw } from "@lucide/vue";
import { useModuleSurface } from "../composables/use-module-surface";
import { useLocaleStore } from "../stores/locale";
import { useShellStore } from "../stores/shell";

const shell = useShellStore();
const locale = useLocaleStore();
const { componentKey, retainedComponentNames, loadedComponent, loadError, loading, missing, retry } =
  useModuleSurface("inspector");
</script>

<template>
  <KeepAlive :include="retainedComponentNames">
    <component :is="loadedComponent" v-if="loadedComponent" :key="componentKey" />
  </KeepAlive>
  <aside
    v-if="!loadedComponent"
    class="inspector-dock glass-panel"
    :aria-label="locale.t('app.inspector.label')"
    :aria-busy="loading"
  >
    <div v-if="loadError || missing" class="inspector-load-state" role="alert">
      <AlertTriangle :size="20" aria-hidden="true" />
      <span>{{ loadError || locale.t("module.load.unavailable", { module: shell.activeModuleId || "<empty>" }) }}</span>
      <button class="button button--quiet" type="button" @click="retry">
        <RotateCcw :size="17" aria-hidden="true" />{{ locale.t("module.load.retry") }}
      </button>
    </div>
    <div v-else class="inspector-load-state" role="status">
      <LoaderCircle class="operation-spinner" :size="20" aria-hidden="true" />
      <span>{{ locale.t("module.inspector.loading") }}</span>
    </div>
  </aside>
</template>
