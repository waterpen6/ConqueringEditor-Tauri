<script setup lang="ts">
import {
  Check,
  CircleOff,
  ChevronLeft,
  ChevronRight,
  ChevronDown,
  Copy,
  FolderOpen,
  GitBranch,
  LayoutTemplate,
  LoaderCircle,
  LockKeyhole,
  List,
  GripVertical,
  PencilLine,
  Plus,
  Power,
  Search,
  SlidersHorizontal,
  Trash2,
  X
} from "@lucide/vue";
import { computed, nextTick, onBeforeUnmount, onMounted, ref, shallowRef, watch } from "vue";
import { useEventLocalization } from "../../composables/use-event-localization";
import { useDialogFocus } from "../../composables/use-dialog-focus";
import { useModuleNavigation } from "../../composables/use-module-navigation";
import { useResizableSidebar } from "../../composables/use-resizable-sidebar";
import { useScenarioDisplayAliases } from "../../composables/use-scenario-display-aliases";
import { useWorkspaceLeaveGuard } from "../../composables/use-workspace-leave-guard";
import { extensionRuntimeDiagnostics } from "../../extension-diagnostics";
import {
  BATTLE_ENTRY_ATLASES_IMPORT_ID,
  battleEntrySprite
} from "../../features/battle-entry-atlases/model";
import {
  scenarioDisplayIdentity,
  scenarioAliasKey,
  type ScenarioDisplaySource,
  type ScenarioThumbnailRequest
} from "../../features/scenario-display/model";
import {
  allocateEventAssetTargetPath,
  eventAssetSlotRegistry,
  type EventAssetAttachRequest,
  type EventAssetRole
} from "../../event-assets";
import {
  cloneEventDefinition,
  cloneEventScenarioState,
  createEventDefinition,
  eventDisplayName,
  eventMatchesFeatureFilter,
  inferEventRoutingType,
  nextEventId,
  normalizeEventRouting,
  type EventFeatureFilter,
  scenarioDisplayKey
} from "../../event-nodes";
import {
  eventWorkspaceViewIdFromNavigationTarget,
  eventWorkspaceViewRegistry,
  type EventWorkspaceViewId
} from "../../event-workspace-views";
import { useShellStore } from "../../stores/shell";
import { useWorkspaceStore } from "../../stores/workspace";
import { cloneEventPopupStyle, createDefaultEventPopupLayout } from "../../event-popup";
import { workspaceLeaveGuardRegistry } from "../../workspace-leave-guards";
import { selectEventAssetFile } from "../../services/native-dialog";
import { isTauriRuntime } from "../../services/tauri-client";
import type {
  CanonicalEventPopupLayout,
  CanonicalEventAction,
  CanonicalEventDefinition,
  CanonicalEventScenario,
  CanonicalEventTriggerRules,
  CanonicalScenario,
  BattleEntryTitleLocale,
  BattlePresentationIdentity,
  EventPopupStyle,
  EventAttributes,
  EventScenarioState
} from "../../types/contracts";
import EventDetailsEditor from "./EventDetailsEditor.vue";
import EventRenameDialog from "./EventRenameDialog.vue";
import EventPopupStyleCatalogDialog from "./EventPopupStyleCatalogDialog.vue";
import EventSequenceThumbnail from "./EventSequenceThumbnail.vue";
import EventWorkspaceViewHost from "./EventWorkspaceViewHost.vue";
import DiscardChangesDialog from "../ui/DiscardChangesDialog.vue";
import ScenarioThumbnail from "../common/ScenarioThumbnail.vue";
import ScenarioRenameDialog from "../scenario/ScenarioRenameDialog.vue";
import ConfirmDialog from "../ui/ConfirmDialog.vue";

interface GlobalEventSearchMatch {
  readonly scenarioIndex: number;
  readonly eventIndex: number;
  readonly event: CanonicalEventDefinition;
}

type PendingEventEditorTransition =
  | { readonly kind: "scenario"; readonly index: number }
  | { readonly kind: "event"; readonly index: number }
  | { readonly kind: "view"; readonly id: EventWorkspaceViewId | "list" }
  | { readonly kind: "close-workflow-editor" };

interface EventItemContextTarget {
  readonly kind: "scenario" | "event";
  readonly index: number | null;
  readonly x: number;
  readonly y: number;
}

interface EventTreeRow {
  readonly event: CanonicalEventDefinition;
  readonly index: number;
  readonly depth: number;
  readonly matched: boolean;
  readonly hasChildren: boolean;
  readonly collapsed: boolean;
}

interface EventReorderPointer {
  readonly pointerId: number;
  readonly sourceIndex: number;
  readonly startX: number;
  readonly startY: number;
  readonly width: number;
  readonly label: string;
  readonly x: number;
  readonly y: number;
  readonly active: boolean;
}

interface ScenarioPickerEntry {
  readonly id: string;
  readonly source: ScenarioDisplaySource;
  readonly mode: CanonicalScenario["mode"];
  readonly fileName: string;
  readonly displayName: string;
  readonly countryCount: number;
  readonly thumbnailRequest: ScenarioThumbnailRequest | null;
  readonly titleRequest: ScenarioThumbnailRequest | null;
  readonly importId: string | null;
  readonly resourceId: string | null;
  readonly artifactPath: string;
}

const TRANSIENT_EVENT_GUARD_IDS = Object.freeze([
  "events.trigger-rule-draft",
  "events.popup-layout-draft"
]);
const EVENT_CONTROL_ACTION_TYPES = new Set([
  "disableEvent", "enableEvent", "resetEvent", "queueEvent", "cancelPendingEvent"
]);

const workspace = useWorkspaceStore();
const shell = useShellStore();
const { locale, t } = useEventLocalization();
const selectedScenarioIndex = ref(0);
const selectedEventIndex = ref(0);
const activeView = ref<EventWorkspaceViewId | "list">("list");
const search = ref("");
const featureFilter = ref<EventFeatureFilter>("all");
const draft = shallowRef<EventScenarioState | null>(null);
const baseline = ref("");
const popupDesignerOpen = ref(false);
const scenarioPickerOpen = ref(false);
const scenarioPickerSelectedIds = ref<ReadonlySet<string>>(new Set());
const createEventAfterScenarioBinding = ref(false);
const scenarioPaneCollapsed = ref(false);
const sequencePaneCollapsed = ref(false);
const draggingEventIndex = ref<number | null>(null);
const eventDropIndex = ref<number | null>(null);
const eventDropPosition = ref<"before" | "after">("before");
const eventReorderPointer = shallowRef<EventReorderPointer | null>(null);
const collapsedEventKeys = ref<ReadonlySet<string>>(new Set());
const pendingEditorTransition = shallowRef<PendingEventEditorTransition | null>(null);
const boundScenarioLoadAttempts = new Set<string>();
const assetDialogError = ref("");
const scenarioRemovalIndex = ref<number | null>(null);
const eventRemovalIndex = ref<number | null>(null);
const eventRenameIndex = ref<number | null>(null);
const itemContextMenu = shallowRef<EventItemContextTarget | null>(null);
const renameScenarioIndex = ref<number | null>(null);
const workflowEditorOpen = ref(false);
const workflowEditorDialog = ref<HTMLElement | null>(null);
const workflowEditorCloseButton = ref<HTMLButtonElement | null>(null);
const { trapFocus: trapWorkflowEditorFocus } = useDialogFocus(
  workflowEditorDialog,
  () => workflowEditorCloseButton.value
);
const localizedEventEditError = computed(() =>
  workspace.eventEditMessage
    ? locale.localizeMessage(workspace.eventEditMessage)
    : workspace.eventEditError
);
const visibleEventError = computed(() =>
  assetDialogError.value || localizedEventEditError.value
);
const {
  aliases: scenarioAliases,
  setAlias: setScenarioAlias
} = useScenarioDisplayAliases(() => workspace.summary?.rootPath);
const {
  adjust: adjustScenarioPane,
  beginResize: beginScenarioPaneResize,
  layoutStyle: scenarioPaneLayoutStyle,
  reset: resetScenarioPane
} = useResizableSidebar({
  storageKey: "conquering-editor.events.scenario-pane-width",
  initialWidth: 230,
  minWidth: 180,
  maxWidth: 430,
  cssVariable: "--event-scenario-pane-width"
});
const {
  adjust: adjustSequencePane,
  beginResize: beginSequencePaneResize,
  layoutStyle: sequencePaneLayoutStyle,
  reset: resetSequencePane
} = useResizableSidebar({
  storageKey: "conquering-editor.events.sequence-pane-width",
  initialWidth: 310,
  minWidth: 250,
  maxWidth: 560,
  cssVariable: "--event-sequence-pane-width"
});
const EVENT_STACKED_SCENARIO_MIN_HEIGHT = 140;
const EVENT_STACKED_SCENARIO_MAX_HEIGHT = 520;
const EVENT_STACKED_SCENARIO_INITIAL_HEIGHT = 260;
const EVENT_STACKED_SCENARIO_STORAGE_KEY = "conquering-editor.events.stacked-scenario-height";
const stackedScenarioPaneHeight = ref(readStoredStackedScenarioHeight());
let stackedPaneResizeActive = false;
let stackedPaneResizeOriginY = 0;
let stackedPaneResizeOriginHeight = stackedScenarioPaneHeight.value;
const eventLayoutStyle = computed(() => ({
  ...scenarioPaneLayoutStyle.value,
  ...sequencePaneLayoutStyle.value,
  "--event-stacked-scenario-height": `${stackedScenarioPaneHeight.value}px`
}));

