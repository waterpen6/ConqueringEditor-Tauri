<script setup lang="ts">
import {
  computed,
  markRaw,
  nextTick,
  onBeforeUnmount,
  readonly,
  ref,
  shallowRef,
  toRef,
  watch,
  type Component
} from "vue";
import { useWorkspaceLeaveGuard } from "../../composables/use-workspace-leave-guard";
import {
  AlertTriangle,
  LoaderCircle,
  RotateCcw
} from "@lucide/vue";
import {
  cloneScenarioAreaObjectState,
  createScenarioAreaObjectState,
  MAX_AREA_ARMIES,
  scenarioAreaObjectStatesEqual
} from "../../features/scenario-objects/model";
import type { LocalizableMessage } from "../../i18n";
import {
  provideScenarioEditorContext,
  scenarioEditorRegistry,
  type ScenarioEditorContribution,
  type ScenarioEditorValidationIssue
} from "../../scenario-editors";
import { useLocaleStore } from "../../stores/locale";
import { useWorkspaceStore } from "../../stores/workspace";
import { scenarioBuildingObjectState } from '../../features/gameplay/scenario-buildings';
import { revealInspectorElement } from "./inspector-scroll";
import type {
  CanonicalScenarioArea,
  CanonicalScenario,
  AreaType,
  ScenarioAreaObjectState,
  ScenarioArmyDraft,
  ScenarioMode
} from "../../types/contracts";

interface LoadedScenarioSection {
  contribution: ScenarioEditorContribution;
  component: Component | null;
  loading: boolean;
  error: string;
  loadId: number;
}

const props = defineProps<{
  unitCapacity?: number;
  scenario?: CanonicalScenario;
  terrain?: "land" | "sea";
  hostModuleId: string;
  mode: ScenarioMode;
  area: CanonicalScenarioArea;
  disabled: boolean;
  busy: boolean;
  errorMessage: LocalizableMessage | null;
  areaType: AreaType;
  areaTypeDisabled: boolean;
  updateAreaType: (value: AreaType) => void;
  hiddenSectionIds?: readonly string[];
  save: (areaId: number, state: ScenarioAreaObjectState) => Promise<boolean>;
}>();

const emit = defineEmits<{
  "state-change": [areaId: number, state: ScenarioAreaObjectState];
}>();

const locale = useLocaleStore();
const workspace = useWorkspaceStore();
const editorRoot = ref<HTMLElement | null>(null);
const areaObjectState = () => scenarioBuildingObjectState(props.area, workspace.gameplayRules, props.scenario?.fileName);
const baseline = ref(areaObjectState());
const draft = ref(cloneScenarioAreaObjectState(baseline.value));
const localIssues = shallowRef<readonly ScenarioEditorValidationIssue[]>([]);
const loadedSections = shallowRef<readonly LoadedScenarioSection[]>([]);
const pendingArmyReveal = ref<number | null>(null);
const autosaving = ref(false);
let saveSequence = 0;
let pendingSaves = 0;
let draftHistoryEpoch = workspace.displayHistoryEpoch;
let savingSnapshot: ScenarioAreaObjectState | null = null;
const autosaveState = ref<"saved" | "pending" | "failed">("saved");
const lastFailedFingerprint = ref("");
const isDirty = computed(() => !scenarioAreaObjectStatesEqual(draft.value, baseline.value));
const workspaceModuleId = props.hostModuleId;
useWorkspaceLeaveGuard({
  id: `${workspaceModuleId}.scenario-area-draft`,
  moduleId: workspaceModuleId,
  label: "Scenario area object draft",
  labelKey: `${workspaceModuleId}.scenario.workspace.unsaved.area-title`,
  description: "Area object changes have not been written to the scenario working copy.",
  descriptionKey: `${workspaceModuleId}.scenario.workspace.unsaved.area-description`,
  isBlocking: () => isDirty.value,
  save: () => persistDraft(true),
  saveWhileEditing: true,
  isSaving: () => autosaving.value || sectionsLoading.value,
  canSave: () => !controlsDisabled.value
    && !sectionsLoading.value && !sectionsFailed.value && loadedSections.value.length > 0,
  discard: resetDraft
});
const controlsDisabled = computed(() => props.disabled || (props.busy && !autosaving.value));
const sectionsLoading = computed(() => loadedSections.value.some((entry) => entry.loading));
const sectionsFailed = computed(() => loadedSections.value.some((entry) => Boolean(entry.error)));
const autosaveBlocked = computed(
  () =>
    controlsDisabled.value ||
    !isDirty.value ||
    loadedSections.value.length === 0 ||
    sectionsLoading.value ||
    sectionsFailed.value
);
const prefix = computed(() => `${props.mode === "conquest" ? "conquest" : "campaign"}.scenario`);
const remoteError = computed(() =>
  props.errorMessage ? locale.localizeMessage(props.errorMessage) : ""
);
let nextLoadId = 0;
let autosaveTimer: ReturnType<typeof setTimeout> | null = null;

