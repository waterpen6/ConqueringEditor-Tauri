<script setup lang="ts">
import {
  AlertTriangle,
  Download,
  Flag,
  ImagePlus,
  LockKeyhole,
  Plus,
  RotateCcw,
  Save,
  Search,
  SlidersHorizontal,
  Upload
} from "@lucide/vue";
import { computed, ref, shallowRef, watch } from "vue";
import { useModuleNavigation } from "../../composables/use-module-navigation";
import { useWorkspaceLeaveGuard } from "../../composables/use-workspace-leave-guard";
import {
  buildCommanderCountryOptions,
  type CommanderCountryOption,
  type CommanderDefinitionCreateRequest
} from "../../features/commander-definitions/model";
import { commandErrorMessage } from "../../i18n/command-error";
import {
  selectExportFile,
  selectGeneralPortraitFile,
  selectLocalDirectory
} from "../../services/native-dialog";
import {
  exportCommanderBundle,
  exportManagedImagePreview
} from "../../services/tauri-client";
import { useLocaleStore } from "../../stores/locale";
import { useWorkspaceStore } from "../../stores/workspace";
import type {
  EditorModuleNavigationTarget
} from "../../commands/contracts";
import type {
  CanonicalCommanderDefinition,
  GeneralPortraitImagePreviewPayload
} from "../../types/contracts";
import CountryFlagThumbnail from "../common/CountryFlagThumbnail.vue";
import GeneralPortraitThumbnail from "../common/GeneralPortraitThumbnail.vue";
import ManagedImagePreviewSource from "../common/ManagedImagePreviewSource.vue";
import CommanderDefinitionCreateDialog from "./CommanderDefinitionCreateDialog.vue";
import CommanderIdentityRenameDialog from "./CommanderIdentityRenameDialog.vue";
import CanvasAssetContextMenu from "../common/CanvasAssetContextMenu.vue";
import DiscardChangesDialog from "../ui/DiscardChangesDialog.vue";
import VisualResourceSelect from "../ui/VisualResourceSelect.vue";

const COMMANDER_DEFINITIONS_IMPORT_ID = "project-commander-definitions";
const GENERAL_PORTRAITS_IMPORT_ID = "project-general-portraits";
const props = withDefaults(defineProps<{
  embedded?: boolean;
  navigationTarget?: EditorModuleNavigationTarget | null;
}>(), {
  embedded: false,
  navigationTarget: null
});
const rankOptions = Array.from({ length: 15 }, (_, index) => index);
const medalOptions = [0, 1, 2, 3] as const;
const medalFields = [
  ["infantry", "general-portraits.commander-definitions.editor.infantry"],
  ["airForce", "general-portraits.commander-definitions.editor.air-force"],
  ["artillery", "general-portraits.commander-definitions.editor.artillery"],
  ["armour", "general-portraits.commander-definitions.editor.armour"],
  ["navy", "general-portraits.commander-definitions.editor.navy"],
  ["honour", "general-portraits.commander-definitions.editor.honour"]
] as const;

const workspace = useWorkspaceStore();
const locale = useLocaleStore();
const searchQuery = ref("");
const selectedName = ref<string | null>(null);
const pendingSelectionName = ref<string | null>(null);
const draft = ref<CanonicalCommanderDefinition | null>(null);
const operationStatusKey = ref<string | null>(null);
const createDialogOpen = ref(false);
const pendingCreateConfirmation = ref(false);
const renameDialogOpen = ref(false);
const pendingRenameConfirmation = ref(false);
const portraitContextMenu = ref<{ x: number; y: number } | null>(null);
const portraitExporting = ref(false);
const bundleBusy = ref(false);
const bundleNotice = ref<{ state: "success" | "error"; text: string } | null>(null);

