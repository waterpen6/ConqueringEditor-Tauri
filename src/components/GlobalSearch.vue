<script setup lang="ts">
import { AlertTriangle, FileSearch2, LoaderCircle, Search, X } from "@lucide/vue";
import {
  nextTick,
  onBeforeUnmount,
  onMounted,
  ref,
  shallowRef,
  watch
} from "vue";
import { useDialogFocus } from "../composables/use-dialog-focus";
import { useEditorCommandRuntime } from "../composables/use-editor-command-runtime";
import {
  extensionRuntimeDiagnostics,
  runtimeErrorMessage,
  runtimeErrorName
} from "../extension-diagnostics";
import { editorModuleRegistry } from "../modules";
import {
  globalSearchProviderRegistry,
  type GlobalSearchActivationContext,
  type GlobalSearchProviderContribution,
  type GlobalSearchResult
} from "../search-providers";
import { useLocaleStore } from "../stores/locale";
import { useShellStore } from "../stores/shell";
import { useWorkspaceStore } from "../stores/workspace";

type SearchState = "prompt" | "loading" | "ready" | "empty" | "stale";

interface SearchRow {
  readonly key: string;
  readonly searchSequence: number;
  readonly normalizedQuery: string;
  readonly workspaceRevision: number;
  readonly providerOwnerId: string;
  readonly providerId: string;
  readonly providerLabel: string;
  readonly providerOrder: number;
  readonly providerGeneration: symbol;
  readonly result: GlobalSearchResult;
}

interface ProviderSearchOutcome {
  readonly provider: GlobalSearchProviderContribution;
  readonly ownerId: string;
  readonly generation: symbol;
  readonly results?: readonly GlobalSearchResult[];
  readonly error?: unknown;
}

const SEARCH_DELAY_MS = 120;
const PROVIDER_TIMEOUT_MS = 5_000;
const ACTIVATION_TIMEOUT_MS = 5_000;
const PER_PROVIDER_LIMIT = 40;
const TOTAL_RESULT_LIMIT = 60;
const MODULE_ID_PATTERN = /^[a-z][a-z0-9]*(?:-[a-z0-9]+)*$/;

const workspace = useWorkspaceStore();
const shell = useShellStore();
const locale = useLocaleStore();
const runtime = useEditorCommandRuntime();
const query = ref("");
const state = ref<SearchState>("prompt");
const rows = shallowRef<readonly SearchRow[]>([]);
const providerFailures = ref<readonly string[]>([]);
const selectedIndex = ref(-1);
const executing = ref(false);
const searchInput = ref<HTMLInputElement | null>(null);
const dialog = ref<HTMLElement | null>(null);
const { trapFocus } = useDialogFocus(dialog, () => searchInput.value);
let searchSequence = 0;
let searchController: AbortController | null = null;
let searchTimer: ReturnType<typeof setTimeout> | null = null;
let executionController: AbortController | null = null;

watch(
  [
    query,
    () => locale.locale,
    () => globalSearchProviderRegistry.revision.value,
    () => workspace.summary?.revision ?? -1
  ],
  (_current, previous) => {
    const registryChanged = previous !== undefined &&
      previous[2] !== globalSearchProviderRegistry.revision.value;
    if (registryChanged) executionController?.abort();
    scheduleSearch(registryChanged ? 0 : SEARCH_DELAY_MS);
  },
  { immediate: true }
);

watch(rows, (next) => {
  selectedIndex.value = next.length > 0 ? 0 : -1;
});

onMounted(() => nextTick(() => searchInput.value?.focus()));

onBeforeUnmount(() => {
  searchSequence += 1;
  searchController?.abort();
  searchController = null;
  executionController?.abort();
  executionController = null;
  if (searchTimer) clearTimeout(searchTimer);
  searchTimer = null;
});

