<script setup lang="ts">
import {
  AlertTriangle,
  Check,
  Copy,
  Flag,
  ImagePlus,
  LoaderCircle,
  ChevronDown,
  Plus,
  RotateCcw,
  Save,
  Search,
  Swords,
  Files,
  Trash2,
  X
} from "@lucide/vue";
import { computed, nextTick, onBeforeUnmount, onMounted, ref, shallowRef, watch } from "vue";
import { useVirtualRows } from "../../composables/use-virtual-rows";
import { useContainedPopover } from "../../composables/use-contained-popover";
import { useWorkspaceLeaveGuard } from "../../composables/use-workspace-leave-guard";
import { useScenarioDisplayAliases } from "../../composables/use-scenario-display-aliases";
import {
  countryFieldRegistry,
  type CountryFieldContribution,
  type CountryFieldGroup
} from "../../country-fields";
import {
  buildCommanderCountryOptions,
  type CommanderCountryOption
} from "../../features/commander-definitions/model";
import {
  buildCountryStats,
  copyCountryAttributes,
  createDefaultCountry,
  countryDisplayName,
  countryFingerprint,
  countryMatchesSearch,
  nextCustomCountryId,
  validateCountryValues,
  type CountryCopySource,
  type CountryStats
} from "../../features/countries/model";
import {
  sameCountryAppearance,
  countryProfile,
  resolveCountryProfileProject,
  withCountryProfile,
  withSharedCountryAppearance,
  withoutCountryProfile,
  type CountryScenarioReference
} from "../../features/country-profiles/model";
import { scenarioDisplayIdentity } from "../../features/scenario-display/model";
import { entryValue } from "../../features/string-tables/model";
import { selectAssetSource } from "../../services/asset-source-picker";
import { useLocaleStore } from "../../stores/locale";
import { useWorkspaceStore } from "../../stores/workspace";
import type {
  CanonicalCountryProfile,
  CanonicalScenario,
  CanonicalScenarioCountry,
  ImportPreview,
  ScenarioResourceDescriptor
} from "../../types/contracts";
import DiscardChangesDialog from "../ui/DiscardChangesDialog.vue";
import CountryFlagThumbnail from "../common/CountryFlagThumbnail.vue";
import GeneralPortraitThumbnail from "../common/GeneralPortraitThumbnail.vue";
import ScenarioThumbnail from "../common/ScenarioThumbnail.vue";
import CountryCopyDialog from "./CountryCopyDialog.vue";
import CountryFieldControl from "./CountryFieldControl.vue";
import CountryFlagVisualEditor from "../country-visuals/CountryFlagVisualEditor.vue";
import ColorPickerField from "../ui/ColorPickerField.vue";
import SmartNumberControl from "../ui/SmartNumberControl.vue";

interface ScenarioEntry {
  artifact: ImportPreview;
  scenario: CanonicalScenario;
  stats: Map<string, CountryStats>;
  dirty: boolean;
}

interface ScenarioCountryRow {
  key: string;
  country: CanonicalScenarioCountry;
  stats: CountryStats;
  references: readonly ScenarioCountryReferenceRow[];
  preferredName: string;
}

interface ScenarioCountryReferenceRow extends CountryScenarioReference {
  resourceId: string;
  resource: ScenarioResourceDescriptor | null;
  areaCount: number;
  armyCount: number;
}

const workspace = useWorkspaceStore();
const locale = useLocaleStore();
const search = ref("");
const selectedKey = ref("");
const pendingSelectionKey = ref("");
const draft = shallowRef<CanonicalScenarioCountry | null>(null);
const displayNameDraft = ref("");
const countryNameEditing = ref(false);
const countryNameEditValue = ref("");
const countryNameInputRef = ref<HTMLInputElement | null>(null);
const baseline = ref("");
type RetainedCountryDraft = { country: CanonicalScenarioCountry; name: string; baseline: string; references: readonly ScenarioCountryReferenceRow[]; valid: boolean };
const retainedCountries = shallowRef(new Map<string, RetainedCountryDraft>());
const countryWrites = new Map<string, { entry: RetainedCountryDraft; promise: Promise<boolean> }>();
const committed = ref(false);
const copyDialogOpen = ref(false);
const commanderPickerOpen = ref(false);
const createDialogOpen = ref(false);
const deleteDialogOpen = ref(false);
const newCountryDisplayName = ref("");
const newCountryCode = ref("");
const newCountryFlagPath = ref("");
const newCountryFlagPicking = ref(false);
const newCountryError = ref("");
const committing = ref(false);
const commanderPickerRef = ref<HTMLElement | null>(null);
const commanderPickerStyle = useContainedPopover(commanderPickerRef, () => commanderPickerOpen.value, ".country-editor-form");
const { aliases } = useScenarioDisplayAliases(() => workspace.summary?.rootPath);
const runtimeEntries = computed(() => workspace.scenarioRuntimeIdentity?.entries ?? []);