provideScenarioEditorContext({
  scenario: readonly(toRef(props, "scenario")),
  terrain: readonly(toRef(props, "terrain")),
  moduleId: props.hostModuleId,
  unitCapacity: computed(() => props.unitCapacity ?? MAX_AREA_ARMIES),
  mode: readonly(toRef(props, "mode")),
  area: readonly(toRef(props, "area")),
  state: readonly(draft),
  areaType: readonly(toRef(props, "areaType")),
  areaTypeDisabled: readonly(toRef(props, "areaTypeDisabled")),
  disabled: readonly(controlsDisabled),
  updateState: (next) => {
    updateDraft(next);
  },
  updateAreaType: (next) => props.updateAreaType(next),
  translate: (key, params = {}, fallback) => locale.t(key, params, fallback),
  localizeMessage: (message) => locale.localizeMessage(message)
});

watch(
  [() => props.area, () => workspace.gameplayRules, () => workspace.displayHistoryEpoch],
  () => {
    const incoming = areaObjectState();
    const historyChanged = draftHistoryEpoch !== workspace.displayHistoryEpoch;
    draftHistoryEpoch = workspace.displayHistoryEpoch;
    if (historyChanged) {
      savingSnapshot = null;
      baseline.value = incoming;
      updateDraft(incoming, false);
      autosaveState.value = "saved";
      lastFailedFingerprint.value = "";
      return;
    }
    if (scenarioAreaObjectStatesEqual(incoming, baseline.value)) return;
    if (savingSnapshot && scenarioAreaObjectStatesEqual(incoming, savingSnapshot)) {
      baseline.value = incoming;
      return;
    }
    
    if (isDirty.value || pendingSaves > 0) return;
    baseline.value = incoming;
    updateDraft(incoming, false);
    autosaveState.value = "saved";
    lastFailedFingerprint.value = "";
  },
  { deep: false }
);

function resetDraft(): void {
  clearAutosaveTimer();
  baseline.value = areaObjectState();
  updateDraft(baseline.value, false);
  autosaveState.value = "saved";
  lastFailedFingerprint.value = "";
}

function updateDraft(next: ScenarioAreaObjectState, schedule = true): void {
  draft.value = cloneScenarioAreaObjectState(next);
  localIssues.value = [];
  emit("state-change", props.area.id, cloneScenarioAreaObjectState(draft.value));
  if (!schedule) return;
  const fingerprint = draftFingerprint();
  if (fingerprint !== lastFailedFingerprint.value) lastFailedFingerprint.value = "";
  scheduleAutosave();
}

watch(
  [() => props.mode, () => props.hiddenSectionIds, scenarioEditorRegistry.revision],
  synchronizeSections,
  { immediate: true }
);

watch(loadedSections, () => {
  if (pendingArmyReveal.value === null) return;
  void nextTick(focusPendingArmy);
});

watch(
  [sectionsLoading, sectionsFailed, () => props.disabled, () => props.busy],
  () => {
    if (isDirty.value) scheduleAutosave();
  }
);

onBeforeUnmount(clearAutosaveTimer);

function t(
  key: string,
  params: Readonly<Record<string, string | number>> = {},
  fallback = key
): string {
  return locale.t(`${prefix.value}.${key}`, params, fallback);
}