function scheduleSearch(delay: number): void {
  searchSequence += 1;
  if (searchTimer) clearTimeout(searchTimer);
  searchController?.abort();
  const normalized = normalizeSearchText(query.value);
  if (!normalized) {
    rows.value = [];
    providerFailures.value = [];
    state.value = "prompt";
    return;
  }
  if (rows.value.length > 0) state.value = "stale";
  searchTimer = setTimeout(() => {
    searchTimer = null;
    void runSearch();
  }, delay);
}

async function runSearch(): Promise<void> {
  const rawQuery = query.value.trim();
  const normalizedQuery = normalizeSearchText(rawQuery);
  const providers = globalSearchProviderRegistry
    .list()
    .filter((provider) => normalizedQuery.length >= (provider.minimumQueryLength ?? 2));
  if (!normalizedQuery || providers.length === 0) {
    rows.value = [];
    providerFailures.value = [];
    state.value = "prompt";
    return;
  }

  const sequence = ++searchSequence;
  const workspaceRevision = workspace.summary?.revision ?? -1;
  const registryRevision = globalSearchProviderRegistry.revision.value;
  const controller = new AbortController();
  searchController?.abort();
  searchController = controller;
  rows.value = [];
  providerFailures.value = [];
  state.value = "loading";

  const outcomes = await Promise.all(
    providers.map((provider) => searchProvider(
      provider,
      rawQuery,
      normalizedQuery,
      locale.locale,
      controller.signal
    ))
  );

  if (
    controller.signal.aborted ||
    sequence !== searchSequence ||
    registryRevision !== globalSearchProviderRegistry.revision.value ||
    workspaceRevision !== (workspace.summary?.revision ?? -1) ||
    normalizedQuery !== normalizeSearchText(query.value)
  ) {
    if (!controller.signal.aborted) {
      state.value = "stale";
      scheduleSearch(0);
    }
    return;
  }

  const failures: string[] = [];
  const nextRows: SearchRow[] = [];
  const keys = new Set<string>();
  for (const outcome of outcomes) {
    if (outcome.error) {
      if (!isAbortError(outcome.error)) {
        failures.push(localizedProviderLabel(outcome.provider));
        extensionRuntimeDiagnostics.report({
          ownerId: outcome.ownerId,
          contributionId: outcome.provider.id,
          phase: "search-query",
          reason: runtimeErrorName(outcome.error) === "TimeoutError" ? "timeout" : "failure",
          message: runtimeErrorMessage(outcome.error, "Search provider failed")
        });
      }
      continue;
    }
    for (const result of outcome.results ?? []) {
      const key = `${outcome.provider.id}:${result.id}`;
      if (keys.has(key)) continue;
      keys.add(key);
      nextRows.push({
        key,
        searchSequence: sequence,
        normalizedQuery,
        workspaceRevision,
        providerOwnerId: outcome.ownerId,
        providerId: outcome.provider.id,
        providerLabel: localizedProviderLabel(outcome.provider),
        providerOrder: outcome.provider.order,
        providerGeneration: outcome.generation,
        result
      });
    }
  }

  nextRows.sort((left, right) =>
    (right.result.score ?? 0) - (left.result.score ?? 0) ||
    left.providerOrder - right.providerOrder ||
    left.result.title.localeCompare(right.result.title, locale.locale)
  );
  rows.value = Object.freeze(nextRows.slice(0, TOTAL_RESULT_LIMIT));
  providerFailures.value = Object.freeze(failures);
  state.value = rows.value.length > 0 ? "ready" : "empty";
}

