<script setup lang="ts">
import {
  AlertTriangle,
  BookOpenText,
  Check,
  ChevronDown,
  FileCode2,
  GitCommitHorizontal,
  RefreshCw,
  Save,
  Undo2
} from "@lucide/vue";
import { computed, nextTick, onBeforeUnmount, onMounted, ref, shallowRef, watch } from "vue";
import { useScenarioDisplayAliases } from "../../composables/use-scenario-display-aliases";
import { useWorkspaceLeaveGuard } from "../../composables/use-workspace-leave-guard";
import { extensionRuntimeDiagnostics } from "../../extension-diagnostics";
import {
  scenarioDisplayIdentity,
  type ScenarioDisplaySource
} from "../../features/scenario-display/model";
import {
  buildCommanderCountryOptions,
  type CommanderDefinitionCreateRequest
} from "../../features/commander-definitions/model";
import {
  createDialogueCommanderCatalog,
  preferredDialogueCommander
} from "../../features/scenario-dialogues/commander-catalog";
import {
  createBattleDialogueLocalizationCatalog,
  resolveBattleDialogueLocalization,
  type BattleDialogueLocalizationResolution
} from "../../features/scenario-dialogues/localization-catalog";
import {
  MAX_BATTLE_DIALOGUES,
  appendBattleDialogueDraft,
  battleDialoguesEqual,
  createBattleDialogueDrafts,
  serializeBattleDialogueDrafts,
  validateBattleDialogueDrafts,
  type BattleDialogueDraft
} from "../../features/scenario-dialogues/model";
import { useCampaignEditorStore } from "../../stores/campaign-editor";
import { useLocaleStore } from "../../stores/locale";
import { useWorkspaceStore } from "../../stores/workspace";
import type {
  CanonicalBattleDialogue,
  ImportPreview,
  ScenarioMode,
  StringTableValuePatch
} from "../../types/contracts";
import {
  workspaceLeaveGuardRegistry,
  type WorkspaceLeaveGuardEvaluation
} from "../../workspace-leave-guards";
import DiscardChangesDialog from "../ui/DiscardChangesDialog.vue";
import ScenarioThumbnail from "../common/ScenarioThumbnail.vue";
import CommanderDefinitionCreateDialog from "../commander-definitions/CommanderDefinitionCreateDialog.vue";
import DialogueCatalog from "./DialogueCatalog.vue";
import DialogueInspector from "./DialogueInspector.vue";

type DialogueLocalizationTransition =
  | { readonly kind: "scenario"; readonly importId: string }
  | { readonly kind: "select"; readonly dialogueKey: string }
  | {
    readonly kind: "patch";
    readonly dialogueKey: string;
    readonly patch: Readonly<Partial<CanonicalBattleDialogue>>;
  }
  | { readonly kind: "add" }
  | { readonly kind: "remove"; readonly dialogueKey: string }
  | { readonly kind: "reload" }
  | { readonly kind: "discard-dialogues" };

interface PendingDialogueLocalizationTransition {
  readonly transition: DialogueLocalizationTransition;
  readonly guards: readonly WorkspaceLeaveGuardEvaluation[];
  readonly changedSincePrompt: boolean;
}

const props = withDefaults(defineProps<{
  mode?: ScenarioMode;
  hostModuleId?: string;
  draftKey?: string;
}>(), {
  mode: "battle",
  hostModuleId: "campaign",
  draftKey: "dialogues"
});

const workspace = useWorkspaceStore();
const campaignEditor = useCampaignEditorStore();
const locale = useLocaleStore();
const selectedImportId = ref("");
const pendingImportId = ref<string | null>(null);
const selectedDialogueKey = ref("");
const baseline = shallowRef<readonly CanonicalBattleDialogue[]>([]);
const baselineByDraftKey = shallowRef<Readonly<Record<string, CanonicalBattleDialogue>>>({});
const drafts = shallowRef<readonly BattleDialogueDraft[]>([]);
const conflict = ref(false);
const operationStatusKey = ref<string | null>(null);
const pendingLocalizationTransition = shallowRef<PendingDialogueLocalizationTransition | null>(null);
const localizationDraftPatches = shallowRef<readonly StringTableValuePatch[]>([]);
const identityInputVersion = ref(0);
const commanderDialogOpen = ref(false);
const scenarioSelectorRef = ref<HTMLElement | null>(null);
const scenarioMenuOpen = ref(false);
const scenarioMenuOpenedByHover = ref(false);
const imagePreviewRevision = ref<number>();
const scenarioLoadingKey = ref("");
let scenarioMenuCloseTimer: ReturnType<typeof setTimeout> | null = null;
const { aliases } = useScenarioDisplayAliases(() => workspace.summary?.rootPath);
const runtimeEntries = computed(() => workspace.scenarioRuntimeIdentity?.entries ?? []);

