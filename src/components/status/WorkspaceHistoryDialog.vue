<script setup lang="ts">
import {
  Check,
  ChevronLeft,
  ChevronRight,
  History,
  RefreshCw,
  RotateCcw,
  ShieldAlert,
  X
} from "@lucide/vue";
import { computed, onMounted, ref, watch } from "vue";
import { useDialogFocus } from "../../composables/use-dialog-focus";
import { useExclusiveBodyDialog } from "../../composables/use-exclusive-body-dialog";
import { getWorkspaceHistory } from "../../services/tauri-client";
import { useLocaleStore } from "../../stores/locale";
import { useWorkspaceStore } from "../../stores/workspace";
import type { WorkspaceHistoryEntry, WorkspaceHistorySnapshot } from "../../types/contracts";

const props = defineProps<{ persistenceWarning: string }>();
const emit = defineEmits<{ close: [] }>();

const locale = useLocaleStore();
const workspace = useWorkspaceStore();
const backdropRef = ref<HTMLElement | null>(null);
const dialogRef = ref<HTMLElement | null>(null);
const closeButtonRef = ref<HTMLButtonElement | null>(null);
const snapshot = ref<WorkspaceHistorySnapshot | null>(null);
const selectedStepsBack = ref<number | null>(null);
const loading = ref(false);
const rollbackBusy = ref(false);
const confirmationOpen = ref(false);
const errorMessage = ref("");
const successMessage = ref("");
const { trapFocus } = useDialogFocus(dialogRef, () => closeButtonRef.value);
const HISTORY_PAGE_SIZE = 8;
const currentPage = ref(1);

useExclusiveBodyDialog(backdropRef);

const historyEntries = computed(() => snapshot.value?.entries ?? []);
const pageCount = computed(() => Math.max(1, Math.ceil(historyEntries.value.length / HISTORY_PAGE_SIZE)));
const pagedEntries = computed(() => {
  const start = (currentPage.value - 1) * HISTORY_PAGE_SIZE;
  return historyEntries.value.slice(start, start + HISTORY_PAGE_SIZE);
});
const visiblePageNumbers = computed(() => {
  const visibleCount = Math.min(5, pageCount.value);
  const start = Math.min(
    Math.max(1, currentPage.value - Math.floor(visibleCount / 2)),
    pageCount.value - visibleCount + 1
  );
  return Array.from({ length: visibleCount }, (_, index) => start + index);
});
const selectedEntry = computed(() =>
  snapshot.value?.entries.find((entry) => entry.stepsBack === selectedStepsBack.value) ?? null
);

watch(pageCount, (count) => {
  currentPage.value = Math.min(currentPage.value, count);
});

function historyKind(entry: WorkspaceHistoryEntry): string {
  return typeof entry.descriptor.kind === "string" ? entry.descriptor.kind : "unknown";
}

function historyLabel(entry: WorkspaceHistoryEntry): string {
  const kind = historyKind(entry);
  if (kind.startsWith("map-")) {
    return locale.t("core-shell.history.kind.map", {}, "地图编辑");
  }
  if (kind.startsWith("scenario-area")) {
    return locale.t("core-shell.history.kind.area", {}, "地块编辑");
  }
  if (kind.includes("country")) {
    return locale.t("core-shell.history.kind.country", {}, "国家编辑");
  }
  if (kind.includes("army")) {
    return locale.t("core-shell.history.kind.army", {}, "部队编辑");
  }
  if (kind.includes("event")) {
    return locale.t("core-shell.history.kind.event", {}, "事件编辑");
  }
  if (kind.startsWith("scenario-")) {
    return locale.t("core-shell.history.kind.scenario", {}, "剧本编辑");
  }
  if (kind.includes("card") || kind.includes("battle")) {
    return locale.t("core-shell.history.kind.battle", {}, "战役资源编辑");
  }
  if (kind === "unloaded-history-entry") {
    return locale.t("core-shell.history.kind.restored", {}, "已恢复的历史编辑");
  }
  return locale.t("core-shell.history.kind.resource", {}, "工程资源编辑");
}