function synchronizeSections(): void {
  const hiddenSectionIds = new Set(props.hiddenSectionIds ?? []);
  const previous = new Map(
    loadedSections.value.map((entry) => [entry.contribution.id, entry] as const)
  );
  const pending: LoadedScenarioSection[] = [];
  const next = scenarioEditorRegistry.list(props.mode)
    .filter((contribution) => !hiddenSectionIds.has(contribution.id))
    .map((contribution) => {
      const existing = previous.get(contribution.id);
      if (existing?.contribution === contribution) return existing;
      const entry: LoadedScenarioSection = {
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
  localIssues.value = [];
  pending.forEach((entry) => void loadSection(entry));
}

async function loadSection(entry: LoadedScenarioSection): Promise<void> {
  try {
    const component = await entry.contribution.component();
    if (!component) throw new Error("组件加载器没有返回 Vue 组件。");
    updateLoadedSection(entry, {
      ...entry,
      component: markRaw(component),
      loading: false,
      error: ""
    });
  } catch (error) {
    updateLoadedSection(entry, {
      ...entry,
      component: null,
      loading: false,
      error: error instanceof Error ? error.message : String(error)
    });
  }
}

function updateLoadedSection(
  expected: LoadedScenarioSection,
  nextEntry: LoadedScenarioSection
): void {
  const index = loadedSections.value.findIndex(
    (entry) =>
      entry.loadId === expected.loadId &&
      entry.contribution === expected.contribution
  );
  if (index < 0) return;
  if (
    scenarioEditorRegistry.get(expected.contribution.mode, expected.contribution.id) !==
    expected.contribution
  ) {
    return;
  }
  const next = loadedSections.value.slice();
  next[index] = nextEntry;
  loadedSections.value = next;
}

function retrySection(entry: LoadedScenarioSection): void {
  const replacement: LoadedScenarioSection = {
    ...entry,
    component: null,
    loading: true,
    error: "",
    loadId: ++nextLoadId
  };
  const index = loadedSections.value.indexOf(entry);
  if (index < 0) return;
  const next = loadedSections.value.slice();
  next[index] = replacement;
  loadedSections.value = next;
  void loadSection(replacement);
}

function sectionLabel(contribution: ScenarioEditorContribution): string {
  return contribution.labelKey
    ? locale.t(contribution.labelKey, {}, contribution.label)
    : contribution.label;
}

function issueKey(issue: ScenarioEditorValidationIssue, index: number): string {
  return `${issue.code}:${issue.path}:${index}`;
}

function validateDraft(): boolean {
  const snapshot = cloneScenarioAreaObjectState(draft.value);
  localIssues.value = scenarioEditorRegistry
    .list(props.mode)
    .flatMap((contribution) => contribution.validate?.(snapshot, props.area, workspace.armyDefinitions?.runtimeProfile) ?? []);
  return localIssues.value.length === 0;
}

function draftFingerprint(): string {
  return JSON.stringify(draft.value);
}

function clearAutosaveTimer(): void {
  if (autosaveTimer === null) return;
  clearTimeout(autosaveTimer);
  autosaveTimer = null;
}

function scheduleAutosave(): void {
  clearAutosaveTimer();
  if (autosaveBlocked.value) return;
  const fingerprint = draftFingerprint();
  if (fingerprint === lastFailedFingerprint.value) return;
  autosaveState.value = "pending";
  void persistDraft(false);
}

async function persistDraft(force: boolean): Promise<boolean> {
  clearAutosaveTimer();
  if (!isDirty.value) return true;
  if (
    controlsDisabled.value
    || loadedSections.value.length === 0
    || sectionsLoading.value
    || sectionsFailed.value
  ) return false;
  if (!validateDraft()) {
    lastFailedFingerprint.value = draftFingerprint();
    autosaveState.value = "failed";
    return false;
  }

  const snapshot = cloneScenarioAreaObjectState(draft.value);
  const previous = cloneScenarioAreaObjectState(baseline.value);
  const request = ++saveSequence;
  const historyEpoch = workspace.displayHistoryEpoch;
  const fingerprint = JSON.stringify(snapshot);
  if (!force && fingerprint === lastFailedFingerprint.value) return false;

  autosaving.value = true;
  pendingSaves += 1;
  savingSnapshot = snapshot;
  baseline.value = cloneScenarioAreaObjectState(snapshot);
  autosaveState.value = "pending";
  try {
    const accepted = await props.save(props.area.id, snapshot);
    if (!accepted) {
      if (request !== saveSequence || historyEpoch !== workspace.displayHistoryEpoch) return false;
      baseline.value = previous;
      updateDraft(snapshot, false);
      lastFailedFingerprint.value = fingerprint;
      autosaveState.value = "failed";
      return false;
    }
    if (request !== saveSequence || historyEpoch !== workspace.displayHistoryEpoch) return true;
    lastFailedFingerprint.value = "";
    autosaveState.value = "saved";
    return true;
  } catch {
    if (request !== saveSequence || historyEpoch !== workspace.displayHistoryEpoch) return false;
    baseline.value = previous;
    updateDraft(snapshot, false);
    lastFailedFingerprint.value = fingerprint;
    autosaveState.value = "failed";
    return false;
  } finally {
    pendingSaves -= 1;
    autosaving.value = pendingSaves > 0;
    if (request === saveSequence) savingSnapshot = null;
  }
}

function reveal(sectionId?: string): void {
  const root = editorRoot.value;
  if (!root) return;
  const section = sectionId
    ? root.querySelector<HTMLElement>(`[data-scenario-editor-id="${sectionId}"]`)
    : null;
  const target = section ?? root;
  revealInspectorElement(target);
}

function reorderArmy(from: number, to: number): boolean {
  if (
    controlsDisabled.value
    || from === to
    || from < 0
    || to < 0
    || from >= draft.value.armies.length
    || to >= draft.value.armies.length
  ) return false;
  const next = cloneScenarioAreaObjectState(draft.value);
  const [army] = next.armies.splice(from, 1);
  if (!army) return false;
  next.armies.splice(to, 0, army);
  updateDraft(next);
  return true;
}

function updateArmy(index: number, army: ScenarioArmyDraft): boolean {
  if (controlsDisabled.value || index < 0 || index >= draft.value.armies.length) return false;
  const next = cloneScenarioAreaObjectState(draft.value);
  next.armies[index] = { ...army };
  updateDraft(next);
  return true;
}

function addArmy(army: ScenarioArmyDraft): boolean {
  if (controlsDisabled.value || draft.value.armies.length >= (props.unitCapacity ?? MAX_AREA_ARMIES)) return false;
  const next = cloneScenarioAreaObjectState(draft.value);
  next.armies.push({ ...army });
  updateDraft(next);
  return true;
}

function removeArmy(index: number): boolean {
  if (controlsDisabled.value || index < 0 || index >= draft.value.armies.length) return false;
  const next = cloneScenarioAreaObjectState(draft.value);
  next.armies.splice(index, 1);
  updateDraft(next);
  return true;
}

function revealArmy(index: number): void {
  pendingArmyReveal.value = index;
  reveal("armies");
  void nextTick(focusPendingArmy);
}

function focusPendingArmy(): void {
  const index = pendingArmyReveal.value;
  if (index === null || !editorRoot.value) return;
  const target = editorRoot.value.querySelector<HTMLElement>(
    `[data-scenario-army-index="${index}"]`
  );
  if (!target) return;
  pendingArmyReveal.value = null;
  revealInspectorElement(target);
}

defineExpose({
  discard: resetDraft,
  flush: () => persistDraft(true),
  submit: () => { void persistDraft(true); return !isDirty.value; },
  reorderArmy,
  addArmy,
  updateArmy,
  removeArmy,
  reveal,
  revealArmy
});
</script>

<template>
  <section
    ref="editorRoot"
    class="scenario-object-editor"
    tabindex="-1"
    :aria-labelledby="`scenario-area-${area.id}-title`"
    :aria-busy="busy || sectionsLoading"
  >
    <span v-if="autosaveState === 'failed'" role="alert">{{ t("editor.autosave.failed", {}, "自动保存失败") }}</span>

    <div class="scenario-editor-sections">
      <section
        v-for="entry in loadedSections"
        :key="`${entry.contribution.mode}:${entry.contribution.id}`"
        class="scenario-contribution-host"
        tabindex="-1"
        :data-scenario-editor-id="entry.contribution.id"
        :aria-label="sectionLabel(entry.contribution)"
      >
        <component
          :is="entry.component"
          v-if="entry.component"
          :key="entry.loadId"
        />
        <div v-else-if="entry.error" class="scenario-section-state scenario-section-state--error" role="alert">
          <AlertTriangle :size="18" aria-hidden="true" />
          <div>
            <strong>{{ t("editor.section.failed", { name: sectionLabel(entry.contribution) }, `${sectionLabel(entry.contribution)}加载失败`) }}</strong>
            <span>{{ entry.error }}</span>
          </div>
          <button class="button button--quiet" type="button" @click="retrySection(entry)">
            <RotateCcw :size="16" aria-hidden="true" />{{ t("editor.section.retry", {}, "重试") }}
          </button>
        </div>
        <div v-else class="scenario-section-state" role="status" aria-live="polite">
          <LoaderCircle class="operation-spinner" :size="18" aria-hidden="true" />
          <span>{{ t("editor.section.loading", { name: sectionLabel(entry.contribution) }, `正在加载${sectionLabel(entry.contribution)}`) }}</span>
        </div>
      </section>
      <div v-if="loadedSections.length === 0" class="scenario-section-empty" role="status">
        {{ t("editor.section.empty", {}, "当前剧本没有可编辑的地块内容。") }}
      </div>
    </div>

    <div v-if="localIssues.length || remoteError" class="scenario-editor-errors" role="alert" aria-live="assertive">
      <AlertTriangle :size="18" aria-hidden="true" />
      <div>
        <span v-for="(issue, index) in localIssues" :key="issueKey(issue, index)">
          {{ locale.localizeMessage(issue) }}
        </span>
        <span v-if="remoteError">{{ remoteError }}</span>
      </div>
    </div>
  </section>
</template>