const fields = computed(() => {
  void countryFieldRegistry.revision.value;
  return countryFieldRegistry.list();
});
const visualFieldIds = new Set(["commander", "red", "green", "blue", "alpha"]);
const groups: readonly CountryFieldGroup[] = ["command", "appearance"];
const fieldsByGroup = computed(() => {
  const result = {} as Record<CountryFieldGroup, readonly CountryFieldContribution[]>;
  for (const group of groups) {
    result[group] = fields.value.filter(
      (field) => field.group === group && !visualFieldIds.has(field.id)
    );
  }
  return result;
});
const scenarioEntries = computed<readonly ScenarioEntry[]>(() =>
  workspace.importedScenarioArtifacts
    .filter((artifact): artifact is ImportPreview & { scenario: CanonicalScenario } =>
      Boolean(artifact.scenario)
    )
    .map((artifact) => ({
      artifact,
      scenario: artifact.scenario,
      stats: buildCountryStats(artifact.scenario),
      dirty: workspace.isScenarioImportDirty(artifact.importId)
    }))
);
const scenarioArtifacts = computed(() => scenarioEntries.value.map((entry) => ({
  ...entry.artifact,
  scenario: entry.scenario
})));
const referencesByCountry = computed<ReadonlyMap<string, readonly ScenarioCountryReferenceRow[]>>(() => {
  const byCountry = new Map<string, Map<string, ScenarioCountryReferenceRow>>();
  const put = (countryId: string, key: string, reference: ScenarioCountryReferenceRow): void => {
    const entries = byCountry.get(countryId) ?? new Map<string, ScenarioCountryReferenceRow>();
    entries.set(key, reference);
    byCountry.set(countryId, entries);
  };

  
  const loadedPaths = new Set(scenarioEntries.value.map(entry => normalizedPath(entry.artifact.artifactPath)));
  for (const resource of workspace.scenarioResources) {
    const scenarioKey = normalizedPath(resource.artifactPath);
    if (scenarioKey && loadedPaths.has(scenarioKey)) continue;
    for (const summary of resource.countries) {
      put(summary.country.id, scenarioKey, {
        importId: "",
        resourceId: resource.resourceId,
        resource,
        scenarioFileName: resource.fileName,
        scenarioId: resource.fileName,
        country: { ...summary.country },
        areaCount: summary.areaCount,
        armyCount: summary.armyCount
      });
    }
  }

  for (const entry of scenarioEntries.value) {
    const scenarioKey = normalizedPath(entry.artifact.artifactPath);
    const resource = workspace.scenarioResources.find(
      (candidate) => normalizedPath(candidate.artifactPath) === scenarioKey
    ) ?? null;
    for (const country of entry.scenario.countries) {
      const stats = entry.stats.get(country.id) ?? { areas: 0, armies: 0 };
      put(country.id, scenarioKey || `import:${entry.artifact.importId}`, {
        importId: entry.artifact.importId,
        resourceId: resource?.resourceId ?? "",
        resource,
        scenarioFileName: entry.scenario.fileName || resource?.fileName || "",
        scenarioId: entry.scenario.id,
        country: { ...country },
        areaCount: stats.areas,
        armyCount: stats.armies
      });
    }
  }

  return new Map([...byCountry].map(([countryId, entries]) => [
    countryId,
    [...entries.values()].sort((left, right) =>
      left.scenarioFileName.localeCompare(right.scenarioFileName, "zh-CN")
    )
  ]));
});
const profileProject = computed(() =>
  resolveCountryProfileProject(
    workspace.countryProfiles,
    scenarioArtifacts.value,
    referencesByCountry.value
  )
);
const newCountryCodeError = computed(() => {
  const code = newCountryCode.value.trim();
  if (!code) return "请输入国家代码。";
  if (!/^[A-Za-z0-9]+$/u.test(code)) return "国家代码只能包含英文字母和数字。";
  if (code.length > 7) return "国家代码不能超过 7 个字符。";
  const normalized = code.toLocaleLowerCase("en-US");
  return profileProject.value.profiles.some(
    (profile) => profile.country.id.toLocaleLowerCase("en-US") === normalized
  )
    ? `国家代码 ${code} 已存在，请使用其它代码。`
    : "";
});
const allCountryLocations = computed<readonly ScenarioCountryRow[]>(() =>
  profileProject.value.profiles.map((profile) => {
    const references = referencesByCountry.value.get(profile.country.id) ?? [];
    const stats = references.reduce<CountryStats>((total, reference) => {
      return {
        areas: total.areas + reference.areaCount,
        armies: total.armies + reference.armyCount
      };
    }, { areas: 0, armies: 0 });
    return {
      key: profile.country.id,
      country: profile.country,
      stats,
      references,
      preferredName: profile.displayName
    };
  })
);
const countryRows = computed<readonly ScenarioCountryRow[]>(() => {
  const query = search.value.trim().toLocaleLowerCase(locale.locale);
  if (!query) return allCountryLocations.value;
  return allCountryLocations.value.filter((row) =>
    countryMatchesSearch(row.country, fields.value, query, locale.locale)
    || displayName(row.country, row.preferredName).toLocaleLowerCase(locale.locale).includes(query)
    || row.references.some((reference) => reference.scenarioFileName
      .toLocaleLowerCase(locale.locale).includes(query))
  );
});
const visibleCountryRows = countryRows;
const selectedLocation = computed(() =>
  allCountryLocations.value.find((location) => location.key === selectedKey.value) ?? null
);
const selectedProfile = computed(() =>
  selectedLocation.value
    ? countryProfile(profileProject.value, selectedLocation.value.country.id)
    : null
);
const selectedReferences = computed(() => selectedLocation.value?.references ?? []);
const selectedStats = computed(() => selectedLocation.value?.stats ?? { areas: 0, armies: 0 });
const totalCountryCount = computed(() =>
  profileProject.value.profiles.length
);
const dirtyScenarioCount = computed(() => scenarioEntries.value.filter((entry) => entry.dirty).length);
const dirty = computed(() =>
  draft.value !== null
  && `${countryFingerprint(draft.value)}\u0000${displayNameDraft.value}` !== baseline.value
);
useWorkspaceLeaveGuard({
  id: "countries.all.country-draft",
  moduleId: "countries",
  label: "All-countries draft",
  labelKey: "countries.all.unsaved.title",
  description: "Country changes have not been written to the controlled working copy.",
  descriptionKey: "countries.all.unsaved.description",
  isBlocking: () => dirty.value || retainedCountries.value.size > 0,
  canSave: () => !workspace.busyAction && (dirty.value && Object.keys(validationErrors.value).length === 0
    || [...retainedCountries.value.values()].some(entry => entry.valid)),
  saveWhileEditing: true,
  save: commitCountry,
  discard: resetDraft
});
const validationErrors = computed(() => {
  const errors: Record<string, string> = {};
  for (const issue of validateCountryValues(draft.value, fields.value)) {
    const field = issue.contribution;
    const label = field.labelKey ? locale.t(field.labelKey, {}, field.label) : field.label;
    errors[field.id] = issue.code === "range"
      ? locale.t("countries.workspace.validation.range", {
          label,
          min: field.min ?? "-Infinity",
          max: field.max ?? "Infinity"
        })
      : issue.code === "bytes"
        ? locale.t("countries.workspace.validation.bytes", {
            label,
            max: field.maxBytes ?? 0
          })
      : locale.t(`countries.workspace.validation.${issue.code}`, { label });
  }
  return errors;
});
const colorHex = computed(() => {
  if (!draft.value) return "#000000";
  return `#${[draft.value.red, draft.value.green, draft.value.blue]
    .map((channel) => Math.max(0, Math.min(255, Number(channel) || 0)).toString(16).padStart(2, "0"))
    .join("")}`;
});
const commanderOptions = computed(() => {
  const values = workspace.commanderDefinitions?.commanders ?? [];
  const current = draft.value?.commander.trim();
  if (!current || values.some((commander) => commander.name === current)) return values;
  return [{
    name: current,
    country: draft.value?.id ?? "",
    rank: 0,
    infantry: 0,
    airForce: 0,
    artillery: 0,
    armour: 0,
    navy: 0,
    honour: 0
  }, ...values];
});
const commanderCountryOptions = computed(() => buildCommanderCountryOptions({
  commanders: commanderOptions.value,
  countryProfiles: profileProject.value.profiles,
  countryVisualAtlases: workspace.countryVisuals?.atlases,
  scenarioArtifacts: scenarioArtifacts.value,
  locale: locale.locale
}));
const selectedCommanderOption = computed(() => commanderOptions.value.find(
  (commander) => commander.name === draft.value?.commander
) ?? null);
const targetCanEdit = computed(() => workspace.countryProfilesEditSupported);
const commitBusy = computed(() =>
  committing.value || Boolean(workspace.busyAction)
);
const structureBusy = computed(() => commitBusy.value);
const draftEditBusy = computed(() => Boolean(workspace.busyAction) && !committing.value);
const countryCreationSupported = computed(() =>
  targetCanEdit.value && workspace.countryVisualEditSupported
);
const localizedError = computed(() =>
  workspace.countryEditMessage ? locale.localizeMessage(workspace.countryEditMessage) : ""
);
const copySources = computed<readonly CountryCopySource[]>(() =>
  allCountryLocations.value
    .filter((location) => location.key !== selectedKey.value)
    .map((location) => ({
      key: location.key,
      importId: location.references[0]?.importId ?? "",
      scenarioFileName: location.references[0]?.scenarioFileName ?? "通用资料",
      country: location.country
    }))
);
const {
  containerRef: countryListRef,
  onScroll: onCountryListScroll,
  scrollToKey,
  totalSize: countryListSize,
  visibleRows: virtualCountryRows
} = useVirtualRows(countryRows, () => 68, {
  overscan: 272,
  initialViewportSize: 640
});