async function searchProvider(
  provider: GlobalSearchProviderContribution,
  rawQuery: string,
  normalizedQuery: string,
  searchLocale: string,
  querySignal: AbortSignal
): Promise<ProviderSearchOutcome> {
  const ownerId = globalSearchProviderRegistry.ownerOf(provider.id) ?? "unknown-owner";
  const generation = globalSearchProviderRegistry.generationOf(provider.id);
  if (!generation) {
    return {
      provider,
      ownerId,
      generation: Symbol(provider.id),
      error: new Error("Provider 已卸载")
    };
  }

  const providerController = new AbortController();
  let timedOut = false;
  const abortFromQuery = () => providerController.abort();
  if (querySignal.aborted) abortFromQuery();
  else querySignal.addEventListener("abort", abortFromQuery, { once: true });
  const timeout = setTimeout(() => {
    timedOut = true;
    providerController.abort();
  }, PROVIDER_TIMEOUT_MS);
  const abortBoundary = rejectWhenAborted(
    providerController.signal,
    () => timedOut,
    "Provider search"
  );

  try {
    const result = await Promise.race([
      Promise.resolve(provider.search(Object.freeze({
        query: rawQuery,
        normalizedQuery,
        locale: searchLocale,
        limit: PER_PROVIDER_LIMIT,
        signal: providerController.signal
      }))),
      abortBoundary.promise
    ]);
    return {
      provider,
      ownerId,
      generation,
      results: validateProviderResults(provider.id, result)
    };
  } catch (error) {
    return { provider, ownerId, generation, error };
  } finally {
    clearTimeout(timeout);
    querySignal.removeEventListener("abort", abortFromQuery);
    abortBoundary.dispose();
  }
}

function rejectWhenAborted(
  signal: AbortSignal,
  timedOut: () => boolean,
  operation: string
): { promise: Promise<never>; dispose(): void } {
  let rejectPromise: ((reason: Error) => void) | null = null;
  const onAbort = () => {
    const error = new Error(`${operation} ${timedOut() ? "timed out" : "aborted"}`);
    error.name = timedOut() ? "TimeoutError" : "AbortError";
    rejectPromise?.(error);
  };
  const promise = new Promise<never>((_resolve, reject) => {
    rejectPromise = reject;
    if (signal.aborted) onAbort();
    else signal.addEventListener("abort", onAbort, { once: true });
  });
  return {
    promise,
    dispose() {
      signal.removeEventListener("abort", onAbort);
      rejectPromise = null;
    }
  };
}

async function execute(row: SearchRow): Promise<void> {
  if (executing.value) return;
  if (
    row.searchSequence !== searchSequence ||
    row.normalizedQuery !== normalizeSearchText(query.value) ||
    row.workspaceRevision !== (workspace.summary?.revision ?? -1) ||
    globalSearchProviderRegistry.generationOf(row.providerId) !== row.providerGeneration
  ) {
    state.value = "stale";
    scheduleSearch(0);
    return;
  }
  executing.value = true;
  const controller = new AbortController();
  executionController?.abort();
  executionController = controller;
  const activationContext: GlobalSearchActivationContext = Object.freeze({
    signal: controller.signal,
    isCurrent: () =>
      executionController === controller &&
      !controller.signal.aborted &&
      globalSearchProviderRegistry.generationOf(row.providerId) === row.providerGeneration
  });
  let timedOut = false;
  const timeout = setTimeout(() => {
    timedOut = true;
    controller.abort();
  }, ACTIVATION_TIMEOUT_MS);
  const abortBoundary = rejectWhenAborted(
    controller.signal,
    () => timedOut,
    "Search result activation"
  );
  try {
    await Promise.race([
      Promise.resolve(row.result.activate(runtime, activationContext)),
      abortBoundary.promise
    ]);
    if (!activationContext.isCurrent()) return;
    shell.closeGlobalSearch();
  } catch (error) {
    if (isAbortError(error)) return;
    if (runtimeErrorName(error) === "TimeoutError") {
      extensionRuntimeDiagnostics.report({
        ownerId: row.providerOwnerId,
        contributionId: row.providerId,
        phase: "search-activation",
        reason: "timeout",
        message: runtimeErrorMessage(error, "Search result activation timed out")
      });
      workspace.errorMessage = locale.t("global-search.activation-timeout");
      return;
    }
    if (controller.signal.aborted) return;
    const message = runtimeErrorMessage(error, "Search result activation failed");
    extensionRuntimeDiagnostics.report({
      ownerId: row.providerOwnerId,
      contributionId: row.providerId,
      phase: "search-activation",
      reason: "failure",
      message
    });
    workspace.errorMessage = message;
  } finally {
    clearTimeout(timeout);
    abortBoundary.dispose();
    if (executionController === controller) {
      executionController = null;
      executing.value = false;
    }
  }
}