watch(
  [
    () => workspace.summary?.rootPath,
    () => workspace.battleEntryAtlases,
    () => workspace.campaignCardAtlases,
    () => workspace.generalPortraits
  ],
  () => {
    imagePreviewRevision.value = workspace.summary?.revision;
  },
  { immediate: true, flush: "post" }
);

const scenarioArtifacts = computed(() =>
  workspace.importedScenarioArtifacts.filter(
    (artifact) => artifact.scenario?.mode === props.mode
  )
);
const scenarioEntries = computed<ScenarioDisplaySource[]>(() => {
  const importedByPath = new Map(
    scenarioArtifacts.value.map((artifact) => [normalizedPath(artifact.artifactPath), artifact] as const)
  );
  const entries: ScenarioDisplaySource[] = workspace.scenarioResources
    .filter((resource) => resource.mode === props.mode)
    .map((resource) => importedByPath.get(normalizedPath(resource.artifactPath)) ?? resource);
  for (const artifact of scenarioArtifacts.value) {
    if (!entries.some((entry) => normalizedPath(entry.artifactPath) === normalizedPath(artifact.artifactPath))) {
      entries.push(artifact);
    }
  }
  return entries;
});
const selectedArtifact = computed(() =>
  scenarioArtifacts.value.find((artifact) => artifact.importId === selectedImportId.value) ?? null
);
const activeScenarioIdentity = computed(() =>
  selectedArtifact.value ? displayIdentity(selectedArtifact.value) : null
);
const scenario = computed(() => selectedArtifact.value?.scenario ?? null);
const selectedDraft = computed(() =>
  drafts.value.find((dialogue) => dialogue.key === selectedDialogueKey.value) ?? null
);
const selectedPosition = computed(() =>
  drafts.value.findIndex((dialogue) => dialogue.key === selectedDialogueKey.value)
);
const commanderCatalog = computed(() => {
  const catalog = createDialogueCommanderCatalog(
    workspace.generalPortraits,
    workspace.commanderReferenceIndex
  );
  const knownNames = new Set([
    ...(workspace.commanderDefinitions?.commanders ?? []).map((commander) => commander.name),
    ...drafts.value.map((dialogue) => dialogue.commander)
  ]);
  return {
    ...catalog,
    options: catalog.options.filter((option) => knownNames.has(option.name))
  };
});
const localizationCatalog = computed(() => createBattleDialogueLocalizationCatalog(
  scenario.value,
  workspace.scenarioRuntimeIdentity,
  workspace.stringTables
));
const selectedLocalization = computed<BattleDialogueLocalizationResolution | null>(() =>
  selectedDraft.value
    ? resolveBattleDialogueLocalization(localizationCatalog.value, selectedDraft.value)
    : null
);
const selectedSourceLocalization = computed<BattleDialogueLocalizationResolution | null>(() => {
  const selected = selectedDraft.value;
  if (!selected) return null;
  const source = baselineByDraftKey.value[selected.key];
  return source ? resolveBattleDialogueLocalization(localizationCatalog.value, source) : null;
});
const issues = computed(() => validateBattleDialogueDrafts(
  drafts.value,
  commanderCatalog.value,
  localizationCatalog.value
));
const localDirty = computed(() => !battleDialoguesEqual(drafts.value, baseline.value));
const workspaceDirty = computed(() =>
  localDirty.value || localizationDraftPatches.value.length > 0
);
useWorkspaceLeaveGuard({
  id: `${props.hostModuleId}.dialogues-draft`,
  moduleId: props.hostModuleId,
  label: "Campaign dialogue draft",
  labelKey: "campaign.dialogues.unsaved.title",
  description: "Dialogue changes have not been written to the controlled working copy.",
  descriptionKey: "campaign.dialogues.unsaved.description",
  isBlocking: () => localDirty.value,
  save: applyDraft,
  discard: discardDraft
});
const backendDirty = computed(() =>
  selectedImportId.value
    ? workspace.summary?.dirtyImportIds.includes(selectedImportId.value) ?? false
    : false
);
const anyBusy = computed(() => Boolean(workspace.busyAction));
const applyBusy = computed(() =>
  workspace.busyAction === "replace-scenario-dialogues"
  || workspace.busyAction === "replace-scenario-dialogues-and-localizations"
  || workspace.busyAction === "patch-string-tables"
);
const localizationBusy = computed(() =>
  workspace.busyAction === "patch-string-tables"
  || workspace.busyAction === "replace-scenario-dialogues-and-localizations"
);
const checkpointBusy = computed(() => workspace.busyAction === "save-scenario-import");
const commanderAddBusy = computed(() =>
  workspace.busyAction === "add-general-portrait"
    || workspace.busyAction === "add-commander-definition"
);
const editingSupported = computed(() =>
  selectedArtifact.value?.capabilities.some(
    (entry) => entry.capability === "scenario-dialogue-edit" && entry.status === "supported"
  ) ?? false
);
const localizedError = computed(() =>
  workspace.dialogueEditMessage
    ? locale.localizeMessage(workspace.dialogueEditMessage)
    : ""
);
const localizedStringTableError = computed(() =>
  workspace.stringTablesEditMessage
    ? locale.localizeMessage(workspace.stringTablesEditMessage)
    : ""
);
const localizedCommanderError = computed(() =>
  workspace.commanderDefinitionEditMessage
    ? locale.localizeMessage(workspace.commanderDefinitionEditMessage)
    : ""
);
const commanderPortraits = computed(() => {
  if (!workspace.generalPortraits?.complete) return [];
  return workspace.generalPortraits.portraits;
});
const usedCommanderPortraitNames = computed(() =>
  (workspace.commanderDefinitions?.commanders ?? []).map((commander) => commander.name)
);
const commanderCountries = computed(() => buildCommanderCountryOptions({
  commanders: workspace.commanderDefinitions?.commanders,
  countryProfiles: workspace.countryProfiles?.profiles,
  countryVisualAtlases: workspace.countryVisuals?.atlases,
  scenarioArtifacts: workspace.importedScenarioArtifacts,
  locale: locale.locale
}));
const canAddCommander = computed(() =>
  workspace.commanderDefinitionAddSupported
  && commanderCountries.value.length > 0
);
const inlineCount = computed(() => drafts.value.filter((dialogue) => dialogue.text !== null).length);
const statusKey = computed(() => {
  if (operationStatusKey.value) return operationStatusKey.value;
  if (workspaceDirty.value) return "campaign.dialogues.status.local";
  if (backendDirty.value) return "campaign.dialogues.status.backend";
  return "campaign.dialogues.status.clean";
});
const applyBlocked = computed(() =>
  !workspaceDirty.value
  || anyBusy.value
  || conflict.value
  || (localDirty.value && (!editingSupported.value || issues.value.length > 0))
  || (localizationDraftPatches.value.length > 0 && !workspace.stringTablesEditSupported)
);

