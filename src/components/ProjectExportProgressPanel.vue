<script setup lang="ts">
import { CheckCircle2, CircleStop, FolderOpen, LoaderCircle, TriangleAlert, X } from "@lucide/vue";
import { computed } from "vue";
import { commandErrorMessage } from "../i18n/command-error";
import { normalizeNativePath } from "../services/native-path";
import { revealNativePath } from "../services/tauri-client";
import { useLocaleStore } from "../stores/locale";
import { useWorkspaceStore } from "../stores/workspace";

const workspace = useWorkspaceStore();
const locale = useLocaleStore();
const english = computed(() => locale.locale.startsWith("en"));
const operation = computed(() => workspace.projectExportOperation);
const title = computed(() => {
  switch (operation.value?.state) {
    case "succeeded": return english.value ? "Export succeeded" : "工程导出成功";
    case "failed": return english.value ? "Export failed" : "工程导出失败";
    case "canceled": return english.value ? "Export canceled" : "工程导出已取消";
    default: return english.value ? "Exporting project" : "正在导出工程";
  }
});
const message = computed(() => operation.value ? locale.localizeMessage(operation.value) : "");
const path = computed(() => operation.value?.state === "succeeded" && operation.value.outputPath
  ? normalizeNativePath(operation.value.outputPath) : "");
const percent = computed(() => {
  const current = operation.value;
  return current && current.total > 0 ? Math.min(100, Math.max(0, Math.round(current.completed / current.total * 100))) : 0;
});
const closeLabel = computed(() => workspace.projectExportActive
  ? (english.value ? "Continue in background" : "后台运行") : (english.value ? "Close" : "关闭"));
function close(): void { workspace.projectExportDialogOpen = false; }
async function openLocation(): Promise<void> {
  if (!path.value) return;
  try { await revealNativePath(path.value); }
  catch (error) { workspace.setGlobalError(commandErrorMessage(error)); }
}
</script>

<template>
  <div class="build-dialog-content project-export-progress">
    <header class="build-dialog-header">
      <div class="build-dialog-status-mark" :class="`is-${operation?.state ?? 'queued'}`" aria-hidden="true">
        <LoaderCircle v-if="workspace.projectExportActive" class="operation-spinner" :size="28" />
        <CheckCircle2 v-else-if="operation?.state === 'succeeded'" :size="28" />
        <CircleStop v-else-if="operation?.state === 'canceled'" :size="28" />
        <TriangleAlert v-else :size="28" />
      </div>
      <div class="build-dialog-heading">
        <h2 id="global-loading-title">{{ title }}</h2>
        <p id="global-loading-description">{{ message }}</p>
      </div>
      <button class="icon-button build-dialog-dismiss" type="button" :aria-label="closeLabel" @click="close">
        <X :size="19" aria-hidden="true" />
      </button>
    </header>
    <section v-if="workspace.projectExportActive" class="build-current-action">
      <div class="build-dialog-meter" role="progressbar" :aria-label="title"
        aria-valuemin="0" aria-valuemax="100" :aria-valuenow="percent">
        <span :style="{ width: `${percent}%` }" />
      </div>
      <div class="build-dialog-progress-caption"><span>{{ message }}</span><strong>{{ percent }}%</strong></div>
    </section>
    <section v-if="path" class="build-artifact-location">
      <FolderOpen :size="20" aria-hidden="true" />
      <div><span>{{ english ? "Exported project" : "导出文件" }}</span><code>{{ path }}</code></div>
      <button class="button button--quiet" type="button" @click="openLocation">
        <FolderOpen :size="17" aria-hidden="true" />{{ english ? "Open file location" : "打开所在文件夹" }}
      </button>
    </section>
    <span class="visually-hidden" role="status" aria-live="polite" aria-atomic="true">{{ title }}。{{ message }}</span>
    <footer class="build-dialog-actions">
      <button class="button button--quiet" type="button" @click="close">{{ closeLabel }}</button>
      <button v-if="workspace.projectExportActive && operation?.cancelable" class="button button--danger" type="button"
        :disabled="workspace.backgroundCancelPending" :aria-busy="workspace.backgroundCancelPending"
        @click="workspace.cancelBackgroundOperation">
        <CircleStop :size="17" aria-hidden="true" />{{ locale.t(workspace.backgroundCancelPending ? 'status.cancelling-operation' : 'status.cancel-operation') }}
      </button>
    </footer>
  </div>
</template>

<style scoped>
.project-export-progress .build-artifact-location code { user-select: text; overflow-wrap: anywhere; }
</style>