const artifact = computed(() => workspace.importedEventArtifact);
const document = computed(() => artifact.value?.scenarioEvents ?? null);
const scenarios = computed(() => document.value?.scenarios ?? []);
const sourceScenario = computed(() => scenarios.value[selectedScenarioIndex.value] ?? null);
const selectedEvent = computed(() => draft.value?.events[selectedEventIndex.value] ?? null);
const boundScenarioResource = computed(() => {
  const fileName = sourceScenario.value?.attributes.file ?? sourceScenario.value?.attributes.name ?? "";
  if (!fileName) return null;
  const fileKey = scenarioAliasKey(fileName);
  return workspace.scenarioResources.find((entry) => scenarioAliasKey(entry.fileName) === fileKey) ?? null;
});
const boundScenarioArtifact = computed(() => {
  const fileName = sourceScenario.value?.attributes.file ?? sourceScenario.value?.attributes.name ?? "";
  if (!fileName) return null;
  const fileKey = scenarioAliasKey(fileName);
  return workspace.importedScenarioArtifacts.find((entry) =>
    entry.scenario && scenarioAliasKey(entry.scenario.fileName) === fileKey
  ) ?? null;
});
const boundScenario = computed(() => boundScenarioArtifact.value?.scenario ?? null);
const availableEventCountries = computed(() => {
  const result = new Map<string, CanonicalScenario["countries"][number]>();
  for (const country of boundScenario.value?.countries ?? []) result.set(country.id, country);
  for (const artifact of workspace.importedScenarioArtifacts) {
    for (const country of artifact.scenario?.countries ?? []) {
      if (!result.has(country.id)) result.set(country.id, country);
    }
  }
  return [...result.values()];
});
const availableEventAreas = computed(() => Object.values(boundScenario.value?.areas ?? {}));
const saveBusy = computed(() => workspace.busyAction === "replace-event-scenario");
const scenarioPickerSubmitting = computed(() =>
  workspace.busyAction === "append-event-scenarios"
  || workspace.busyAction === "create-event-document"
);
const triggerBusy = computed(() => workspace.busyAction === "set-event-trigger");
const assetBusy = computed(() =>
  workspace.busyAction === "put-event-asset" || workspace.busyAction === "remove-event-asset"
);
const popupLayoutBusy = computed(() => workspace.busyAction === "replace-event-popup-layout");
const popupDesignerBusy = computed(() => assetBusy.value || popupLayoutBusy.value);
const busy = computed(() => triggerBusy.value || popupDesignerBusy.value);
const eventModuleLoading = computed(() => workspace.busyAction === "autoload-module-events");
const assets = computed(() => artifact.value?.eventAssets ?? []);
const popupStyles = computed<readonly EventPopupStyle[]>(() => {
  const layout = artifact.value?.eventPopupLayout ?? createDefaultEventPopupLayout();
  return [cloneEventPopupStyle(layout), ...layout.styles.map(cloneEventPopupStyle)];
});
const draftFingerprint = computed(() => draft.value ? JSON.stringify(draft.value) : "");
const dirty = computed(() => draft.value !== null && draftFingerprint.value !== baseline.value);
const retainedEventDrafts = shallowRef(new Map<string, { snapshot: EventScenarioState; baseline: string; serialized: string }>());
const eventWrites = new Map<string, Promise<boolean>>();
const eventDraftKey = () => `${artifact.value?.importId}:${selectedScenarioIndex.value}`;
const autosaveFailed = ref(false);
let autosaveTimer: number | null = null;
let autosavePending = false;
let autosaveWriting = false;
let triggerWriting = false;
let autosavePromise: Promise<boolean> | null = null;
useWorkspaceLeaveGuard({
  id: "events.scenario-draft",
  moduleId: "events",
  label: "Scenario event draft",
  labelKey: "events.unsaved.scenario.title",
  description: "Event document changes have not been written to the controlled working copy.",
  descriptionKey: "events.unsaved.scenario.description",
  isBlocking: () => dirty.value || retainedEventDrafts.value.size > 0,
  save: saveScenario,
  discard: loadDraft
});
const eventCount = computed(() => scenarios.value.reduce((total, scenario) => total + scenario.events.length, 0));
const workspaceViews = computed(() => {
  void eventWorkspaceViewRegistry.revision.value;
  const capabilities = artifact.value?.capabilities ?? [];
  return eventWorkspaceViewRegistry.list().filter((view) =>
    !view.capability || capabilities.some(
      (entry) => entry.capability === view.capability && entry.status === "supported"
    )
  );
});
const viewStateScope = computed(() => {
  const importId = artifact.value?.importId ?? "unloaded";
  const scenario = sourceScenario.value;
  return [
    importId,
    scenario?.sourceIndex ?? selectedScenarioIndex.value,
    scenario?.attributes.file ?? `scenario-${selectedScenarioIndex.value}`
  ].join(":");
});
const lockedCount = computed(() => scenarios.value.reduce(
  (total, scenario) => total + scenario.events.filter((event) => event.extensionLocked).length,
  0
));
const eventTreeRows = computed<readonly EventTreeRow[]>(() => {
  const query = search.value.trim().toLocaleLowerCase();
  const events = draft.value?.events ?? [];
  const matches = new Set(events.flatMap((event, index) => {
    if (!eventMatchesFeatureFilter(event, featureFilter.value)) return [];
    if (query && !searchableEventText(event).toLocaleLowerCase().includes(query)) return [];
    return [index];
  }));
  const collapsed = new Set(events.flatMap((event, index) =>
    collapsedEventKeys.value.has(eventTreeKey(event, index)) ? [index] : []
  ));
  return buildEventTreeRows(
    events,
    matches,
    Boolean(query || featureFilter.value !== "all"),
    collapsed
  );
});
const globalSearchMatches = computed<readonly GlobalEventSearchMatch[]>(() => {
  const query = search.value.trim().toLocaleLowerCase();
  if (!query) return [];
  return scenarios.value.flatMap((scenario, scenarioIndex) => {
    const events = scenarioIndex === selectedScenarioIndex.value
      ? draft.value?.events ?? scenario.events
      : scenario.events;
    return events.flatMap((event, eventIndex) => {
      if (!eventMatchesFeatureFilter(event, featureFilter.value)) return [];
      return searchableEventText(event).toLocaleLowerCase().includes(query)
        ? [{ scenarioIndex, eventIndex, event }]
        : [];
    });
  });
});
const renameScenario = computed(() =>
  renameScenarioIndex.value === null
    ? null
    : scenarios.value[renameScenarioIndex.value] ?? null
);
const scenarioRemoval = computed(() =>
  scenarioRemovalIndex.value === null
    ? null
    : scenarios.value[scenarioRemovalIndex.value] ?? null
);
const eventRemoval = computed(() =>
  eventRemovalIndex.value === null
    ? null
    : draft.value?.events[eventRemovalIndex.value] ?? null
);
const eventRename = computed(() =>
  eventRenameIndex.value === null
    ? null
    : draft.value?.events[eventRenameIndex.value] ?? null
);
const runtimeScenarioEntries = computed(() => workspace.scenarioRuntimeIdentity?.entries ?? []);
const scenarioPickerEntries = computed<readonly ScenarioPickerEntry[]>(() => {
  const imported = workspace.importedScenarioArtifacts.filter(
    (entry): entry is typeof entry & { scenario: CanonicalScenario } => Boolean(entry.scenario)
  );
  const importedByPath = new Map(imported.map((entry) => [normalizedPath(entry.artifactPath), entry]));
  const result: ScenarioPickerEntry[] = workspace.scenarioResources.map((resource) => {
    const loaded = importedByPath.get(normalizedPath(resource.artifactPath)) ?? null;
    return scenarioPickerEntry(loaded ?? resource, loaded?.importId ?? null, resource.resourceId);
  });
  for (const entry of imported) {
    if (result.some((candidate) => normalizedPath(candidate.artifactPath) === normalizedPath(entry.artifactPath))) {
      continue;
    }
    result.push(scenarioPickerEntry(entry, entry.importId, null));
  }
  return result;
});
const scenarioPickerGroups = computed(() => ([
  {
    id: "battle",
    label: t("workspace.scenario-picker.battle", {}, "战役剧本"),
    entries: scenarioPickerEntries.value.filter((entry) => entry.mode === "battle")
  },
  {
    id: "conquest",
    label: t("workspace.scenario-picker.conquest", {}, "征服剧本"),
    entries: scenarioPickerEntries.value.filter((entry) => entry.mode === "conquest")
  }
].filter((group) => group.entries.length)));
const selectedScenarioPickerEntries = computed(() => scenarioPickerEntries.value.filter(
  (entry) => scenarioPickerSelectedIds.value.has(entry.id)
    && !scenarioAlreadyBound(entry.fileName)
));
const eventRemovalIndexes = computed(() => eventRemovalIndex.value === null
  ? []
  : descendantEventIndexes(draft.value?.events ?? [], eventRemovalIndex.value));
const eventRemovalBlockers = computed(() => {
  const events = draft.value?.events ?? [];
  const removedIndexes = new Set(eventRemovalIndexes.value);
  const removedIds = new Set(eventRemovalIndexes.value.flatMap((index) => {
    const id = events[index]?.attributes.id?.trim();
    return id ? [id] : [];
  }));
  if (!removedIds.size) return [] as string[];
  return events.flatMap((event, index) => {
    if (removedIndexes.has(index)) return [];
    return eventReferenceTargets(event).some((id) => removedIds.has(id))
      ? [displayEvent(event)]
      : [];
  });
});

watch(
  document,
  () => {
    if (autosaveWriting || triggerWriting || dirty.value) return;
    const maxIndex = Math.max(0, scenarios.value.length - 1);
    selectedScenarioIndex.value = Math.min(selectedScenarioIndex.value, maxIndex);
    const scenario = sourceScenario.value;
    const sourceState = scenario ? JSON.stringify(cloneEventScenarioState(scenario)) : "";
    if (draft.value && sourceState === baseline.value) return;
    loadDraft();
  },
  { immediate: true }
);

watch(selectedScenarioIndex, () => loadDraft());
watch(
  () => [
    sourceScenario.value?.attributes.file ?? sourceScenario.value?.attributes.name ?? "",
    workspace.summary?.rootPath ?? "",
    workspace.summary?.revision ?? 0,
    workspace.busyAction ?? "",
    workspace.backgroundOperationActive,
    workspace.scenarioResources.length,
    workspace.importedScenarioArtifacts.length
  ] as const,
  () => { void ensureBoundScenarioArtifact(); },
  { immediate: true }
);
watch(workspaceViews, ensureActiveView, { immediate: true });
watch(draftFingerprint, () => scheduleScenarioAutosave());
watch(() => workspace.displayHistoryEpoch, () => {
  loadDraft(false);
}, { flush: "post" });
watch(workflowEditorOpen, (open) => {
  if (open) void nextTick(() => workflowEditorCloseButton.value?.focus());
});
onMounted(() => {
  window.addEventListener("pointerdown", closeItemContextMenu);
  window.addEventListener("blur", closeItemContextMenu);
  window.addEventListener("resize", closeItemContextMenu);
  window.addEventListener("keydown", onContextMenuKeydown);
});
onBeforeUnmount(() => {
  window.removeEventListener("pointerdown", closeItemContextMenu);
  window.removeEventListener("blur", closeItemContextMenu);
  window.removeEventListener("resize", closeItemContextMenu);
  window.removeEventListener("keydown", onContextMenuKeydown);
  endStackedPaneResize();
  cancelEventPointerReorder();
  clearScenarioAutosaveTimer();
  if (dirty.value && !autosavePromise) void flushScenarioAutosave();
});

async function ensureBoundScenarioArtifact(): Promise<void> {
  const resource = boundScenarioResource.value;
  const attemptKey = [
    workspace.summary?.rootPath ?? "",
    workspace.summary?.revision ?? 0,
    resource?.resourceId ?? ""
  ].join("\u0000");
  if (
    !resource
    || boundScenario.value
    || boundScenarioLoadAttempts.has(attemptKey)
    || workspace.busyAction
    || workspace.backgroundOperationActive
    || !isTauriRuntime()
  ) return;
  boundScenarioLoadAttempts.add(attemptKey);
  await workspace.loadScenarioResource(resource.resourceId, false);
}

function ensureActiveView(): void {
  if (activeView.value === "list") return;
  if (!workspaceViews.value.some((view) => view.id === activeView.value)) {
    activeView.value = "list";
  }
}

function loadDraft(restoreRetained = true): void {
  clearScenarioAutosaveTimer();
  autosavePending = false;
  const scenario = sourceScenario.value;
  draft.value = scenario ? cloneEventScenarioState(scenario) : null;
  baseline.value = draft.value ? JSON.stringify(draft.value) : "";
  const retained = restoreRetained ? retainedEventDrafts.value.get(eventDraftKey()) : undefined;
  if (retained) {
    draft.value = cloneEventScenarioState(retained.snapshot);
    baseline.value = eventWrites.has(eventDraftKey()) ? retained.serialized : retained.baseline;
  }
  selectedEventIndex.value = Math.min(
    selectedEventIndex.value,
    Math.max(0, (draft.value?.events.length ?? 1) - 1)
  );
  scenarioRemovalIndex.value = null;
  eventRemovalIndex.value = null;
  eventRenameIndex.value = null;
  itemContextMenu.value = null;
  workflowEditorOpen.value = false;
  autosaveFailed.value = false;
}

async function selectScenario(
  index: number,
  isCurrent: () => boolean = () => true
): Promise<void> {
  if (index === selectedScenarioIndex.value || busy.value) return;
  if (transientEventBlockers().length) {
    if (!await workspace.captureDrafts()) return;
  }
  await completeScenarioSelection(index, isCurrent);
}

async function completeScenarioSelection(
  index: number,
  isCurrent: () => boolean = () => true
): Promise<void> {
  if (dirty.value) void saveScenario();
  if (!isCurrent()) return;
  selectedScenarioIndex.value = index;
  selectedEventIndex.value = 0;
}

useModuleNavigation("events", async (target, context) => {
  const viewId = eventWorkspaceViewIdFromNavigationTarget(target);
  if (viewId) {
    if (context.isCurrent()) selectView(viewId as EventWorkspaceViewId | "list");
    return;
  }
  if (target.kind === "scenario-event") {
    await focusEventTarget(target.params, context.signal, context.isCurrent);
  }
});

async function focusEventTarget(
  params: Readonly<Record<string, string | number | boolean>>,
  signal: AbortSignal,
  isCurrent: () => boolean
): Promise<void> {
  const importId = params.importId;
  const scenarioIndex = params.scenarioIndex;
  const eventIndex = params.eventIndex;
  const eventKey = params.eventKey;
  const eventSourceIndex = params.eventSourceIndex;
  if (
    typeof importId !== "string"
    || typeof scenarioIndex !== "number"
    || !Number.isInteger(scenarioIndex)
    || typeof eventIndex !== "number"
    || !Number.isInteger(eventIndex)
    || (eventKey !== undefined && typeof eventKey !== "string")
    || (eventSourceIndex !== undefined && (
      typeof eventSourceIndex !== "number"
      || !Number.isInteger(eventSourceIndex)
      || eventSourceIndex < 0
    ))
    || scenarioIndex < 0
    || eventIndex < 0
    || signal.aborted
    || !isCurrent()
    || artifact.value?.importId !== importId
  ) return;

  const sourceEvent = scenarios.value[scenarioIndex]?.events[eventIndex];
  if (!sourceEvent || !matchesEventTarget(sourceEvent, eventKey, eventSourceIndex)) return;

  await selectScenario(scenarioIndex, isCurrent);
  await nextTick();
  const currentSourceEvent = scenarios.value[scenarioIndex]?.events[eventIndex];
  if (
    signal.aborted
    || !isCurrent()
    || artifact.value?.importId !== importId
    || selectedScenarioIndex.value !== scenarioIndex
    || !currentSourceEvent
    || !matchesEventTarget(currentSourceEvent, eventKey, eventSourceIndex)
  ) return;
  search.value = "";
  featureFilter.value = "all";
  const targetIndex = resolveDraftEventIndex(eventIndex, eventKey, eventSourceIndex);
  if (targetIndex !== null) selectEvent(targetIndex);
}