watch(
  scenarioArtifacts,
  (available) => {
    if (available.some((artifact) => artifact.importId === selectedImportId.value)) return;
    selectScenario(available[0]?.importId ?? "");
  },
  { immediate: true }
);

onMounted(() => document.addEventListener("pointerdown", onDocumentPointerDown));

watch(
  selectedArtifact,
  (artifact, previous) => {
    if (!artifact?.scenario) {
      resetDrafts();
      return;
    }
    if (previous?.importId !== artifact.importId) {
      loadAuthoritative(artifact);
      return;
    }
    if (dialogueFingerprint(artifact.scenario.dialogues) === dialogueFingerprint(baseline.value)) {
      return;
    }
    if (localDirty.value || dialogueLocalizationBlockers().length) {
      conflict.value = true;
      operationStatusKey.value = null;
      return;
    }
    loadAuthoritative(artifact);
  }
);

watch(
  workspaceDirty,
  (dirty) => campaignEditor.setViewDraftDirty(props.draftKey, dirty),
  { immediate: true }
);

onBeforeUnmount(() => {
  campaignEditor.setViewDraftDirty(props.draftKey, false);
  document.removeEventListener("pointerdown", onDocumentPointerDown);
  if (scenarioMenuCloseTimer) clearTimeout(scenarioMenuCloseTimer);
});

function scenarioEntryId(entry: ScenarioDisplaySource): string {
  return "importId" in entry ? entry.importId : `catalog:${entry.resourceId}`;
}

function normalizedPath(value: string): string {
  return value.replace(/\\/gu, "/").replace(/\/+$/gu, "").toLocaleLowerCase();
}

function toggleScenarioMenu(): void {
  cancelScenarioMenuClose();
  if (scenarioMenuOpen.value && scenarioMenuOpenedByHover.value) {
    scenarioMenuOpenedByHover.value = false;
    return;
  }
  scenarioMenuOpenedByHover.value = false;
  scenarioMenuOpen.value = !scenarioMenuOpen.value;
  if (!scenarioMenuOpen.value) return;
  void nextTick(() => {
    const selected = scenarioSelectorRef.value?.querySelector<HTMLButtonElement>("[role='menuitemradio'][aria-checked='true']");
    (selected ?? scenarioSelectorRef.value?.querySelector<HTMLButtonElement>("[role='menuitemradio']"))?.focus();
  });
}

function openScenarioMenuOnHover(): void {
  if (!scenarioEntries.value.length) return;
  cancelScenarioMenuClose();
  scenarioMenuOpenedByHover.value = !scenarioMenuOpen.value;
  scenarioMenuOpen.value = true;
}

function scheduleScenarioMenuClose(): void {
  cancelScenarioMenuClose();
  scenarioMenuCloseTimer = setTimeout(() => {
    scenarioMenuOpen.value = false;
    scenarioMenuOpenedByHover.value = false;
    scenarioMenuCloseTimer = null;
  }, 140);
}