watch(countryRows, (rows) => {
  if (selectedLocation.value || dirty.value) return;
  const first = rows[0];
  if (first) loadCountry(first);
}, { immediate: true });

watch(
  () => selectedProfile.value,
  (source) => {
    if (!source || dirty.value || committing.value) return;
    const fingerprint = `${countryFingerprint(source.country)}\u0000${source.displayName}`;
    if (fingerprint !== baseline.value) loadCountrySource(source);
  }
);

onMounted(() => document.addEventListener("pointerdown", closeCommanderPickerFromOutside));

onBeforeUnmount(() => {
  document.removeEventListener("pointerdown", closeCommanderPickerFromOutside);
});

function closeCommanderPickerFromOutside(event: PointerEvent): void {
  if (!commanderPickerOpen.value || commanderPickerRef.value?.contains(event.target as Node)) return;
  commanderPickerOpen.value = false;
}

function normalizedPath(path: string): string {
  return path.replaceAll("\\", "/").toLocaleLowerCase("en-US");
}

function displayName(country: CanonicalScenarioCountry, preferredName = ""): string {
  return countryDisplayName(country, locale.t("countries.workspace.unnamed"), preferredName);
}

function referenceNames(row: ScenarioCountryRow): string[] {
  return [...new Set(row.references.map((reference) =>
    referenceIdentity(reference)?.displayName ?? reference.scenarioFileName
  ))];
}

function referenceSummary(row: ScenarioCountryRow): string {
  const names = referenceNames(row);
  if (!names.length) return "未被剧本引用";
  const visible = names.slice(0, 2).join("、");
  return names.length > 2 ? `${visible} 等 ${names.length} 个剧本` : visible;
}

function loadCountry(row: ScenarioCountryRow): void {
  selectedKey.value = row.key;
  loadCountrySource({
    displayName: row.preferredName,
    country: row.country
  });
  const retained = retainedCountries.value.get(row.key);
  if (retained) { draft.value = { ...retained.country }; displayNameDraft.value = retained.name; baseline.value = retained.baseline; }
  pendingSelectionKey.value = "";
}

function loadCountrySource(profile: CanonicalCountryProfile): void {
  draft.value = { ...profile.country };
  displayNameDraft.value = profile.displayName;
  countryNameEditing.value = false;
  countryNameEditValue.value = "";
  baseline.value = `${countryFingerprint(profile.country)}\u0000${profile.displayName}`;
  committed.value = false;
  commanderPickerOpen.value = false;
}

function requestSelection(row: ScenarioCountryRow): void {
  if (row.key === selectedKey.value) return;
  rememberCountryDraft();
  void commitCountry();
  loadCountry(row);
}

function discardAndSwitch(): void {
  const next = allCountryLocations.value.find((row) => row.key === pendingSelectionKey.value);
  if (next) loadCountry(next);
  else pendingSelectionKey.value = "";
}

function updateField(contribution: CountryFieldContribution, value: string): void {
  const current = draft.value;
  if (!current || contribution.readOnly) return;
  const normalized = contribution.normalize?.(value, current) ?? value;
  draft.value = { ...current, [contribution.field]: normalized,
    ...(contribution.field === "ai" ? { controlMode: "fixed" } : {}) };
  committed.value = false;
}

