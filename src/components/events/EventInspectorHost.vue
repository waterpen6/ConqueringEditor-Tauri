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
  eventInspectorSectionRegistry,
  provideEventInspectorContext,
  type EventInspectorSectionContribution
} from "../../event-inspectors";
import { useLocaleStore } from "../../stores/locale";
import type {
  CanonicalEventDefinition,
  CanonicalEventTriggerRules,
  CanonicalScenarioCountry,
  CapabilityEntry
} from "../../types/contracts";

interface LoadedSection {
  contribution: EventInspectorSectionContribution;
  component: Component | null;
  loading: boolean;
  error: string;
  loadId: number;
}

const props = defineProps<{
  event: CanonicalEventDefinition;
  capabilities: readonly CapabilityEntry[];
  disabled?: boolean;
  busyAction?: string | null;
  countries?: readonly CanonicalScenarioCountry[];
  events?: readonly CanonicalEventDefinition[];
  persistTrigger: (rules: CanonicalEventTriggerRules) => Promise<void>;
}>();
const emit = defineEmits<{
  update: [event: CanonicalEventDefinition];
  applyTrigger: [rules: CanonicalEventTriggerRules];
}>();

const locale = useLocaleStore();
const loadedSections = shallowRef<readonly LoadedSection[]>([]);
const disabled = computed(() => Boolean(props.disabled));
const busyAction = computed(() => props.busyAction ?? null);
const countries = computed(() => props.countries ?? []);
const events = computed(() => props.events ?? []);
let nextLoadId = 0;

provideEventInspectorContext({
  event: readonly(toRef(props, "event")),
  disabled: readonly(disabled),
  busyAction: readonly(busyAction),
  countries: readonly(countries),
  events: readonly(events),
  isCapabilitySupported,
  updateDraft,
  applyTrigger,
  translate: (key, params = {}, fallback) => locale.t(key, params, fallback)
});

watch(eventInspectorSectionRegistry.revision, synchronizeSections, { immediate: true });

function isCapabilitySupported(capability: string): boolean {
  return props.capabilities.some(
    (entry) => entry.capability === capability && entry.status === "supported"
  );
}

function updateDraft(event: CanonicalEventDefinition): void {
  if (disabled.value || busyAction.value) return;
  emit("update", event);
}

async function applyTrigger(rules: CanonicalEventTriggerRules): Promise<void> {
  if (
    disabled.value
    || busyAction.value
    || !isCapabilitySupported("scenario-event-trigger-edit")
  ) {
    return;
  }
  await props.persistTrigger(rules);
}

function synchronizeSections(): void {
  const previous = new Map(
    loadedSections.value.map((entry) => [entry.contribution.id, entry] as const)
  );
  const pending: LoadedSection[] = [];
  const next = eventInspectorSectionRegistry.list().map((contribution) => {
    const existing = previous.get(contribution.id);
    if (existing?.contribution === contribution) return existing;
    const entry: LoadedSection = {
      contribution,
      component: null,
      loading: true,
      error: "",
      loadId: ++nextLoadId
    };
    pending.push(entry);
    return entry;
  });
  loadedSections.value = next;
  pending.forEach((entry) => void loadSection(entry));
}

async function loadSection(entry: LoadedSection): Promise<void> {
  try {
    const component = await entry.contribution.component();
    if (!component) throw new Error("组件加载器没有返回 Vue 组件。");
    updateSection(entry, {
      ...entry,
      component: markRaw(component),
      loading: false,
      error: ""
    });
  } catch (error) {
    updateSection(entry, {
      ...entry,
      component: null,
      loading: false,
      error: error instanceof Error ? error.message : String(error)
    });
  }
}

function updateSection(expected: LoadedSection, replacement: LoadedSection): void {
  const index = loadedSections.value.findIndex(
    (entry) => entry.loadId === expected.loadId && entry.contribution === expected.contribution
  );
  if (index < 0) return;
  if (eventInspectorSectionRegistry.get(expected.contribution.id) !== expected.contribution) {
    return;
  }
  const next = loadedSections.value.slice();
  next[index] = replacement;
  loadedSections.value = next;
}

function retrySection(entry: LoadedSection): void {
  const index = loadedSections.value.indexOf(entry);
  if (index < 0) return;
  const replacement: LoadedSection = {
    ...entry,
    component: null,
    loading: true,
    error: "",
    loadId: ++nextLoadId
  };
  const next = loadedSections.value.slice();
  next[index] = replacement;
  loadedSections.value = next;
  void loadSection(replacement);
}

function label(contribution: EventInspectorSectionContribution): string {
  return contribution.labelKey
    ? locale.t(contribution.labelKey, {}, contribution.label)
    : contribution.label;
}
</script>

<template>
  <div class="event-inspector-host" :aria-busy="Boolean(busyAction)">
    <section
      v-for="entry in loadedSections"
      :key="entry.contribution.id"
      class="event-inspector-contribution"
      :aria-label="label(entry.contribution)"
    >
      <component :is="entry.component" v-if="entry.component" :key="entry.loadId" />
      <div v-else-if="entry.error" class="event-inspector-load-state event-inspector-load-state--error" role="alert">
        <AlertTriangle :size="18" aria-hidden="true" />
        <div>
          <strong>{{ locale.t("events.inspector.host.failed", { name: label(entry.contribution) }, `${label(entry.contribution)}加载失败`) }}</strong>
          <span>{{ entry.error }}</span>
        </div>
        <button class="button button--quiet" type="button" @click="retrySection(entry)">
          <RotateCcw :size="16" aria-hidden="true" />
          {{ locale.t("events.inspector.host.retry", {}, "重试") }}
        </button>
      </div>
      <div v-else class="event-inspector-load-state" role="status" aria-live="polite">
        <LoaderCircle class="operation-spinner" :size="18" aria-hidden="true" />
        <span>{{ locale.t("events.inspector.host.loading", { name: label(entry.contribution) }, `正在加载${label(entry.contribution)}`) }}</span>
      </div>
    </section>
  </div>
</template>