function cancelScenarioMenuClose(): void {
  if (!scenarioMenuCloseTimer) return;
  clearTimeout(scenarioMenuCloseTimer);
  scenarioMenuCloseTimer = null;
}

function onDocumentPointerDown(event: PointerEvent): void {
  if (!scenarioSelectorRef.value?.contains(event.target as Node)) {
    scenarioMenuOpen.value = false;
    scenarioMenuOpenedByHover.value = false;
  }
}

function onScenarioMenuKeydown(event: KeyboardEvent): void {
  const menu = scenarioSelectorRef.value?.querySelector<HTMLElement>("[role='menu']");
  if (!menu) return;
  const items = [...menu.querySelectorAll<HTMLButtonElement>("[role='menuitemradio']:not(:disabled)")];
  if (!items.length) return;
  const current = Math.max(0, items.indexOf(document.activeElement as HTMLButtonElement));
  let next = current;
  if (event.key === "ArrowDown") next = (current + 1) % items.length;
  else if (event.key === "ArrowUp") next = (current - 1 + items.length) % items.length;
  else if (event.key === "Home") next = 0;
  else if (event.key === "End") next = items.length - 1;
  else if (event.key === "Escape") {
    scenarioMenuOpen.value = false;
    scenarioSelectorRef.value?.querySelector<HTMLButtonElement>("[aria-haspopup='menu']")?.focus();
    event.preventDefault();
    return;
  } else return;
  items[next]?.focus();
  event.preventDefault();
}

async function requestScenarioEntry(entryKey: string): Promise<void> {
  if (!entryKey || scenarioLoadingKey.value || anyBusy.value) return;
  const entry = scenarioEntries.value.find((candidate) => scenarioEntryId(candidate) === entryKey);
  if (!entry) return;
  scenarioMenuOpen.value = false;
  scenarioMenuOpenedByHover.value = false;
  if ("importId" in entry) {
    requestScenario(entry.importId);
    return;
  }
  scenarioLoadingKey.value = entryKey;
  try {
    if (!await workspace.loadScenarioResource(entry.resourceId, false)) return;
    const imported = workspace.importedScenarioArtifacts.find((artifact) =>
      artifact.scenario?.mode === props.mode
      && normalizedPath(artifact.artifactPath) === normalizedPath(entry.artifactPath)
    );
    if (imported) requestScenario(imported.importId);
  } finally {
    if (scenarioLoadingKey.value === entryKey) scenarioLoadingKey.value = "";
  }
}

function requestScenario(importId: string): void {
  if (!importId || importId === selectedImportId.value) return;
  requestLocalizationTransition({ kind: "scenario", importId });
}

async function completeScenarioRequest(importId: string): Promise<void> {
  if (localDirty.value) {
    if (!await workspace.captureDrafts()) return;
  }
  selectScenario(importId);
}

function displayIdentity(artifact: ScenarioDisplaySource) {
  return scenarioDisplayIdentity(artifact, runtimeEntries.value, aliases.value);
}

function openCommanderDialog(): void {
  if (!canAddCommander.value || anyBusy.value) return;
  workspace.clearCommanderDefinitionEditError();
  commanderDialogOpen.value = true;
}

async function createCommanderDefinition(
  request: CommanderDefinitionCreateRequest
): Promise<void> {
  if (anyBusy.value) return;
  const { definition, portraitSourcePath } = request;
  const portraitExists = workspace.generalPortraits?.portraits.some(
    (portrait) => portrait.name === definition.name
  ) ?? false;
  if (
    portraitSourcePath
    && !portraitExists
    && !await workspace.addGeneralPortrait(definition.name, portraitSourcePath)
  ) return;
  if (await workspace.addCommanderDefinition(definition)) {
    commanderDialogOpen.value = false;
    updateSelected({ commander: definition.name });
  }
}

function selectScenario(importId: string): void {
  selectedImportId.value = importId;
  if (!importId) {
    resetDrafts();
    return;
  }
  const artifact = scenarioArtifacts.value.find((candidate) => candidate.importId === importId);
  if (artifact) loadAuthoritative(artifact);
}

function discardAndSwitch(): void {
  const importId = pendingImportId.value;
  pendingImportId.value = null;
  if (importId) selectScenario(importId);
}

function loadAuthoritative(artifact: ImportPreview): void {
  const dialogues = artifact.scenario?.dialogues ?? [];
  baseline.value = dialogues.map((dialogue) => ({ ...dialogue }));
  const nextDrafts = createBattleDialogueDrafts(dialogues);
  drafts.value = nextDrafts;
  const sourceByKey: Record<string, CanonicalBattleDialogue> = {};
  nextDrafts.forEach((draft, index) => {
    const source = dialogues[index];
    if (source) sourceByKey[draft.key] = Object.freeze({ ...source });
  });
  baselineByDraftKey.value = Object.freeze(sourceByKey);
  selectedDialogueKey.value = nextDrafts[0]?.key ?? "";
  conflict.value = false;
  operationStatusKey.value = null;
  localizationDraftPatches.value = [];
}