function matchesEventTarget(
  event: CanonicalEventDefinition,
  eventKey: string | number | boolean | undefined,
  eventSourceIndex: string | number | boolean | undefined
): boolean {
  if (typeof eventSourceIndex === "number" && event.sourceIndex !== eventSourceIndex) return false;
  if (typeof eventKey === "string" && eventKey && stableEventKey(event) !== eventKey) return false;
  return true;
}

function resolveDraftEventIndex(
  fallbackIndex: number,
  eventKey: string | number | boolean | undefined,
  eventSourceIndex: string | number | boolean | undefined
): number | null {
  const events = draft.value?.events ?? [];
  const matches = typeof eventSourceIndex === "number"
    ? events
      .map((event, index) => ({ event, index }))
      .filter(({ event }) => event.sourceIndex === eventSourceIndex)
    : typeof eventKey === "string" && eventKey
      ? events
        .map((event, index) => ({ event, index }))
        .filter(({ event }) => stableEventKey(event) === eventKey)
      : [];
  if (matches.length === 1) return matches[0]?.index ?? null;
  if (matches.length > 1 || dirty.value) return null;
  return events[fallbackIndex] ? fallbackIndex : null;
}

function stableEventKey(event: CanonicalEventDefinition): string {
  return event.attributes.id || event.attributes.name || event.attributes.key || "";
}

function eventTreeKey(event: CanonicalEventDefinition, index: number): string {
  const scenario = sourceScenario.value ? scenarioFileName(sourceScenario.value) : "unbound";
  return `${scenarioAliasKey(scenario)}:${stableEventKey(event) || `index-${index}`}`;
}

function toggleEventBranch(index: number): void {
  const event = draft.value?.events[index];
  if (!event) return;
  const key = eventTreeKey(event, index);
  const next = new Set(collapsedEventKeys.value);
  if (next.has(key)) next.delete(key);
  else next.add(key);
  collapsedEventKeys.value = next;
}

function updateDraft(next: EventScenarioState): void {
  draft.value = next;
}

async function selectEvent(index: number): Promise<void> {
  if (index === selectedEventIndex.value || busy.value) return;
  if (transientEventBlockers().length) {
    if (!await workspace.captureDrafts()) return;
  }
  selectedEventIndex.value = index;
}

async function selectView(id: EventWorkspaceViewId | "list"): Promise<void> {
  if (busy.value || activeView.value === id) return;
  if (id !== "list" && !workspaceViews.value.some((view) => view.id === id)) return;
  if (transientEventBlockers().length) {
    if (!await workspace.captureDrafts()) return;
  }
  activeView.value = id;
}

function transientEventBlockers() {
  const selected = new Set(TRANSIENT_EVENT_GUARD_IDS);
  return workspaceLeaveGuardRegistry
    .listBlocking("events")
    .filter((blocker) => selected.has(blocker.contribution.id));
}

async function discardTransientAndContinue(): Promise<void> {
  const pending = pendingEditorTransition.value;
  if (!pending) return;
  const issues = workspaceLeaveGuardRegistry.discardBlocking(
    "events",
    TRANSIENT_EVENT_GUARD_IDS
  );
  issues.forEach((issue) => extensionRuntimeDiagnostics.report({
    ownerId: issue.ownerId,
    contributionId: issue.contributionId,
    phase: "workspace-leave",
    reason: "failure",
    message: issue.message
  }));
  if (issues.length || transientEventBlockers().length) {
    workspace.errorMessage = issues[0]?.message
      ?? t("workspace.unsaved-child.failed", {}, "局部草稿无法安全丢弃，已保留当前编辑位置。");
    return;
  }
  pendingEditorTransition.value = null;
  if (pending.kind === "scenario") {
    await completeScenarioSelection(pending.index);
  } else if (pending.kind === "event") {
    selectedEventIndex.value = pending.index;
  } else if (pending.kind === "view") {
    activeView.value = pending.id;
  } else {
    workflowEditorOpen.value = false;
  }
}

function openWorkflowEventEditor(index: number): void {
  if (!draft.value?.events[index] || busy.value) return;
  selectedEventIndex.value = index;
  workflowEditorOpen.value = true;
}

async function requestWorkflowEditorClose(): Promise<void> {
  if (transientEventBlockers().length) {
    if (!await workspace.captureDrafts()) return;
  }
  workflowEditorOpen.value = false;
}

function updateEvent(event: CanonicalEventDefinition): void {
  if (!draft.value) return;
  const events = [...draft.value.events];
  const previous = events[selectedEventIndex.value];
  const normalized = normalizeEventRouting(event);
  events[selectedEventIndex.value] = normalized;
  if (previous && previous.choices.length === normalized.choices.length) {
    const targetEventId = normalized.attributes.id?.trim() ?? "";
    const previousIds = new Set(previous.choices.map((choice) => choice.attributes.id?.trim() ?? ""));
    const nextIds = new Set(normalized.choices.map((choice) => choice.attributes.id?.trim() ?? ""));
    const renames = new Map<string, string>();
    previous.choices.forEach((choice, index) => {
      const previousId = choice.attributes.id?.trim() ?? "";
      const nextId = normalized.choices[index]?.attributes.id?.trim() ?? "";
      if (previousId && nextId && previousId !== nextId
          && !nextIds.has(previousId) && !previousIds.has(nextId)) {
        renames.set(previousId, nextId);
      }
    });
    if (targetEventId && renames.size) {
      for (let index = 0; index < events.length; index += 1) {
        events[index] = rewriteChoiceReferences(events[index]!, targetEventId, renames);
      }
    }
  }
  updateDraft({ ...draft.value, events });
}

function rewriteChoiceReferences(
  event: CanonicalEventDefinition,
  targetEventId: string,
  renames: ReadonlyMap<string, string>
): CanonicalEventDefinition {
  const triggerAttributes = { ...event.triggerAttributes };
  if (triggerAttributes.eventId?.trim() === targetEventId) {
    const nextChoiceId = renames.get(triggerAttributes.choiceId?.trim() ?? "");
    if (nextChoiceId) triggerAttributes.choiceId = nextChoiceId;
  }
  const conditions = event.conditions.map((condition) => {
    if (condition.attributes.type !== "eventChoice") return condition;
    const referencedEvent = condition.attributes.eventId?.trim()
      || condition.attributes.event?.trim()
      || "";
    if (referencedEvent !== targetEventId) return condition;
    const nextChoiceId = renames.get(condition.attributes.choiceId?.trim() ?? "");
    return nextChoiceId
      ? { ...condition, attributes: { ...condition.attributes, choiceId: nextChoiceId } }
      : condition;
  });
  return { ...event, triggerAttributes, conditions };
}

function updateEventAt(index: number, event: CanonicalEventDefinition): void {
  if (!draft.value || !draft.value.events[index]) return;
  const events = [...draft.value.events];
  events[index] = normalizeEventRouting(event);
  updateDraft({ ...draft.value, events });
}

function eventIsDisabled(event: CanonicalEventDefinition): boolean {
  return ["0", "false"].includes((event.attributes.enabled ?? "1").trim().toLowerCase());
}

function toggleEventDisabled(index: number): void {
  const event = draft.value?.events[index];
  if (!event || busy.value || event.extensionLocked) return;
  const attributes = { ...event.attributes };
  if (eventIsDisabled(event)) {
    delete attributes.enabled;
  } else {
    attributes.enabled = "0";
  }
  updateEventAt(index, { ...event, attributes });
  closeItemContextMenu();
}

function openScenarioContextMenu(event: MouseEvent, index: number): void {
  itemContextMenu.value = contextMenuTarget("scenario", index, event, 3);
}

function openEventContextMenu(event: MouseEvent, index: number): void {
  itemContextMenu.value = contextMenuTarget("event", index, event, 5);
}

function openScenarioPaneContextMenu(event: MouseEvent): void {
  itemContextMenu.value = contextMenuTarget("scenario", null, event, 1);
}

function openEventPaneContextMenu(event: MouseEvent): void {
  itemContextMenu.value = contextMenuTarget("event", null, event, 1);
}

function contextMenuTarget(
  kind: EventItemContextTarget["kind"],
  index: number | null,
  event: MouseEvent,
  itemCount: number
): EventItemContextTarget {
  const width = 210;
  const height = itemCount * 44 + 12;
  return {
    kind,
    index,
    x: Math.max(8, Math.min(event.clientX, window.innerWidth - width - 8)),
    y: Math.max(8, Math.min(event.clientY, window.innerHeight - height - 8))
  };
}

function closeItemContextMenu(): void {
  itemContextMenu.value = null;
}

function onContextMenuKeydown(event: KeyboardEvent): void {
  if (event.key === "Escape") closeItemContextMenu();
}

function contextEventIsDisabled(): boolean {
  const target = itemContextMenu.value;
  if (!target || target.kind !== "event" || target.index === null) return false;
  const event = draft.value?.events[target.index];
  return event ? eventIsDisabled(event) : false;
}

function requestScenarioRename(index: number): void {
  renameScenarioIndex.value = index;
  closeItemContextMenu();
}

function requestEventRename(index: number): void {
  const event = draft.value?.events[index];
  if (!event || busy.value || event.extensionLocked) return;
  eventRenameIndex.value = index;
  closeItemContextMenu();
}

function saveEventName(name: string, eventId: string): void {
  const index = eventRenameIndex.value;
  const event = index === null ? null : draft.value?.events[index] ?? null;
  if (index === null || !event || event.extensionLocked) return;
  const previousId = event.attributes.id?.trim() ?? "";
  const nextId = eventId.trim();
  if (!nextId || nextId !== previousId && draft.value?.events.some((candidate, candidateIndex) =>
    candidateIndex !== index && candidate.attributes.id?.trim() === nextId
  )) return;
  const events = (draft.value?.events ?? []).map((candidate, candidateIndex) => {
    const rewritten = previousId && previousId !== nextId
      ? rewriteEventReferences(candidate, previousId, nextId)
      : candidate;
    if (candidateIndex !== index) return normalizeEventRouting(rewritten);
    return normalizeEventRouting({
      ...rewritten,
      attributes: { ...rewritten.attributes, id: nextId, name }
    });
  });
  if (draft.value) updateDraft({ ...draft.value, events });
  eventRenameIndex.value = null;
}

function rewriteEventReferences(
  event: CanonicalEventDefinition,
  previousId: string,
  nextId: string
): CanonicalEventDefinition {
  const rewrite = (attributes: EventAttributes, names: readonly string[]): EventAttributes => {
    const next = { ...attributes };
    for (const name of names) if (next[name]?.trim() === previousId) next[name] = nextId;
    return next;
  };
  const rewriteAction = (action: CanonicalEventAction): CanonicalEventAction =>
    EVENT_CONTROL_ACTION_TYPES.has(action.attributes.type ?? "")
      ? { ...action, attributes: rewrite(action.attributes, ["eventId", "event"]) }
      : action;
  return {
    ...event,
    attributes: rewrite(event.attributes, ["prerequisite", "prerequisiteId", "fallbackEventId"]),
    triggerAttributes: rewrite(event.triggerAttributes, ["eventId"]),
    conditions: event.conditions.map((condition) => condition.attributes.type === "eventChoice"
      ? { ...condition, attributes: rewrite(condition.attributes, ["eventId", "event"]) }
      : condition),
    actions: event.actions.map(rewriteAction),
    choices: event.choices.map((choice) => ({
      ...choice,
      actions: choice.actions.map(rewriteAction)
    }))
  };
}

async function requestEventAsset(request: EventAssetAttachRequest): Promise<void> {
  const targetPath = await storeEventAsset(request.role);
  if (targetPath && request.attach) await attachEventAsset(request, targetPath);
}

async function storeEventAsset(role: EventAssetRole): Promise<string | null> {
  const slot = eventAssetSlotRegistry.get(role);
  if (!slot || busy.value) return null;
  assetDialogError.value = "";
  try {
    const sourcePath = await selectEventAssetFile(slot);
    if (!sourcePath) return null;
    if (!(await flushBeforeEventCommand())) return null;
    const targetPath = allocateEventAssetTargetPath(
      sourcePath,
      slot,
      assets.value.map((asset) => asset.relativePath)
    );
    if (!(await workspace.putEventAsset(sourcePath, targetPath))) {
      return null;
    }
    return targetPath;
  } catch (error) {
    assetDialogError.value = error instanceof Error ? error.message : String(error);
    return null;
  }
}

async function importPopupAsset(): Promise<string | null> {
  return storeEventAsset("popup-image");
}

async function savePopupLayout(layout: CanonicalEventPopupLayout): Promise<boolean> {
  assetDialogError.value = "";
  if (!(await flushBeforeEventCommand())) return false;
  return workspace.replaceEventPopupLayout(layout);
}

