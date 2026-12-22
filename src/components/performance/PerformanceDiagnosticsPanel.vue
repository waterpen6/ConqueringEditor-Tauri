<script setup lang="ts">
import {
  Activity,
  Cpu,
  Gauge,
  HardDrive,
  FolderOpen,
  Trash2,
  MemoryStick
} from "@lucide/vue";
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import { useLocaleStore } from "../../stores/locale";
import { usePerformanceTelemetryStore } from "../../stores/performance-telemetry";
import { useShellStore } from "../../stores/shell";
import { useSystemResourcesStore } from "../../stores/system-resources";
import { useWorkspaceStore } from "../../stores/workspace";
import ResourceModeControl from "./ResourceModeControl.vue";
import EditorStorageCard from "./EditorStorageCard.vue";
import ConfirmDialog from "../ui/ConfirmDialog.vue";
import { cleanProjectCaches, isTauriRuntime, revealNativePath } from "../../services/tauri-client";
import { releaseManagedImagePreviewCache } from "../../composables/use-managed-image-preview";
import { workspaceLeaveGuardRegistry } from "../../workspace-leave-guards";

const props = withDefaults(defineProps<{
  idPrefix?: string;
}>(), {
  idPrefix: "performance-panel"
});
const telemetry = usePerformanceTelemetryStore();
const shell = useShellStore();
const systemResources = useSystemResourcesStore();
const workspace = useWorkspaceStore();
const locale = useLocaleStore();
const cleanupConfirmOpen = ref(false);
const cleanupBusy = ref(false);
const cleanupScanning = ref(false);
const cleanupGroups = ref<{ id: string; directory: string; bytes: number }[]>([]);
const selectedCleanupGroups = ref<string[]>([]);
const cleanupRoot = ref("");
const cleanupError = ref("");
const directoryMessage = ref("");

async function openCleanup(): Promise<void> {
  if (!workspace.summary || cleanupBusy.value || cleanupScanning.value) return;
  cleanupRoot.value = workspace.summary.rootPath;
  cleanupConfirmOpen.value = true;
  cleanupScanning.value = true;
  cleanupError.value = "";
  directoryMessage.value = "";
  cleanupGroups.value = [];
  selectedCleanupGroups.value = [];
  try {
    const { value } = await cleanProjectCaches(workspace.summary.revision, [], true);
    if (workspace.summary?.rootPath !== cleanupRoot.value) throw new Error("当前工程已变更，请重新打开清理窗口。");
    cleanupGroups.value = value.groups;
    selectedCleanupGroups.value = value.groups.filter(group => group.bytes > 0).map(group => group.id);
  } catch (error) {
    cleanupError.value = error instanceof Error ? error.message : "无法扫描清理目录，请重试。";
  } finally {
    cleanupScanning.value = false;
  }
}

async function openProjectDirectory(): Promise<void> {
  const path = workspace.summary?.rootPath;
  if (!path) return;
  try {
    await revealNativePath(path);
  } catch (error) {
    directoryMessage.value = error instanceof Error ? error.message : "无法打开工程目录。";
  }
}

async function cleanCaches(): Promise<void> {
  if (!workspace.summary || workspace.busyAction || workspace.backgroundOperationActive || cleanupBusy.value || cleanupScanning.value || !selectedCleanupGroups.value.length) return;
  const rootPath = workspace.summary.rootPath;
  if (rootPath !== cleanupRoot.value) { cleanupError.value = "当前工程已变更，请重新打开清理窗口。"; return; }
  cleanupBusy.value = true;
  cleanupError.value = "";
  try {
    if (!await workspaceLeaveGuardRegistry.saveBlocking()) return;
    if (!await workspace.saveCheckpoint()) throw new Error(workspace.checkpointError || "全局保存失败，已停止清理。");
    if (workspace.summary?.rootPath !== rootPath || workspace.busyAction || workspace.backgroundOperationActive) {
      throw new Error("工程或后台任务状态已变化，已停止清理。");
    }
    workspace.busyAction = "clean-project-caches";
    const { value } = await cleanProjectCaches(workspace.summary.revision, [...selectedCleanupGroups.value]);
    if (selectedCleanupGroups.value.includes("map")) releaseManagedImagePreviewCache();
    directoryMessage.value = "";
    if (value.warnings.length) {
      cleanupError.value = "部分目录未能清理，相关文件已保留。请关闭占用程序后重新扫描。";
    } else {
      cleanupConfirmOpen.value = false;
    }
    await systemResources.refresh(workspace.summary?.rootPath ?? "");
  } catch (error) {
    cleanupError.value = error instanceof Error ? error.message
      : (error && typeof error === "object" && "message" in error ? String(error.message) : "工程缓存清理失败。");
  } finally {
    cleanupBusy.value = false;
    if (workspace.busyAction === "clean-project-caches") workspace.busyAction = null;
  }
}