function resetDrafts(): void {
  baseline.value = [];
  baselineByDraftKey.value = {};
  drafts.value = [];
  selectedDialogueKey.value = "";
  conflict.value = false;
  operationStatusKey.value = null;
  localizationDraftPatches.value = [];
}

function reloadAuthoritative(): void {
  if (selectedArtifact.value) loadAuthoritative(selectedArtifact.value);
}

function addDialogue(): void {
  requestLocalizationTransition({ kind: "add" });
}

function completeAddDialogue(): void {
  if (anyBusy.value || drafts.value.length >= MAX_BATTLE_DIALOGUES) return;
  drafts.value = appendBattleDialogueDraft(
    drafts.value,
    preferredDialogueCommander(commanderCatalog.value),
    props.mode === "conquest" ? "" : null
  );
  const added = drafts.value.at(-1);
  if (!added) return;
  selectedDialogueKey.value = added.key;
  operationStatusKey.value = null;
}

function requestDialogueSelection(dialogueKey: string): void {
  if (!dialogueKey || dialogueKey === selectedDialogueKey.value || anyBusy.value) return;
  requestLocalizationTransition({ kind: "select", dialogueKey });
}

function updateSelected(patch: Partial<CanonicalBattleDialogue>): void {
  if (localizationContextChanges(patch)) {
    requestLocalizationTransition({
      kind: "patch",
      dialogueKey: selectedDialogueKey.value,
      patch: Object.freeze({ ...patch })
    });
    return;
  }
  completeSelectedUpdate(patch);
}

function completeSelectedUpdate(patch: Readonly<Partial<CanonicalBattleDialogue>>): void {
  const key = selectedDialogueKey.value;
  if (!key || anyBusy.value) return;
  drafts.value = drafts.value.map((dialogue) =>
    dialogue.key === key ? { ...dialogue, ...patch } : dialogue
  );
  operationStatusKey.value = null;
}

function moveSelected(offset: -1 | 1): void {
  const index = selectedPosition.value;
  const target = index + offset;
  if (index < 0 || target < 0 || target >= drafts.value.length || anyBusy.value) return;
  const next = [...drafts.value];
  [next[index], next[target]] = [next[target]!, next[index]!];
  drafts.value = next;
  operationStatusKey.value = null;
}

function removeSelected(): void {
  if (!selectedDialogueKey.value) return;
  requestLocalizationTransition({
    kind: "remove",
    dialogueKey: selectedDialogueKey.value
  });
}

function completeRemoveSelected(): void {
  const index = selectedPosition.value;
  if (index < 0 || anyBusy.value) return;
  const next = drafts.value.filter((_, position) => position !== index);
  drafts.value = next;
  selectedDialogueKey.value = next[Math.min(index, next.length - 1)]?.key ?? "";
  operationStatusKey.value = null;
}

function discardDraft(): void {
  if (selectedArtifact.value) loadAuthoritative(selectedArtifact.value);
}

function requestReloadAuthoritative(): void {
  requestLocalizationTransition({ kind: "reload" });
}

function requestDiscardDraft(): void {
  requestLocalizationTransition({ kind: "discard-dialogues" });
}

async function applyLocalizations(patches: readonly StringTableValuePatch[]): Promise<void> {
  if (!patches.length || anyBusy.value || !workspace.stringTablesEditSupported) return;
  if (localDirty.value) {
    await applyDialogueTransaction(patches);
    return;
  }
  await workspace.patchStringTableValues(patches);
}

function updateLocalizationDraftPatches(
  patches: readonly StringTableValuePatch[]
): void {
  localizationDraftPatches.value = patches.map((patch) => Object.freeze({ ...patch }));
}

function localizationContextChanges(
  patch: Readonly<Partial<CanonicalBattleDialogue>>
): boolean {
  const current = selectedDraft.value;
  if (!current) return false;
  return (
    Object.hasOwn(patch, "commander") && patch.commander !== current.commander
  ) || (
    Object.hasOwn(patch, "index") && patch.index !== current.index
  ) || (
    Object.hasOwn(patch, "text") && patch.text !== current.text
  );
}

async function requestLocalizationTransition(transition: DialogueLocalizationTransition): Promise<void> {
  if (pendingLocalizationTransition.value || pendingImportId.value) return;
  const guards = dialogueLocalizationBlockers();
  if (!guards.length) {
    executeLocalizationTransition(transition);
    return;
  }
  if (await workspace.captureDrafts()) executeLocalizationTransition(transition);
}

function dialogueLocalizationBlockers(): readonly WorkspaceLeaveGuardEvaluation[] {
  return workspaceLeaveGuardRegistry
    .listBlocking(props.hostModuleId)
    .filter((guard) => guard.contribution.id === `${props.hostModuleId}.dialogue-localizations-draft`);
}

