<script setup lang="ts">
import { AlertTriangle, LoaderCircle, RotateCcw } from "@lucide/vue";
import {
  computed,
  markRaw,
  readonly,
  shallowRef,
  toRef,
  watch,
  type Component
} from "vue";
import {
  eventWorkspaceViewRegistry,
  provideEventWorkspaceViewContext,
  readEventWorkspaceViewState,
  writeEventWorkspaceViewState,
  type EventWorkspaceViewContribution,
  type EventWorkspaceViewId
} from "../../event-workspace-views";
import { useLocaleStore } from "../../stores/locale";
import type {
  CapabilityEntry,
  EventAssetSummary,
  EventScenarioState
} from "../../types/contracts";

interface LoadedView {
  contribution: EventWorkspaceViewContribution | null;
  component: Component | null;
  loading: boolean;
  error: string;
  loadId: number;
}

const props = defineProps<{
  viewId: EventWorkspaceViewId;
  scenario: EventScenarioState;
  scenarioLabel: string;
  selectedEventIndex: number;
  disabled?: boolean;
  busyAction?: string | null;
  capabilities: readonly CapabilityEntry[];
  assets: readonly EventAssetSummary[];
  importId: string;
  revision?: number;
  stateScope: string;
}>();

const emit = defineEmits<{
  "update:scenario": [state: EventScenarioState];
  "update:selectedEventIndex": [index: number];
  "activate-view": [id: EventWorkspaceViewId];
  "open-event-editor": [index: number];
}>();

const locale = useLocaleStore();
const loaded = shallowRef<LoadedView>({
  contribution: null,
  component: null,
  loading: true,
  error: "",
  loadId: 0
});
const disabled = computed(() => Boolean(props.disabled));
const busyAction = computed(() => props.busyAction ?? null);
const scenario = toRef(props, "scenario");
const selectedEventIndex = toRef(props, "selectedEventIndex");
const capabilitySignature = computed(() => props.capabilities
  .map((entry) => `${entry.capability}:${entry.status}`)
  .sort()
  .join("|"));
let nextLoadId = 0;

provideEventWorkspaceViewContext({
  scenario: readonly(scenario),
  scenarioLabel: readonly(toRef(props, "scenarioLabel")),
  selectedEventIndex: readonly(selectedEventIndex),
  disabled: readonly(disabled),
  busyAction: readonly(busyAction),
  capabilities: readonly(toRef(props, "capabilities")),
  assets: readonly(toRef(props, "assets")),
  importId: readonly(toRef(props, "importId")),
  revision: readonly(toRef(props, "revision")),
  stateScope: props.stateScope,
  updateScenario,
  selectEvent,
  openEventEditor: (index) => emit("open-event-editor", index),
  activateView: (id) => emit("activate-view", id),
  isCapabilitySupported,
  readState: <T>(fallback: T, validate: (value: unknown) => value is T) => readEventWorkspaceViewState(
    props.viewId,
    props.stateScope,
    fallback,
    validate
  ),
  writeState: <T>(state: T) => writeEventWorkspaceViewState(
    props.viewId,
    props.stateScope,
    state
  ),
  translate: (key, params = {}, fallback) => locale.t(key, params, fallback)
});

watch(
  [eventWorkspaceViewRegistry.revision, () => props.viewId, capabilitySignature],
  synchronize,
  { immediate: true }
);

function updateScenario(state: EventScenarioState): void {
  if (disabled.value) return;
  emit("update:scenario", state);
}

function selectEvent(index: number): void {
  if (disabled.value || !Number.isInteger(index)) return;
  const max = Math.max(0, props.scenario.events.length - 1);
  emit("update:selectedEventIndex", Math.max(0, Math.min(index, max)));
}

function isCapabilitySupported(capability: string): boolean {
  return props.capabilities.some(
    (entry) => entry.capability === capability && entry.status === "supported"
  );
}

function synchronize(): void {
  const contribution = eventWorkspaceViewRegistry.get(props.viewId);
  const loadId = ++nextLoadId;
  if (!contribution) {
    loaded.value = {
      contribution: null,
      component: null,
      loading: false,
      error: "事件工作区视图未注册或已经卸载。",
      loadId
    };
    return;
  }
  if (contribution.capability && !isCapabilitySupported(contribution.capability)) {
    loaded.value = {
      contribution,
      component: null,
      loading: false,
      error: locale.t(
        "events.view.host.capability-missing",
        { capability: contribution.capability },
        `当前工程不支持事件工作区视图所需能力：${contribution.capability}`
      ),
      loadId
    };
    return;
  }
  const entry: LoadedView = {
    contribution,
    component: null,
    loading: true,
    error: "",
    loadId
  };
  loaded.value = entry;
  void load(entry);
}

async function load(entry: LoadedView): Promise<void> {
  try {
    const component = await entry.contribution?.component();
    if (!component) throw new Error("视图加载器没有返回 Vue 组件。");
    updateLoaded(entry, {
      ...entry,
      component: markRaw(component),
      loading: false,
      error: ""
    });
  } catch (error) {
    updateLoaded(entry, {
      ...entry,
      component: null,
      loading: false,
      error: error instanceof Error ? error.message : String(error)
    });
  }
}

function updateLoaded(expected: LoadedView, replacement: LoadedView): void {
  if (
    loaded.value.loadId !== expected.loadId
    || loaded.value.contribution !== expected.contribution
    || !expected.contribution
    || eventWorkspaceViewRegistry.get(expected.contribution.id) !== expected.contribution
  ) return;
  loaded.value = replacement;
}

function retry(): void {
  synchronize();
}

function label(contribution: EventWorkspaceViewContribution | null): string {
  if (!contribution) return props.viewId;
  return contribution.labelKey
    ? locale.t(contribution.labelKey, {}, contribution.label)
    : contribution.label;
}
</script>

<template>
  <section class="event-workspace-view-host" :aria-busy="loaded.loading || Boolean(busyAction)">
    <component
      :is="loaded.component"
      v-if="loaded.component"
      :key="loaded.loadId"
    />
    <div v-else-if="loaded.error" class="event-workspace-view-state event-workspace-view-state--error" role="alert">
      <AlertTriangle :size="19" aria-hidden="true" />
      <div>
        <strong>{{ locale.t("events.view.host.failed", { name: label(loaded.contribution) }, `${label(loaded.contribution)}加载失败`) }}</strong>
        <span>{{ loaded.error }}</span>
      </div>
      <button class="button button--quiet" type="button" @click="retry">
        <RotateCcw :size="16" aria-hidden="true" />
        {{ locale.t("events.view.host.retry", {}, "重试") }}
      </button>
    </div>
    <div v-else class="event-workspace-view-state" role="status" aria-live="polite">
      <LoaderCircle class="operation-spinner" :size="19" aria-hidden="true" />
      <span>{{ locale.t("events.view.host.loading", { name: label(loaded.contribution) }, `正在加载${label(loaded.contribution)}`) }}</span>
    </div>
  </section>
</template>