function historyDetail(entry: WorkspaceHistoryEntry): string {
  const descriptor = entry.descriptor;
  const scenarioId = typeof descriptor.scenarioId === "string" ? descriptor.scenarioId : "";
  const mapId = typeof descriptor.mapId === "number" ? descriptor.mapId : null;
  const areaId = typeof descriptor.areaId === "number" ? descriptor.areaId : null;
  const affectedAreaIds = Array.isArray(descriptor.affectedAreaIds)
    ? descriptor.affectedAreaIds.length
    : 0;
  if (scenarioId && areaId !== null) return `${scenarioId} · 地块 #${areaId}`;
  if (scenarioId && affectedAreaIds > 0) return `${scenarioId} · ${affectedAreaIds} 个地块`;
  if (scenarioId) return scenarioId;
  if (mapId !== null && areaId !== null) return `地图 #${mapId} · 地块 #${areaId}`;
  if (mapId !== null) return `地图 #${mapId}`;
  if (entry.affectedEntities.length > 0) {
    return locale.t(
      "core-shell.history.affected",
      { count: entry.affectedEntities.length },
      `影响 ${entry.affectedEntities.length} 项内容`
    );
  }
  return locale.t("core-shell.history.details-unavailable", {}, "详细信息已从内存释放");
}

function errorText(error: unknown): string {
  if (error && typeof error === "object" && "message" in error) {
    return String((error as { message: unknown }).message);
  }
  return String(error);
}

async function refreshHistory(): Promise<void> {
  if (loading.value || rollbackBusy.value) return;
  const revision = workspace.summary?.revision;
  if (revision === undefined) {
    snapshot.value = null;
    return;
  }
  loading.value = true;
  errorMessage.value = "";
  try {
    snapshot.value = await getWorkspaceHistory(revision);
    if (!snapshot.value.entries.some((entry) => entry.stepsBack === selectedStepsBack.value)) {
      selectedStepsBack.value = null;
      confirmationOpen.value = false;
    }
  } catch (error) {
    errorMessage.value = errorText(error);
  } finally {
    loading.value = false;
  }
}

function requestRollback(): void {
  if (!selectedEntry.value || rollbackBusy.value) return;
  confirmationOpen.value = true;
  successMessage.value = "";
}

function setHistoryPage(page: number): void {
  currentPage.value = Math.min(pageCount.value, Math.max(1, page));
  dialogRef.value?.querySelector<HTMLElement>(".workspace-history-list")?.scrollTo({ top: 0 });
}

async function confirmRollback(): Promise<void> {
  const requestedSteps = selectedEntry.value?.stepsBack;
  if (!requestedSteps || rollbackBusy.value) return;
  rollbackBusy.value = true;
  errorMessage.value = "";
  successMessage.value = "";
  let completedSteps = 0;
  let rollbackError = "";
  try {
    while (completedSteps < requestedSteps && workspace.summary?.canUndo) {
      const previousRevision = workspace.summary.revision;
      await workspace.undo();
      if (workspace.summary?.revision === previousRevision) break;
      completedSteps += 1;
    }
    if (completedSteps !== requestedSteps) {
      throw new Error(
        locale.t(
          "core-shell.history.rollback-partial",
          { completed: completedSteps, requested: requestedSteps },
          `仅完成 ${completedSteps}/${requestedSteps} 步回退，请检查工作区错误后重试。`
        )
      );
    }
    confirmationOpen.value = false;
    successMessage.value = locale.t(
      "core-shell.history.rollback-complete",
      { count: completedSteps },
      `已回退 ${completedSteps} 步。`
    );
  } catch (error) {
    rollbackError = errorText(error);
  } finally {
    rollbackBusy.value = false;
    await refreshHistory();
    if (rollbackError) {
      errorMessage.value = errorMessage.value
        ? `${rollbackError} ${errorMessage.value}`
        : rollbackError;
    }
  }
}

function close(): void {
  if (!rollbackBusy.value) emit("close");
}

onMounted(() => {
  void refreshHistory();
});
</script>