function beginCountryNameEdit(): void {
  if (!draft.value || draftEditBusy.value || !targetCanEdit.value) return;
  countryNameEditValue.value = displayName(draft.value, displayNameDraft.value);
  countryNameEditing.value = true;
  void nextTick(() => {
    countryNameInputRef.value?.focus();
    countryNameInputRef.value?.select();
  });
}

function commitCountryNameEdit(): void {
  if (!countryNameEditing.value || !draft.value) return;
  const value = countryNameEditValue.value.trim();
  const current = displayName(draft.value, displayNameDraft.value);
  countryNameEditing.value = false;
  countryNameEditValue.value = "";
  if (!value || value === current) return;
  displayNameDraft.value = value;
  draft.value = { ...draft.value, label: value };
  committed.value = false;
}

function cancelCountryNameEdit(): void {
  countryNameEditing.value = false;
  countryNameEditValue.value = "";
}

function selectCommander(value: string): void {
  const contribution = fields.value.find((field) => field.id === "commander");
  if (contribution) updateField(contribution, value);
  commanderPickerOpen.value = false;
}

function commanderDisplayName(name: string): string {
  if (!name) return "未指定";
  return entryValue(workspace.stringTables, "cn", "desktop", name) || name;
}

function commanderCountryOption(countryCode: string): CommanderCountryOption {
  const normalized = countryCode.trim().toLocaleLowerCase("en-US");
  return commanderCountryOptions.value.find((country) => country.value === normalized) ?? {
    value: normalized || countryCode,
    label: countryCode || "未指定国家"
  };
}

function updateColor(value: string): void {
  const match = /^#([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i.exec(value);
  if (!match || !draft.value) return;
  draft.value = {
    ...draft.value,
    red: String(Number.parseInt(match[1]!, 16)),
    green: String(Number.parseInt(match[2]!, 16)),
    blue: String(Number.parseInt(match[3]!, 16))
  };
  committed.value = false;
}

function updateAlpha(value: string): void {
  if (!draft.value) return;
  draft.value = {
    ...draft.value,
    alpha: value
  };
  committed.value = false;
}

function resetDraft(): void {
  retainedCountries.value = new Map([...retainedCountries.value].filter(([key]) => key !== selectedKey.value));
  const source = selectedProfile.value;
  if (source) loadCountrySource(source);
}

function openCreateCountry(): void {
  if (dirty.value || structureBusy.value || !countryCreationSupported.value) return;
  newCountryDisplayName.value = "新国家";
  newCountryCode.value = nextCustomCountryId(new Set(profileProject.value.profiles.map(profile => profile.country.id)));
  newCountryFlagPath.value = "";
  newCountryError.value = "";
  createDialogOpen.value = true;
}

function closeCreateCountry(): void {
  if (structureBusy.value || newCountryFlagPicking.value) return;
  createDialogOpen.value = false;
  newCountryCode.value = "";
  newCountryFlagPath.value = "";
  newCountryError.value = "";
}

async function pickNewCountryFlag(): Promise<void> {
  if (structureBusy.value || newCountryFlagPicking.value) return;
  newCountryFlagPicking.value = true;
  newCountryError.value = "";
  try {
    const sourcePath = await selectAssetSource({
      title: "选择新国家的国旗资源",
      filterName: "PNG、JPEG 或 WebP 图片",
      extensions: ["png", "jpg", "jpeg", "webp"],
      libraryKinds: ["image"],
      importKind: "image"
    });
    if (sourcePath) newCountryFlagPath.value = sourcePath;
  } catch (error) {
    newCountryError.value = error instanceof Error ? error.message : "无法打开国旗素材选择器。";
  } finally {
    newCountryFlagPicking.value = false;
  }
}

function sourceFileName(sourcePath: string): string {
  return sourcePath.split(/[\\/]/u).at(-1) || sourcePath;
}

async function createCountry(): Promise<void> {
  if (structureBusy.value) return;
  const flagPath = newCountryFlagPath.value.trim();
  if (!countryCreationSupported.value) {
    newCountryError.value = "当前工程缺少可编辑的国家档案或国家旗帜资源，不能新增国家。";
    return;
  }
  if (!flagPath) {
    newCountryError.value = "请先选择新国家的国旗资源。";
    return;
  }
  const id = newCountryCode.value.trim();
  if (newCountryCodeError.value) {
    newCountryError.value = newCountryCodeError.value;
    return;
  }
  const displayName = newCountryDisplayName.value.trim() || "新国家";
  const nextProject = withCountryProfile(profileProject.value, {
    displayName,
    country: createDefaultCountry(id, displayName)
  });
  newCountryError.value = "";
  if (!await workspace.createCountry(id, flagPath, nextProject)) {
    newCountryError.value = workspace.countryEditMessage
      ? locale.localizeMessage(workspace.countryEditMessage)
      : "国家创建失败，未写入国家或国旗，请检查后重试。";
    return;
  }
  createDialogOpen.value = false;
  newCountryCode.value = "";
  newCountryFlagPath.value = "";
  const row = allCountryLocations.value.find((entry) => entry.key === id);
  if (row) {
    loadCountry(row);
    void nextTick(() => scrollToKey(row.key));
  }
}

function requestDeleteCountry(): void {
  if (
    dirty.value
    || structureBusy.value
    || !targetCanEdit.value
    || !selectedProfile.value
    || selectedReferences.value.length > 0
  ) return;
  deleteDialogOpen.value = true;
}

async function deleteCountry(): Promise<void> {
  const profile = selectedProfile.value;
  if (!profile || selectedReferences.value.length > 0 || structureBusy.value) return;
  const nextProject = withoutCountryProfile(profileProject.value, profile.country.id);
  if (!await workspace.replaceCountryProfiles(nextProject)) return;
  deleteDialogOpen.value = false;
  selectedKey.value = "";
  draft.value = null;
  baseline.value = "";
  const next = allCountryLocations.value[0];
  if (next) loadCountry(next);
}

