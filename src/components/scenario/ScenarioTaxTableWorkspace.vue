<script setup lang="ts">
import {
  computed,
  nextTick,
  onBeforeUnmount,
  onMounted,
  reactive,
  ref,
  shallowRef,
  watch
} from "vue";
import {
  AlertTriangle,
  ChevronLeft,
  ChevronRight,
  CircleDollarSign,
  Copy,
  Database,
  LoaderCircle,
  Percent,
  Search,
  SlidersHorizontal,
  Trash2,
  X
} from "@lucide/vue";
import { useScenarioRuleContext } from "../../scenario-rules";
import { useBlockingLoadingOverlay } from "../../composables/use-blocking-loading-overlay";
import { useWorkspaceStore } from "../../stores/workspace";
import SmartNumberControl from "../ui/SmartNumberControl.vue";
import ConfirmDialog from "../ui/ConfirmDialog.vue";
import type {
  AreaType,
  ImportPreview,
  MapEconomyAreaTypeMutation,
  MapEconomyBatchOperation,
  MapEconomyNumberMutation,
  ScenarioTaxAreaTypeMutation,
  ScenarioTaxBatchOperation,
  ScenarioTaxBatchSelector,
  ScenarioTaxNumberMutation,
  ScenarioTaxOverrideFilter,
  ScenarioTaxTablePage
} from "../../types/contracts";

const emit = defineEmits<{ close: [] }>();
const context = useScenarioRuleContext();
const workspace = useWorkspaceStore();
const dialog = ref<HTMLElement | null>(null);
const page = shallowRef<ScenarioTaxTablePage | null>(null);
const selectedAreaIds = shallowRef<ReadonlySet<number>>(new Set());
const selectedMapImportId = ref("");
const offset = ref(0);
const loading = ref(false);
const applying = ref(false);
const error = ref("");
const confirming = ref(false);
const queryGeneration = ref(0);
let searchTimer: ReturnType<typeof setTimeout> | null = null;
let previouslyFocused: HTMLElement | null = null;
useBlockingLoadingOverlay(loading);

const filters = reactive({
  search: "",
  areaType: "all" as AreaType | "all",
  overrideFilter: "all" as ScenarioTaxOverrideFilter
});
const batch = reactive({
  target: "scenario" as "scenario" | "shared",
  scope: "selected" as "selected" | "all" | "type",
  scopeAreaType: "normal" as AreaType,
  operation: "copy" as "copy" | "clear" | "patch",
  areaTypeAction: "keep" as ScenarioTaxAreaTypeMutation["action"],
  areaTypeValue: "normal" as AreaType,
  taxAction: "keep" as ScenarioTaxNumberMutation["action"],
  taxValue: 0,
  industryAction: "keep" as ScenarioTaxNumberMutation["action"],
  industryValue: 0
});

const namespace = computed(() => `scenario.rule.${context.mode.value}.tax`);
const scenario = computed(() => context.scenario.value);
const candidates = computed(() => workspace.importedProjectArtifacts.filter((artifact) =>
  artifact.artifactKind.startsWith("native-package-")
  && artifact.maps.some((map) => map.mapId === scenario.value.mapId)
));
const selectedMapArtifact = computed(() => candidates.value.find(
  (artifact) => artifact.importId === selectedMapImportId.value
) ?? null);
const mapEconomyEditable = computed(() => {
  const artifact = selectedMapArtifact.value;
  if (!artifact) return false;
  return workspace.mapCapability(
    artifact.importId,
    scenario.value.mapId,
    "area-property-edit"
  )?.status === "supported";
});
const commandBusy = computed(() => workspace.busyAction !== null || applying.value);
const firstVisible = computed(() => page.value && page.value.filteredCount > 0
  ? page.value.offset + 1
  : 0);
const lastVisible = computed(() => page.value ? page.value.offset + page.value.rows.length : 0);
const canGoBack = computed(() => (page.value?.offset ?? 0) > 0 && !loading.value);
const canGoForward = computed(() => page.value?.nextOffset !== null && !loading.value);
const pageAreaIds = computed(() => page.value?.rows.map((row) => row.areaId) ?? []);
const allPageSelected = computed(() => pageAreaIds.value.length > 0
  && pageAreaIds.value.every((areaId) => selectedAreaIds.value.has(areaId)));