function freezeLocalizationTransition(
  transition: DialogueLocalizationTransition,
  guards: readonly WorkspaceLeaveGuardEvaluation[],
  changedSincePrompt: boolean
): PendingDialogueLocalizationTransition {
  return Object.freeze({
    transition: Object.freeze(transition),
    guards: Object.freeze([...guards]),
    changedSincePrompt
  });
}

function sameLocalizationGuards(
  left: readonly WorkspaceLeaveGuardEvaluation[],
  right: readonly WorkspaceLeaveGuardEvaluation[]
): boolean {
  return left.length === right.length && left.every((guard, index) => {
    const candidate = right[index];
    return candidate?.contribution.id === guard.contribution.id
      && candidate.ownerId === guard.ownerId
      && candidate.registrationToken === guard.registrationToken;
  });
}

function discardLocalizationAndContinue(): void {
  const pending = pendingLocalizationTransition.value;
  if (!pending) return;
  const current = dialogueLocalizationBlockers();
  if (!sameLocalizationGuards(pending.guards, current)) {
    if (!current.length) {
      pendingLocalizationTransition.value = null;
      executeLocalizationTransition(pending.transition);
      return;
    }
    pendingLocalizationTransition.value = freezeLocalizationTransition(
      pending.transition,
      current,
      true
    );
    return;
  }

  const issues = workspaceLeaveGuardRegistry.discardBlocking(
    props.hostModuleId,
    [`${props.hostModuleId}.dialogue-localizations-draft`]
  );
  issues.forEach((issue) => extensionRuntimeDiagnostics.report({
    ownerId: issue.ownerId,
    contributionId: issue.contributionId,
    phase: "workspace-leave",
    reason: "failure",
    message: issue.message
  }));
  const remaining = dialogueLocalizationBlockers();
  if (issues.length || remaining.length) {
    identityInputVersion.value += 1;
    workspace.errorMessage = issues[0]?.message
      ?? locale.t("campaign.dialogues.localization.unsaved.discard-failed");
    pendingLocalizationTransition.value = freezeLocalizationTransition(
      pending.transition,
      remaining,
      true
    );
    return;
  }
  pendingLocalizationTransition.value = null;
  executeLocalizationTransition(pending.transition);
}

function keepLocalizationDraft(): void {
  pendingLocalizationTransition.value = null;
  identityInputVersion.value += 1;
}

function executeLocalizationTransition(transition: DialogueLocalizationTransition): void {
  switch (transition.kind) {
    case "scenario":
      if (scenarioArtifacts.value.some((artifact) => artifact.importId === transition.importId)) {
        completeScenarioRequest(transition.importId);
      }
      return;
    case "select":
      if (drafts.value.some((dialogue) => dialogue.key === transition.dialogueKey)) {
        selectedDialogueKey.value = transition.dialogueKey;
      }
      return;
    case "patch":
      if (
        selectedDialogueKey.value === transition.dialogueKey
        && drafts.value.some((dialogue) => dialogue.key === transition.dialogueKey)
      ) completeSelectedUpdate(transition.patch);
      return;
    case "add":
      completeAddDialogue();
      return;
    case "remove":
      if (selectedDialogueKey.value === transition.dialogueKey) completeRemoveSelected();
      return;
    case "reload":
      reloadAuthoritative();
      return;
    case "discard-dialogues":
      discardDraft();
  }
}

async function applyDraft(): Promise<void> {
  if (
    !selectedArtifact.value
    || !workspaceDirty.value
    || anyBusy.value
    || conflict.value
    || (localDirty.value && (issues.value.length || !editingSupported.value))
    || (localizationDraftPatches.value.length && !workspace.stringTablesEditSupported)
  ) return;
  if (localDirty.value && localizationDraftPatches.value.length) {
    await applyDialogueTransaction(localizationDraftPatches.value);
    return;
  }
  if (localizationDraftPatches.value.length) {
    if (await workspace.patchStringTableValues(localizationDraftPatches.value)) {
      operationStatusKey.value = "campaign.dialogues.status.applied-with-localizations";
    }
    return;
  }
  const next = serializeBattleDialogueDrafts(drafts.value);
  if (await workspace.replaceScenarioDialogues(next, selectedArtifact.value.importId)) {
    const updated = workspace.importedScenarioArtifacts.find(
      (artifact) => artifact.importId === selectedArtifact.value?.importId
    );
    if (updated) loadAuthoritative(updated);
    operationStatusKey.value = "campaign.dialogues.status.applied";
  }
}