const project = computed(() => workspace.commanderDefinitions);
const commanderResource = computed(() => workspace.managedResources.find(
  (candidate) => candidate.importId === COMMANDER_DEFINITIONS_IMPORT_ID
));
const portraitResource = computed(() => workspace.managedResources.find(
  (candidate) => candidate.importId === GENERAL_PORTRAITS_IMPORT_ID
));
const filteredCommanders = computed(() => {
  const query = searchQuery.value.trim().toLocaleLowerCase();
  const commanders = project.value?.commanders ?? [];
  if (!query) return commanders;
  return commanders.filter((commander) =>
    commander.name.toLocaleLowerCase().includes(query)
      || commander.country.toLocaleLowerCase().includes(query)
  );
});
const selectedCommander = computed(() => project.value?.commanders.find(
  (commander) => commander.name === selectedName.value
) ?? null);
const selectedPortrait = computed(() => workspace.generalPortraits?.portraits.find(
  (portrait) => portrait.name === selectedName.value
) ?? null);
const portraitPreviewRequest = computed<GeneralPortraitImagePreviewPayload | null>(() => {
  if (!selectedPortrait.value?.resolvedFileName || !selectedName.value) return null;
  return {
    resourceId: GENERAL_PORTRAITS_IMPORT_ID,
    selector: { name: selectedName.value }
  };
});
const allPortraits = computed(() => {
  if (!workspace.generalPortraits?.complete) return [];
  return workspace.generalPortraits.portraits;
});
const usedPortraitNames = computed(() =>
  (project.value?.commanders ?? []).map((commander) => commander.name)
);
const availableCountries = computed<readonly CommanderCountryOption[]>(() => {
  return buildCommanderCountryOptions({
    commanders: project.value?.commanders,
    countryProfiles: workspace.countryProfiles?.profiles,
    countryVisualAtlases: workspace.countryVisuals?.atlases,
    scenarioArtifacts: workspace.importedScenarioArtifacts,
    locale: locale.locale
  });
});
const countrySelectOptions = computed(() => availableCountries.value.map((country) => ({
  ...country,
  description: `国家代码 · ${country.value}`
})));
const referenceIndex = computed(() => workspace.commanderReferenceIndex);
const selectedReferenceIdentity = computed(() => referenceIndex.value?.identities.find(
  (identity) => identity.name === selectedName.value
) ?? null);
const selectedReferences = computed(() => referenceIndex.value?.references.filter(
  (reference) => reference.identity === selectedName.value
) ?? []);
const renameGate = computed(() => selectedReferenceIdentity.value?.operationGates.find(
  (gate) => gate.operation === "rename"
) ?? null);
const renameScenarioCount = computed(() => new Set(
  selectedReferences.value
    .filter((reference) =>
      reference.kind === "scenario-country" || reference.kind === "scenario-dialogue"
        || reference.kind === "scenario-army-portrait"
    )
    .map((reference) => reference.resourcePath)
).size);
const renameStringKeyCount = computed(() => {
  const referenceCount = selectedReferenceIdentity.value?.stringKeyReferenceCount ?? 0;
  const documentCount = referenceIndex.value?.stringTableDocumentCount ?? 0;
  return documentCount > 0 ? Math.floor(referenceCount / documentCount) : 0;
});
const selectedFilteredIndex = computed(() => filteredCommanders.value.findIndex(
  (commander) => commander.name === selectedName.value
));
const commanderDirty = computed(() => workspace.summary?.dirtyImportIds.includes(
  COMMANDER_DEFINITIONS_IMPORT_ID
) ?? false);
const portraitDirty = computed(() => workspace.summary?.dirtyImportIds.includes(
  GENERAL_PORTRAITS_IMPORT_ID
) ?? false);
const dirty = computed(() => commanderDirty.value || portraitDirty.value);
const busy = computed(() => Boolean(workspace.busyAction) || bundleBusy.value);
const applyBusy = computed(() => workspace.busyAction === "replace-commander-definition");
const draftEditBusy = computed(() => busy.value && !applyBusy.value);
const retainedDefinitions = shallowRef(new Map<string, CanonicalCommanderDefinition>());
const definitionWrites = new Map<string, { definition: CanonicalCommanderDefinition; promise: Promise<boolean> }>();
watch(() => workspace.displayHistoryEpoch, () => {
  const pending = selectedName.value ? definitionWrites.get(selectedName.value) : undefined;
  const reload = !draftChanged.value || Boolean(pending && draft.value
    && definitionDraftSignature(draft.value) === definitionDraftSignature(pending.definition));
  retainedDefinitions.value = new Map([...retainedDefinitions.value].filter(([name, value]) => {
    const write = definitionWrites.get(name);
    return !write || definitionDraftSignature(write.definition) !== definitionDraftSignature(value);
  }));
  definitionWrites.clear();
  if (reload) resetDraft();
});
const portraitReplaceBusy = computed(() => workspace.busyAction === "replace-general-portrait");
const addBusy = computed(() =>
  workspace.busyAction === "add-general-portrait"
    || workspace.busyAction === "add-commander-definition"
);
const renameBusy = computed(() => workspace.busyAction === "rename-commander-identity");
const checkpointBusy = computed(() =>
  workspace.busyAction === "save-commander-definitions"
    || workspace.busyAction === "save-general-portraits"
);
const canExportBundle = computed(() => Boolean(
  project.value?.initialized
    && workspace.generalPortraits?.complete
    && commanderResource.value?.exportable
    && portraitResource.value?.exportable
));
const canImportBundle = computed(() => Boolean(
  workspace.commanderDefinitionAddSupported
    && workspace.generalPortraitEditSupported
    && project.value?.initialized
    && workspace.generalPortraits?.complete
));
const localizedError = computed(() => {
  const message = workspace.commanderDefinitionEditMessage
    || workspace.generalPortraitEditMessage;
  return message ? locale.localizeMessage(message) : "";
});
const canReplacePortrait = computed(() => Boolean(
  workspace.generalPortraitEditSupported
    && selectedPortrait.value?.resolvedFileName
    && portraitResource.value
));
const draftChanged = computed(() => Boolean(
  draft.value
    && selectedCommander.value
    && definitionDraftSignature(draft.value) !== definitionDraftSignature(selectedCommander.value)
));
useWorkspaceLeaveGuard({
  id: "general-portraits.commander-definitions.numeric-draft",
  moduleId: "general-portraits",
  label: "Commander definition draft",
  labelKey: "general-portraits.commander-definitions.unsaved.title",
  description: "Commander definition changes have not been written to the controlled working copy.",
  descriptionKey: "general-portraits.commander-definitions.unsaved.description",
  isBlocking: () => draftChanged.value || retainedDefinitions.value.size > 0,
  saveWhileEditing: true,
  canSave: () => !busy.value && !editBlocked.value,
  save: applyDraft,
  discard: resetDraft
});
const editBlocked = computed(() => Boolean(
  !workspace.commanderDefinitionEditSupported
    || selectedCommander.value?.extensionsPresent
));