const patchHasMutation = computed(() => batch.target === "shared"
  ? batch.areaTypeAction === "set"
    || batch.taxAction === "set"
    || batch.taxAction === "multiply"
    || batch.industryAction === "set"
    || batch.industryAction === "multiply"
  : batch.areaTypeAction !== "keep"
    || batch.taxAction !== "keep"
    || batch.industryAction !== "keep");
const patchValuesValid = computed(() =>
  validMutationValue(batch.taxAction, batch.taxValue)
  && validMutationValue(batch.industryAction, batch.industryValue)
);
const sharedPartialClear = computed(() => batch.target === "scenario"
  && scenario.value.taxRules.mode === "shared"
  && batch.operation === "clear"
  && batch.scope !== "all");
const batchValid = computed(() => {
  if (!page.value || commandBusy.value) return false;
  if (batch.target === "shared" && !mapEconomyEditable.value) return false;
  if (batch.scope === "selected" && selectedAreaIds.value.size === 0) return false;
  if (sharedPartialClear.value) return false;
  if (batch.target === "shared" && batch.operation === "clear") return false;
  return batch.operation !== "patch" || (patchHasMutation.value && patchValuesValid.value);
});
const batchTargetLabel = computed(() => batch.target === "shared"
  ? t("table.batch.target-shared", {}, "共享地图")
  : t("table.batch.target-scenario", {}, "场景覆盖"));
const selectionCountLabel = computed(() => {
  if (batch.scope === "all") return t("table.batch.scope-all-count", { count: page.value?.areaCount ?? 0 }, `${page.value?.areaCount ?? 0} 个地块`);
  if (batch.scope === "type") return t("table.batch.scope-type-count", { type: areaTypeLabel(batch.scopeAreaType) }, areaTypeLabel(batch.scopeAreaType));
  return t("table.batch.scope-selected-count", { count: selectedAreaIds.value.size }, `${selectedAreaIds.value.size} 个已选地块`);
});

const areaTypeOptions = computed<ReadonlyArray<{ value: AreaType; label: string }>>(() => [
  { value: "normal", label: t("type.normal", {}, "普通地块") },
  { value: "normal city", label: t("type.normal-city", {}, "普通城市") },
  { value: "large city", label: t("type.large-city", {}, "大型城市") },
  { value: "capital", label: t("type.capital", {}, "首都") },
  { value: "port", label: t("type.port", {}, "港口") }
]);

watch(candidates, (available) => {
  if (available.some((artifact) => artifact.importId === selectedMapImportId.value)) return;
  const active = available.find((artifact) => artifact.importId === workspace.importedArtifact?.importId);
  selectedMapImportId.value = active?.importId ?? available[0]?.importId ?? "";
}, { immediate: true });

watch(selectedMapImportId, () => {
  resetQuery();
  void loadPage();
}, { immediate: true });

watch(() => [filters.areaType, filters.overrideFilter], () => {
  resetQuery();
  void loadPage();
});

watch(() => filters.search, () => {
  if (searchTimer) clearTimeout(searchTimer);
  searchTimer = setTimeout(() => {
    resetQuery();
    void loadPage();
  }, 220);
});

watch(() => [context.importId.value, scenario.value.id, scenario.value.mapId], () => {
  resetQuery();
  void loadPage();
});

watch(() => workspace.summary?.revision, (next, previous) => {
  if (next === previous) return;
  resetQuery();
  void loadPage();
});

watch(() => batch.target, (target) => {
  if (target === "shared") {
    if (batch.operation === "clear") batch.operation = "copy";
    if (batch.areaTypeAction === "inherit") batch.areaTypeAction = "keep";
    if (batch.taxAction === "inherit") batch.taxAction = "keep";
    if (batch.industryAction === "inherit") batch.industryAction = "keep";
  }
  confirming.value = false;
});