function onSearchKeydown(event: KeyboardEvent): void {
  if (rows.value.length === 0) return;
  if (event.key === "ArrowDown") {
    event.preventDefault();
    selectedIndex.value = (selectedIndex.value + 1) % rows.value.length;
  } else if (event.key === "ArrowUp") {
    event.preventDefault();
    selectedIndex.value = (selectedIndex.value - 1 + rows.value.length) % rows.value.length;
  } else if (event.key === "Home") {
    event.preventDefault();
    selectedIndex.value = 0;
  } else if (event.key === "End") {
    event.preventDefault();
    selectedIndex.value = rows.value.length - 1;
  } else if (event.key === "Enter") {
    event.preventDefault();
    const row = rows.value[selectedIndex.value];
    if (row) void execute(row);
  }
}

function validateProviderResults(
  providerId: string,
  source: readonly GlobalSearchResult[]
): readonly GlobalSearchResult[] {
  if (!Array.isArray(source)) {
    throw new Error(`全局搜索 Provider ${providerId} 返回值不是数组。`);
  }
  const ids = new Set<string>();
  return source.map((candidate, index) => {
    if (!candidate || typeof candidate !== "object") {
      throw new Error(`全局搜索 Provider ${providerId} 的第 ${index + 1} 项无效。`);
    }
    if (
      typeof candidate.id !== "string" ||
      !candidate.id.trim() ||
      candidate.id.length > 256 ||
      ids.has(candidate.id)
    ) {
      throw new Error(`全局搜索 Provider ${providerId} 返回了无效或重复的结果 ID。`);
    }
    if (
      typeof candidate.title !== "string" ||
      !candidate.title.trim() ||
      candidate.title.length > 512
    ) {
      throw new Error(`全局搜索 Provider ${providerId} 返回了无效标题。`);
    }
    if (typeof candidate.moduleId !== "string" || !MODULE_ID_PATTERN.test(candidate.moduleId)) {
      throw new Error(`全局搜索 Provider ${providerId} 返回了无效模块 ID。`);
    }
    if (!editorModuleRegistry.has(candidate.moduleId)) {
      throw new Error(`全局搜索 Provider ${providerId} 返回了未注册模块。`);
    }
    if (candidate.score !== undefined && !Number.isFinite(candidate.score)) {
      throw new Error(`全局搜索 Provider ${providerId} 返回了无效相关度。`);
    }
    if (
      candidate.keywords !== undefined &&
      (!Array.isArray(candidate.keywords)
        || candidate.keywords.some((keyword: unknown) => typeof keyword !== "string"))
    ) {
      throw new Error(`全局搜索 Provider ${providerId} 返回了无效关键词。`);
    }
    if (typeof candidate.activate !== "function") {
      throw new Error(`全局搜索 Provider ${providerId} 返回的结果无法激活。`);
    }
    ids.add(candidate.id);
    return Object.freeze({
      ...candidate,
      keywords: candidate.keywords ? Object.freeze([...candidate.keywords]) : undefined
    });
  });
}

function localizedProviderLabel(provider: GlobalSearchProviderContribution): string {
  return provider.labelKey
    ? locale.t(provider.labelKey, {}, provider.label)
    : provider.label;
}

function providerFailureList(): string {
  return providerFailures.value.join(locale.locale.startsWith("zh") ? "、" : ", ");
}