function applyCopy(source: CountryCopySource): void {
  const current = draft.value;
  if (!current) return;
  draft.value = copyCountryAttributes(source.country, current);
  committed.value = false;
  copyDialogOpen.value = false;
}

function rememberCountryDraft(): void {
  if (!dirty.value || !draft.value) return;
  const entries = new Map(retainedCountries.value);
  const previous = entries.get(selectedKey.value);
  const country = { ...draft.value }, name = displayNameDraft.value;
  if (previous && countryFingerprint(previous.country) === countryFingerprint(country) && previous.name === name) return;
  entries.set(selectedKey.value, { country, name, baseline: baseline.value,
    references: [...selectedReferences.value], valid: Object.keys(validationErrors.value).length === 0 });
  retainedCountries.value = entries;
}

function commitCountry(): Promise<boolean> {
  rememberCountryDraft();
  for (const [selection, entry] of retainedCountries.value) {
    if (!entry.valid || workspace.busyAction || countryWrites.get(selection)?.entry === entry) continue;
    const write = { entry, promise: Promise.resolve(false) };
    write.promise = persistCountryEntry(selection, entry).finally(() => {
      if (countryWrites.get(selection) === write) countryWrites.delete(selection);
      committing.value = countryWrites.size > 0;
    });
    countryWrites.set(selection, write);
  }
  committing.value = countryWrites.size > 0;
  return Promise.all([...countryWrites.values()].map(write => write.promise))
    .then(results => results.every(Boolean));
}

async function persistCountryEntry(selection: string, entry: RetainedCountryDraft): Promise<boolean> {
  const current = entry.country;
  const persistedName = entry.name.trim();
  const session = workspace.projectSessionGeneration;
  const epoch = workspace.displayHistoryEpoch;
  const stillCurrent = () => session === workspace.projectSessionGeneration && epoch === workspace.displayHistoryEpoch
    && retainedCountries.value.get(selection) === entry;
  const profile = countryProfile(profileProject.value, current.id);
  if (!profile) return false;
  try {
    for (const reference of entry.references) {
      if (!await loadReferenceForEdit(reference)) return false;
      if (!stillCurrent()) return true;
    }
    let nextProject = withCountryProfile(profileProject.value, {
      displayName: persistedName,
      country: current
    });
    if (!sameCountryAppearance(current, profile.country)) {
      nextProject = withSharedCountryAppearance(nextProject, current.id, current);
    }
    if (!await workspace.replaceCountryProfiles(nextProject)) return false;
    if (!stillCurrent()) return true;
    if (retainedCountries.value.get(selection) === entry) {
      const retained = new Map(retainedCountries.value); retained.delete(selection); retainedCountries.value = retained;
    }
    if (selectedKey.value !== selection || draft.value?.id !== current.id) return true;
    baseline.value = `${countryFingerprint(current)}\u0000${persistedName}`;
    if (displayNameDraft.value === entry.name) displayNameDraft.value = persistedName;
    committed.value = !dirty.value;
    return true;
  } catch (error) {
    workspace.errorMessage = error instanceof Error ? error.message : String(error);
    return false;
  } finally {
    if (epoch !== workspace.displayHistoryEpoch && retainedCountries.value.get(selection) === entry) {
      const retained = new Map(retainedCountries.value); retained.delete(selection); retainedCountries.value = retained;
      const source = countryProfile(profileProject.value, current.id);
      if (selectedKey.value === selection && source) loadCountrySource(source);
    }
  }
}

async function loadReferenceForEdit(
  reference: ScenarioCountryReferenceRow
): Promise<{ importId: string; country: CanonicalScenarioCountry } | null> {
  let entry = referenceEntry(reference);
  if (!entry && reference.resourceId) {
    if (!await workspace.loadScenarioResource(reference.resourceId, false)) return null;
    entry = referenceEntry(reference);
  }
  const country = entry?.scenario.countries.find((candidate) => candidate.id === reference.country.id);
  return entry && country ? { importId: entry.artifact.importId, country } : null;
}

function referenceEntry(reference: ScenarioCountryReferenceRow): ScenarioEntry | null {
  if (reference.importId) {
    const byImportId = scenarioEntries.value.find(
      (entry) => entry.artifact.importId === reference.importId
    );
    if (byImportId) return byImportId;
  }
  const resourcePath = reference.resource?.artifactPath;
  return resourcePath
    ? scenarioEntries.value.find(
        (entry) => normalizedPath(entry.artifact.artifactPath) === normalizedPath(resourcePath)
      ) ?? null
    : null;
}

function referenceIdentity(reference: ScenarioCountryReferenceRow) {
  const entry = referenceEntry(reference);
  const source = entry?.artifact ?? reference.resource;
  return source ? scenarioDisplayIdentity(source, runtimeEntries.value, aliases.value) : null;
}

function scenarioOverrideFieldCount(reference: ScenarioCountryReferenceRow): number {
  const countryId = draft.value?.id;
  if (!countryId) return 0;
  return profileProject.value.scenarioOverrides.find((entry) =>
    entry.countryId === countryId
    && entry.scenarioFileName.toLocaleLowerCase() === reference.scenarioFileName.toLocaleLowerCase()
  )?.fields.length ?? 0;
}

function groupLabel(group: CountryFieldGroup): string {
  return locale.t(`countries.workspace.group.${group}`);
}

function moveSelection(direction: -1 | 1 | "first" | "last"): void {
  const rows = visibleCountryRows.value;
  if (rows.length === 0) return;
  const currentIndex = rows.findIndex((row) => row.key === selectedKey.value);
  const nextIndex = direction === "first"
    ? 0
    : direction === "last"
      ? rows.length - 1
      : Math.max(0, Math.min(rows.length - 1, (currentIndex < 0 ? 0 : currentIndex) + direction));
  const next = rows[nextIndex];
  if (!next) return;
  requestSelection(next);
  if (!dirty.value || next.key === selectedKey.value) {
    void nextTick(async () => {
      scrollToKey(next.key);
      await nextTick();
      if (selectedKey.value === next.key) {
        countryListRef.value?.querySelector<HTMLElement>(".all-country-index-row.is-selected")?.focus({ preventScroll: true });
      }
    });
  }
}
</script>