const currentWindow = computed(() => telemetry.latestWindow);
const resourceSnapshot = computed(() => systemResources.snapshot);
const runtimeStatusLabel = computed(() => {
  if (!telemetry.supported) return locale.t("performance.runtime.unsupported");
  if (!telemetry.monitoring) return locale.t("performance.runtime.stopped");
  if (shell.autoReduceTransparency) return locale.t("performance.runtime.reduced");
  return locale.t("performance.runtime.monitoring");
});
const runtimeErrorLabel = computed(() => telemetry.runtimeError
  ? locale.t(telemetry.runtimeError, {}, telemetry.runtimeError)
  : "");

function metric(value: number | undefined, maximumFractionDigits = 1): string {
  if (value === undefined || !Number.isFinite(value)) return locale.t("performance.value.none");
  return new Intl.NumberFormat(locale.locale, {
    minimumFractionDigits: 0,
    maximumFractionDigits
  }).format(value);
}

function bytesLabel(value: number | null | undefined): string {
  if (value === null || value === undefined || !Number.isFinite(value) || value < 0) {
    return locale.t("performance.value.none");
  }
  const units = ["B", "KB", "MB", "GB", "TB"];
  let scaled = value;
  let unitIndex = 0;
  while (scaled >= 1024 && unitIndex < units.length - 1) {
    scaled /= 1024;
    unitIndex += 1;
  }
  return `${metric(scaled, scaled >= 100 || unitIndex === 0 ? 0 : 1)} ${units[unitIndex]}`;
}

function ratio(value: number | undefined, total: number | undefined): number {
  if (value === undefined || total === undefined || total <= 0) return 0;
  return Math.min(100, Math.max(0, value / total * 100));
}

onBeforeUnmount(() => {
  telemetry.releaseMonitoring();
});

onMounted(() => {
  telemetry.cancelCapture();
  telemetry.requestMonitoring();
  void systemResources.refresh(workspace.summary?.rootPath ?? "");
});
</script>