async function attachEventAsset(request: EventAssetAttachRequest, targetPath: string): Promise<void> {
  const current = selectedEvent.value;
  if (!current || current.extensionLocked) {
    await rollbackUnusedEventAsset(targetPath);
    return;
  }
  if (request.role === "notice-image") {
    const images = current.notice.images.map((image) => ({
      attributes: { ...image.attributes }
    }));
    if (request.imageIndex === null) {
      if (images.length >= 3) {
        await rollbackUnusedEventAsset(targetPath);
        return;
      }
      images.push({ attributes: { src: targetPath, fit: "contain" } });
    } else {
      const image = images[request.imageIndex];
      if (!image) {
        await rollbackUnusedEventAsset(targetPath);
        return;
      }
      images[request.imageIndex] = {
        attributes: { ...image.attributes, src: targetPath }
      };
    }
    updateEventAndSave({ ...current, notice: { ...current.notice, images } });
    return;
  }
  const attribute = ({
    background: "background",
    "popup-background": "popupBackground",
    audio: "audio"
  } as const)[request.role as Exclude<EventAssetRole, "notice-image" | "popup-image">];
  if (!attribute) {
    await rollbackUnusedEventAsset(targetPath);
    return;
  }
  updateEventAndSave({
    ...current,
    notice: {
      ...current.notice,
      attributes: { ...current.notice.attributes, [attribute]: targetPath }
    }
  });
}

function updateEventAndSave(event: CanonicalEventDefinition): void {
  updateEvent(event);
  clearScenarioAutosaveTimer();
  void flushScenarioAutosave();
}

async function rollbackUnusedEventAsset(relativePath: string): Promise<void> {
  await workspace.removeEventAsset(relativePath);
}

function addEvent(): void {
  if (!draft.value) {
    openScenarioPicker(true);
    return;
  }
  const event = validNewEvent(draft.value.events);
  const events = [...draft.value.events, event];
  updateDraft({ ...draft.value, events });
  selectedEventIndex.value = events.length - 1;
  closeItemContextMenu();
}

function duplicateEvent(index = selectedEventIndex.value): void {
  const current = draft.value?.events[index];
  if (!draft.value || !current || current.extensionLocked) return;
  const copy = normalizeEventRouting(cloneEventDefinition(current));
  copy.sourceIndex = null;
  copy.extensionLocked = false;
  copy.attributes.id = nextEventId(draft.value.events, "copy");
  const sourceName = displayEvent(current);
  copy.attributes.name = t("workspace.copy-name", { name: sourceName }, `${sourceName} 副本`);
  const events = [...draft.value.events];
  const branch = descendantEventIndexes(draft.value.events, index);
  const insertAt = Math.max(index, ...branch) + 1;
  events.splice(insertAt, 0, copy);
  updateDraft({ ...draft.value, events });
  selectedEventIndex.value = insertAt;
  closeItemContextMenu();
}

function requestEventRemoval(index = selectedEventIndex.value): void {
  const event = draft.value?.events[index];
  if (!event || busy.value || event.extensionLocked) return;
  eventRemovalIndex.value = index;
  closeItemContextMenu();
}

function deleteEvent(): void {
  const index = eventRemovalIndex.value;
  const current = index === null ? null : draft.value?.events[index] ?? null;
  if (!draft.value || index === null || !current || current.extensionLocked
      || eventRemovalBlockers.value.length > 0) return;
  const removed = new Set(eventRemovalIndexes.value);
  const selectedBefore = selectedEventIndex.value;
  const removedBeforeSelection = [...removed].filter((candidate) => candidate < selectedBefore).length;
  const events = draft.value.events.filter((_, candidate) => !removed.has(candidate));
  updateDraft({ ...draft.value, events });
  selectedEventIndex.value = removed.has(selectedBefore)
    ? Math.min(Math.max(0, index - removedBeforeSelection), Math.max(0, events.length - 1))
    : Math.min(selectedBefore - removedBeforeSelection, Math.max(0, events.length - 1));
  eventRemovalIndex.value = null;
}

function beginEventPointerReorder(index: number, event: PointerEvent): void {
  if (
    !canDragEvent(index)
    || eventReorderPointer.value
    || (event.pointerType === "mouse" && event.button !== 0)
  ) return;
  const row = (event.currentTarget as HTMLElement).closest<HTMLElement>(".event-sequence-item");
  const sourceEvent = draft.value?.events[index];
  if (!row || !sourceEvent) return;
  const bounds = row.getBoundingClientRect();
  draggingEventIndex.value = index;
  eventDropIndex.value = index;
  eventReorderPointer.value = {
    pointerId: event.pointerId,
    sourceIndex: index,
    startX: event.clientX,
    startY: event.clientY,
    width: bounds.width,
    label: displayEvent(sourceEvent),
    x: event.clientX,
    y: event.clientY,
    active: false
  };
  window.addEventListener("pointermove", trackEventPointerReorder, true);
  window.addEventListener("pointerup", finishEventPointerReorder, true);
  window.addEventListener("pointercancel", cancelEventPointerReorder, true);
  event.preventDefault();
}

function trackEventPointerReorder(event: PointerEvent): void {
  const state = eventReorderPointer.value;
  if (!state || state.pointerId !== event.pointerId) return;
  const active = state.active || Math.hypot(
    event.clientX - state.startX,
    event.clientY - state.startY
  ) >= 5;
  eventReorderPointer.value = {
    ...state,
    x: event.clientX,
    y: event.clientY,
    active
  };
  if (!active) return;
  event.preventDefault();
  const row = window.document.elementFromPoint(event.clientX, event.clientY)
    ?.closest<HTMLElement>(".event-sequence-item[data-event-index]");
  const index = Number(row?.dataset.eventIndex);
  if (!row || !Number.isInteger(index) || !canReorderEventBranch(state.sourceIndex, index)) {
    eventDropIndex.value = null;
    return;
  }
  eventDropIndex.value = index;
  const bounds = row.getBoundingClientRect();
  eventDropPosition.value = event.clientY >= bounds.top + bounds.height / 2 ? "after" : "before";
}

function finishEventPointerReorder(event: PointerEvent): void {
  const state = eventReorderPointer.value;
  if (!state || state.pointerId !== event.pointerId) return;
  const target = eventDropIndex.value;
  const position = eventDropPosition.value;
  const active = state.active;
  cancelEventPointerReorder();
  if (active && target !== null) reorderEventBranch(state.sourceIndex, target, position);
}

function cancelEventPointerReorder(): void {
  window.removeEventListener("pointermove", trackEventPointerReorder, true);
  window.removeEventListener("pointerup", finishEventPointerReorder, true);
  window.removeEventListener("pointercancel", cancelEventPointerReorder, true);
  eventReorderPointer.value = null;
  draggingEventIndex.value = null;
  eventDropIndex.value = null;
  eventDropPosition.value = "before";
}

function canDragEvent(index: number): boolean {
  if (
    busy.value
    || search.value.trim()
    || featureFilter.value !== "all"
    || !draft.value?.events[index]
  ) return false;
  return descendantEventIndexes(draft.value.events, index).every(
    (candidate) => !draft.value?.events[candidate]?.extensionLocked
  );
}

function eventParentReference(event: CanonicalEventDefinition | undefined): string {
  return event?.attributes.prerequisite?.trim()
    || event?.attributes.prerequisiteId?.trim()
    || "";
}

function canReorderEventBranch(source: number, target: number): boolean {
  if (!draft.value || source === target || !canDragEvent(source)) return false;
  const sourceEvent = draft.value.events[source];
  const targetEvent = draft.value.events[target];
  if (!sourceEvent || !targetEvent) return false;
  if (eventParentReference(sourceEvent) !== eventParentReference(targetEvent)) return false;
  return !descendantEventIndexes(draft.value.events, source).includes(target);
}

function reorderEventBranch(
  source: number,
  target: number,
  position: "before" | "after"
): void {
  if (!draft.value || !canReorderEventBranch(source, target)) return;
  const events = draft.value.events;
  const selected = events[selectedEventIndex.value];
  const all = new Set(events.map((_, index) => index));
  const treeOrder = buildEventTreeRows(events, all, false, new Set()).map((row) => row.index);
  const sourceBranch = new Set(descendantEventIndexes(events, source));
  const targetBranch = new Set(descendantEventIndexes(events, target));
  const moving = treeOrder.filter((index) => sourceBranch.has(index));
  const remaining = treeOrder.filter((index) => !sourceBranch.has(index));
  const targetPositions = remaining.flatMap((index, candidate) =>
    targetBranch.has(index) ? [candidate] : []
  );
  if (!moving.length || !targetPositions.length) return;
  const insertAt = position === "before"
    ? targetPositions[0]!
    : targetPositions[targetPositions.length - 1]! + 1;
  remaining.splice(insertAt, 0, ...moving);
  const reordered = remaining.map((index) => events[index]!).filter(Boolean);
  if (reordered.every((event, index) => event === events[index])) return;
  updateDraft({ ...draft.value, events: reordered });
  selectedEventIndex.value = selected ? Math.max(0, reordered.indexOf(selected)) : 0;
}

function onEventDragHandleKeydown(index: number, event: KeyboardEvent): void {
  if (event.key !== "ArrowUp" && event.key !== "ArrowDown") return;
  const rows = eventTreeRows.value;
  const position = rows.findIndex((row) => row.index === index);
  if (position < 0) return;
  const parent = eventParentReference(draft.value?.events[index]);
  const direction = event.key === "ArrowUp" ? -1 : 1;
  const sibling = rows
    .slice(direction < 0 ? 0 : position + 1, direction < 0 ? position : undefined)
    .filter((row) => eventParentReference(row.event) === parent)
    .at(direction < 0 ? -1 : 0);
  if (!sibling) return;
  reorderEventBranch(index, sibling.index, direction < 0 ? "before" : "after");
  event.preventDefault();
}

async function submitGlobalEventSearch(): Promise<void> {
  const match = globalSearchMatches.value[0];
  if (!match) return;
  await focusGlobalEventMatch(match);
}

async function focusGlobalEventMatch(match: GlobalEventSearchMatch): Promise<void> {
  if (busy.value) return;
  if (match.scenarioIndex !== selectedScenarioIndex.value) {
    await selectScenario(match.scenarioIndex);
    await nextTick();
  }
  if (selectedScenarioIndex.value !== match.scenarioIndex) return;
  const target = resolveDraftEventIndex(
    match.eventIndex,
    stableEventKey(match.event),
    match.event.sourceIndex ?? undefined
  );
  if (target === null) return;
  activeView.value = "list";
  selectEvent(target);
  await nextTick();
  window.document.querySelector<HTMLElement>(".event-details-editor")
    ?.focus({ preventScroll: true });
}

function onPaneResizeKeydown(
  pane: "scenario" | "sequence",
  event: KeyboardEvent
): void {
  if (event.key === "Home") {
    event.preventDefault();
    pane === "scenario" ? resetScenarioPane() : resetSequencePane();
    return;
  }
  const direction = event.key === "ArrowRight" ? 1 : event.key === "ArrowLeft" ? -1 : 0;
  if (!direction) return;
  event.preventDefault();
  const delta = direction * (event.shiftKey ? 32 : 8);
  pane === "scenario" ? adjustScenarioPane(delta) : adjustSequencePane(delta);
}

function beginStackedPaneResize(event: PointerEvent): void {
  if (event.button !== 0) return;
  event.preventDefault();
  stackedPaneResizeActive = true;
  stackedPaneResizeOriginY = event.clientY;
  stackedPaneResizeOriginHeight = stackedScenarioPaneHeight.value;
  window.addEventListener("pointermove", resizeStackedPane);
  window.addEventListener("pointerup", endStackedPaneResize, { once: true });
  window.addEventListener("pointercancel", endStackedPaneResize, { once: true });
  window.document.documentElement.classList.add("is-resizing-event-pane-height");
}

function resizeStackedPane(event: PointerEvent): void {
  if (!stackedPaneResizeActive) return;
  stackedScenarioPaneHeight.value = clampStackedScenarioHeight(
    stackedPaneResizeOriginHeight + event.clientY - stackedPaneResizeOriginY
  );
}

function endStackedPaneResize(): void {
  if (!stackedPaneResizeActive) return;
  stackedPaneResizeActive = false;
  window.removeEventListener("pointermove", resizeStackedPane);
  window.removeEventListener("pointerup", endStackedPaneResize);
  window.removeEventListener("pointercancel", endStackedPaneResize);
  window.document.documentElement.classList.remove("is-resizing-event-pane-height");
  persistStackedScenarioHeight();
}