watch(
  project,
  (currentProject) => {
    const commanders = currentProject?.commanders ?? [];
    if (selectedName.value && commanders.some(
      (commander) => commander.name === selectedName.value
    )) return;
    selectedName.value = commanders[0]?.name ?? null;
  },
  { immediate: true }
);

watch(
  selectedCommander,
  (commander) => {
    if (commander?.name === draft.value?.name && definitionWrites.has(commander!.name)) return;
    const retained = commander && retainedDefinitions.value.get(commander.name);
    if (retained) { draft.value = cloneDefinition(retained); return; }
    if (JSON.stringify(draft.value) === JSON.stringify(commander ?? null)) return;
    draft.value = commander ? cloneDefinition(commander) : null;
  },
  { immediate: true }
);

function cloneDefinition(
  definition: CanonicalCommanderDefinition
): CanonicalCommanderDefinition {
  return {
    ...definition,
    sourceAttributes: definition.sourceAttributes
      ? { ...definition.sourceAttributes }
      : undefined
  };
}

function definitionDraftSignature(definition: CanonicalCommanderDefinition): string {
  return [
    definition.country,
    definition.rank,
    definition.infantry,
    definition.airForce,
    definition.artillery,
    definition.armour,
    definition.navy,
    definition.honour
  ].join(":");
}

function countryOption(countryCode: string): CommanderCountryOption {
  const normalized = countryCode.trim().toLocaleLowerCase("en-US");
  return availableCountries.value.find((country) => country.value === normalized) ?? {
    value: normalized || countryCode,
    label: countryCode || "未指定国家"
  };
}

function countryLabel(countryCode: string): string {
  return countryOption(countryCode).label;
}

function countryFlagId(countryCode: string): string {
  return countryOption(countryCode).value;
}

function selectCommander(commander: CanonicalCommanderDefinition): void {
  selectedName.value = commander.name;
  pendingSelectionName.value = null;
  operationStatusKey.value = null;
}

async function requestCreateDefinition(): Promise<void> {
  if (
    busy.value
    || !workspace.commanderDefinitionAddSupported
  ) return;
  if (draftChanged.value) {
    if (!await workspace.captureDrafts()) return;
  }
  showCreateDialog();
}

async function requestRenameIdentity(): Promise<void> {
  if (busy.value || !selectedCommander.value || !renameGate.value?.supported) return;
  if (draftChanged.value) {
    if (!await workspace.captureDrafts()) return;
  }
  showRenameDialog();
}

function showRenameDialog(): void {
  pendingRenameConfirmation.value = false;
  workspace.clearCommanderDefinitionEditError();
  renameDialogOpen.value = true;
}

function discardDraftAndRename(): void {
  resetDraft();
  showRenameDialog();
}

async function renameIdentity(newName: string): Promise<void> {
  const currentName = selectedCommander.value?.name;
  if (!currentName || busy.value) return;
  if (await workspace.renameCommanderIdentity(currentName, newName)) {
    renameDialogOpen.value = false;
    searchQuery.value = "";
    selectedName.value = newName;
    operationStatusKey.value = "general-portraits.commander-definitions.status.renamed";
  }
}

function showCreateDialog(): void {
  pendingCreateConfirmation.value = false;
  workspace.clearCommanderDefinitionEditError();
  createDialogOpen.value = true;
}

function discardDraftAndCreate(): void {
  resetDraft();
  showCreateDialog();
}