<template>
  <div class="performance-diagnostics-panel">
    <section class="performance-section" :aria-labelledby="`${props.idPrefix}-runtime-title`">
      <div class="performance-section-heading">
        <Activity :size="20" aria-hidden="true" />
        <div>
          <h3 :id="`${props.idPrefix}-runtime-title`">{{ locale.t("performance.runtime.title") }}</h3>
        </div>
      </div>

      <div class="performance-runtime-summary" role="status" aria-live="polite">
        <span
          class="performance-state-mark"
          :class="{ 'is-reduced': shell.autoReduceTransparency, 'is-unavailable': !telemetry.supported }"
          aria-hidden="true"
        />
        <div>
          <strong>{{ runtimeStatusLabel }}</strong>
          <span v-if="telemetry.runtimeError" class="performance-runtime-error">
            {{ runtimeErrorLabel }}
          </span>
          <span v-else>{{ locale.t("performance.runtime.window-size", { count: currentWindow?.sampleCount ?? 0 }) }}</span>
        </div>
      </div>
    </section>

    <section class="performance-section" :aria-labelledby="`${props.idPrefix}-resources-title`">
      <div class="performance-section-heading">
        <Cpu :size="20" aria-hidden="true" />
        <div>
          <h3 :id="`${props.idPrefix}-resources-title`">{{ locale.t("performance.resources.title") }}</h3>
        </div>
      </div>

      <div class="performance-resource-grid" role="status" aria-live="polite">
        <template v-if="resourceSnapshot">
        <article class="performance-resource-card performance-resource-card--cpu">
          <header><Cpu :size="17" aria-hidden="true" />{{ locale.t("performance.resources.cpu") }}</header>
          <strong>{{ metric(resourceSnapshot.processCpuPercent) }}%</strong>
          <progress :value="resourceSnapshot.processCpuPercent" max="100" />
        </article>
        <article class="performance-resource-card performance-resource-card--memory">
          <header><MemoryStick :size="17" aria-hidden="true" />{{ locale.t("performance.resources.memory") }}</header>
          <strong>{{ bytesLabel(resourceSnapshot.processPhysicalMemoryBytes) }}</strong>
          <span>{{ locale.t("performance.resources.system-used", {
            used: bytesLabel(resourceSnapshot.systemMemoryUsedBytes),
            total: bytesLabel(resourceSnapshot.systemMemoryTotalBytes)
          }) }}</span>
          <progress
            :value="ratio(resourceSnapshot.systemMemoryUsedBytes, resourceSnapshot.systemMemoryTotalBytes)"
            max="100"
          />
        </article>
        <article class="performance-resource-card performance-resource-card--disk">
          <header><HardDrive :size="17" aria-hidden="true" />{{ locale.t("performance.resources.disk") }}</header>
          <strong>{{ bytesLabel(resourceSnapshot.projectDirectoryPhysicalBytes) }}</strong>
          <button class="button button--quiet" type="button" :disabled="!workspace.summary || !isTauriRuntime()" :title="workspace.summary?.rootPath" @click="openProjectDirectory">
            <FolderOpen :size="16" aria-hidden="true" />打开工程目录
          </button>
          <button class="button button--quiet" type="button" :disabled="!workspace.summary || !!workspace.busyAction || workspace.backgroundOperationActive || cleanupBusy || cleanupScanning || !isTauriRuntime()" @click="openCleanup">
            <Trash2 :size="16" aria-hidden="true" />一键工程瘦身
          </button>
        </article>
        </template>
        <EditorStorageCard />
      </div>
      <div v-if="!resourceSnapshot" class="performance-runtime-summary" role="status" aria-live="polite">
        <span class="performance-state-mark is-unavailable" aria-hidden="true" />
        <div>
          <strong>{{ locale.t(systemResources.status === "error"
            ? "performance.resources.unavailable"
            : "performance.resources.collecting") }}</strong>
          <span v-if="systemResources.error" class="performance-runtime-error">{{ systemResources.error }}</span>
        </div>
      </div>
      <p v-if="directoryMessage" role="status" aria-live="polite">{{ directoryMessage }}</p>
    </section>

    <ConfirmDialog
      v-if="cleanupConfirmOpen"
      title="工程瘦身"
      description="请选择需要清理的目录。容量为预计可释放空间。"
      confirm-label="清理所选目录"
      :busy="cleanupBusy || cleanupScanning"
      :confirm-disabled="!selectedCleanupGroups.length || !!cleanupError"
      :danger="true"
      :z-index="4500"
      @confirm="cleanCaches"
      @close="!cleanupBusy && !cleanupScanning && (cleanupConfirmOpen = false)"
    >
      <div class="cleanup-directory-list">
        <p v-if="cleanupScanning" role="status">正在扫描目录…</p>
        <label v-for="group in cleanupGroups" :key="group.id" class="cleanup-directory-row">
          <input v-model="selectedCleanupGroups" type="checkbox" :value="group.id" :disabled="cleanupBusy || group.bytes === 0" />
          <span>{{ group.directory }}</span>
          <strong>{{ metric(group.bytes / 1048576, 2) }} MB</strong>
        </label>
        <p v-if="cleanupError" role="alert" class="performance-runtime-error">{{ cleanupError }}</p>
      </div>
    </ConfirmDialog>
    <ResourceModeControl :id-prefix="`${props.idPrefix}-resources`" />

    <section class="performance-section" :aria-labelledby="`${props.idPrefix}-current-title`">
      <div class="performance-section-heading">
        <Gauge :size="20" aria-hidden="true" />
        <div>
          <h3 :id="`${props.idPrefix}-current-title`">{{ locale.t("performance.current.title") }}</h3>
        </div>
      </div>

      <dl class="performance-metric-grid">
        <div>
          <dt>{{ locale.t("performance.metric.p95") }}</dt>
          <dd>{{ metric(currentWindow?.p95Ms) }} ms</dd>
        </div>
        <div>
          <dt>{{ locale.t("performance.metric.average") }}</dt>
          <dd>{{ metric(currentWindow?.averageMs) }} ms</dd>
        </div>
        <div>
          <dt>{{ locale.t("performance.metric.maximum") }}</dt>
          <dd>{{ metric(currentWindow?.maximumMs) }} ms</dd>
        </div>
        <div>
          <dt>{{ locale.t("performance.metric.over-budget") }}</dt>
          <dd>{{ currentWindow?.framesOverBudget ?? 0 }}</dd>
        </div>
      </dl>
    </section>

  </div>
</template>

<style scoped>
.cleanup-directory-list {
  display: grid;
  max-height: min(52vh, 420px);
  overflow-y: auto;
}
.cleanup-directory-row {
  display: grid;
  grid-template-columns: 16px minmax(0, 1fr) auto;
  align-items: center;
  gap: 10px;
  padding: 12px 0;
  border-bottom: 1px solid var(--border-subtle);
  font-size: 0.8125rem;
}
.cleanup-directory-row input { width: 16px; height: 16px; margin: 0; }
.cleanup-directory-row span { overflow-wrap: anywhere; }
.cleanup-directory-row strong { white-space: nowrap; font-variant-numeric: tabular-nums; }
</style>