function onStackedPaneResizeKeydown(event: KeyboardEvent): void {
  if (event.key === "Home") {
    event.preventDefault();
    resetStackedScenarioHeight();
    return;
  }
  const direction = event.key === "ArrowDown" ? 1 : event.key === "ArrowUp" ? -1 : 0;
  if (!direction) return;
  event.preventDefault();
  stackedScenarioPaneHeight.value = clampStackedScenarioHeight(
    stackedScenarioPaneHeight.value + direction * (event.shiftKey ? 32 : 8)
  );
  persistStackedScenarioHeight();
}

function resetStackedScenarioHeight(): void {
  stackedScenarioPaneHeight.value = EVENT_STACKED_SCENARIO_INITIAL_HEIGHT;
  persistStackedScenarioHeight();
}

function readStoredStackedScenarioHeight(): number {
  try {
    const stored = window.localStorage.getItem(EVENT_STACKED_SCENARIO_STORAGE_KEY);
    const parsed = stored === null ? Number.NaN : Number(stored);
    return clampStackedScenarioHeight(
      Number.isFinite(parsed) ? parsed : EVENT_STACKED_SCENARIO_INITIAL_HEIGHT
    );
  } catch {
    return EVENT_STACKED_SCENARIO_INITIAL_HEIGHT;
  }
}

function persistStackedScenarioHeight(): void {
  try {
    window.localStorage.setItem(
      EVENT_STACKED_SCENARIO_STORAGE_KEY,
      String(stackedScenarioPaneHeight.value)
    );
  } catch {
    
  }
}

function clampStackedScenarioHeight(value: number): number {
  return Math.max(
    EVENT_STACKED_SCENARIO_MIN_HEIGHT,
    Math.min(EVENT_STACKED_SCENARIO_MAX_HEIGHT, Math.round(value))
  );
}

async function saveScenario(): Promise<boolean> {
  clearScenarioAutosaveTimer();
  if (!draft.value || !sourceScenario.value || !dirty.value) {
    const results = await Promise.all([...eventWrites.values()]);
    return results.every(Boolean) && retainedEventDrafts.value.size === 0;
  }
  const snapshot = cloneEventScenarioState(draft.value);
  const serialized = draftFingerprint.value;
  const key = eventDraftKey();
  const epoch = workspace.displayHistoryEpoch;
  const previous = baseline.value;
  const retained = new Map(retainedEventDrafts.value);
  const entry = { snapshot, serialized, baseline: previous };
  retained.set(key, entry);
  retainedEventDrafts.value = retained;
  baseline.value = serialized;
  autosavePending = false;
  autosaveWriting = true;
  const write = workspace.replaceEventScenario(selectedScenarioIndex.value, snapshot);
  eventWrites.set(key, write);
  autosavePromise = write;
  let saved = false;
  let failedWithException = false;
  try {
    saved = await write;
    if (epoch === workspace.displayHistoryEpoch && eventDraftKey() === key) autosaveFailed.value = !saved;
    if (saved && retainedEventDrafts.value.get(key) === entry) {
      const next = new Map(retainedEventDrafts.value); next.delete(key); retainedEventDrafts.value = next;
    }
    return saved;
  } catch (error) {
    failedWithException = true;
    autosaveFailed.value = true;
    assetDialogError.value = error instanceof Error ? error.message : String(error);
    return false;
  } finally {
    if (autosavePromise === write) autosavePromise = null;
    if (eventWrites.get(key) === write) eventWrites.delete(key);
    autosaveWriting = eventWrites.size > 0;
    if (!saved && epoch === workspace.displayHistoryEpoch && eventDraftKey() === key && retainedEventDrafts.value.get(key) === entry) {
      baseline.value = previous;
      draft.value = snapshot;
    }
    if (!saved && !failedWithException && !localizedEventEditError.value) {
      assetDialogError.value = t(
        "workspace.autosave-failed",
        {},
        "事件草稿保存失败，当前修改仍保留在页面中。"
      );
    }
    if (saved && (autosavePending || dirty.value)) scheduleScenarioAutosave();
  }
}

async function flushBeforeEventCommand(): Promise<boolean> {
  clearScenarioAutosaveTimer();
  return saveScenario();
}

function scheduleScenarioAutosave(): void {
  if (!dirty.value || saveBusy.value) return;
  autosaveFailed.value = false;
  assetDialogError.value = "";
  if (autosaveTimer !== null) window.clearTimeout(autosaveTimer);
  void flushScenarioAutosave();
}

function clearScenarioAutosaveTimer(): void {
  if (autosaveTimer === null) return;
  window.clearTimeout(autosaveTimer);
  autosaveTimer = null;
}

async function flushScenarioAutosave(): Promise<void> {
  if (!dirty.value) return;
  if (triggerWriting || workspace.busyAction) {
    scheduleScenarioAutosave();
    return;
  }
  if (saveBusy.value) {
    autosavePending = true;
    return;
  }
  autosavePending = false;
  await saveScenario();
}

async function applyEventTrigger(rules: CanonicalEventTriggerRules): Promise<void> {
  if (!selectedEvent.value || busy.value) return;
  const importId = artifact.value?.importId;
  const scenarioIndex = selectedScenarioIndex.value;
  const eventIndex = selectedEventIndex.value;
  if (!(await flushBeforeEventCommand())) return;
  await nextTick();
  if (artifact.value?.importId !== importId || selectedScenarioIndex.value !== scenarioIndex
    || selectedEventIndex.value !== eventIndex) return;
  const event = selectedEvent.value;
  if (!event || event.extensionLocked) return;
  const before = sourceScenario.value?.events[eventIndex];
  if (!before) return;
  triggerWriting = true;
  try {
    if (!await workspace.setEventTrigger(scenarioIndex, eventIndex, rules)) return;
    await nextTick();
    const source = sourceScenario.value;
    const saved = source?.events[eventIndex];
    const current = draft.value?.events[eventIndex];
    if (artifact.value?.importId !== importId || selectedScenarioIndex.value !== scenarioIndex
      || !source || !saved || !current) return;
    
    
    const attributes = { ...current.attributes };
    for (const key of new Set([...Object.keys(before.attributes), ...Object.keys(saved.attributes)])) {
      if (before.attributes[key] === saved.attributes[key]) continue;
      if (saved.attributes[key] === undefined) delete attributes[key];
      else attributes[key] = saved.attributes[key];
    }
    baseline.value = JSON.stringify(cloneEventScenarioState(source));
    updateEventAt(eventIndex, {
      ...current,
      attributes,
      triggerAttributes: { ...saved.triggerAttributes }
    });
  } finally {
    triggerWriting = false;
    if (dirty.value) scheduleScenarioAutosave();
  }
}

function addScenario(): void {
  openScenarioPicker(false);
}

function openScenarioPicker(createEventAfterBinding: boolean): void {
  if (busy.value || saveBusy.value || scenarioPickerSubmitting.value) return;
  closeItemContextMenu();
  createEventAfterScenarioBinding.value = createEventAfterBinding;
  scenarioPickerSelectedIds.value = new Set();
  scenarioPickerOpen.value = true;
}

function closeScenarioPicker(): void {
  if (scenarioPickerSubmitting.value) return;
  scenarioPickerOpen.value = false;
  scenarioPickerSelectedIds.value = new Set();
  createEventAfterScenarioBinding.value = false;
}

function toggleScenarioPickerEntry(entry: ScenarioPickerEntry): void {
  if (
    scenarioPickerSubmitting.value
    || saveBusy.value
    || scenarioAlreadyBound(entry.fileName)
  ) return;
  const next = new Set(scenarioPickerSelectedIds.value);
  if (next.has(entry.id)) next.delete(entry.id);
  else next.add(entry.id);
  scenarioPickerSelectedIds.value = next;
}

async function bindSelectedScenarioEntries(): Promise<void> {
  const entries = selectedScenarioPickerEntries.value;
  if (!entries.length || scenarioPickerSubmitting.value || saveBusy.value) return;
  assetDialogError.value = "";
  if (!(await flushBeforeEventCommand())) return;
  const firstNewScenarioIndex = scenarios.value.length;
  const states = entries.map((entry, index): EventScenarioState => {
    const file = entry.fileName || `${nextScenarioFile().replace(/\.xml$/iu, "")}_${index + 1}.xml`;
    return {
      attributes: { file, mode: entry.mode },
      events: []
    };
  });
  const selectedIds = new Set(entries.map((entry) => entry.id));
  const shouldCreateEvent = createEventAfterScenarioBinding.value;
  const write = artifact.value
    ? workspace.appendEventScenarios(states)
    : workspace.createEventDocument(states);
  if (!(await write)) {
    scenarioPickerSelectedIds.value = selectedIds;
    scenarioPickerOpen.value = true;
    return;
  }
  await nextTick();
  scenarioPickerOpen.value = false;
  scenarioPickerSelectedIds.value = new Set();
  createEventAfterScenarioBinding.value = false;
  selectedScenarioIndex.value = Math.min(
    firstNewScenarioIndex,
    Math.max(0, scenarios.value.length - 1)
  );
  selectedEventIndex.value = 0;
  loadDraft();
  if (shouldCreateEvent && draft.value) addEvent();
}

function requestScenarioRemoval(index = selectedScenarioIndex.value): void {
  if (!scenarios.value[index] || busy.value || saveBusy.value) return;
  scenarioRemovalIndex.value = index;
  closeItemContextMenu();
}

async function deleteScenario(): Promise<void> {
  const index = scenarioRemovalIndex.value;
  const scenario = index === null ? null : scenarios.value[index] ?? null;
  if (!scenario || index === null || busy.value || saveBusy.value) return;
  if (!(await flushBeforeEventCommand())) return;
  scenarioRemovalIndex.value = null;
  const removal = workspace.replaceEventScenario(index, null);
  await nextTick();
  if (selectedScenarioIndex.value > index) selectedScenarioIndex.value -= 1;
  selectedScenarioIndex.value = Math.min(selectedScenarioIndex.value, Math.max(0, scenarios.value.length - 1));
  selectedEventIndex.value = 0;
  loadDraft();
  await removal;
}

function validNewEvent(existing: readonly CanonicalEventDefinition[]): CanonicalEventDefinition {
  return createEventDefinition(nextEventId(existing), {
    name: t("workspace.new-event-name", {}, "新事件"),
    noticeTitle: t("workspace.new-event-notice-title", {}, "战报")
  });
}

function nextScenarioFile(): string {
  const used = new Set(scenarios.value.map((scenario) => scenario.attributes.file));
  let index = scenarios.value.length + 1;
  while (used.has(`conquest_${index}.xml`)) index += 1;
  return `conquest_${index}.xml`;
}

function displayScenario(scenario: CanonicalEventScenario): string {
  const fileName = scenario.attributes.file ?? scenario.attributes.name ?? "";
  return scenarioAliases.value[scenarioAliasKey(fileName)] || scenarioDisplayKey(
    scenario,
    t(
      "workspace.scenario-fallback",
      { index: scenario.sourceIndex + 1 },
      `剧本绑定 ${scenario.sourceIndex + 1}`
    )
  );
}

function scenarioFileName(scenario: CanonicalEventScenario): string {
  return scenario.attributes.file ?? scenario.attributes.name ?? "";
}

function saveScenarioAlias(name: string): void {
  const index = renameScenarioIndex.value;
  if (index === null) return;
  const scenario = scenarios.value[index];
  if (scenario) setScenarioAlias(scenarioFileName(scenario), name);
}

function scenarioArtifact(scenario: CanonicalEventScenario): ScenarioDisplaySource | null {
  const fileName = scenario.attributes.file ?? scenario.attributes.name ?? "";
  return workspace.importedScenarioArtifacts.find((entry) =>
    entry.scenario && scenarioAliasKey(entry.scenario.fileName) === scenarioAliasKey(fileName)
  ) ?? workspace.scenarioResources.find((entry) =>
    scenarioAliasKey(entry.fileName) === scenarioAliasKey(fileName)
  ) ?? null;
}

function scenarioThumbnail(scenario: CanonicalEventScenario) {
  const artifact = scenarioArtifact(scenario);
  return artifact
    ? scenarioDisplayIdentity(artifact, runtimeScenarioEntries.value, scenarioAliases.value)
      .thumbnailRequest
    : null;
}

function displayEvent(event: CanonicalEventDefinition): string {
  return eventDisplayName(event, t("details.unnamed", {}, "未命名事件"));
}

function eventBody(event: CanonicalEventDefinition): string {
  return event.notice.attributes.body
    || event.notice.attributes.text
    || event.notice.attributes.title
    || event.attributes.description
    || t("workspace.event-body-empty", {}, "暂无事件正文");
}

function eventThumbnailAsset(event: CanonicalEventDefinition) {
  const requestedPath = event.notice.images[0]?.attributes.src
    || event.notice.attributes.background
    || event.notice.attributes.popupBackground;
  if (!requestedPath) return null;
  const normalized = requestedPath.replace(/\\/gu, "/").toLocaleLowerCase();
  return assets.value.find((asset) =>
    asset.kind !== "media-audio"
    && asset.kind !== "popup-layout"
    && asset.relativePath.replace(/\\/gu, "/").toLocaleLowerCase() === normalized
  ) ?? null;
}

