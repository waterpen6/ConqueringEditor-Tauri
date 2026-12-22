<script setup lang="ts">
import {
  Download,
  FileText,
  FolderOpen,
  RefreshCw,
  Search,
  Trash2,
  TriangleAlert
} from "@lucide/vue";
import { computed, onMounted, ref } from "vue";
import {
  appLogger,
  type AppLogLevel,
  type AppLogOverview,
  type AppLogRecord
} from "../../services/app-logger";
import { selectExportFile } from "../../services/native-dialog";
import { isTauriRuntime, revealNativePath } from "../../services/tauri-client";
import { useLocaleStore } from "../../stores/locale";
import LogClearDialog from "./LogClearDialog.vue";

type LogLevelFilter = "ALL" | AppLogLevel;

const locale = useLocaleStore();
const nativeRuntime = isTauriRuntime();
const overview = ref<AppLogOverview | null>(null);
const loading = ref(false);
const actionBusy = ref<"export" | "clear" | "folder" | null>(null);
const levelFilter = ref<LogLevelFilter>("ALL");
const searchQuery = ref("");
const feedback = ref("");
const errorMessage = ref("");
const clearDialogOpen = ref(false);
const clearError = ref("");
const exportHours = ref(24);
const exportRanges = [1, 6, 12, 24, 360, 720];
const levelOptions: readonly LogLevelFilter[] = ["ALL", "DEBUG", "INFO", "WARN", "ERROR"];

const filteredEntries = computed(() => {
  const query = searchQuery.value.trim().toLocaleLowerCase(locale.locale);
  return (overview.value?.entries ?? []).filter((entry) => {
    if (levelFilter.value !== "ALL" && entry.level !== levelFilter.value) return false;
    if (!query) return true;
    const details = printableDetails(entry);
    return [entry.timestamp, entry.level, entry.module, entry.message, entry.thread, entry.fileName, entry.stack, details]
      .some((value) => value.toLocaleLowerCase(locale.locale).includes(query));
  });
});

function errorText(error: unknown): string {
  if (error && typeof error === "object" && "message" in error) {
    return String((error as { message: unknown }).message);
  }
  return String(error);
}

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  const units = ["KiB", "MiB", "GiB"];
  let value = bytes / 1024;
  let unit = units[0]!;
  for (let index = 1; index < units.length && value >= 1024; index += 1) {
    value /= 1024;
    unit = units[index]!;
  }
  return `${new Intl.NumberFormat(locale.locale, { maximumFractionDigits: 1 }).format(value)} ${unit}`;
}

function formatTimestamp(entry: AppLogRecord): string {
  const parsed = Date.parse(entry.timestamp);
  const timestamp = Number.isNaN(parsed) ? entry.receivedAtUnixMs : parsed;
  if (!timestamp) return entry.timestamp || "-";
  return new Intl.DateTimeFormat(locale.locale, {
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
    hour12: false
  }).format(timestamp);
}

function printableDetails(entry: AppLogRecord): string {
  if (entry.details === null || entry.details === undefined) return "";
  if (typeof entry.details === "object" && Object.keys(entry.details as object).length === 0) return "";
  try {
    return JSON.stringify(entry.details, null, 2);
  } catch {
    return String(entry.details);
  }
}

function hasDetails(entry: AppLogRecord): boolean {
  return Boolean(printableDetails(entry) || entry.stack);
}

function levelLabel(level: LogLevelFilter): string {
  if (level === "ALL") return locale.t("settings.logs.level.all", {}, "全部");
  return locale.t(`settings.logging.level.${level.toLowerCase()}`, {}, level);
}

async function refreshLogs(): Promise<void> {
  if (!nativeRuntime || loading.value || actionBusy.value) return;
  loading.value = true;
  feedback.value = "";
  errorMessage.value = "";
  try {
    await appLogger.flush(true);
    overview.value = await appLogger.list(500);
  } catch (error) {
    errorMessage.value = locale.t(
      "settings.logs.load-failed",
      { message: errorText(error) },
      `无法读取应用日志：${errorText(error)}`
    );
  } finally {
    loading.value = false;
  }
}