onMounted(() => {
  previouslyFocused = document.activeElement instanceof HTMLElement ? document.activeElement : null;
  window.addEventListener("keydown", onKeydown);
  void nextTick(() => dialog.value?.focus());
});

onBeforeUnmount(() => {
  queryGeneration.value += 1;
  if (searchTimer) clearTimeout(searchTimer);
  window.removeEventListener("keydown", onKeydown);
  previouslyFocused?.focus();
});

function t(
  key: string,
  params: Readonly<Record<string, string | number>> = {},
  fallback = key
): string {
  return context.translate(`${namespace.value}.${key}`, params, fallback);
}

function candidateLabel(artifact: ImportPreview): string {
  const map = artifact.maps.find((entry) => entry.mapId === scenario.value.mapId);
  return `${map?.name ?? `#${scenario.value.mapId}`} · ${artifact.artifactKind}`;
}

function areaTypeLabel(value: AreaType): string {
  return areaTypeOptions.value.find((option) => option.value === value)?.label ?? value;
}

function shortHash(value: string): string {
  return value.slice(0, 12);
}

function resetQuery(): void {
  offset.value = 0;
  page.value = null;
  error.value = "";
  confirming.value = false;
  selectedAreaIds.value = new Set();
}

async function loadPage(): Promise<void> {
  const mapImportId = selectedMapImportId.value;
  if (!mapImportId) {
    page.value = null;
    error.value = candidates.value.length === 0
      ? t("table.error.no-map", {}, "没有已导入且包含目标地图的 native 地图包。")
      : "";
    return;
  }
  const generation = ++queryGeneration.value;
  loading.value = true;
  error.value = "";
  try {
    const result = await workspace.queryScenarioTaxTable({
      scenarioImportId: context.importId.value,
      scenarioId: scenario.value.id,
      mapImportId,
      mapId: scenario.value.mapId,
      offset: offset.value,
      limit: 100,
      ...(filters.search.trim() ? { search: filters.search.trim() } : {}),
      ...(filters.areaType === "all" ? {} : { sharedAreaType: filters.areaType }),
      overrideFilter: filters.overrideFilter
    });
    if (generation !== queryGeneration.value) return;
    if (
      result.scenarioImportId !== context.importId.value
      || result.scenarioId !== scenario.value.id
      || result.mapImportId !== selectedMapImportId.value
    ) {
      throw new Error(t("table.error.stale", {}, "场景收入分页结果与当前目标不一致。"));
    }
    page.value = result;
  } catch (cause) {
    if (generation !== queryGeneration.value) return;
    page.value = null;
    error.value = cause instanceof Error ? cause.message : String(cause);
  } finally {
    if (generation === queryGeneration.value) loading.value = false;
  }
}

function toggleArea(areaId: number, checked: boolean): void {
  const next = new Set(selectedAreaIds.value);
  if (checked) next.add(areaId);
  else next.delete(areaId);
  selectedAreaIds.value = next;
  confirming.value = false;
}

function togglePage(checked: boolean): void {
  const next = new Set(selectedAreaIds.value);
  pageAreaIds.value.forEach((areaId) => checked ? next.add(areaId) : next.delete(areaId));
  selectedAreaIds.value = next;
  confirming.value = false;
}

function toggleAreaFromEvent(areaId: number, event: Event): void {
  toggleArea(areaId, (event.target as HTMLInputElement | null)?.checked ?? false);
}

function togglePageFromEvent(event: Event): void {
  togglePage((event.target as HTMLInputElement | null)?.checked ?? false);
}

function previousPage(): void {
  if (!page.value || !canGoBack.value) return;
  offset.value = Math.max(0, page.value.offset - page.value.limit);
  void loadPage();
}

function nextPage(): void {
  if (page.value?.nextOffset === null || page.value?.nextOffset === undefined) return;
  offset.value = page.value.nextOffset;
  void loadPage();
}