function searchableEventText(event: CanonicalEventDefinition): string {
  return [
    event.attributes.id,
    event.attributes.name,
    inferEventRoutingType(event),
    event.attributes.description,
    event.notice.attributes.title,
    event.notice.attributes.body,
    event.notice.attributes.text
  ].filter(Boolean).join("\n");
}

function scenarioPickerEntry(
  source: ScenarioDisplaySource,
  importId: string | null,
  resourceId: string | null
): ScenarioPickerEntry {
  const identity = scenarioDisplayIdentity(source, runtimeScenarioEntries.value, scenarioAliases.value);
  const scenario = "scenario" in source ? source.scenario : null;
  const mode = scenario?.mode ?? ("mode" in source ? source.mode : "battle");
  const countries = scenario?.countries.length
    ?? ("countries" in source ? source.countries.length : 0);
  return {
    id: importId ?? resourceId ?? source.artifactPath,
    source,
    mode,
    fileName: identity.xmlFileName,
    displayName: identity.displayName,
    countryCount: countries,
    thumbnailRequest: identity.thumbnailRequest,
    titleRequest: scenarioTitleRequest(identity),
    importId,
    resourceId,
    artifactPath: source.artifactPath
  };
}

function scenarioTitleRequest(
  identity: ReturnType<typeof scenarioDisplayIdentity>
): ScenarioThumbnailRequest | null {
  const battle = battlePresentationIdentity(identity);
  if (!battle) return null;
  const preferred = currentBattleTitleLocale(locale.locale);
  const atlases = workspace.battleEntryAtlases;
  const titleLocale = !atlases || battleEntrySprite(atlases, battle, "title", preferred)
    ? preferred
    : battleEntrySprite(atlases, battle, "title", "default")
      ? "default"
      : null;
  if (!titleLocale) return null;
  return {
    resourceId: BATTLE_ENTRY_ATLASES_IMPORT_ID,
    selector: { kind: "title", identity: battle, locale: titleLocale }
  };
}

function battlePresentationIdentity(
  identity: ReturnType<typeof scenarioDisplayIdentity>
): BattlePresentationIdentity | null {
  if (
    identity.runtime?.mode === "battle"
    && identity.runtime.series
    && identity.runtime.level !== undefined
  ) return { series: identity.runtime.series, level: identity.runtime.level };
  const match = /^battle_(axis|allies|wto|nato)(\d+)\.xml$/iu.exec(identity.xmlFileName);
  return match
    ? { series: match[1]!.toLocaleLowerCase("en-US"), level: Number(match[2]) }
    : null;
}

function currentBattleTitleLocale(value: string): BattleEntryTitleLocale {
  if (value === "zh-TW") return "zhTw";
  if (value === "en-US") return "default";
  if (value === "ja-JP") return "ja";
  if (value === "ko-KR") return "ko";
  if (value === "ru-RU") return "ru";
  return "zhCn";
}

function normalizedPath(value: string): string {
  return value.replace(/\\/gu, "/").replace(/\/+$/gu, "").toLocaleLowerCase();
}

function scenarioAlreadyBound(fileName: string): boolean {
  return scenarios.value.some((entry) =>
    scenarioAliasKey(entry.attributes.file ?? entry.attributes.name ?? "") === scenarioAliasKey(fileName)
  );
}

function buildEventTreeRows(
  events: readonly CanonicalEventDefinition[],
  matches: ReadonlySet<number>,
  filtered: boolean,
  collapsedIndexes: ReadonlySet<number>
): EventTreeRow[] {
  const byId = new Map<string, number>();
  events.forEach((event, index) => {
    const id = event.attributes.id?.trim();
    if (id && !byId.has(id)) byId.set(id, index);
  });
  const parentByChild = new Map<number, number>();
  const childrenByParent = new Map<number, number[]>();
  events.forEach((event, index) => {
    const prerequisite = event.attributes.prerequisite?.trim()
      || event.attributes.prerequisiteId?.trim()
      || "";
    const parent = prerequisite ? byId.get(prerequisite) : undefined;
    if (parent === undefined || parent === index) return;
    parentByChild.set(index, parent);
    const children = childrenByParent.get(parent) ?? [];
    children.push(index);
    childrenByParent.set(parent, children);
  });
  const included = filtered ? new Set(matches) : new Set(events.map((_, index) => index));
  if (filtered) {
    for (const index of matches) {
      let parent = parentByChild.get(index);
      const visited = new Set<number>();
      while (parent !== undefined && !visited.has(parent)) {
        visited.add(parent);
        included.add(parent);
        parent = parentByChild.get(parent);
      }
    }
  }
  const rows: EventTreeRow[] = [];
  const placed = new Set<number>();
  const hideBranch = (index: number, active: ReadonlySet<number>): void => {
    if (placed.has(index) || active.has(index) || !included.has(index)) return;
    placed.add(index);
    const nextActive = new Set(active).add(index);
    for (const child of childrenByParent.get(index) ?? []) {
      hideBranch(child, nextActive);
    }
  };
  const visit = (index: number, depth: number, active: ReadonlySet<number>): void => {
    if (placed.has(index) || !included.has(index)) return;
    const event = events[index];
    if (!event) return;
    placed.add(index);
    const nextActive = new Set(active).add(index);
    const children = (childrenByParent.get(index) ?? []).filter((child) =>
      included.has(child) && !nextActive.has(child)
    );
    const collapsed = !filtered && collapsedIndexes.has(index) && children.length > 0;
    rows.push({
      event,
      index,
      depth,
      matched: matches.has(index),
      hasChildren: children.length > 0,
      collapsed
    });
    if (collapsed) children.forEach((child) => hideBranch(child, nextActive));
    else children.forEach((child) => visit(child, depth + 1, nextActive));
  };
  events.forEach((_, index) => {
    if (included.has(index) && !parentByChild.has(index)) visit(index, 0, new Set());
  });
  events.forEach((_, index) => {
    if (included.has(index) && !placed.has(index)) visit(index, 0, new Set());
  });
  return rows;
}

function descendantEventIndexes(
  events: readonly CanonicalEventDefinition[],
  rootIndex: number
): number[] {
  if (!events[rootIndex]) return [];
  const byId = new Map<string, number>();
  events.forEach((event, index) => {
    const id = event.attributes.id?.trim();
    if (id && !byId.has(id)) byId.set(id, index);
  });
  const children = new Map<number, number[]>();
  events.forEach((event, index) => {
    const prerequisite = event.attributes.prerequisite?.trim()
      || event.attributes.prerequisiteId?.trim()
      || "";
    const parent = prerequisite ? byId.get(prerequisite) : undefined;
    if (parent === undefined || parent === index) return;
    const entries = children.get(parent) ?? [];
    entries.push(index);
    children.set(parent, entries);
  });
  const result: number[] = [];
  const visit = (index: number): void => {
    if (result.includes(index)) return;
    result.push(index);
    for (const child of children.get(index) ?? []) visit(child);
  };
  visit(rootIndex);
  return result.sort((left, right) => left - right);
}

function eventRemovalDescription(): string {
  if (!eventRemoval.value) return "";
  if (eventRemovalBlockers.value.length > 0) {
    const preview = eventRemovalBlockers.value.slice(0, 3).join("、");
    const remaining = eventRemovalBlockers.value.length - Math.min(3, eventRemovalBlockers.value.length);
    return `不能删除：分支外的 ${preview}${remaining > 0 ? ` 等 ${eventRemovalBlockers.value.length} 个事件` : ""} 仍引用该事件或其子事件。请先清理这些引用。`;
  }
  const descendants = Math.max(0, eventRemovalIndexes.value.length - 1);
  return descendants > 0
    ? t(
      "workspace.event-delete-branch-confirm",
      { name: displayEvent(eventRemoval.value), count: descendants },
      `删除事件“${displayEvent(eventRemoval.value)}”及其 ${descendants} 个子事件？整个触发分支会一并删除。`
    )
    : t(
      "workspace.event-delete-confirm",
      { name: displayEvent(eventRemoval.value) },
      `删除事件“${displayEvent(eventRemoval.value)}”？`
    );
}

function eventReferenceTargets(event: CanonicalEventDefinition): string[] {
  const targets = [
    event.attributes.prerequisite,
    event.attributes.prerequisiteId,
    event.attributes.fallbackEventId,
    event.triggerAttributes.eventId
  ];
  for (const condition of event.conditions) {
    if (condition.attributes.type === "eventChoice") {
      targets.push(condition.attributes.eventId, condition.attributes.event);
    }
  }
  for (const action of [
    ...event.actions,
    ...event.choices.flatMap((choice) => choice.actions)
  ]) {
    if (EVENT_CONTROL_ACTION_TYPES.has(action.attributes.type ?? "")) {
      targets.push(action.attributes.eventId, action.attributes.event);
    }
  }
  return targets.flatMap((target) => target?.trim() ? [target.trim()] : []);
}
</script>