<template>
  <Teleport to="body">
    <div ref="backdropRef" class="module-leave-backdrop" @click.self="close">
      <section
        ref="dialogRef"
        class="workspace-history-dialog glass-modal"
        role="dialog"
        aria-modal="true"
        aria-labelledby="workspace-history-title"
        :aria-busy="loading || rollbackBusy"
        tabindex="-1"
        @keydown="trapFocus"
        @keydown.esc.prevent.stop="close"
      >
        <header class="workspace-history-header">
          <div>
            <p class="eyebrow">{{ locale.t("core-shell.history.eyebrow", {}, "工作区") }}</p>
            <h2 id="workspace-history-title">
              {{ locale.t("core-shell.history.title", {}, "历史操作") }}
            </h2>
            <p>{{ locale.t("core-shell.history.description", {}, "选择一个记录，将工作区回退到该操作执行之前。") }}</p>
          </div>
          <div class="workspace-history-header-actions">
            <button
              class="settings-icon-button"
              type="button"
              data-tooltip-disabled="true"
              :disabled="loading || rollbackBusy"
              :aria-label="locale.t('core-shell.history.refresh', {}, '刷新历史')"
              @click="refreshHistory"
            >
              <RefreshCw :size="18" :class="{ 'is-spinning': loading }" aria-hidden="true" />
            </button>
            <button
              ref="closeButtonRef"
              class="settings-icon-button"
              type="button"
              data-tooltip-disabled="true"
              :disabled="rollbackBusy"
              :aria-label="locale.t('core-shell.history.close', {}, '关闭历史操作')"
              @click="close"
            >
              <X :size="19" aria-hidden="true" />
            </button>
          </div>
        </header>

        <div v-if="props.persistenceWarning" class="workspace-history-warning" role="status">
          <ShieldAlert :size="18" aria-hidden="true" />
          <span>{{ props.persistenceWarning }}</span>
        </div>

        <div class="workspace-history-summary">
          <span>
            {{ locale.t(
              "core-shell.history.undo-count",
              { count: snapshot?.totalUndo ?? 0 },
              `可回退 ${snapshot?.totalUndo ?? 0} 步`
            ) }}
          </span>
          <span v-if="snapshot?.totalRedo">
            {{ locale.t(
              "core-shell.history.redo-count",
              { count: snapshot.totalRedo },
              `${snapshot.totalRedo} 步可重做`
            ) }}
          </span>
          <span v-if="snapshot && snapshot.totalUndo > historyEntries.length">
            {{ locale.t(
              "core-shell.history.recent-limit",
              { count: historyEntries.length },
              `列表显示最近 ${historyEntries.length} 条`
            ) }}
          </span>
        </div>

        <div class="workspace-history-list-region">
          <div class="workspace-history-list" role="radiogroup" :aria-label="locale.t('core-shell.history.recent', {}, '最近历史')">
            <button
              v-for="entry in pagedEntries"
              :key="entry.editId"
              class="workspace-history-entry"
              :class="{ 'is-selected': selectedStepsBack === entry.stepsBack }"
              type="button"
              role="radio"
              :aria-checked="selectedStepsBack === entry.stepsBack"
              :disabled="rollbackBusy"
              @click="selectedStepsBack = entry.stepsBack; confirmationOpen = false"
            >
              <span class="workspace-history-step">{{ entry.stepsBack }}</span>
              <span class="workspace-history-entry-copy">
                <strong>{{ historyLabel(entry) }}</strong>
                <small>{{ historyDetail(entry) }}</small>
              </span>
              <Check v-if="selectedStepsBack === entry.stepsBack" :size="18" aria-hidden="true" />
            </button>

            <div v-if="!loading && historyEntries.length === 0" class="workspace-history-empty">
              <History :size="24" aria-hidden="true" />
              <strong>{{ locale.t("core-shell.history.empty", {}, "当前没有可回退的操作") }}</strong>
              <span>{{ locale.t("core-shell.history.empty-description", {}, "对工程做出修改后，最近操作会显示在这里。") }}</span>
            </div>
          </div>

          <nav
            v-if="historyEntries.length > HISTORY_PAGE_SIZE"
            class="workspace-history-pagination"
            :aria-label="locale.t('core-shell.history.pagination', {}, '历史记录分页')"
          >
            <span>
              {{ locale.t(
                "core-shell.history.page",
                { current: currentPage, total: pageCount },
                `第 ${currentPage} / ${pageCount} 页`
              ) }}
            </span>
            <div>
              <button
                type="button"
                :disabled="currentPage === 1 || rollbackBusy"
                :aria-label="locale.t('core-shell.history.previous-page', {}, '上一页')"
                @click="setHistoryPage(currentPage - 1)"
              >
                <ChevronLeft :size="16" aria-hidden="true" />
              </button>
              <button
                v-for="page in visiblePageNumbers"
                :key="page"
                type="button"
                :class="{ 'is-active': page === currentPage }"
                :aria-current="page === currentPage ? 'page' : undefined"
                :aria-label="locale.t('core-shell.history.go-to-page', { page }, `转到第 ${page} 页`)"
                @click="setHistoryPage(page)"
              >
                {{ page }}
              </button>
              <button
                type="button"
                :disabled="currentPage === pageCount || rollbackBusy"
                :aria-label="locale.t('core-shell.history.next-page', {}, '下一页')"
                @click="setHistoryPage(currentPage + 1)"
              >
                <ChevronRight :size="16" aria-hidden="true" />
              </button>
            </div>
          </nav>
        </div>

        <p v-if="errorMessage" class="workspace-history-error" role="alert">{{ errorMessage }}</p>
        <p v-if="successMessage" class="workspace-history-success" role="status">{{ successMessage }}</p>

        <footer class="workspace-history-footer">
          <div v-if="confirmationOpen && selectedEntry" class="workspace-history-confirmation">
            <strong>{{ locale.t("core-shell.history.confirm-title", {}, "确认回退") }}</strong>
            <span>
              {{ locale.t(
                "core-shell.history.confirm-description",
                { count: selectedEntry.stepsBack },
                `将连续撤销 ${selectedEntry.stepsBack} 步；之后仍可使用重做恢复。`
              ) }}
            </span>
          </div>
          <span v-else class="workspace-history-selection">
            {{ selectedEntry
              ? locale.t(
                "core-shell.history.selected",
                { count: selectedEntry.stepsBack },
                `已选择回退 ${selectedEntry.stepsBack} 步`
              )
              : locale.t("core-shell.history.select", {}, "选择一条历史记录") }}
          </span>
          <div class="workspace-history-actions">
            <button
              v-if="confirmationOpen"
              class="button button--quiet"
              type="button"
              :disabled="rollbackBusy"
              @click="confirmationOpen = false"
            >
              {{ locale.t("core-shell.history.cancel", {}, "取消") }}
            </button>
            <button
              class="button"
              :class="confirmationOpen ? 'button--danger' : 'button--primary'"
              type="button"
              :disabled="!selectedEntry || loading || rollbackBusy"
              @click="confirmationOpen ? confirmRollback() : requestRollback()"
            >
              <RotateCcw :size="17" aria-hidden="true" />
              <span>
                {{ rollbackBusy
                  ? locale.t("core-shell.history.rolling-back", {}, "正在回退…")
                  : confirmationOpen
                    ? locale.t("core-shell.history.confirm", {}, "确认回退")
                    : locale.t("core-shell.history.rollback", {}, "回退到此操作之前") }}
              </span>
            </button>
          </div>
        </footer>
      </section>
    </div>
  </Teleport>