<template>
  <section class="all-countries-workspace solid-surface" :aria-busy="workspace.scenarioCatalogLoading || commitBusy">
    <header class="all-countries-header">
      <div>
        <p class="eyebrow">剧本与国家</p>
        <h1>{{ locale.t("module.countries.label", {}, "国家") }}</h1>
        <p>{{ locale.t("countries.all.workspace.summary", {
          scenarios: workspace.scenarioResources.length || scenarioEntries.length,
          countries: totalCountryCount,
          dirty: dirtyScenarioCount
        }) }}</p>
      </div>
      <div class="all-countries-header-actions">
        <label class="workspace-search">
          <Search :size="16" aria-hidden="true" />
          <span class="visually-hidden">{{ locale.t("countries.all.workspace.search") }}</span>
          <input v-model="search" type="search" :placeholder="locale.t('countries.all.workspace.search-placeholder')" />
        </label>
        <button
          class="button button--quiet"
          type="button"
          :disabled="dirty || structureBusy || !countryCreationSupported"
          :title="countryCreationSupported ? '新增国家' : '当前工程缺少可编辑的国家档案或旗帜资源'"
          @click="openCreateCountry"
        >
          <Plus :size="17" aria-hidden="true" />新增国家
        </button>
      </div>
    </header>

    <div v-if="workspace.scenarioCatalogFailures.length" class="all-country-failure" role="alert">
      <AlertTriangle :size="17" aria-hidden="true" />
      <details>
        <summary>{{ locale.t("countries.all.catalog.failed", { count: workspace.scenarioCatalogFailures.length }) }}</summary>
        <ul>
          <li v-for="failure in workspace.scenarioCatalogFailures" :key="failure.resourceId">
            {{ locale.t("countries.all.catalog.failure-item", {
              file: failure.fileName,
              message: locale.localizeMessage(failure)
            }) }}
          </li>
        </ul>
      </details>
    </div>

    <div v-if="workspace.scenarioResources.length === 0 && scenarioEntries.length === 0 && totalCountryCount === 0" class="all-country-empty">
      <Flag :size="30" aria-hidden="true" />
      <strong>{{ locale.t("countries.all.catalog.empty") }}</strong>
    </div>

    <div v-else class="all-countries-layout">
      <section class="all-country-index" :aria-label="locale.t('countries.all.list.title')">
        <header>
          <span>{{ locale.t("countries.all.list.title") }}</span>
          <small>{{ locale.t("countries.all.list.count", { count: visibleCountryRows.length }) }}</small>
        </header>
        <div
          ref="countryListRef"
          class="all-country-virtual-list"
          role="listbox"
          :aria-label="locale.t('countries.all.list.title')"
          @scroll="onCountryListScroll"
        >
          <div class="all-country-virtual-spacer" :style="{ height: `${countryListSize}px` }">
            <template v-for="virtualRow in virtualCountryRows" :key="virtualRow.item.key">
              <button
                :id="`all-country-row-${virtualRow.index}`"
                class="all-country-index-row"
                :class="{ 'is-selected': selectedKey === virtualRow.item.key }"
                type="button"
                role="option"
                :aria-selected="selectedKey === virtualRow.item.key"
                :tabindex="selectedKey === virtualRow.item.key ? 0 : -1"
                :style="{ height: `${virtualRow.size}px`, transform: `translate3d(0, ${virtualRow.offset}px, 0)` }"
                @click="requestSelection(virtualRow.item)"
                @keydown.up.prevent="moveSelection(-1)"
                @keydown.down.prevent="moveSelection(1)"
                @keydown.home.prevent="moveSelection('first')"
                @keydown.end.prevent="moveSelection('last')"
              >
                <CountryFlagThumbnail :country-id="virtualRow.item.country.id" :resource-name="virtualRow.item.country.name" />
                <span class="country-list-copy">
                  <strong>{{ displayName(virtualRow.item.country, virtualRow.item.preferredName) }}</strong>
                  <small class="country-list-code">国家代码 · {{ virtualRow.item.country.id }}</small>
                  <small :title="referenceNames(virtualRow.item).join('、')">
                    {{ referenceSummary(virtualRow.item) }}
                  </small>
                </span>
                <span class="country-list-stats">
                  <small>{{ locale.t("countries.all.list.territory", { count: virtualRow.item.stats.areas }) }}</small>
                  <small>{{ locale.t("countries.all.list.armies", { count: virtualRow.item.stats.armies }) }}</small>
                </span>
              </button>
            </template>
          </div>
          <div v-if="visibleCountryRows.length === 0" class="all-country-list-empty">
            {{ locale.t("countries.all.list.no-match") }}
          </div>
        </div>
      </section>

      <main class="all-country-editor">
        <template v-if="draft && selectedLocation">
          <header class="country-editor-header">
            <div class="country-editor-identity">
              <CountryFlagVisualEditor
                :country-id="draft.id"
                :resource-name="draft.name"
                :title="displayName(draft, displayNameDraft)"
                action-label="替换旗帜"
                picker-title="选择国家旗帜"
                :disabled="dirty || commitBusy"
                compact
              />
              <div>
                <input
                  v-if="countryNameEditing"
                  ref="countryNameInputRef"
                  v-model="countryNameEditValue"
                  class="country-editor-name-input"
                  type="text"
                  maxlength="256"
                  aria-label="国家名称"
                  @blur="commitCountryNameEdit"
                  @keydown.enter.stop.prevent="commitCountryNameEdit"
                  @keydown.esc.stop.prevent="cancelCountryNameEdit"
                />
                <h2
                  v-else
                  class="country-editor-name"
                  role="button"
                  tabindex="0"
                  :aria-disabled="commitBusy || !targetCanEdit"
                  title="双击重命名国家"
                  aria-label="双击或按回车重命名国家"
                  @dblclick="beginCountryNameEdit"
                  @keydown.enter.prevent="beginCountryNameEdit"
                  @keydown.f2.prevent="beginCountryNameEdit"
                >{{ displayName(draft, displayNameDraft) }}</h2>
                <div class="country-editor-meta">
                  <span class="country-editor-code">国家代码 · <code>{{ draft.id }}</code></span>
                  <span>被 {{ selectedReferences.length }} 个剧本引用</span>
                </div>
              </div>
            </div>
            <div class="country-editor-metrics">
              <span><Flag :size="15" aria-hidden="true" />{{ selectedStats.areas }}</span>
              <span><Swords :size="15" aria-hidden="true" />{{ selectedStats.armies }}</span>
            </div>
          </header>

          <form class="country-editor-form" @submit.prevent="commitCountry">
            <fieldset v-for="group in groups" :key="group" class="country-field-group">
              <legend :class="{ 'visually-hidden': group === 'appearance' }">{{ groupLabel(group) }}</legend>
              <div class="country-field-grid">
                <div v-if="group === 'command'" :ref="element => { commanderPickerRef = element as HTMLElement | null; }" class="country-visual-field country-commander-picker">
                  <span>指挥官</span>
                  <button
                    class="country-commander-control"
                    type="button"
                    :aria-expanded="commanderPickerOpen"
                    aria-haspopup="listbox"
                    :disabled="draftEditBusy || !targetCanEdit"
                    @click="commanderPickerOpen = !commanderPickerOpen"
                  >
                    <GeneralPortraitThumbnail v-if="draft.commander" :name="draft.commander" />
                    <span>
                      <strong>{{ commanderDisplayName(draft.commander) }}</strong>
                      <small v-if="selectedCommanderOption" class="country-commander-country">
                        <CountryFlagThumbnail
                          :country-id="commanderCountryOption(selectedCommanderOption.country).value"
                          alt=""
                          :interactive="false"
                        />
                        <span>{{ commanderCountryOption(selectedCommanderOption.country).label }}</span>
                        <code>{{ selectedCommanderOption.country }}</code>
                      </small>
                      <small v-else>{{ draft.commander || "未指定" }}</small>
                    </span>
                    <ChevronDown :size="17" aria-hidden="true" />
                  </button>
                  <div v-if="commanderPickerOpen" class="country-commander-popover" :style="commanderPickerStyle" role="listbox" aria-label="选择指挥官">
                    <button
                      type="button"
                      role="option"
                      :aria-selected="!draft.commander"
                      :class="{ 'is-selected': !draft.commander }"
                      @click="selectCommander('')"
                    >
                      <span class="country-commander-empty" aria-hidden="true">无</span>
                      <span><strong>不指定指挥官</strong><small>清除当前选择</small></span>
                      <Check v-if="!draft.commander" :size="17" aria-hidden="true" />
                    </button>
                    <button
                      v-for="commander in commanderOptions"
                      :key="commander.name"
                      type="button"
                      role="option"
                      :aria-selected="draft.commander === commander.name"
                      :class="{ 'is-selected': draft.commander === commander.name }"
                      @click="selectCommander(commander.name)"
                    >
                      <GeneralPortraitThumbnail :name="commander.name" />
                      <span>
                        <strong>{{ commanderDisplayName(commander.name) }}</strong>
                        <small class="country-commander-country">
                          <CountryFlagThumbnail
                            :country-id="commanderCountryOption(commander.country).value"
                            alt=""
                            :eager="false"
                            :interactive="false"
                          />
                          <span>{{ commanderCountryOption(commander.country).label }}</span>
                          <code>{{ commander.country }}</code>
                        </small>
                      </span>
                      <Check v-if="draft.commander === commander.name" :size="17" aria-hidden="true" />
                    </button>
                  </div>
                </div>
                <div v-if="group === 'appearance'" class="country-visual-field country-color-picker">
                  <ColorPickerField :model-value="colorHex" label="地图颜色" :disabled="draftEditBusy || !targetCanEdit" @update="updateColor" />
                  <div class="country-opacity-control">
                    <label for="country-map-opacity">透明度</label>
                    <SmartNumberControl input-id="country-map-opacity" :model-value="draft.alpha" :min="0" :max="255" :step="1" value-suffix=" / 255" variant="range" aria-label="地图颜色透明度" :disabled="draftEditBusy || !targetCanEdit" @update="updateAlpha" />
                  </div>
                </div>
                <CountryFieldControl
                  v-for="field in fieldsByGroup[group]"
                  :key="field.id"
                  :contribution="field"
                  :model-value="draft[field.field]"
                  :control-mode="draft.controlMode"
                  :disabled="draftEditBusy || !targetCanEdit"
                  :error="validationErrors[field.id]"
                  @update="updateField(field, $event)"
                />
              </div>
            </fieldset>

            <fieldset class="country-field-group country-reference-group">
              <legend><Files :size="16" aria-hidden="true" />引用剧本</legend>
              <div v-if="selectedReferences.length" class="country-reference-list">
                <article
                  v-for="reference in selectedReferences"
                  :key="`${reference.resourceId || reference.importId}:${reference.scenarioFileName}`"
                  class="country-reference-row"
                >
                  <ScenarioThumbnail
                    :request="referenceIdentity(reference)?.thumbnailRequest ?? null"
                    :revision="workspace.summary?.revision"
                    :alt="`${referenceIdentity(reference)?.displayName ?? reference.scenarioFileName} 剧本缩略图`"
                  />
                  <span>
                    <strong>{{ referenceIdentity(reference)?.displayName ?? reference.scenarioFileName }}</strong>
                    <small>{{ reference.scenarioFileName }}</small>
                  </span>
                  <em>
                    {{ scenarioOverrideFieldCount(reference) }} 个专属字段
                  </em>
                </article>
              </div>
              <p v-else class="country-reference-empty">当前国家尚未被任何剧本引用。</p>
            </fieldset>
          </form>

          <div v-if="localizedError" class="country-editor-error" role="alert">
            <AlertTriangle :size="17" aria-hidden="true" />{{ localizedError }}
          </div>
          <footer class="all-country-editor-footer">
            <div class="all-country-save-state" role="status" aria-live="polite">
              <span>{{ selectedReferences.length }} 个剧本引用</span>
            </div>
            <div class="all-country-editor-actions">
              <button
                class="button button--quiet all-country-delete-button"
                type="button"
                :disabled="dirty || structureBusy || !targetCanEdit || selectedReferences.length > 0"
                :title="selectedReferences.length > 0 ? '该国家仍被剧本引用，需先在对应地图剧本中完成结构变更。' : '删除未被剧本引用的通用国家'"
                @click="requestDeleteCountry"
              >
                <Trash2 :size="17" aria-hidden="true" />删除
              </button>
              <button class="button button--quiet" type="button" :disabled="!copySources.length || commitBusy" @click="copyDialogOpen = true">
                <Copy :size="17" aria-hidden="true" />{{ locale.t("countries.all.action.copy") }}
              </button>
              <button class="button button--quiet" type="button" :disabled="!dirty || commitBusy" @click="resetDraft">
                <RotateCcw :size="17" aria-hidden="true" />{{ locale.t("countries.all.action.reset") }}
              </button>
            </div>
          </footer>
        </template>
        <div v-else class="country-editor-empty">
          <Flag :size="28" aria-hidden="true" />
          <strong>{{ locale.t("countries.all.editor.empty-title") }}</strong>
          <span>{{ locale.t("countries.all.editor.empty-description") }}</span>
        </div>
      </main>
    </div>

    <CountryCopyDialog
      v-if="copyDialogOpen && draft"
      :sources="copySources"
      :target-id="draft.id"
      @apply="applyCopy"
      @close="copyDialogOpen = false"
    />
    <DiscardChangesDialog
      v-if="pendingSelectionKey"
      :title="locale.t('countries.all.unsaved.title')"
      :description="locale.t('countries.all.unsaved.description')"
      :keep-label="locale.t('countries.all.unsaved.keep')"
      :discard-label="locale.t('countries.all.unsaved.discard')"
      @keep="pendingSelectionKey = ''"
      @discard="discardAndSwitch"
    />
    <Teleport to="body">
      <div v-if="createDialogOpen" class="all-country-dialog-backdrop" @click.self="closeCreateCountry">
        <form class="all-country-structure-dialog glass-modal" @submit.prevent="createCountry">
          <header>
            <div><p class="eyebrow">通用国家资料</p><h2>新增国家</h2></div>
            <button class="icon-button" type="button" title="关闭" aria-label="关闭" :disabled="structureBusy" @click="closeCreateCountry">
              <X :size="19" aria-hidden="true" />
            </button>
          </header>
          <label>
            <span>新国家名称</span>
            <input v-model="newCountryDisplayName" type="text" maxlength="80" autocomplete="off" placeholder="新国家" autofocus />
          </label>
          <label>
            <span>国家代码</span>
            <input
              v-model="newCountryCode"
              type="text"
              maxlength="40"
              autocomplete="off"
              spellcheck="false"
              pattern="[A-Za-z0-9]+"
              placeholder="例如 custom1"
              :aria-invalid="Boolean(newCountryCodeError)"
              aria-describedby="all-country-code-hint"
            />
            <small id="all-country-code-hint" :class="{ 'is-error': newCountryCodeError }">
              {{ newCountryCodeError || "仅支持英文字母和数字；代码在整个工程中必须唯一。" }}
            </small>
          </label>
          <div class="all-country-flag-upload">
            <span>国旗资源</span>
            <button
              class="all-country-flag-picker"
              type="button"
              :disabled="structureBusy || newCountryFlagPicking || !workspace.countryVisualEditSupported"
              @click="pickNewCountryFlag"
            >
              <LoaderCircle v-if="newCountryFlagPicking" class="operation-spinner" :size="20" aria-hidden="true" />
              <ImagePlus v-else :size="20" aria-hidden="true" />
              <span>
                <strong>{{ newCountryFlagPath ? sourceFileName(newCountryFlagPath) : "选择国旗图片" }}</strong>
                <small>{{ newCountryFlagPath ? "点击可重新选择" : "支持 PNG、JPEG、WebP" }}</small>
              </span>
            </button>
          </div>
          <p v-if="newCountryError" class="all-country-create-error" role="alert">{{ newCountryError }}</p>
          <p>编辑器已生成一个可用代码，您也可以在新增前修改。新增后可在地图页面加入指定剧本。</p>
          <footer>
            <button class="button button--quiet" type="button" :disabled="structureBusy" @click="closeCreateCountry">取消</button>
            <button
              class="button button--primary"
              type="submit"
              :disabled="structureBusy || newCountryFlagPicking || !countryCreationSupported || !newCountryFlagPath || Boolean(newCountryCodeError)"
            >新增</button>
          </footer>
        </form>
      </div>
      <div v-if="deleteDialogOpen && selectedProfile" class="all-country-dialog-backdrop" @click.self="deleteDialogOpen = false">
        <section class="all-country-structure-dialog glass-modal" role="alertdialog" aria-modal="true" aria-labelledby="delete-country-title">
          <header>
            <div><p class="eyebrow">通用国家资料</p><h2 id="delete-country-title">删除 {{ displayName(selectedProfile.country, selectedProfile.displayName) }}</h2></div>
            <button class="icon-button" type="button" title="关闭" aria-label="关闭" :disabled="structureBusy" @click="deleteDialogOpen = false"><X :size="19" aria-hidden="true" /></button>
          </header>
          <p>该国家没有剧本引用。删除只会移除通用资料。</p>
          <footer>
            <button class="button button--quiet" type="button" :disabled="structureBusy" @click="deleteDialogOpen = false">取消</button>
            <button class="button button--primary all-country-delete-confirm" type="button" :disabled="structureBusy" @click="deleteCountry"><Trash2 :size="17" aria-hidden="true" />确认删除</button>
          </footer>
        </section>
      </div>
    </Teleport>
  </section>
</template>