function validMutationValue(action: ScenarioTaxNumberMutation["action"], value: number): boolean {
  if (action === "keep" || action === "inherit") return true;
  const maximum = action === "multiply" ? 1_000 : 9_999;
  const minimum = action === "multiply" ? 0 : -9_999;
  return Number.isInteger(value) && value >= minimum && value <= maximum;
}

function batchSelector(): ScenarioTaxBatchSelector {
  switch (batch.scope) {
    case "all":
      return { type: "all" };
    case "type":
      return { type: "sharedAreaType", areaType: batch.scopeAreaType };
    default:
      return { type: "areaIds", areaIds: [...selectedAreaIds.value].sort((a, b) => a - b) };
  }
}

function areaTypeMutation(): ScenarioTaxAreaTypeMutation {
  return batch.areaTypeAction === "set"
    ? { action: "set", value: batch.areaTypeValue }
    : { action: batch.areaTypeAction };
}

function numberMutation(
  action: ScenarioTaxNumberMutation["action"],
  value: number
): ScenarioTaxNumberMutation {
  if (action === "set") return { action, value };
  if (action === "multiply") return { action, percent: value };
  return { action };
}

function batchOperation(): ScenarioTaxBatchOperation {
  if (batch.operation === "copy") return { type: "replaceFromShared" };
  if (batch.operation === "clear") return { type: "clearOverrides" };
  return {
    type: "patch",
    areaType: areaTypeMutation(),
    tax: numberMutation(batch.taxAction, batch.taxValue),
    industry: numberMutation(batch.industryAction, batch.industryValue)
  };
}

function mapAreaTypeMutation(): MapEconomyAreaTypeMutation {
  return batch.areaTypeAction === "set"
    ? { action: "set", value: batch.areaTypeValue }
    : { action: "keep" };
}

function mapNumberMutation(
  action: ScenarioTaxNumberMutation["action"],
  value: number
): MapEconomyNumberMutation {
  if (action === "set") return { action, value };
  if (action === "multiply") return { action, percent: value };
  return { action: "keep" };
}

function mapBatchOperation(): MapEconomyBatchOperation {
  if (batch.operation === "copy") return { type: "copyScenarioEffective" };
  if (batch.operation !== "patch") {
    throw new Error(t("table.error.invalid-map-operation", {}, "共享地图不支持当前批处理操作。"));
  }
  return {
    type: "patch",
    areaType: mapAreaTypeMutation(),
    tax: mapNumberMutation(batch.taxAction, batch.taxValue),
    industry: mapNumberMutation(batch.industryAction, batch.industryValue)
  };
}

function requestApply(): void {
  if (!batchValid.value) return;
  confirming.value = true;
}

function closeDialog(): void {
  if (!applying.value) emit("close");
}

async function confirmApply(): Promise<void> {
  if (!batchValid.value || !page.value) return;
  applying.value = true;
  error.value = "";
  try {
    const accepted = batch.target === "shared"
      ? await workspace.applyMapEconomyBatch(
          context.importId.value,
          scenario.value.id,
          page.value.mapImportId,
          scenario.value.mapId,
          batchSelector(),
          mapBatchOperation()
        )
      : await workspace.applyScenarioTaxBatch(
          context.importId.value,
          scenario.value.id,
          page.value.mapImportId,
          scenario.value.mapId,
          batchSelector(),
          batchOperation()
        );
    if (!accepted) {
      const issue = workspace.scenarioRuleMessageFor("tax");
      throw new Error(issue
        ? context.localizeMessage(issue)
        : batch.target === "shared"
          ? t("table.error.apply-map", {}, "共享地图经济批处理未被接受。")
          : t("table.error.apply", {}, "场景收入批处理未被接受。"));
    }
    selectedAreaIds.value = new Set();
    confirming.value = false;
    await loadPage();
  } catch (cause) {
    error.value = cause instanceof Error ? cause.message : String(cause);
  } finally {
    applying.value = false;
  }
}

function onKeydown(event: KeyboardEvent): void {
  if (event.key === "Tab") {
    trapFocus(event);
    return;
  }
  if (event.key === "Escape" && !applying.value) {
    event.preventDefault();
    confirming.value ? (confirming.value = false) : closeDialog();
  }
}