function exportFileName(hours: number): string {
  const date = new Date().toISOString().replaceAll(':', '-');
  return `conquering-editor-logs-${date}-${hours}h.jsonl`;
}

async function exportLogs(): Promise<void> {
  if (!nativeRuntime || loading.value || actionBusy.value) return;
  const hours = exportHours.value;
  const path = await selectExportFile(
    locale.t("settings.logs.export", {}, "导出日志"),
    exportFileName(hours),
    [{ name: "JSON Lines", extensions: ["jsonl"] }]
  );
  if (!path) return;
  actionBusy.value = "export";
  feedback.value = "";
  errorMessage.value = "";
  try {
    await appLogger.flush(true);
    const receipt = await appLogger.export(path, hours);
    feedback.value = locale.t(
      "settings.logs.exported",
      { count: receipt.entryCount, path: receipt.path },
      `已导出 ${receipt.entryCount} 条日志到 ${receipt.path}`
    );
    if (receipt.skippedEntries) feedback.value += locale.t('settings.logs.export-skipped', { count: receipt.skippedEntries }, `；跳过 ${receipt.skippedEntries} 条时间缺失或损坏的记录`);
    appLogger.audit("logging", "应用日志已导出", {
      hours,
      entryCount: receipt.entryCount,
      fileCount: receipt.fileCount,
      outputPath: receipt.path
    });
  } catch (error) {
    errorMessage.value = locale.t(
      "settings.logs.export-failed",
      { message: errorText(error) },
      `无法导出应用日志：${errorText(error)}`
    );
  } finally {
    actionBusy.value = null;
  }
}

async function openLogDirectory(): Promise<void> {
  if (!nativeRuntime || loading.value || actionBusy.value) return;
  actionBusy.value = "folder";
  feedback.value = "";
  errorMessage.value = "";
  try {
    const status = await appLogger.getStatus();
    await revealNativePath(status.directoryPath);
  } catch (error) {
    errorMessage.value = locale.t(
      "settings.logging.directory-failed",
      { message: errorText(error) },
      `无法打开日志目录：${errorText(error)}`
    );
  } finally {
    actionBusy.value = null;
  }
}

async function clearLogs(): Promise<void> {
  if (!nativeRuntime || actionBusy.value) return;
  actionBusy.value = "clear";
  clearError.value = "";
  feedback.value = "";
  try {
    await appLogger.flush(true);
    const receipt = await appLogger.clear();
    const discardedEntries = appLogger.discardPendingEntries();
    appLogger.audit("logging", "应用日志已由用户清理", {
      discardedEntries,
      removedBytes: receipt.removedBytes,
      removedFiles: receipt.removedFiles
    });
    await appLogger.flush(true);
    clearDialogOpen.value = false;
    const clearedFeedback = locale.t(
      "settings.logs.cleared",
      { count: receipt.removedFiles, size: formatBytes(receipt.removedBytes) },
      `已清理 ${receipt.removedFiles} 个日志文件，共 ${formatBytes(receipt.removedBytes)}。`
    );
    actionBusy.value = null;
    await refreshLogs();
    feedback.value = clearedFeedback;
  } catch (error) {
    clearError.value = locale.t(
      "settings.logs.clear-failed",
      { message: errorText(error) },
      `无法清理应用日志：${errorText(error)}`
    );
  } finally {
    if (actionBusy.value === "clear") actionBusy.value = null;
  }
}

onMounted(() => {
  if (nativeRuntime) void refreshLogs();
});
</script>