</template>

<style scoped>
.workspace-history-dialog {
  width: min(760px, calc(100vw - 32px));
  max-height: min(760px, calc(100vh - 40px));
  display: grid;
  grid-template-rows: auto auto auto minmax(180px, 1fr) auto auto;
  overflow: hidden;
  border: 1px solid var(--border-strong);
  border-radius: 8px;
  box-shadow: var(--shadow-floating);
}

.workspace-history-header,
.workspace-history-footer {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 18px;
  padding: 18px 20px;
}

.workspace-history-header {
  border-bottom: 1px solid var(--border-subtle);
}

.workspace-history-header h2 {
  margin-top: 3px;
  font-size: 1.125rem;
}

.workspace-history-header p:last-child {
  margin-top: 4px;
  color: var(--text-secondary);
  font-size: 0.75rem;
}

.workspace-history-header-actions,
.workspace-history-actions {
  display: flex;
  align-items: center;
  gap: 8px;
}

.workspace-history-warning {
  display: grid;
  grid-template-columns: auto minmax(0, 1fr);
  align-items: start;
  gap: 9px;
  padding: 11px 20px;
  border-bottom: 1px solid color-mix(in srgb, var(--warning) 30%, var(--border-subtle));
  background: color-mix(in srgb, var(--warning) 8%, var(--surface-solid));
  color: var(--text-secondary);
  font-size: 0.75rem;
  line-height: 1.5;
}

.workspace-history-warning svg {
  margin-top: 1px;
  color: var(--warning);
}

.workspace-history-summary {
  display: flex;
  gap: 16px;
  padding: 10px 20px;
  border-bottom: 1px solid var(--border-subtle);
  color: var(--text-muted);
  font-size: 0.6875rem;
}

.workspace-history-list-region {
  min-height: 0;
  display: grid;
  grid-template-rows: minmax(0, 1fr) auto;
}