function trapFocus(event: KeyboardEvent): void {
  const root = dialog.value;
  if (!root) return;
  const focusable = [...root.querySelectorAll<HTMLElement>(
    "button:not([disabled]), input:not([disabled]), select:not([disabled]), [tabindex]:not([tabindex='-1'])"
  )].filter((element) => !element.hidden && element.getClientRects().length > 0);
  if (focusable.length === 0) {
    event.preventDefault();
    root.focus();
    return;
  }
  const first = focusable[0]!;
  const last = focusable[focusable.length - 1]!;
  if (event.shiftKey && (document.activeElement === first || !root.contains(document.activeElement))) {
    event.preventDefault();
    last.focus();
  } else if (!event.shiftKey && document.activeElement === last) {
    event.preventDefault();
    first.focus();
  }
}
</script>

<template>
  <div class="scenario-tax-table-backdrop" @click.self="closeDialog">
    <section
      ref="dialog"
      class="scenario-tax-table-dialog"
      role="dialog"
      aria-modal="true"
      :aria-label="t('table.title', {}, '全图收入')"
      :aria-busy="loading || applying"
      tabindex="-1"
    >
    <header class="scenario-tax-table-titlebar glass-surface">
      <div>
        <p class="eyebrow">{{ t("table.eyebrow", {}, "场景经济") }}</p>
        <h2>{{ t("table.title", {}, "全图收入") }}</h2>
        <p>{{ scenario.fileName }} · {{ t("table.map", { id: scenario.mapId }, `地图 #${scenario.mapId}`) }}</p>
      </div>
      <div class="scenario-tax-table-identity">
        <span v-if="page" :title="page.mapAreaSha256">
          <Database :size="15" aria-hidden="true" />
          {{ shortHash(page.mapAreaSha256) }}
        </span>
        <button
          class="icon-button"
          type="button"
          :disabled="applying"
          :aria-label="t('table.close', {}, '关闭全图收入')"
          :title="t('table.close', {}, '关闭全图收入')"
          @click="closeDialog"
        ><X :size="20" aria-hidden="true" /></button>
      </div>
    </header>

    <div class="scenario-tax-table-layout">
      <main class="scenario-tax-table-main solid-surface">
        <div class="scenario-tax-table-filters">
          <label>
            <span>{{ t("table.source", {}, "共享地图来源") }}</span>
            <select v-model="selectedMapImportId" :disabled="loading || commandBusy">
              <option v-for="artifact in candidates" :key="artifact.importId" :value="artifact.importId">
                {{ candidateLabel(artifact) }}
              </option>
            </select>
          </label>
          <label class="scenario-tax-table-search">
            <span>{{ t("table.search", {}, "搜索") }}</span>
            <Search :size="16" aria-hidden="true" />
            <input
              v-model="filters.search"
              type="search"
              maxlength="200"
              :disabled="commandBusy"
              :placeholder="t('table.search-placeholder', {}, '地块 ID 或名称')"
            />
          </label>
          <label>
            <span>{{ t("table.filter-type", {}, "共享类型") }}</span>
            <select v-model="filters.areaType" :disabled="commandBusy">
              <option value="all">{{ t("table.filter-all", {}, "全部") }}</option>
              <option v-for="option in areaTypeOptions" :key="option.value" :value="option.value">{{ option.label }}</option>
            </select>
          </label>
          <label>
            <span>{{ t("table.filter-state", {}, "覆盖状态") }}</span>
            <select v-model="filters.overrideFilter" :disabled="commandBusy">
              <option value="all">{{ t("table.filter-all", {}, "全部") }}</option>
              <option value="overridden">{{ t("table.filter-overridden", {}, "已有覆盖") }}</option>
              <option value="inherited">{{ t("table.filter-inherited", {}, "继承共享") }}</option>
            </select>
          </label>
        </div>

        <div v-if="error" class="scenario-tax-table-error" role="alert" aria-live="assertive">
          <AlertTriangle :size="18" aria-hidden="true" /><span>{{ error }}</span>
          <button class="button button--quiet" type="button" :disabled="loading" @click="loadPage">
            {{ t("table.retry", {}, "重试") }}
          </button>
        </div>

        <div class="scenario-tax-table-viewport">
          <div v-if="loading" class="scenario-tax-table-loading" role="status" aria-live="polite">
            <LoaderCircle class="operation-spinner" :size="22" aria-hidden="true" />
            <span>{{ t("table.loading", {}, "正在核对地图身份与收入分页") }}</span>
          </div>
          <div v-else-if="page && page.rows.length === 0" class="scenario-tax-table-empty">
            {{ t("table.empty", {}, "当前筛选没有匹配地块。") }}
          </div>
          <table v-else-if="page" class="scenario-tax-data-table">
            <thead>
              <tr>
                <th class="scenario-tax-check-cell">
                  <input
                    type="checkbox"
                    :checked="allPageSelected"
                    :aria-label="t('table.select-page', {}, '选择当前页')"
                    @change="togglePageFromEvent"
                  />
                </th>
                <th>{{ t("table.area", {}, "地块") }}</th>
                <th>{{ t("table.shared", {}, "共享地图") }}</th>
                <th>{{ t("table.override", {}, "场景覆盖") }}</th>
                <th>{{ t("table.effective", {}, "运行值") }}</th>
              </tr>
            </thead>
            <tbody>
              <tr v-for="row in page.rows" :key="row.areaId" :class="{ 'is-selected': selectedAreaIds.has(row.areaId) }">
                <td class="scenario-tax-check-cell" :data-label="t('table.select', {}, '选择')">
                  <input
                    type="checkbox"
                    :checked="selectedAreaIds.has(row.areaId)"
                    :aria-label="t('table.select-area', { id: row.areaId }, `选择地块 ${row.areaId}`)"
                    @change="toggleAreaFromEvent(row.areaId, $event)"
                  />
                </td>
                <td :data-label="t('table.area', {}, '地块')">
                  <strong>#{{ row.areaId }}</strong><span>{{ row.name }}</span>
                </td>
                <td :data-label="t('table.shared', {}, '共享地图')">
                  <span>{{ areaTypeLabel(row.sharedAreaType) }}</span>
                  <small><CircleDollarSign :size="13" aria-hidden="true" />{{ row.sharedTax }} · {{ t("field.industry", {}, "工业") }} {{ row.sharedIndustry }}</small>
                </td>
                <td :data-label="t('table.override', {}, '场景覆盖')">
                  <template v-if="row.scenarioOverride">
                    <span>{{ row.scenarioOverride.areaType ? areaTypeLabel(row.scenarioOverride.areaType) : t("table.inherit", {}, "继承") }}</span>
                    <small>{{ row.scenarioOverride.tax ?? t("table.inherit", {}, "继承") }} · {{ row.scenarioOverride.industry ?? t("table.inherit", {}, "继承") }}</small>
                    <em v-if="Object.keys(row.scenarioOverride.sourceAttributes).length">{{ t("table.extension-locked", {}, "扩展锁定") }}</em>
                  </template>
                  <span v-else class="scenario-tax-muted">{{ t("table.none", {}, "无覆盖") }}</span>
                </td>
                <td :data-label="t('table.effective', {}, '运行值')">
                  <span>{{ areaTypeLabel(row.effectiveAreaType) }}</span>
                  <small><CircleDollarSign :size="13" aria-hidden="true" />{{ row.effectiveTax }} · {{ t("field.industry", {}, "工业") }} {{ row.effectiveIndustry }}</small>
                </td>
              </tr>
            </tbody>
          </table>
        </div>

        <footer v-if="page" class="scenario-tax-table-pagination">
          <span>{{ t("table.range", { first: firstVisible, last: lastVisible, total: page.filteredCount }, `${firstVisible}–${lastVisible} / ${page.filteredCount}`) }}</span>
          <div>
            <button class="icon-button" type="button" :disabled="!canGoBack || commandBusy" :aria-label="t('table.previous', {}, '上一页')" :title="t('table.previous', {}, '上一页')" @click="previousPage"><ChevronLeft :size="18" aria-hidden="true" /></button>
            <button class="icon-button" type="button" :disabled="!canGoForward || commandBusy" :aria-label="t('table.next', {}, '下一页')" :title="t('table.next', {}, '下一页')" @click="nextPage"><ChevronRight :size="18" aria-hidden="true" /></button>
          </div>
        </footer>
      </main>

      <aside class="scenario-tax-batch-inspector solid-surface" :aria-label="t('table.batch.title', {}, '批处理')">
        <header>
          <SlidersHorizontal :size="18" aria-hidden="true" />
          <div><p class="eyebrow">{{ t("table.batch.eyebrow", {}, "语义命令") }}</p><h3>{{ t("table.batch.title", {}, "批处理") }}</h3></div>
        </header>

        <fieldset class="scenario-tax-batch-target" :disabled="commandBusy || !page">
          <legend>{{ t("table.batch.target", {}, "写入目标") }}</legend>
          <label>
            <input v-model="batch.target" type="radio" value="scenario" />
            <SlidersHorizontal :size="15" aria-hidden="true" />
            {{ t("table.batch.target-scenario", {}, "场景覆盖") }}
          </label>
          <label>
            <input v-model="batch.target" type="radio" value="shared" />
            <Database :size="15" aria-hidden="true" />
            {{ t("table.batch.target-shared", {}, "共享地图") }}
          </label>
        </fieldset>

        <fieldset :disabled="commandBusy || !page">
          <legend>{{ t("table.batch.scope", {}, "作用范围") }}</legend>
          <label><input v-model="batch.scope" type="radio" value="selected" />{{ t("table.batch.selected", { count: selectedAreaIds.size }, `已选 ${selectedAreaIds.size}`) }}</label>
          <label><input v-model="batch.scope" type="radio" value="all" />{{ t("table.batch.all", {}, "全部地块") }}</label>
          <label><input v-model="batch.scope" type="radio" value="type" />{{ t("table.batch.type", {}, "共享类型") }}</label>
          <select v-if="batch.scope === 'type'" v-model="batch.scopeAreaType" :aria-label="t('table.batch.type-value', {}, '共享地块类型')">
            <option v-for="option in areaTypeOptions" :key="option.value" :value="option.value">{{ option.label }}</option>
          </select>
        </fieldset>

        <fieldset :disabled="commandBusy || !page">
          <legend>{{ t("table.batch.operation", {}, "操作") }}</legend>
          <label><input v-model="batch.operation" type="radio" value="copy" /><Copy :size="15" aria-hidden="true" />{{ batch.target === "shared" ? t("table.batch.copy-to-shared", {}, "复制场景运行值") : t("table.batch.copy-to-scenario", {}, "复制共享值") }}</label>
          <label v-if="batch.target === 'scenario'"><input v-model="batch.operation" type="radio" value="clear" /><Trash2 :size="15" aria-hidden="true" />{{ t("table.batch.clear", {}, "恢复继承") }}</label>
          <label><input v-model="batch.operation" type="radio" value="patch" /><Percent :size="15" aria-hidden="true" />{{ t("table.batch.patch", {}, "字段变换") }}</label>
        </fieldset>

        <div v-if="batch.operation === 'patch'" class="scenario-tax-batch-fields">
          <label>
            <span>{{ t("field.type", {}, "地块类型") }}</span>
            <select v-model="batch.areaTypeAction" :disabled="commandBusy">
              <option value="keep">{{ t("table.batch.keep", {}, "保持") }}</option>
              <option v-if="batch.target === 'scenario'" value="inherit">{{ t("table.batch.inherit", {}, "继承共享") }}</option>
              <option value="set">{{ t("table.batch.set", {}, "设为") }}</option>
            </select>
            <select v-if="batch.areaTypeAction === 'set'" v-model="batch.areaTypeValue" :disabled="commandBusy" :aria-label="t('table.batch.area-type-value', {}, '目标地块类型')">
              <option v-for="option in areaTypeOptions" :key="option.value" :value="option.value">{{ option.label }}</option>
            </select>
          </label>
          <label>
            <span>{{ t("field.tax", {}, "税收") }}</span>
            <select v-model="batch.taxAction" :disabled="commandBusy">
              <option value="keep">{{ t("table.batch.keep", {}, "保持") }}</option>
              <option v-if="batch.target === 'scenario'" value="inherit">{{ t("table.batch.inherit", {}, "继承共享") }}</option>
              <option value="set">{{ t("table.batch.fixed", {}, "固定值") }}</option>
              <option value="multiply">{{ t("table.batch.multiply", {}, "百分比") }}</option>
            </select>
            <SmartNumberControl v-if="batch.taxAction === 'set' || batch.taxAction === 'multiply'" :model-value="batch.taxValue" :min="batch.taxAction === 'multiply' ? 0 : -9999" :max="batch.taxAction === 'multiply' ? 1000 : 9999" :step="1" :value-suffix="batch.taxAction === 'multiply' ? '%' : ''" @update="batch.taxValue = Number($event)" />
          </label>
          <label>
            <span>{{ t("field.industry", {}, "工业") }}</span>
            <select v-model="batch.industryAction" :disabled="commandBusy">
              <option value="keep">{{ t("table.batch.keep", {}, "保持") }}</option>
              <option v-if="batch.target === 'scenario'" value="inherit">{{ t("table.batch.inherit", {}, "继承共享") }}</option>
              <option value="set">{{ t("table.batch.fixed", {}, "固定值") }}</option>
              <option value="multiply">{{ t("table.batch.multiply", {}, "百分比") }}</option>
            </select>
            <SmartNumberControl v-if="batch.industryAction === 'set' || batch.industryAction === 'multiply'" :model-value="batch.industryValue" :min="batch.industryAction === 'multiply' ? 0 : -9999" :max="batch.industryAction === 'multiply' ? 1000 : 9999" :step="1" :value-suffix="batch.industryAction === 'multiply' ? '%' : ''" @update="batch.industryValue = Number($event)" />
          </label>
        </div>

        <div v-if="sharedPartialClear" class="scenario-tax-batch-warning" role="alert">
          <AlertTriangle :size="17" aria-hidden="true" />{{ t("table.batch.shared-clear", {}, "共享模式下必须一次清除全部休眠覆盖。") }}
        </div>
        <div v-if="batch.target === 'shared' && !mapEconomyEditable" class="scenario-tax-batch-warning" role="alert">
          <AlertTriangle :size="17" aria-hidden="true" />{{ t("table.batch.map-unsupported", {}, "目标地图没有受验证的原生地块编辑能力。") }}
        </div>
        <div v-else-if="batch.target === 'shared'" class="scenario-tax-batch-warning" role="status">
          <AlertTriangle :size="17" aria-hidden="true" />{{ t("table.batch.shared-impact", {}, "共享地图写入会影响所有引用该地图且继承对应字段的场景。") }}
        </div>
        <div v-if="batch.operation === 'patch' && !patchHasMutation" class="scenario-tax-batch-warning" role="status">
          <AlertTriangle :size="17" aria-hidden="true" />{{ t("table.batch.no-change", {}, "至少选择一个字段变换。") }}
        </div>

        <footer>
          <button class="button button--primary" type="button" :disabled="!batchValid" @click="requestApply">
            {{ t("table.batch.apply", {}, "应用批处理") }}
          </button>
        </footer>
      </aside>
    </div>
    </section>
  </div>
  <ConfirmDialog
    v-if="confirming"
    :title="t('table.batch.confirm-title', {}, '确认批量修改')"
    :description="`${batchTargetLabel} · ${selectionCountLabel}`"
    :confirm-label="applying ? t('table.batch.applying', {}, '正在应用') : t('table.batch.confirm', {}, '应用')"
    :cancel-label="t('table.batch.cancel', {}, '取消')"
    :busy="applying"
    :danger="false"
    @close="confirming = false"
    @confirm="confirmApply"
  />
</template>