async function createDefinition(request: CommanderDefinitionCreateRequest): Promise<void> {
  if (busy.value) return;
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
    createDialogOpen.value = false;
    searchQuery.value = "";
    selectedName.value = definition.name;
    operationStatusKey.value = "general-portraits.commander-definitions.status.added";
  }
}

async function requestCommanderSelection(commander: CanonicalCommanderDefinition): Promise<void> {
  if (commander.name === selectedName.value) return;
  if (draftChanged.value) {
    if (editBlocked.value) return;
    void applyDraft();
  }
  selectCommander(commander);
}

function discardAndSwitchCommander(): void {
  const commander = project.value?.commanders.find(
    (candidate) => candidate.name === pendingSelectionName.value
  );
  if (commander) selectCommander(commander);
  else pendingSelectionName.value = null;
}

function onCatalogKeydown(event: KeyboardEvent): void {
  if (!["ArrowDown", "ArrowUp", "Home", "End"].includes(event.key)) return;
  const commanders = filteredCommanders.value;
  if (!commanders.length) return;
  event.preventDefault();
  const current = selectedFilteredIndex.value;
  const next = event.key === "Home"
    ? 0
    : event.key === "End"
      ? commanders.length - 1
      : event.key === "ArrowDown"
        ? current < 0
          ? 0
          : Math.min(commanders.length - 1, current + 1)
        : current < 0
          ? commanders.length - 1
          : Math.max(0, current - 1);
  const commander = commanders[next];
  if (commander) requestCommanderSelection(commander);
}

function applyNavigationTarget(target: EditorModuleNavigationTarget): void {
  if (target.kind !== "commander-definition" && target.kind !== "general-portrait") return;
  const name = target.params.name;
  if (typeof name !== "string") return;
  const commander = project.value?.commanders.find((candidate) => candidate.name === name);
  if (!commander) return;
  searchQuery.value = "";
  requestCommanderSelection(commander);
}

if (!props.embedded) useModuleNavigation("general-portraits", applyNavigationTarget);
watch(() => props.navigationTarget, (target) => {
  if (target) applyNavigationTarget(target);
}, { immediate: true });

function resetDraft(): void {
  if (!selectedCommander.value) return;
  const retained = new Map(retainedDefinitions.value);
  retained.delete(selectedCommander.value.name);
  retainedDefinitions.value = retained;
  draft.value = cloneDefinition(selectedCommander.value);
  operationStatusKey.value = null;
}

function applyDraft(): Promise<boolean> {
  if (busy.value) return Promise.resolve(false);
  if (draftChanged.value && draft.value && !editBlocked.value) {
    const retained = new Map(retainedDefinitions.value);
    retained.set(draft.value.name, cloneDefinition(draft.value));
    retainedDefinitions.value = retained;
  }
  const epoch = workspace.displayHistoryEpoch;
  for (const [name, definition] of retainedDefinitions.value) {
    const signature = definitionDraftSignature(definition);
    const pending = definitionWrites.get(name);
    if (pending && definitionDraftSignature(pending.definition) === signature) continue;
    const write = { definition, promise: Promise.resolve(false) };
    write.promise = workspace.replaceCommanderDefinition(definition).then(success => {
      if (!success) return false;
      if (epoch !== workspace.displayHistoryEpoch) return true;
      const retainedDefinition = retainedDefinitions.value.get(name);
      if (retainedDefinition && definitionDraftSignature(retainedDefinition) === signature) {
        const retained = new Map(retainedDefinitions.value); retained.delete(name); retainedDefinitions.value = retained;
      }
      return true;
    }).finally(() => {
      if (definitionWrites.get(name) !== write) return;
      definitionWrites.delete(name);
      if (selectedName.value === name && !retainedDefinitions.value.has(name)
        && draft.value && definitionDraftSignature(draft.value) === signature && selectedCommander.value) {
        draft.value = cloneDefinition(selectedCommander.value);
      }
    });
    definitionWrites.set(name, write);
  }
  return Promise.all([...definitionWrites.values()].map(write => write.promise)).then(results => results.every(Boolean));
}

async function replaceSelectedPortrait(): Promise<void> {
  portraitContextMenu.value = null;
  const name = selectedCommander.value?.name;
  if (!name || !canReplacePortrait.value || busy.value) return;
  const sourcePath = await selectGeneralPortraitFile(
    locale.t("general-portraits.dialog.title", { name }),
    locale.t("general-portraits.dialog.filter")
  );
  if (!sourcePath) return;
  if (await workspace.replaceGeneralPortrait(name, sourcePath)) {
    operationStatusKey.value = "general-portraits.status.replaced";
  }
}

function openPortraitContextMenu(event: MouseEvent): void {
  if (!portraitPreviewRequest.value || busy.value) return;
  portraitContextMenu.value = { x: event.clientX, y: event.clientY };
}