async function applyDialogueTransaction(
  patches: readonly StringTableValuePatch[]
): Promise<boolean> {
  if (
    !selectedArtifact.value
    || !localDirty.value
    || !patches.length
    || issues.value.length
    || anyBusy.value
    || conflict.value
    || !editingSupported.value
    || !workspace.stringTablesEditSupported
  ) return false;
  const next = serializeBattleDialogueDrafts(drafts.value);
  const importId = selectedArtifact.value.importId;
  const applied = await workspace.replaceScenarioDialoguesAndLocalizations(
    next,
    patches,
    importId
  );
  if (!applied) return false;
  const updated = workspace.importedScenarioArtifacts.find(
    (artifact) => artifact.importId === importId
  );
  if (updated) loadAuthoritative(updated);
  operationStatusKey.value = "campaign.dialogues.status.applied-with-localizations";
  return true;
}

async function createCheckpoint(): Promise<void> {
  if (!selectedImportId.value || workspaceDirty.value || !backendDirty.value || anyBusy.value) return;
  if (await workspace.saveScenarioImport(selectedImportId.value)) {
    operationStatusKey.value = "campaign.dialogues.status.saved";
  }
}

function dialogueFingerprint(dialogues: readonly CanonicalBattleDialogue[]): string {
  return JSON.stringify(dialogues);
}
</script>