<template>
  <div class="log-viewer">
    <header class="log-viewer-header">
      <div>
        <p class="eyebrow">{{ locale.t("settings.logs.eyebrow", {}, "诊断") }}</p>
        <h2>{{ locale.t("settings.logs.title", {}, "应用日志") }}</h2>
        <p>{{ locale.t("settings.logs.description", {}, "查看经过脱敏处理的前后端运行记录，并导出或清理本机轮转日志。") }}</p>
      </div>
      <div class="log-viewer-actions">
        <button
          class="settings-icon-button"
          type="button"
          data-tooltip-disabled="true"
          :disabled="loading || Boolean(actionBusy) || !nativeRuntime"
          :aria-label="locale.t('settings.logs.refresh', {}, '刷新日志')"
          @click="refreshLogs"
        >
          <RefreshCw :size="18" :class="{ 'is-spinning': loading }" aria-hidden="true" />
        </button>
        <button
          class="button button--quiet"
          type="button"
          :disabled="loading || Boolean(actionBusy) || !nativeRuntime"
          @click="openLogDirectory"
        >
          <FolderOpen :size="17" aria-hidden="true" />
          {{ locale.t("settings.logging.open-directory") }}
        </button>
        <label class="log-export-range" :title="locale.t('settings.logs.export-range-help')">
          <span>{{ locale.t('settings.logs.export-range') }}</span>
          <select v-model.number="exportHours" :disabled="Boolean(actionBusy)">
            <option v-for="hours in exportRanges" :key="hours" :value="hours">{{ locale.t(hours <= 24 ? 'settings.logs.range-hours' : 'settings.logs.range-days', { count: hours <= 24 ? hours : hours / 24 }) }}</option>
          </select>
        </label>
        <button class="button button--quiet" type="button" :disabled="loading || Boolean(actionBusy) || !nativeRuntime" @click="exportLogs">
          <Download :size="17" aria-hidden="true" />
          {{ locale.t("settings.logs.export", {}, "导出日志") }}
        </button>
        <button
          class="button button--danger"
          type="button"
          :disabled="loading || Boolean(actionBusy) || !nativeRuntime"
          @click="clearDialogOpen = true; clearError = ''"
        >
          <Trash2 :size="17" aria-hidden="true" />
          {{ locale.t("settings.logs.clear", {}, "清理日志") }}
        </button>
      </div>
    </header>

    <div class="log-viewer-toolbar">
      <label class="log-search">
        <Search :size="17" aria-hidden="true" />
        <span class="visually-hidden">{{ locale.t("settings.logs.search", {}, "搜索日志") }}</span>
        <input
          v-model="searchQuery"
          type="search"
          :placeholder="locale.t('settings.logs.search-placeholder', {}, '搜索消息、模块或详细信息')"
        />
      </label>
      <div class="log-level-filter" role="group" :aria-label="locale.t('settings.logging.level')">
        <button
          v-for="level in levelOptions"
          :key="level"
          type="button"
          :class="{ 'is-active': levelFilter === level }"
          :aria-pressed="levelFilter === level"
          @click="levelFilter = level"
        >
          {{ levelLabel(level) }}
        </button>
      </div>
    </div>

    <div class="log-viewer-summary" aria-live="polite">
      <span>{{ locale.t(
        "settings.logs.showing",
        { shown: filteredEntries.length, total: overview?.totalEntries ?? 0 },
        `显示 ${filteredEntries.length} / ${overview?.totalEntries ?? 0} 条`
      ) }}</span>
      <span>{{ overview?.fileCount ?? 0 }} {{ locale.t("settings.logs.files", {}, "个文件") }}</span>
      <span>{{ formatBytes(overview?.totalBytes ?? 0) }}</span>
      <span v-if="overview?.skippedEntries" class="log-viewer-skipped">
        <TriangleAlert :size="14" aria-hidden="true" />
        {{ locale.t(
          "settings.logs.skipped",
          { count: overview.skippedEntries },
          `${overview.skippedEntries} 条损坏记录已跳过`
        ) }}
      </span>
    </div>

    <div class="log-table" role="region" :aria-label="locale.t('settings.logs.title', {}, '应用日志')" tabindex="0">
      <div class="log-table-header" aria-hidden="true">
        <span>{{ locale.t("settings.logs.time", {}, "时间") }}</span>
        <span>{{ locale.t("settings.logs.level", {}, "级别") }}</span>
        <span>{{ locale.t("settings.logs.module", {}, "模块") }}</span>
        <span>{{ locale.t("settings.logs.message", {}, "消息") }}</span>
      </div>
      <details v-for="(entry, index) in filteredEntries" :key="`${entry.fileName}:${entry.receivedAtUnixMs}:${index}`" class="log-row">
        <summary>
          <time>{{ formatTimestamp(entry) }}</time>
          <span class="log-level" :class="`is-${entry.level.toLowerCase()}`">{{ entry.level }}</span>
          <code>{{ entry.module }}</code>
          <span class="log-message">{{ entry.message }}</span>
          <span v-if="hasDetails(entry)" class="log-detail-mark">+</span>
        </summary>
        <div class="log-row-details">
          <dl>
            <div><dt>{{ locale.t("settings.logs.thread", {}, "线程") }}</dt><dd>{{ entry.thread }}</dd></div>
            <div><dt>{{ locale.t("settings.logs.file", {}, "文件") }}</dt><dd>{{ entry.fileName }}</dd></div>
          </dl>
          <pre v-if="printableDetails(entry)">{{ printableDetails(entry) }}</pre>
          <pre v-if="entry.stack">{{ entry.stack }}</pre>
        </div>
      </details>
      <div v-if="!loading && filteredEntries.length === 0" class="log-viewer-empty">
        <FileText :size="25" aria-hidden="true" />
        <strong>{{ locale.t("settings.logs.empty", {}, "没有符合条件的日志") }}</strong>
        <span>{{ locale.t("settings.logs.empty-description", {}, "调整筛选条件，或在应用运行后刷新日志。") }}</span>
      </div>
    </div>

    <p v-if="!nativeRuntime" class="log-viewer-notice" role="status">
      {{ locale.t("settings.logging.preview-unavailable") }}
    </p>
    <p v-if="errorMessage" class="log-viewer-error" role="alert">{{ errorMessage }}</p>
    <p v-if="feedback" class="log-viewer-feedback" role="status">{{ feedback }}</p>

    <LogClearDialog
      v-if="clearDialogOpen"
      :busy="actionBusy === 'clear'"
      :error="clearError"
      @cancel="clearDialogOpen = false; clearError = ''"
      @confirm="clearLogs"
    />
  </div>