function portraitExportFileName(): string {
  const safeName = (selectedCommander.value?.name ?? "commander")
    .replace(/[<>:"/\\|?*\u0000-\u001f]/gu, "_")
    .replace(/[. ]+$/u, "")
    .trim();
  return `${safeName || "commander"}.png`;
}

async function saveSelectedPortraitAs(): Promise<void> {
  const request = portraitPreviewRequest.value;
  const revision = workspace.summary?.revision;
  const name = selectedCommander.value?.name;
  portraitContextMenu.value = null;
  if (!request || revision === undefined || !name || portraitExporting.value || bundleBusy.value) {
    return;
  }
  bundleNotice.value = null;
  try {
    const targetPath = await selectExportFile(
      locale.t("general-portraits.commander-definitions.bundle.portrait-save-picker", { name }),
      portraitExportFileName(),
      [{ name: locale.t("general-portraits.commander-definitions.bundle.png-filter"), extensions: ["png"] }]
    );
    if (!targetPath) return;
    portraitExporting.value = true;
    const result = await exportManagedImagePreview(revision, {
      ...request,
      targetPath
    });
    bundleNotice.value = {
      state: "success",
      text: locale.t("general-portraits.commander-definitions.bundle.portrait-saved", {
        path: result.value.artifactPath
      })
    };
  } catch (error) {
    bundleNotice.value = {
      state: "error",
      text: locale.localizeMessage(commandErrorMessage(error))
    };
  } finally {
    portraitExporting.value = false;
  }
}

async function exportAllCommanderAssets(): Promise<void> {
  if (!workspace.summary || !canExportBundle.value || busy.value) return;
  const session = workspace.projectSessionGeneration;
  const targetPath = await selectLocalDirectory(
    locale.t("general-portraits.commander-definitions.bundle.export-picker")
  );
  if (!targetPath || session !== workspace.projectSessionGeneration) return;
  if (!await workspace.saveCheckpoint() || session !== workspace.projectSessionGeneration) return;
  const revision = workspace.summary?.revision;
  if (revision === undefined || !canExportBundle.value || busy.value) return;
  bundleBusy.value = true;
  bundleNotice.value = null;
  try {
    const result = await exportCommanderBundle(revision, targetPath);
    bundleNotice.value = {
      state: "success",
      text: locale.t("general-portraits.commander-definitions.bundle.exported", {
        count: result.value.entryCount,
        path: result.value.artifactPath
      })
    };
  } catch (error) {
    bundleNotice.value = {
      state: "error",
      text: locale.localizeMessage(commandErrorMessage(error))
    };
  } finally {
    bundleBusy.value = false;
  }
}

async function importCommanderAssets(): Promise<void> {
  if (!workspace.summary || !canImportBundle.value || busy.value) return;
  const session = workspace.projectSessionGeneration;
  const sourcePath = await selectLocalDirectory(
    locale.t("general-portraits.commander-definitions.bundle.import-picker")
  );
  if (!sourcePath || session !== workspace.projectSessionGeneration) return;
  if (!await workspace.saveCheckpoint() || session !== workspace.projectSessionGeneration
    || !canImportBundle.value || busy.value) return;

  bundleBusy.value = true;
  bundleNotice.value = null;
  try {
    const imported = await workspace.importCommanderBundle(sourcePath);
    if (!imported) {
      throw new Error(
        localizedError.value
          || locale.t("general-portraits.commander-definitions.bundle.import-failed")
      );
    }
    const firstCommander = imported.importedNames[0];
    if (firstCommander) {
      searchQuery.value = "";
      selectedName.value = firstCommander;
    }
    bundleNotice.value = {
      state: "success",
      text: locale.t("general-portraits.commander-definitions.bundle.imported", {
        count: imported.importedEntryCount,
        renamed: imported.duplicateRenameCount,
        skipped: imported.skippedDefinitionNames.length
      })
    };
  } catch (error) {
    const message = error instanceof Error
      ? error.message
      : locale.localizeMessage(commandErrorMessage(error));
    bundleNotice.value = {
      state: "error",
      text: message
    };
  } finally {
    bundleBusy.value = false;
  }
}

async function createCheckpoint(): Promise<void> {
  if (
    !dirty.value
    || busy.value
    || (commanderDirty.value && !commanderResource.value)
    || (portraitDirty.value && !portraitResource.value)
  ) return;
  if (commanderDirty.value && commanderResource.value) {
    if (!await workspace.saveManagedResource(COMMANDER_DEFINITIONS_IMPORT_ID)) return;
  }
  if (portraitDirty.value && portraitResource.value) {
    if (!await workspace.saveManagedResource(GENERAL_PORTRAITS_IMPORT_ID)) return;
  }
  operationStatusKey.value = "general-portraits.commander-definitions.status.saved";
}

</script>

<template>
  <section
    class="commander-definitions-workspace solid-surface"
    :class="{ 'is-embedded': embedded }"
    :aria-busy="busy"
    aria-labelledby="commander-definitions-title"
  >
    <header class="commander-definitions-header">
      <div>
        <p class="eyebrow">{{ locale.t("general-portraits.commander-definitions.workspace.eyebrow") }}</p>
        <h1 id="commander-definitions-title">
          {{ locale.t("general-portraits.commander-definitions.workspace.title") }}
        </h1>
        <p>{{ locale.t("general-portraits.commander-definitions.workspace.summary", {
          count: project?.commanders.length ?? 0
        }) }}</p>
      </div>
    </header>

    <div v-if="!project?.initialized" class="commander-definitions-empty">
      <AlertTriangle :size="32" aria-hidden="true" />
      <strong>{{ locale.t("general-portraits.commander-definitions.workspace.empty-title") }}</strong>
      <span>{{ locale.t("general-portraits.commander-definitions.workspace.empty-description") }}</span>
    </div>

    <template v-else>
      <div class="commander-definitions-command-layer glass-panel">
        <label class="commander-definitions-search">
          <span class="visually-hidden">
            {{ locale.t("general-portraits.commander-definitions.search.label") }}
          </span>
          <Search :size="17" aria-hidden="true" />
          <input
            v-model="searchQuery"
            type="search"
            :placeholder="locale.t('general-portraits.commander-definitions.search.placeholder')"
          />
        </label>
        <div class="commander-definitions-command-actions">
          <button
            class="button button--quiet"
            type="button"
            :disabled="busy || !canImportBundle"
            :aria-busy="bundleBusy"
            @click="importCommanderAssets"
          >
            <Upload :size="17" aria-hidden="true" />
            {{ locale.t("general-portraits.commander-definitions.bundle.import") }}
          </button>
          <button
            class="button button--quiet"
            type="button"
            :disabled="busy || !canExportBundle"
            :aria-busy="bundleBusy"
            @click="exportAllCommanderAssets"
          >
            <Download :size="17" aria-hidden="true" />
            {{ locale.t("general-portraits.commander-definitions.bundle.export") }}
          </button>
          <button
            class="button button--primary commander-definitions-add-action"
            type="button"
            :disabled="busy
              || !workspace.commanderDefinitionAddSupported"
            :title="locale.t(!workspace.commanderDefinitionAddSupported
              ? 'general-portraits.commander-definitions.add.unavailable'
              : 'general-portraits.commander-definitions.add.action')"
            @click="requestCreateDefinition"
          >
            <Plus :size="17" aria-hidden="true" />
            {{ locale.t("general-portraits.commander-definitions.add.action") }}
          </button>
        </div>
      </div>

      <div class="commander-definitions-body">
        <section class="commander-definitions-catalog">
          <h2 class="visually-hidden">
            {{ locale.t("general-portraits.commander-definitions.catalog.label") }}
          </h2>
          <div
            class="commander-definitions-list"
            role="listbox"
            tabindex="0"
            :aria-label="locale.t('general-portraits.commander-definitions.catalog.label')"
            :aria-activedescendant="selectedFilteredIndex >= 0
              ? `commander-definition-row-${selectedFilteredIndex}`
              : undefined"
            @keydown="onCatalogKeydown"
          >
            <div v-if="filteredCommanders.length === 0" class="commander-definitions-no-results">
              {{ locale.t("general-portraits.commander-definitions.search.empty") }}
            </div>
            <button
              v-for="(commander, index) in filteredCommanders"
              v-else
              :id="`commander-definition-row-${index}`"
              :key="commander.name"
              class="commander-definition-row"
              :class="{
                'is-selected': commander.name === selectedName,
                'is-locked': commander.extensionsPresent
              }"
              type="button"
              role="option"
              :aria-selected="commander.name === selectedName"
              @click="requestCommanderSelection(commander)"
            >
              <GeneralPortraitThumbnail :name="commander.name" />
              <span class="commander-definition-row-copy">
                <strong>{{ commander.name }}</strong>
                <small class="commander-definition-row-country">
                  <CountryFlagThumbnail
                    :country-id="countryFlagId(commander.country)"
                    alt=""
                    :eager="commander.name === selectedName"
                    :interactive="false"
                  />
                  <span>{{ countryLabel(commander.country) }}</span>
                  <code>{{ commander.country }}</code>
                </small>
              </span>
              <span class="commander-definition-row-rank">
                {{ locale.t("general-portraits.commander-definitions.catalog.rank", { rank: commander.rank }) }}
              </span>
              <LockKeyhole
                v-if="commander.extensionsPresent"
                :size="16"
                aria-hidden="true"
              />
            </button>
          </div>
        </section>

        <section class="commander-definitions-editor" aria-live="polite">
          <div v-if="!draft" class="commander-definitions-no-selection">
            {{ locale.t("general-portraits.commander-definitions.editor.no-selection") }}
          </div>
          <template v-else>
            <header class="commander-definitions-editor-header">
              <div>
                <p class="eyebrow">{{ locale.t("general-portraits.commander-definitions.editor.identity") }}</p>
                <h2
                  class="commander-definition-title"
                  role="button"
                  tabindex="0"
                  :aria-disabled="busy || !renameGate?.supported"
                  :title="locale.t(renameGate?.supported
                    ? 'general-portraits.commander-definitions.rename.action'
                    : 'general-portraits.commander-definitions.rename.unavailable')"
                  @dblclick="requestRenameIdentity"
                  @keydown.enter="requestRenameIdentity"
                  @keydown.space.prevent="requestRenameIdentity"
                >
                  {{ draft.name }}
                </h2>
                <p class="commander-definition-country">{{ draft.country }}</p>
              </div>
            </header>

            <div class="commander-definition-detail">
              <section
                class="commander-definition-portrait"
                :aria-label="locale.t('general-portraits.editor.preview')"
              >
                <div
                  class="commander-definition-portrait-frame"
                  @contextmenu.prevent.stop="openPortraitContextMenu"
                >
                  <ManagedImagePreviewSource
                    :request="portraitPreviewRequest"
                    :revision="workspace.summary?.revision"
                    :alt="locale.t('general-portraits.preview.alt', { name: draft.name })"
                    :loading-label="locale.t('general-portraits.preview.loading')"
                    :unavailable-label="locale.t('general-portraits.preview.unavailable')"
                    :error-label="locale.t('general-portraits.preview.failed')"
                  />
                </div>
                <button
                  class="button button--quiet"
                  type="button"
                  :disabled="!canReplacePortrait || busy"
                  :aria-busy="portraitReplaceBusy"
                  @click="replaceSelectedPortrait"
                >
                  <ImagePlus :size="17" aria-hidden="true" />
                  {{ locale.t(portraitReplaceBusy
                    ? "general-portraits.action.replacing"
                    : "general-portraits.action.replace") }}
                </button>
              </section>

              <div class="commander-definition-fields">
                <p
                  v-if="draft.extensionsPresent"
                  class="commander-definitions-extension-warning"
                  role="alert"
                >
                  <AlertTriangle :size="18" aria-hidden="true" />
                  {{ locale.t("general-portraits.commander-definitions.editor.extension-locked") }}
                </p>

                <fieldset class="commander-definitions-country" :disabled="editBlocked || draftEditBusy">
                  <legend>
                    <Flag :size="17" aria-hidden="true" />
                    {{ locale.t("general-portraits.commander-definitions.editor.country") }}
                  </legend>
                  <label>
                    <span>{{ locale.t("general-portraits.commander-definitions.editor.country") }}</span>
                    <VisualResourceSelect
                      v-model="draft.country"
                      :options="countrySelectOptions"
                      :ariaLabel="locale.t('general-portraits.commander-definitions.editor.country')"
                      :disabled="editBlocked || draftEditBusy"
                    >
                      <template #visual="{ option, selected }">
                        <CountryFlagThumbnail
                          v-if="option"
                          :country-id="option.value"
                          alt=""
                          :eager="selected"
                          :interactive="false"
                        />
                        <Flag v-else :size="18" aria-hidden="true" />
                      </template>
                    </VisualResourceSelect>
                  </label>
                </fieldset>

                <fieldset class="commander-definitions-rank" :disabled="editBlocked || draftEditBusy">
                  <legend>
                    <SlidersHorizontal :size="17" aria-hidden="true" />
                    {{ locale.t("general-portraits.commander-definitions.editor.rank") }}
                  </legend>
                  <label>
                    <span>{{ locale.t("general-portraits.commander-definitions.editor.rank") }}</span>
                    <select v-model.number="draft.rank">
                      <option v-for="rank in rankOptions" :key="rank" :value="rank">
                        {{ rank }}
                      </option>
                    </select>
                  </label>
                </fieldset>

                <fieldset class="commander-definitions-medals" :disabled="editBlocked || draftEditBusy">
                  <legend>{{ locale.t("general-portraits.commander-definitions.editor.medals") }}</legend>
                  <label v-for="([field, labelKey]) in medalFields" :key="field">
                    <span>{{ locale.t(labelKey) }}</span>
                    <select v-model.number="draft[field]">
                      <option v-for="level in medalOptions" :key="level" :value="level">
                        {{ level }}
                      </option>
                    </select>
                  </label>
                </fieldset>

                <div class="commander-definitions-actions">
                  <button
                    class="button button--quiet"
                    type="button"
                    :disabled="!draftChanged || busy"
                    @click="resetDraft"
                  >
                    <RotateCcw :size="17" aria-hidden="true" />
                    {{ locale.t("general-portraits.commander-definitions.action.reset") }}
                  </button>
                </div>
              </div>
            </div>
          </template>
        </section>
      </div>

      <footer class="commander-definitions-footer">
        <div class="commander-definitions-status" aria-live="polite">
          <span
            v-if="bundleNotice"
            :class="{ 'commander-definitions-error': bundleNotice.state === 'error' }"
            :role="bundleNotice.state === 'error' ? 'alert' : 'status'"
          >
            {{ bundleNotice.text }}
          </span>
          <span v-else-if="localizedError" class="commander-definitions-error" role="alert">
            {{ localizedError }}
          </span>
          <span v-else-if="operationStatusKey">{{ locale.t(operationStatusKey) }}</span>
        </div>
        <button
          class="button button--quiet"
          type="button"
          :disabled="!dirty
            || busy
            || (commanderDirty && !commanderResource)
            || (portraitDirty && !portraitResource)"
          :aria-busy="checkpointBusy"
          @click="createCheckpoint"
        >
          <Save :size="17" aria-hidden="true" />
          {{ locale.t(checkpointBusy
            ? "general-portraits.commander-definitions.action.checkpointing"
            : "general-portraits.commander-definitions.action.checkpoint") }}
        </button>
      </footer>
    </template>
  </section>
  <DiscardChangesDialog
    v-if="pendingSelectionName"
    :title="locale.t('general-portraits.commander-definitions.unsaved.title')"
    :description="locale.t('general-portraits.commander-definitions.unsaved.description')"
    :keep-label="locale.t('general-portraits.commander-definitions.unsaved.keep')"
    :discard-label="locale.t('general-portraits.commander-definitions.unsaved.discard')"
    @keep="pendingSelectionName = null"
    @discard="discardAndSwitchCommander"
  />
  <DiscardChangesDialog
    v-if="pendingRenameConfirmation"
    :title="locale.t('general-portraits.commander-definitions.rename.unsaved.title')"
    :description="locale.t('general-portraits.commander-definitions.rename.unsaved.description')"
    :keep-label="locale.t('general-portraits.commander-definitions.unsaved.keep')"
    :discard-label="locale.t('general-portraits.commander-definitions.rename.unsaved.discard')"
    @keep="pendingRenameConfirmation = false"
    @discard="discardDraftAndRename"
  />
  <DiscardChangesDialog
    v-if="pendingCreateConfirmation"
    :title="locale.t('general-portraits.commander-definitions.add.unsaved.title')"
    :description="locale.t('general-portraits.commander-definitions.add.unsaved.description')"
    :keep-label="locale.t('general-portraits.commander-definitions.unsaved.keep')"
    :discard-label="locale.t('general-portraits.commander-definitions.add.unsaved.discard')"
    @keep="pendingCreateConfirmation = false"
    @discard="discardDraftAndCreate"
  />
  <CommanderDefinitionCreateDialog
    v-if="createDialogOpen"
    :portraits="allPortraits"
    :existing-portrait-names="workspace.generalPortraits?.portraits.map((portrait) => portrait.name) ?? []"
    :used-portrait-names="usedPortraitNames"
    :countries="availableCountries"
    :busy="addBusy"
    :error-message="localizedError"
    @close="createDialogOpen = false"
    @confirm="createDefinition"
  />
  <CommanderIdentityRenameDialog
    v-if="renameDialogOpen && selectedCommander && selectedReferenceIdentity"
    :current-name="selectedCommander.name"
    :known-names="referenceIndex?.identities.map((identity) => identity.name) ?? []"
    :scenario-count="renameScenarioCount"
    :tutorial-reference-count="selectedReferenceIdentity.tutorialReferenceCount"
    :string-key-count="renameStringKeyCount"
    :busy="renameBusy"
    :error-message="localizedError"
    @close="renameDialogOpen = false"
    @confirm="renameIdentity"
  />
  <CanvasAssetContextMenu
    v-if="portraitContextMenu && selectedCommander"
    :x="portraitContextMenu.x"
    :y="portraitContextMenu.y"
    :title="selectedCommander.name"
    :replace-label="locale.t('general-portraits.action.replace')"
    :save-as-label="locale.t('general-portraits.commander-definitions.bundle.portrait-save-as')"
    :busy="portraitExporting || portraitReplaceBusy || bundleBusy"
    @replace="replaceSelectedPortrait"
    @save-as="saveSelectedPortraitAs"
    @close="portraitContextMenu = null"
  />
</template>