.workspace-history-list {
  min-height: 0;
  overflow: auto;
  padding: 6px 16px;
}

.workspace-history-entry {
  width: 100%;
  min-height: 58px;
  display: grid;
  grid-template-columns: 30px minmax(0, 1fr) auto;
  align-items: center;
  gap: 12px;
  padding: 9px 8px;
  border: 0;
  border-radius: 5px;
  background: transparent;
  box-shadow: none;
  color: var(--text-primary);
  text-align: left;
  cursor: pointer;
  transition: background-color var(--motion-fast) ease, color var(--motion-fast) ease;
}

.workspace-history-entry:hover:not(:disabled),
.workspace-history-entry.is-selected {
  background: var(--accent-soft);
}

.workspace-history-step {
  width: 26px;
  height: 26px;
  display: grid;
  place-items: center;
  border: 0;
  border-radius: 50%;
  background: var(--surface-inset);
  color: var(--text-muted);
  font-size: 0.6875rem;
  font-weight: 750;
}

.workspace-history-entry.is-selected .workspace-history-step {
  background: color-mix(in srgb, var(--accent) 16%, var(--surface-inset));
  color: var(--accent-strong);
}

.workspace-history-pagination {
  min-height: 56px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 6px 20px 8px;
  border-top: 1px solid var(--border-subtle);
  color: var(--text-muted);
  font-size: 0.6875rem;
}

.workspace-history-pagination > div {
  display: flex;
  align-items: center;
  gap: 3px;
}

.workspace-history-pagination button {
  width: 44px;
  height: 44px;
  display: grid;
  place-items: center;
  padding: 0;
  border: 0;
  border-radius: 5px;
  background: transparent;
  color: var(--text-secondary);
  font-size: 0.75rem;
  font-weight: 700;
  cursor: pointer;
}

.workspace-history-pagination button:hover:not(:disabled),
.workspace-history-pagination button:focus-visible {
  background: var(--surface-hover);
  color: var(--text-primary);
}

.workspace-history-pagination button.is-active {
  background: var(--accent-soft);
  color: var(--accent-strong);
}

.workspace-history-pagination button:disabled {
  opacity: 0.38;
  cursor: default;
}

.workspace-history-entry-copy {
  min-width: 0;
  display: grid;
  gap: 3px;
}

.workspace-history-entry-copy strong {
  font-size: 0.8125rem;
}

.workspace-history-entry-copy small {
  overflow: hidden;
  color: var(--text-secondary);
  font-size: 0.6875rem;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.workspace-history-entry > svg {
  color: var(--accent-strong);
}

.workspace-history-empty {
  min-height: 190px;
  display: grid;
  place-items: center;
  align-content: center;
  gap: 7px;
  color: var(--text-muted);
  text-align: center;
}

.workspace-history-empty strong {
  color: var(--text-primary);
  font-size: 0.8125rem;
}

.workspace-history-empty span {
  font-size: 0.75rem;
}

.workspace-history-error,
.workspace-history-success {
  margin: 0;
  padding: 10px 20px;
  border-top: 1px solid var(--border-subtle);
  font-size: 0.75rem;
}

.workspace-history-error {
  color: var(--danger);
}

.workspace-history-success {
  color: var(--success);
}

.workspace-history-footer {
  min-height: 72px;
  border-top: 1px solid var(--border-subtle);
  background: var(--surface-raised);
}

.workspace-history-confirmation,
.workspace-history-selection {
  min-width: 0;
  color: var(--text-secondary);
  font-size: 0.75rem;
}

.workspace-history-confirmation {
  display: grid;
  gap: 3px;
}

.workspace-history-confirmation strong {
  color: var(--danger);
}

.is-spinning {
  animation: workspace-history-spin 700ms linear infinite;
}

@keyframes workspace-history-spin {
  to { transform: rotate(360deg); }
}

@media (max-width: 640px) {
  .workspace-history-dialog {
    width: calc(100vw - 20px);
    max-height: calc(100vh - 20px);
  }

  .workspace-history-header,
  .workspace-history-footer {
    align-items: flex-start;
  }

  .workspace-history-footer {
    flex-direction: column;
  }

  .workspace-history-pagination {
    align-items: flex-start;
    flex-direction: column;
  }

  .workspace-history-actions,
  .workspace-history-actions .button {
    width: 100%;
  }
}
</style>