</template>

<style scoped>
.log-viewer {
  min-width: 0;
  min-height: 0;
  height: 100%;
  display: grid;
  grid-template-rows: auto auto auto minmax(220px, 1fr) auto;
  padding-top: 20px;
}

.log-viewer-header {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 24px;
  padding: 8px 0 20px;
  border-bottom: 1px solid var(--border-subtle);
}

.log-viewer-header h2 {
  margin-top: 4px;
  font-size: 1.25rem;
}

.log-viewer-header p:last-child {
  max-width: 680px;
  margin-top: 5px;
  color: var(--text-secondary);
  font-size: 0.75rem;
  line-height: 1.55;
}

.log-viewer-actions {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  justify-content: flex-end;
  gap: 8px;
}
.log-export-range { display: flex; align-items: center; gap: 8px; min-width: 0; color: var(--text-secondary); font-size: 0.7rem; }
.log-export-range select { min-height: 36px; padding: 6px 10px; border: 1px solid var(--border-subtle); border-radius: var(--radius-control); background: var(--surface-inset); color: var(--text-primary); font: inherit; }
.log-export-range select:focus-visible { outline: 2px solid var(--focus-ring, var(--accent)); outline-offset: 2px; }

.log-viewer-toolbar {
  display: grid;
  grid-template-columns: minmax(220px, 1fr) auto;
  align-items: center;
  gap: 14px;
  padding: 14px 0;
}

.log-search {
  min-width: 0;
  height: 42px;
  display: grid;
  grid-template-columns: auto minmax(0, 1fr);
  align-items: center;
  gap: 9px;
  padding: 0 12px;
  border: 1px solid var(--border-subtle);
  border-radius: var(--radius-control);
  background: var(--surface-inset);
  color: var(--text-muted);
}

.log-search:focus-within {
  border-color: var(--accent);
}

.log-search input {
  min-width: 0;
  height: 100%;
  border: 0;
  outline: 0;
  background: transparent;
  color: var(--text-primary);
}

.log-level-filter {
  display: flex;
  gap: 3px;
  padding: 3px;
  border: 0;
  border-radius: var(--radius-control);
  background: var(--surface-inset);
}

.log-level-filter button {
  min-height: 34px;
  padding: 0 11px;
  border: 0;
  border-radius: 6px;
  background: transparent;
  color: var(--text-secondary);
  font-size: 0.6875rem;
  box-shadow: none;
}