function moduleLabel(moduleId: string): string {
  void editorModuleRegistry.revision.value;
  const module = editorModuleRegistry.get(moduleId);
  return module?.labelKey
    ? locale.t(module.labelKey, {}, module.label)
    : module?.label ?? locale.t(`module.${moduleId}.label`, {}, moduleId);
}

function resultDomId(index: number): string {
  return `global-search-result-${index}`;
}

function normalizeSearchText(value: string): string {
  return value.normalize("NFKC").trim().toLocaleLowerCase(locale.locale);
}

function isAbortError(error: unknown): boolean {
  return runtimeErrorName(error) === "AbortError";
}
</script>

<template>
  <div class="modal-backdrop global-search-backdrop" role="presentation" @mousedown.self="shell.closeGlobalSearch">
    <section
      ref="dialog"
      class="global-search glass-modal"
      role="dialog"
      aria-modal="true"
      aria-labelledby="global-search-title"
      tabindex="-1"
      @keydown="trapFocus"
      @keydown.esc.stop="shell.closeGlobalSearch"
    >
      <header>
        <FileSearch2 :size="20" aria-hidden="true" />
        <h2 id="global-search-title">{{ locale.t("global-search.title") }}</h2>
        <kbd>Esc</kbd>
        <button
          class="icon-button"
          type="button"
          :aria-label="locale.t('global-search.close')"
          :title="locale.t('global-search.close')"
          @click="shell.closeGlobalSearch"
        >
          <X :size="18" aria-hidden="true" />
        </button>
      </header>

      <label class="global-search-input">
        <Search :size="19" aria-hidden="true" />
        <span class="visually-hidden">{{ locale.t("global-search.search") }}</span>
        <input
          ref="searchInput"
          v-model="query"
          type="search"
          role="searchbox"
          autocomplete="off"
          :disabled="executing || state === 'stale'"
          :placeholder="locale.t('global-search.placeholder')"
          :aria-activedescendant="selectedIndex >= 0 ? resultDomId(selectedIndex) : undefined"
          :aria-controls="rows.length ? 'global-search-results' : undefined"
          @keydown="onSearchKeydown"
        />
        <LoaderCircle v-if="state === 'loading'" class="operation-spinner" :size="18" aria-hidden="true" />
      </label>

      <div class="global-search-status" role="status" aria-live="polite">
        <span v-if="state === 'ready'">{{ locale.t("global-search.result-count", { count: rows.length }) }}</span>
        <span v-else-if="state === 'loading'">{{ locale.t("global-search.loading") }}</span>
        <span v-else-if="state === 'stale'">{{ locale.t("global-search.stale") }}</span>
        <span v-else-if="state === 'empty'">{{ locale.t("global-search.empty") }}</span>
        <span v-else>{{ locale.t("global-search.prompt") }}</span>
      </div>

      <p v-if="providerFailures.length" class="global-search-warning" role="alert">
        <AlertTriangle :size="16" aria-hidden="true" />
        <span>{{ locale.t("global-search.provider-error", { providers: providerFailureList() }) }}</span>
      </p>

      <div
        v-if="rows.length"
        id="global-search-results"
        class="global-search-results"
        role="listbox"
        :aria-label="locale.t('global-search.available')"
      >
        <button
          v-for="(row, index) in rows"
          :id="resultDomId(index)"
          :key="row.key"
          type="button"
          role="option"
          :aria-selected="selectedIndex === index"
          :disabled="executing"
          @mouseenter="selectedIndex = index"
          @mousedown.prevent
          @click="execute(row)"
        >
          <span class="global-search-result-copy">
            <strong>{{ row.result.title }}</strong>
            <small v-if="row.result.subtitle">{{ row.result.subtitle }}</small>
          </span>
          <span class="global-search-result-meta">
            <span>{{ moduleLabel(row.result.moduleId) }}</span>
            <small>{{ row.providerLabel }}</small>
          </span>
        </button>
      </div>
    </section>
  </div>
</template>