<template>
  <section class="event-workspace solid-surface" :aria-busy="busy || saveBusy || eventModuleLoading">
    <header class="event-workspace-header">
      <div>
        <p class="eyebrow">{{ t("workspace.eyebrow", {}, "WC2 事件系统") }}</p>
        <h1>{{ document?.fileName ?? t("workspace.default-title", {}, "事件编排") }}</h1>
        <p>{{ t("workspace.summary", { scenarioCount: scenarios.length, eventCount, lockedCount }, `${scenarios.length} 个剧本绑定 · ${eventCount} 个事件 · ${lockedCount} 个扩展锁定`) }}</p>
      </div>
      <div class="event-workspace-actions">
        <form class="event-global-search" role="search" @submit.prevent="submitGlobalEventSearch">
          <label class="workspace-search">
            <Search :size="16" aria-hidden="true" />
            <span class="visually-hidden">{{ t("workspace.search-all", {}, "搜索全部剧本事件") }}</span>
            <input
              v-model="search"
              type="search"
              :placeholder="t('workspace.search-all', {}, '搜索全部事件，回车定位')"
            />
          </label>
          <label class="event-global-feature-filter workspace-filter">
            <SlidersHorizontal :size="15" aria-hidden="true" />
            <span class="visually-hidden">{{ t("workspace.filter-aria", {}, "筛选事件功能") }}</span>
            <select v-model="featureFilter">
              <option value="all">{{ t("workspace.filter-all", {}, "全部事件") }}</option>
              <option value="opening">{{ t("workspace.filter-opening", {}, "开局触发") }}</option>
              <option value="prerequisite">{{ t("workspace.filter-prerequisite", {}, "有前置事件") }}</option>
              <option value="condition">{{ t("workspace.filter-condition", {}, "有触发条件") }}</option>
              <option value="decision">{{ t("workspace.filter-decision", {}, "玩家决议") }}</option>
            </select>
            <ChevronDown class="workspace-filter-chevron" :size="15" aria-hidden="true" />
          </label>
          <span v-if="search.trim()" class="event-global-search-count" aria-live="polite">
            {{ globalSearchMatches.length }}
          </span>
        </form>
        <nav class="event-view-tabs" :aria-label="t('workspace.views-aria', {}, '事件工作区视图')">
          <button
            class="event-view-tab"
            type="button"
            :class="{ 'is-active': activeView === 'list' }"
            :aria-pressed="activeView === 'list'"
            @click="selectView('list')"
          >
            <List :size="16" aria-hidden="true" />{{ t("workspace.view-list", {}, "列表") }}
          </button>
          <button
            v-for="view in workspaceViews"
            :key="view.id"
            class="event-view-tab"
            type="button"
            :class="{ 'is-active': activeView === view.id }"
            :aria-pressed="activeView === view.id"
            :title="view.descriptionKey ? t(view.descriptionKey, {}, view.description) : view.description"
            @click="selectView(view.id)"
          >
            <GitBranch :size="16" aria-hidden="true" />
            {{ view.labelKey ? t(view.labelKey, {}, view.label) : view.label }}
          </button>
        </nav>
        <div class="event-workspace-tools">
          <button
            class="button button--quiet"
            type="button"
            :disabled="busy"
            :aria-label="t('workspace.popup-designer', {}, '弹窗设计器')"
            :title="t('workspace.popup-designer', {}, '弹窗设计器')"
            @click="popupDesignerOpen = true"
          >
            <LayoutTemplate :size="17" aria-hidden="true" />
            <span>{{ t("workspace.popup-designer", {}, "弹窗设计器") }}</span>
          </button>
          <button
            class="button button--quiet"
            type="button"
            :disabled="busy"
            :aria-label="locale.t('module.asset-library.label', {}, '素材库')"
            :title="locale.t('module.asset-library.label', {}, '素材库')"
            @click="shell.activateModule('asset-library')"
          >
            <FolderOpen :size="17" aria-hidden="true" />
            <span>{{ locale.t("module.asset-library.label", {}, "素材库") }}</span>
          </button>
        </div>
      </div>
    </header>

    <div v-if="eventModuleLoading" class="event-local-loading" role="status" aria-live="polite">
      <div class="event-local-loading__dialog">
        <LoaderCircle class="spin" :size="24" aria-hidden="true" />
        <div>
          <strong>{{ t("workspace.loading.title", {}, "正在加载事件资源") }}</strong>
          <span>{{ t("workspace.loading.description", {}, "事件文件会继续在后台读取，可先切换到其它页面。") }}</span>
        </div>
      </div>
    </div>

    <template v-else>
      <div class="event-fact-strip" :class="{ 'is-empty': !visibleEventError }" :aria-label="t('workspace.facts-aria', {}, '事件摘要')">
        <span v-if="visibleEventError" class="event-fact-error" role="alert">{{ visibleEventError }}</span>
      </div>

      <div
        class="event-workspace-layout"
        :class="{ 'is-workflow-view': activeView !== 'list', 'is-scenario-collapsed': scenarioPaneCollapsed, 'is-sequence-collapsed': sequencePaneCollapsed }"
        :style="eventLayoutStyle"
      >
        <aside class="event-scenario-pane" :aria-label="t('workspace.scenario-pane-aria', {}, '事件剧本绑定')">
          <header class="event-pane-heading">
            <button class="icon-button event-pane-collapse" type="button" :aria-expanded="!scenarioPaneCollapsed" :aria-label="scenarioPaneCollapsed ? '展开剧本绑定' : '折叠剧本绑定'" @click="scenarioPaneCollapsed = !scenarioPaneCollapsed"><ChevronRight v-if="scenarioPaneCollapsed" :size="18" /><ChevronLeft v-else :size="18" /></button>
            <strong v-if="!scenarioPaneCollapsed">{{ t("workspace.scenario-pane-title", {}, "剧本绑定") }}</strong>
            <button v-if="!scenarioPaneCollapsed" class="icon-button" type="button" :disabled="busy || saveBusy" :aria-label="t('workspace.scenario-add', {}, '新增剧本绑定')" :title="t('workspace.scenario-add', {}, '新增剧本绑定')" @click="addScenario"><Plus :size="18" /></button>
          </header>
          <template v-if="!scenarioPaneCollapsed">
          <nav id="event-scenario-list" class="event-scenario-list" :aria-label="t('workspace.scenario-list-aria', {}, '事件剧本')" @contextmenu.prevent.stop="openScenarioPaneContextMenu">
            <button
              v-for="(scenario, index) in scenarios"
              :key="`${scenario.sourceIndex}:${displayScenario(scenario)}`"
              type="button"
              :class="{ 'is-active': selectedScenarioIndex === index }"
              @click="selectScenario(index)"
              @contextmenu.prevent.stop="openScenarioContextMenu($event, index)"
            >
              <ScenarioThumbnail
                :request="scenarioThumbnail(scenario)"
                :revision="workspace.summary?.revision"
                :alt="displayScenario(scenario)"
              />
              <span class="event-scenario-list-copy">
                <strong>{{ displayScenario(scenario) }}</strong>
                <small>{{ scenarioFileName(scenario) || t("workspace.scenario-file-missing", {}, "未绑定文件") }}</small>
                <small>{{ t("workspace.scenario-event-count", { count: scenario.events.length }, `${scenario.events.length} 事件`) }}</small>
              </span>
            </button>
          </nav>
          </template>
          <button
            v-if="!scenarioPaneCollapsed"
            class="event-pane-resizer event-pane-resizer--scenario"
            type="button"
            role="separator"
            aria-orientation="vertical"
            aria-label="调整剧本列表宽度"
            title="拖动调整剧本列表宽度；双击复位"
            @pointerdown="beginScenarioPaneResize"
            @dblclick="resetScenarioPane"
            @keydown="onPaneResizeKeydown('scenario', $event)"
          />
          <button
            v-if="activeView === 'list' && !scenarioPaneCollapsed && !sequencePaneCollapsed"
            class="event-pane-resizer event-pane-resizer--stacked-height"
            type="button"
            role="separator"
            aria-orientation="horizontal"
            aria-controls="event-scenario-list event-sequence-list"
            aria-label="调整剧本绑定与事件序列高度"
            title="上下拖动调整高度；双击复位"
            :aria-valuemin="EVENT_STACKED_SCENARIO_MIN_HEIGHT"
            :aria-valuemax="EVENT_STACKED_SCENARIO_MAX_HEIGHT"
            :aria-valuenow="stackedScenarioPaneHeight"
            @pointerdown="beginStackedPaneResize"
            @dblclick="resetStackedScenarioHeight"
            @keydown="onStackedPaneResizeKeydown"
          />
        </aside>

        <template v-if="activeView === 'list'">
          <aside class="event-list-pane">
          <header class="event-pane-heading">
            <button class="icon-button event-pane-collapse" type="button" :aria-expanded="!sequencePaneCollapsed" :aria-label="sequencePaneCollapsed ? '展开事件序列' : '折叠事件序列'" @click="sequencePaneCollapsed = !sequencePaneCollapsed"><ChevronRight v-if="sequencePaneCollapsed" :size="18" /><ChevronLeft v-else :size="18" /></button>
            <strong v-if="!sequencePaneCollapsed">{{ t("workspace.sequence-title", {}, "事件序列") }}</strong>
            <span v-if="!sequencePaneCollapsed">{{ draft?.events.length ?? 0 }}</span>
            <button v-if="!sequencePaneCollapsed" class="icon-button" type="button" :disabled="busy || saveBusy" aria-label="新增事件" title="新增事件" @click="addEvent"><Plus :size="18" /></button>
          </header>
          <template v-if="!sequencePaneCollapsed">
          <div id="event-sequence-list" class="event-sequence-list" role="listbox" :aria-label="t('workspace.sequence-aria', {}, '事件序列')" @contextmenu.prevent.stop="openEventPaneContextMenu">
            <article
              v-for="item in eventTreeRows"
              :key="`${item.event.attributes.id}:${item.index}`"
              class="event-sequence-item"
              :class="{
                'is-active': selectedEventIndex === item.index,
                'is-dragging': draggingEventIndex === item.index,
                'is-drop-target': eventDropIndex === item.index && draggingEventIndex !== item.index,
                'is-drop-before': eventDropIndex === item.index && eventDropPosition === 'before',
                'is-drop-after': eventDropIndex === item.index && eventDropPosition === 'after',
                'has-thumbnail': Boolean(eventThumbnailAsset(item.event)),
                'is-disabled': eventIsDisabled(item.event),
                'is-tree-context': !item.matched
              }"
              :style="{ '--event-tree-depth': Math.min(item.depth, 8) }"
              role="option"
              :data-event-index="item.index"
              tabindex="0"
              :aria-selected="selectedEventIndex === item.index"
              @keydown.enter.self.prevent="selectEvent(item.index)"
              @keydown.space.self.prevent="selectEvent(item.index)"
              @click="selectEvent(item.index)"
              @contextmenu.prevent.stop="openEventContextMenu($event, item.index)"
            >
              <span
                class="event-tree-control"
                :class="{ 'has-children': item.hasChildren, 'is-root': item.depth === 0 }"
              >
                <button
                  v-if="item.hasChildren"
                  type="button"
                  :aria-expanded="!item.collapsed"
                  :aria-label="item.collapsed ? '展开子事件' : '折叠子事件'"
                  :title="item.collapsed ? '展开子事件' : '折叠子事件'"
                  @click.stop="toggleEventBranch(item.index)"
                >
                  <ChevronRight v-if="item.collapsed" :size="14" aria-hidden="true" />
                  <ChevronDown v-else :size="14" aria-hidden="true" />
                </button>
              </span>
              <span class="event-sequence-index">{{ String(item.index + 1).padStart(2, "0") }}</span>
              <EventSequenceThumbnail
                v-if="eventThumbnailAsset(item.event)"
                :asset="eventThumbnailAsset(item.event)"
                :import-id="artifact?.importId"
                :revision="workspace.summary?.revision"
                :alt="displayEvent(item.event)"
              />
              <span class="event-sequence-copy"><strong>{{ displayEvent(item.event) }}</strong><small>{{ eventBody(item.event) }}</small></span>
              <span class="event-sequence-status">
                <CircleOff v-if="eventIsDisabled(item.event)" :size="14" :aria-label="t('workspace.event-disabled', {}, '事件已禁用')" />
                <LockKeyhole v-if="item.event.extensionLocked" :size="14" :aria-label="t('workspace.extension-locked', {}, '扩展锁定')" />
              </span>
              <button
                class="event-sequence-drag-handle"
                :class="{ 'is-disabled': !canDragEvent(item.index) }"
                type="button"
                :disabled="!canDragEvent(item.index)"
                aria-label="拖动调整事件顺序"
                title="按住后移动到同层级事件上方或下方；方向键可微调"
                @click.stop
                @pointerdown.stop="beginEventPointerReorder(item.index, $event)"
                @dragstart.prevent
                @keydown.stop="onEventDragHandleKeydown(item.index, $event)"
              >
                <GripVertical :size="16" aria-hidden="true" />
              </button>
            </article>
            <div v-if="!eventTreeRows.length" class="event-inline-empty">
              {{ draft
                ? t("workspace.no-matches", {}, "没有匹配事件")
                : t("workspace.no-bound-scenario", {}, "尚未绑定剧本") }}
            </div>
          </div>
          </template>
          <button
            v-if="!sequencePaneCollapsed"
            class="event-pane-resizer event-pane-resizer--sequence"
            type="button"
            role="separator"
            aria-orientation="vertical"
            aria-label="调整事件列表宽度"
            title="拖动调整事件列表宽度；双击复位"
            @pointerdown="beginSequencePaneResize"
            @dblclick="resetSequencePane"
            @keydown="onPaneResizeKeydown('sequence', $event)"
          />
          </aside>

          <EventDetailsEditor
            v-if="selectedEvent"
            :key="`${artifact?.importId}:${selectedScenarioIndex}:${selectedEventIndex}`"
            :event="selectedEvent"
            :disabled="popupDesignerBusy || selectedEvent.extensionLocked || eventIsDisabled(selectedEvent)"
            :asset-busy="assetBusy"
            :capabilities="artifact?.capabilities ?? []"
            :busy-action="workspace.busyAction"
            :assets="assets"
            :popup-styles="popupStyles"
            :import-id="artifact?.importId"
            :revision="workspace.summary?.revision"
            :countries="availableEventCountries"
            :events="draft?.events ?? []"
            :areas="availableEventAreas"
            :map-id="boundScenario?.mapId"
            :scenario="boundScenario"
            :area-enable-state="boundScenarioArtifact?.scenarioAreaEnableState"
            @update="updateEvent"
            @apply-trigger="applyEventTrigger"
            :persist-trigger="applyEventTrigger"
            @request-asset="requestEventAsset"
          />
          <div v-else class="event-selection-empty">
            {{ draft
              ? t("workspace.selection-empty", {}, "选择或新增事件继续")
              : t("workspace.no-bound-scenario", {}, "尚未绑定剧本") }}
          </div>
        </template>
        <EventWorkspaceViewHost
          v-else-if="draft"
          :key="`${activeView}:${viewStateScope}`"
          :view-id="activeView"
          :scenario="draft"
          :scenario-label="sourceScenario ? displayScenario(sourceScenario) : ''"
          :selected-event-index="selectedEventIndex"
          :disabled="busy"
          :busy-action="workspace.busyAction"
          :capabilities="artifact?.capabilities ?? []"
          :assets="assets"
          :import-id="artifact?.importId ?? ''"
          :revision="workspace.summary?.revision"
          :state-scope="viewStateScope"
          @update:scenario="updateDraft"
          @update:selected-event-index="selectEvent"
          @activate-view="selectView"
          @open-event-editor="openWorkflowEventEditor"
        />
      </div>
    </template>

    <Teleport to="body">
      <div v-if="scenarioPickerOpen" class="event-scenario-picker-backdrop" @mousedown.self="closeScenarioPicker">
        <section
          class="event-scenario-picker glass-modal"
          role="dialog"
          aria-modal="true"
          aria-labelledby="event-scenario-picker-title"
          aria-describedby="event-scenario-picker-description"
          :aria-busy="scenarioPickerSubmitting"
        >
          <header>
            <div>
              <p class="eyebrow">{{ t("workspace.scenario-picker.eyebrow", {}, "项目剧本") }}</p>
              <h2 id="event-scenario-picker-title">{{ t("workspace.scenario-picker.title", {}, "选择剧本绑定") }}</h2>
              <p id="event-scenario-picker-description">
                {{ t("workspace.scenario-picker.description", {}, "可同时选择多个剧本，确认后一次完成绑定。") }}
              </p>
            </div>
            <button class="icon-button" type="button" :disabled="scenarioPickerSubmitting" aria-label="关闭剧本选择" title="关闭" @click="closeScenarioPicker"><X :size="19" /></button>
          </header>
          <div class="event-scenario-picker-groups">
            <section v-for="group in scenarioPickerGroups" :key="group.id" class="event-scenario-picker-group">
              <header><strong>{{ group.label }}</strong><span>{{ group.entries.length }}</span></header>
              <div class="event-scenario-picker-grid">
                <button
                  v-for="entry in group.entries"
                  :key="entry.id"
                  type="button"
                  :class="{
                    'is-bound': scenarioAlreadyBound(entry.fileName),
                    'is-selected': scenarioPickerSelectedIds.has(entry.id)
                  }"
                  :disabled="busy || saveBusy || scenarioPickerSubmitting || scenarioAlreadyBound(entry.fileName)"
                  :aria-pressed="scenarioAlreadyBound(entry.fileName) ? undefined : scenarioPickerSelectedIds.has(entry.id)"
                  @click="toggleScenarioPickerEntry(entry)"
                >
                  <span class="event-scenario-picker-visual" :class="{ 'has-title': entry.titleRequest }">
                    <ScenarioThumbnail
                      :request="entry.thumbnailRequest"
                      :revision="workspace.summary?.revision"
                      :alt="`${entry.displayName} 剧本缩略图`"
                    />
                    <ScenarioThumbnail
                      v-if="entry.titleRequest"
                      class="event-scenario-picker-title"
                      :request="entry.titleRequest"
                      :revision="workspace.summary?.revision"
                      :alt="`${entry.displayName} 标题图`"
                    />
                  </span>
                  <span class="event-scenario-picker-copy">
                    <strong>{{ entry.displayName }}</strong>
                    <small>{{ t("workspace.scenario-picker.country-count", { count: entry.countryCount }, `${entry.countryCount} 个国家`) }}</small>
                  </span>
                  <span
                    class="event-scenario-picker-check"
                    :class="{ 'is-checked': scenarioAlreadyBound(entry.fileName) || scenarioPickerSelectedIds.has(entry.id) }"
                    :aria-label="scenarioAlreadyBound(entry.fileName) ? '已绑定' : scenarioPickerSelectedIds.has(entry.id) ? '已选择' : '未选择'"
                  >
                    <LoaderCircle v-if="scenarioPickerSubmitting && scenarioPickerSelectedIds.has(entry.id)" class="spin" :size="15" aria-hidden="true" />
                    <Check v-else-if="scenarioAlreadyBound(entry.fileName) || scenarioPickerSelectedIds.has(entry.id)" :size="14" aria-hidden="true" />
                  </span>
                </button>
              </div>
            </section>
          </div>
          <footer>
            <span>{{ t(
              "workspace.scenario-picker.selected-count",
              { count: selectedScenarioPickerEntries.length },
              `已选择 ${selectedScenarioPickerEntries.length} 个剧本`
            ) }}</span>
            <div>
              <button class="button button--quiet" type="button" :disabled="scenarioPickerSubmitting" @click="closeScenarioPicker">
                {{ t("workspace.scenario-picker.cancel", {}, "取消") }}
              </button>
              <button
                class="button button--primary"
                type="button"
                :disabled="!selectedScenarioPickerEntries.length || scenarioPickerSubmitting || saveBusy"
                :aria-busy="scenarioPickerSubmitting"
                @click="bindSelectedScenarioEntries"
              >
                <LoaderCircle v-if="scenarioPickerSubmitting" class="spin" :size="17" aria-hidden="true" />
                <Check v-else :size="17" aria-hidden="true" />
                {{ scenarioPickerSubmitting
                  ? t("workspace.scenario-picker.confirming", {}, "正在绑定")
                  : t("workspace.scenario-picker.confirm", { count: selectedScenarioPickerEntries.length }, `添加所选（${selectedScenarioPickerEntries.length}）`) }}
              </button>
            </div>
          </footer>
        </section>
      </div>
    </Teleport>
    <Teleport to="body">
      <div v-if="workflowEditorOpen && selectedEvent" class="event-workflow-editor-backdrop" @mousedown.self="requestWorkflowEditorClose">
        <section
          ref="workflowEditorDialog"
          class="event-workflow-editor-dialog glass-modal"
          role="dialog"
          aria-modal="true"
          aria-labelledby="event-workflow-editor-title"
          @keydown="trapWorkflowEditorFocus"
          @keydown.esc.prevent.stop="requestWorkflowEditorClose"
        >
          <header>
            <div>
              <p class="eyebrow">{{ sourceScenario ? displayScenario(sourceScenario) : t("workspace.default-title", {}, "事件编排") }}</p>
              <h2 id="event-workflow-editor-title">{{ displayEvent(selectedEvent) }}</h2>
            </div>
            <button ref="workflowEditorCloseButton" class="icon-button" type="button" :aria-label="t('common.close', {}, '关闭')" :title="t('common.close', {}, '关闭')" @click="requestWorkflowEditorClose">
              <X :size="19" aria-hidden="true" />
            </button>
          </header>
          <EventDetailsEditor
            :key="`workflow:${artifact?.importId}:${selectedScenarioIndex}:${selectedEventIndex}`"
            :event="selectedEvent"
            :disabled="popupDesignerBusy || selectedEvent.extensionLocked || eventIsDisabled(selectedEvent)"
            :asset-busy="assetBusy"
            :capabilities="artifact?.capabilities ?? []"
            :busy-action="workspace.busyAction"
            :assets="assets"
            :popup-styles="popupStyles"
            :import-id="artifact?.importId"
            :revision="workspace.summary?.revision"
            :countries="availableEventCountries"
            :events="draft?.events ?? []"
            :areas="availableEventAreas"
            :map-id="boundScenario?.mapId"
            :scenario="boundScenario"
            :area-enable-state="boundScenarioArtifact?.scenarioAreaEnableState"
            @update="updateEvent"
            @apply-trigger="applyEventTrigger"
            :persist-trigger="applyEventTrigger"
            @request-asset="requestEventAsset"
          />
        </section>
      </div>
    </Teleport>
    <Teleport to="body">
      <div
        v-if="eventReorderPointer?.active"
        class="event-sequence-reorder-ghost"
        :style="{
          left: `${eventReorderPointer.x + 14}px`,
          top: `${eventReorderPointer.y + 14}px`,
          width: `${Math.min(eventReorderPointer.width, 420)}px`
        }"
        aria-hidden="true"
      >
        <GripVertical :size="16" />
        <span>{{ eventReorderPointer.label }}</span>
      </div>
    </Teleport>
    <Teleport to="body">
      <div
        v-if="itemContextMenu"
        class="event-item-context-menu"
        :style="{ left: `${itemContextMenu.x}px`, top: `${itemContextMenu.y}px` }"
        role="menu"
        @pointerdown.stop
        @contextmenu.prevent
      >
        <template v-if="itemContextMenu.kind === 'scenario'">
          <button type="button" role="menuitem" :disabled="busy || saveBusy" @click="addScenario">
            <Plus :size="16" aria-hidden="true" />
            {{ t("workspace.context.add-scenario", {}, "新增剧本绑定") }}
          </button>
          <button v-if="itemContextMenu.index !== null" type="button" role="menuitem" @click="requestScenarioRename(itemContextMenu.index)">
            <PencilLine :size="16" aria-hidden="true" />
            {{ t("workspace.context.rename-scenario", {}, "重命名剧本") }}
          </button>
          <button v-if="itemContextMenu.index !== null" class="is-danger" type="button" role="menuitem" :disabled="busy || saveBusy" @click="requestScenarioRemoval(itemContextMenu.index)">
            <Trash2 :size="16" aria-hidden="true" />
            {{ t("workspace.context.delete-scenario", {}, "删除剧本绑定") }}
          </button>
        </template>
        <template v-else>
          <button type="button" role="menuitem" :disabled="busy || saveBusy" @click="addEvent">
            <Plus :size="16" aria-hidden="true" />
            {{ t("workspace.context.add-event", {}, "新增事件") }}
          </button>
          <button v-if="itemContextMenu.index !== null" type="button" role="menuitem" :disabled="busy || draft?.events[itemContextMenu.index]?.extensionLocked" @click="requestEventRename(itemContextMenu.index)">
            <PencilLine :size="16" aria-hidden="true" />
            {{ t("workspace.context.rename-event", {}, "重命名事件") }}
          </button>
          <button v-if="itemContextMenu.index !== null" type="button" role="menuitem" :disabled="busy || draft?.events[itemContextMenu.index]?.extensionLocked" @click="duplicateEvent(itemContextMenu.index)">
            <Copy :size="16" aria-hidden="true" />
            {{ t("workspace.context.copy-event", {}, "复制事件") }}
          </button>
          <button v-if="itemContextMenu.index !== null" type="button" role="menuitem" :disabled="busy || draft?.events[itemContextMenu.index]?.extensionLocked" @click="toggleEventDisabled(itemContextMenu.index)">
            <Power :size="16" aria-hidden="true" />
            {{ contextEventIsDisabled()
              ? t("workspace.context.enable-event", {}, "启用事件")
              : t("workspace.context.disable-event", {}, "禁用事件") }}
          </button>
          <button v-if="itemContextMenu.index !== null" class="is-danger" type="button" role="menuitem" :disabled="busy || draft?.events[itemContextMenu.index]?.extensionLocked" @click="requestEventRemoval(itemContextMenu.index)">
            <Trash2 :size="16" aria-hidden="true" />
            {{ t("workspace.context.delete-event", {}, "删除事件") }}
          </button>
        </template>
      </div>
    </Teleport>
    <EventPopupStyleCatalogDialog
      :open="popupDesignerOpen"
      :layout="artifact?.eventPopupLayout"
      :preview-event="selectedEvent"
      :assets="assets"
      :import-id="artifact?.importId"
      :revision="workspace.summary?.revision"
      :busy="popupDesignerBusy"
      :disabled="!workspace.eventPopupLayoutSupported"
      :error="visibleEventError"
      :import-asset="importPopupAsset"
      @close="popupDesignerOpen = false"
      @save="savePopupLayout"
      :persist="savePopupLayout"
    />
    <ScenarioRenameDialog
      :open="Boolean(renameScenario)"
      :current-name="renameScenario ? displayScenario(renameScenario) : ''"
      :xml-file-name="renameScenario ? scenarioFileName(renameScenario) : ''"
      @close="renameScenarioIndex = null"
      @save="saveScenarioAlias"
      :persist="saveScenarioAlias"
    />
    <EventRenameDialog
      :open="Boolean(eventRename)"
      :current-name="eventRename ? displayEvent(eventRename) : ''"
      :event-id="eventRename?.attributes.id ?? ''"
      :event-ids="draft?.events.map((event) => event.attributes.id ?? '') ?? []"
      @close="eventRenameIndex = null"
      @save="saveEventName"
    />
  </section>
  <DiscardChangesDialog
    v-if="pendingEditorTransition"
    :title="t('workspace.unsaved-child.title', {}, '放弃当前事件子编辑器草稿？')"
    :description="t('workspace.unsaved-child.description', {}, '触发规则或 Popup 布局尚未应用；继续会丢弃这些局部修改。')"
    :keep-label="t('workspace.unsaved-child.keep', {}, '继续编辑')"
    :discard-label="t('workspace.unsaved-child.discard', {}, '放弃并继续')"
    @keep="pendingEditorTransition = null"
    @discard="discardTransientAndContinue"
  />
  <ConfirmDialog
    v-if="scenarioRemoval"
    :title="t('workspace.scenario-delete-title', {}, '删除剧本绑定')"
    :description="t('workspace.scenario-delete-confirm', { name: displayScenario(scenarioRemoval) }, `删除事件剧本绑定“${displayScenario(scenarioRemoval)}”？`)"
    :confirm-label="t('workspace.scenario-delete-action', {}, '删除')"
    :cancel-label="t('common.cancel', {}, '取消')"
    :busy="busy"
    @close="scenarioRemovalIndex = null"
    @confirm="deleteScenario"
  />
  <ConfirmDialog
    v-if="eventRemoval"
    :title="t('workspace.event-delete-title', {}, '删除事件')"
    :description="eventRemovalDescription()"
    :confirm-label="t('workspace.event-delete-action', {}, '删除事件')"
    :cancel-label="t('common.cancel', {}, '取消')"
    :busy="busy"
    :confirm-disabled="eventRemovalBlockers.length > 0"
    @close="eventRemovalIndex = null"
    @confirm="deleteEvent"
  />
</template>