.log-level-filter button.is-active {
  background: var(--surface-solid);
  color: var(--accent-strong);
  box-shadow: none;
}

.log-viewer-summary {
  display: flex;
  align-items: center;
  gap: 14px;
  min-height: 34px;
  border-block: 1px solid var(--border-subtle);
  color: var(--text-muted);
  font-size: 0.6875rem;
}

.log-viewer-skipped {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  color: var(--warning);
}

.log-table {
  min-width: 0;
  min-height: 0;
  overflow: auto;
  outline: 0;
}

.log-table-header,
.log-row summary {
  min-width: 720px;
  display: grid;
  grid-template-columns: 112px 64px minmax(110px, 0.35fr) minmax(260px, 1fr) 20px;
  align-items: center;
  gap: 10px;
}

.log-table-header {
  position: sticky;
  top: 0;
  z-index: 1;
  min-height: 36px;
  border-bottom: 1px solid var(--border-strong);
  background: var(--surface-raised);
  color: var(--text-muted);
  font-size: 0.625rem;
  font-weight: 750;
}

.log-row {
  border-bottom: 1px solid var(--border-subtle);
}

.log-row summary {
  min-height: 46px;
  cursor: pointer;
  list-style: none;
  color: var(--text-secondary);
  font-size: 0.6875rem;
}

.log-row summary::-webkit-details-marker {
  display: none;
}

.log-row summary:hover {
  background: var(--surface-raised);
}

.log-row time,
.log-row code,
.log-message {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.log-level {
  width: max-content;
  min-width: 48px;
  padding: 3px 6px;
  border-radius: 4px;
  background: var(--surface-inset);
  color: var(--text-secondary);
  font-size: 0.625rem;
  font-weight: 800;
  text-align: center;
}

.log-level.is-warn { color: var(--warning); }
.log-level.is-error { color: var(--danger); }
.log-level.is-info { color: var(--accent-metal); }

.log-message {
  color: var(--text-primary);
}

.log-detail-mark {
  color: var(--text-muted);
  font-weight: 800;
}

.log-row[open] .log-detail-mark {
  transform: rotate(45deg);
}

.log-row-details {
  display: grid;
  gap: 10px;
  padding: 10px 20px 14px 250px;
  background: var(--surface-inset);
}

.log-row-details dl {
  display: flex;
  flex-wrap: wrap;
  gap: 18px;
  margin: 0;
}

.log-row-details dl > div {
  display: flex;
  gap: 6px;
}

.log-row-details dt { color: var(--text-muted); }
.log-row-details dd { margin: 0; color: var(--text-secondary); }

.log-row-details pre {
  max-height: 240px;
  margin: 0;
  overflow: auto;
  padding: 10px 12px;
  border: 1px solid var(--border-subtle);
  border-radius: 6px;
  background: var(--surface-solid);
  color: var(--text-secondary);
  font-family: var(--font-mono);
  font-size: 0.625rem;
  line-height: 1.55;
  white-space: pre-wrap;
  overflow-wrap: anywhere;
}

.log-viewer-empty {
  min-height: 220px;
  display: grid;
  place-items: center;
  align-content: center;
  gap: 7px;
  color: var(--text-muted);
  text-align: center;
}

.log-viewer-empty strong {
  color: var(--text-primary);
  font-size: 0.8125rem;
}

.log-viewer-empty span,
.log-viewer-error,
.log-viewer-feedback,
.log-viewer-notice {
  font-size: 0.75rem;
}

.log-viewer-error { color: var(--danger); }
.log-viewer-feedback { color: var(--success); }
.log-viewer-notice { color: var(--text-secondary); }

.is-spinning {
  animation: log-viewer-spin 700ms linear infinite;
}

@keyframes log-viewer-spin {
  to { transform: rotate(360deg); }
}

@media (max-width: 900px) {
  .log-viewer-header {
    flex-direction: column;
  }

  .log-viewer-actions {
    justify-content: flex-start;
  }

  .log-viewer-toolbar {
    grid-template-columns: minmax(0, 1fr);
  }

  .log-level-filter {
    overflow-x: auto;
  }
}
</style>