<template>
  <section
    class="dialogue-workspace dialogue-workspace--streamlined"
    :aria-busy="anyBusy"
    aria-labelledby="dialogue-workspace-title"
  >
    <header class="dialogue-workspace-header">
      <div>
        <h2 id="dialogue-workspace-title">{{ locale.t("campaign.dialogues.title") }}</h2>
        <p v-if="scenario">
          {{ drafts.length }} 条对话 · {{ inlineCount }} 条内嵌文本
        </p>
      </div>
      <div class="dialogue-workspace-header-actions">
        <span class="dialogue-workspace-revision">
          {{ locale.t("campaign.dialogues.revision", { revision: workspace.summary?.revision ?? 0 }) }}
        </span>
      </div>
    </header>

    <nav
      ref="scenarioSelectorRef"
      class="dialogue-scenario-chain"
      aria-label="对话剧本选择"
      @pointerenter="openScenarioMenuOnHover"
      @pointerleave="scheduleScenarioMenuClose"
    >
      <button
        type="button"
        aria-haspopup="menu"
        :aria-expanded="scenarioMenuOpen"
        :disabled="anyBusy || Boolean(scenarioLoadingKey) || !scenarioEntries.length"
        @click="toggleScenarioMenu"
      >
        <ScenarioThumbnail
          v-if="selectedArtifact && activeScenarioIdentity"
          :request="activeScenarioIdentity.thumbnailRequest"
          :revision="imagePreviewRevision"
          :alt="`${activeScenarioIdentity.displayName} 缩略图`"
          eager
        />
        <BookOpenText v-else :size="17" aria-hidden="true" />
        <span>
          <small>当前剧本</small>
          <strong>{{ activeScenarioIdentity?.displayName ?? (scenarioLoadingKey ? '正在读取剧本' : '选择剧本') }}</strong>
        </span>
        <ChevronDown :size="15" aria-hidden="true" />
      </button>
      <div
        v-if="scenarioMenuOpen"
        class="dialogue-scenario-menu solid-surface"
        role="menu"
        @keydown="onScenarioMenuKeydown"
      >
        <button
          v-for="entry in scenarioEntries"
          :key="scenarioEntryId(entry)"
          type="button"
          role="menuitemradio"
          :aria-checked="'importId' in entry && entry.importId === selectedImportId"
          :disabled="anyBusy || Boolean(scenarioLoadingKey)"
          @click="requestScenarioEntry(scenarioEntryId(entry))"
        >
          <ScenarioThumbnail
            :request="displayIdentity(entry).thumbnailRequest"
            :revision="imagePreviewRevision"
            :alt="`${displayIdentity(entry).displayName} 缩略图`"
          />
          <span>
            <strong>{{ displayIdentity(entry).displayName }}</strong>
            <small>{{ displayIdentity(entry).xmlFileName }}<template v-if="'scenario' in entry && entry.scenario"> · {{ entry.scenario.dialogues.length }} 条对话</template></small>
          </span>
        </button>
      </div>
    </nav>

    <div class="dialogue-workspace-main">
      <div v-if="!scenario" class="dialogue-empty">
        <FileCode2 :size="32" aria-hidden="true" />
        <strong>{{ locale.t("campaign.dialogues.empty-title") }}</strong>
        <span>{{ locale.t("campaign.dialogues.empty-description") }}</span>
      </div>

      <template v-else>
        <p v-if="conflict" class="dialogue-alert is-warning" role="alert">
          <AlertTriangle :size="18" aria-hidden="true" />
          <span>{{ locale.t("campaign.dialogues.conflict") }}</span>
          <button
            class="button button--quiet"
            type="button"
            :disabled="anyBusy"
            @click="requestReloadAuthoritative"
          >
            <RefreshCw :size="17" aria-hidden="true" />
            {{ locale.t("campaign.dialogues.conflict.reload") }}
          </button>
        </p>
        <p v-else-if="localizedError" class="dialogue-alert" role="alert">
          <AlertTriangle :size="18" aria-hidden="true" />
          <span>{{ localizedError }}</span>
        </p>
        <p v-else-if="issues.length" class="dialogue-alert is-warning" role="alert">
          <AlertTriangle :size="18" aria-hidden="true" />
          <span>{{ locale.t("campaign.dialogues.validation.summary", {
            count: issues.length,
            path: issues[0]?.path ?? "dialogues"
          }) }}</span>
        </p>

        <div class="dialogue-workspace-body">
          <DialogueCatalog
            :drafts="drafts"
            :selected-key="selectedDialogueKey"
            :disabled="anyBusy"
            :editing-supported="editingSupported"
            :force-inline-text="mode === 'conquest'"
            @select="requestDialogueSelection"
            @add="addDialogue"
          />

          <DialogueInspector
            v-if="selectedDraft && selectedLocalization"
            :draft="selectedDraft"
            :position="selectedPosition"
            :count="drafts.length"
            :issues="issues"
            :commander-catalog="commanderCatalog"
            :localization="selectedLocalization"
            :source-localization="selectedSourceLocalization"
            :identity-input-version="identityInputVersion"
            :revision="imagePreviewRevision"
            :disabled="anyBusy"
            :editing-supported="editingSupported"
            :can-add-commander="canAddCommander"
            :force-inline-text="mode === 'conquest'"
            :localization-editable="workspace.stringTablesEditSupported"
            :localization-busy="localizationBusy"
            :localization-error="localizedStringTableError"
            :host-module-id="hostModuleId"
            @update="updateSelected"
            @move="moveSelected"
            @remove="removeSelected"
            @add-commander="openCommanderDialog"
            @apply-localizations="applyLocalizations"
            :persist-localizations="applyLocalizations"
            @localization-draft-change="updateLocalizationDraftPatches"
          />

          <div v-else class="dialogue-editor-empty">
            {{ locale.t("campaign.dialogues.select") }}
          </div>
        </div>

        <footer class="dialogue-footer">
          <p :class="{ 'is-error': localizedError || conflict }" aria-live="polite">
            <AlertTriangle v-if="localizedError || conflict" :size="17" aria-hidden="true" />
            <Check v-else :size="17" aria-hidden="true" />
            <span>{{ locale.t(statusKey) }}</span>
          </p>
          <div>
            <button
              class="button button--quiet"
              type="button"
              :disabled="anyBusy || !workspaceDirty"
              @click="requestDiscardDraft"
            >
              <Undo2 :size="17" aria-hidden="true" />
              {{ locale.t("campaign.dialogues.action.discard") }}
            </button>
            <button
              class="button button--quiet"
              type="button"
              :disabled="anyBusy || workspaceDirty || !backendDirty"
              :aria-busy="checkpointBusy"
              @click="createCheckpoint"
            >
              <GitCommitHorizontal :size="17" aria-hidden="true" />
              {{ locale.t(checkpointBusy
                ? "campaign.dialogues.action.checkpointing"
                : "campaign.dialogues.action.checkpoint") }}
            </button>
          </div>
        </footer>
      </template>
    </div>

    <CommanderDefinitionCreateDialog
      v-if="commanderDialogOpen"
      :portraits="commanderPortraits"
      :existing-portrait-names="workspace.generalPortraits?.portraits.map((portrait) => portrait.name) ?? []"
      :used-portrait-names="usedCommanderPortraitNames"
      :countries="commanderCountries"
      :busy="commanderAddBusy"
      :error-message="localizedCommanderError"
      :host-module-id="hostModuleId"
      @close="commanderDialogOpen = false"
      @confirm="createCommanderDefinition"
    />

    <DiscardChangesDialog
      v-if="pendingLocalizationTransition"
      :title="locale.t('campaign.dialogues.localization.unsaved.title')"
      :description="locale.t(pendingLocalizationTransition.changedSincePrompt
        ? 'campaign.dialogues.localization.unsaved.changed'
        : 'campaign.dialogues.localization.unsaved.description')"
      :keep-label="locale.t('campaign.dialogues.localization.unsaved.keep')"
      :discard-label="locale.t('campaign.dialogues.localization.unsaved.discard')"
      @keep="keepLocalizationDraft"
      @discard="discardLocalizationAndContinue"
    />

    <DiscardChangesDialog
      v-else-if="pendingImportId"
      :title="locale.t('campaign.dialogues.unsaved.title')"
      :description="locale.t('campaign.dialogues.unsaved.description')"
      :keep-label="locale.t('campaign.dialogues.unsaved.keep')"
      :discard-label="locale.t('campaign.dialogues.unsaved.discard')"
      @keep="pendingImportId = null"
      @discard="discardAndSwitch"
    />
  </section>
</template>
