<script setup lang="ts">
import {
  AlertTriangle,
  Copy,
  FileCode2,
  Globe2,
  Plus,
  Pencil,
  PanelLeftClose,
  PanelLeftOpen,
  Plane,
  RotateCcw,
  Save,
  Search,
  Shield,
  Ship,
  SlidersHorizontal,
  Trash2
} from "@lucide/vue";
import { computed, nextTick, ref, shallowRef, watch } from "vue";
import { useWorkspaceLeaveGuard } from "../../composables/use-workspace-leave-guard";
import { useResizableSidebar } from "../../composables/use-resizable-sidebar";
import { useVirtualGroups } from "../../composables/use-virtual-groups";
import { useShellStore } from "../../stores/shell";
import { resolveArmyVisualTarget } from "../../features/country-visuals/model";
import {
  countryDisplayName,
  countryRuntimeResourceKey,
  standardCountryName
} from "../../features/countries/model";
import {
  armyFieldRegistry,
  type ArmyFieldContribution,
  type ArmyFieldGroup
} from "../../army-fields";
import {
  armyDefinitionCountries,
  armyDefinitionDomain,
  armyDefinitionFingerprint,
  armyDefinitionRows,
  armyFieldValue,
  armyIdentityKey,
  armyMatchesSearch,
  armyPlacementIdentity,
  sameRuntimeArmyType,
  cloneArmyDefinition,
  mergeArmyDefinitionDraft,
  createArmyPlacement,
  findArmyDefinition,
  hasArmyIdentity,
  updateArmyField,
  validArmyKey,
  validArmyCode,
  validArmyDisplayName,
  validateArmyPlacement,
  type ArmyDefinitionRow
} from "../../features/armies/model";
import { armyCounterSelectionPresentation } from "../../features/armies/counter-classes";
import { useArmyDisplayNames } from "../../composables/use-army-display-names";
import { useModuleNavigation } from "../../composables/use-module-navigation";
import { useLocaleStore } from "../../stores/locale";
import { useWorkspaceStore } from "../../stores/workspace";
import type {
  ArmyDefinitionIdentity,
  CanonicalArmyDefinition,
  CanonicalArmyDefinitionPlacement,
  CanonicalScenarioCountry
} from "../../types/contracts";
import DiscardChangesDialog from "../ui/DiscardChangesDialog.vue";
import ArmyCountriesDialog from "./ArmyCountriesDialog.vue";
import CountryArmyRoster from "./CountryArmyRoster.vue";
import { boundedCountryArmySpriteName, countryArmyRoster } from "../../features/armies/country-roster";
import ArmyCounterClassesDialog from "./ArmyCounterClassesDialog.vue";
import ArmyDeleteDialog from "./ArmyDeleteDialog.vue";
import ArmyFieldControl from "./ArmyFieldControl.vue";
import { armyRuntimeDefaults } from '../../features/armies/runtime-defaults';
import ArmyIdentityDialog from "./ArmyIdentityDialog.vue";
import ArmyMatchupTable from "./ArmyMatchupTable.vue";
import ArmyGlobalCombatRules from "./ArmyGlobalCombatRules.vue";
import CountryVisualSpriteEditor from "../country-visuals/CountryVisualSpriteEditor.vue";
import ArmyDefinitionThumbnail from "../common/ArmyDefinitionThumbnail.vue";
import CountryFlagThumbnail from "../common/CountryFlagThumbnail.vue";
import VisualResourceSelect from "../ui/VisualResourceSelect.vue";

type ArmySort = "type" | "country" | "strength" | "movement";
type IdentityDialogMode = "create" | "clone";

const FIELD_GROUPS: readonly ArmyFieldGroup[] = [
  "identity",
  "combat",
  "production",
  "behavior",
  "range",
  "modifiers",
  "traits"
];
const editorSections = [
  { id: "identity", label: "基础与外观", icon: Shield, groups: ["identity", "combat", "production", "range", "modifiers", "behavior", "traits"] },
  { id: "matchups", label: "兵种克制", icon: Copy, groups: [] }
] as const;
const activeEditorSection = ref("identity");
const visibleFieldGroups = computed(() =>
  editorSections.find(section => section.id === activeEditorSection.value)?.groups ?? []
);

const workspace = useWorkspaceStore();
const locale = useLocaleStore();
const shell = useShellStore();
const workspaceRoot = ref<HTMLElement | null>(null);
const search = ref("");
const countryFilter = ref("all");
const armyPage = ref<"catalog" | "country">("catalog");
const rosterCountry = ref("");
const rosterBusy = ref(false);
const sort = ref<ArmySort>("type");
const selectedKey = ref("");
const pendingSelectionKey = ref("");
const draft = shallowRef<CanonicalArmyDefinitionPlacement | null>(null);
const baseline = ref("");
const { displayArmyName } = useArmyDisplayNames();
const baselinePlacement = computed<CanonicalArmyDefinitionPlacement | null>(() => baseline.value ? JSON.parse(baseline.value) : null);
type RetainedArmyDraft = {
  placement: CanonicalArmyDefinitionPlacement;
  original: ArmyDefinitionIdentity | null;
  baseline: string;
};
const retainedDrafts = shallowRef<ReadonlyMap<string, RetainedArmyDraft>>(new Map());
const saved = ref(false);
const armyNameEditing = ref(false);
const armyNameEditValue = ref("");
const armyNameEditError = ref("");
const armyNameInputRef = ref<HTMLInputElement | null>(null);
const identityDialogMode = ref<IdentityDialogMode | null>(null);
const countriesDialogOpen = ref(false);
const counterClassesDialogOpen = ref(false);
const deleteDialogOpen = ref(false);
const {
  beginResize: beginSidebarResize,
  collapsed: sidebarCollapsed,
  layoutStyle: sidebarLayoutStyle,
  toggle: toggleSidebar
} = useResizableSidebar({
  storageKey: "conquering-editor.armies.sidebar-width",
  initialWidth: 310,
  minWidth: 250,
  maxWidth: 520
});

const catalog = computed(() => workspace.armyDefinitions);
const rows = computed(() => armyDefinitionRows(catalog.value));
const productionSummary = computed(() => {
  const current = draft.value;
  if (!current) return "";
  const attributes = current.definition.attributes;
  const city = `城市 ${attributes.productioncitylevel || "1"} 级`;
  const industry = `工业 ${attributes.productionindustrylevel || "1"} 级`;
  const rules: Record<string, string> = { city, industry, either: `${city}或${industry}`, both: `${city}且${industry}`, any: "不限制建筑等级" };
  if (attributes.productionrule) return `陆军招募要求：${rules[attributes.productionrule.toLowerCase()] ?? "未知规则"}。`;
  const groups = workspace.cardDefinitions?.groups;
  if (!groups) return "尚未载入卡片定义，默认产出条件需结合招募卡片确认。";
  const cards = new Map((groups.find(group => group.countryId === "others")?.definitions ?? []).map(card => [Number(card.id), card]));
  for (const card of groups.find(group => group.countryId === current.countryId)?.definitions ?? []) cards.set(Number(card.id), card);
  const defaults: Record<number, string> = { 0: "城市 3 级", 1: "工业 1 级", 2: "工业 1 级", 3: "工业 3 级", 4: "工业 2 级", 5: "工业 3 级", 28: "城市 4 级或工业 1 级" };
  const related = [...cards.values()].filter(card => sameRuntimeArmyType(card.relatedArmyId || card.id, current.definition.armyType, catalog.value?.runtimeProfile)
    && !["strategy", "development"].includes(card.cardType));
  return related.length ? related.map(card => `${card.title || card.name}：${card.cardType === "navy" ? "己方海上港口" : card.cardType === "airforce" ? "沿用机场与空军行动规则" : defaults[Number(card.id)] ?? "不限制建筑等级"}`).join("；")
    : "当前国家没有关联的招募卡片；仅修改兵种不能新增招募入口。";
});
const fields = computed(() => {
  void armyFieldRegistry.revision.value;
  return armyFieldRegistry.list();
});
const fieldsByGroup = computed(() => {
  const result = {} as Record<ArmyFieldGroup, readonly ArmyFieldContribution[]>;
  FIELD_GROUPS.forEach((group) => {
    result[group] = fields.value.filter(
      (field) => field.group === group && !["sprite", "counter-classes"].includes(field.id)
    );
  });
  return result;
});
const counterClassesField = computed(() => fields.value.find(
  (field) => field.id === "counter-classes"
) ?? null);
const counterClasses = computed(() => counterClassesField.value && draft.value
  ? armyFieldValue(draft.value.definition, counterClassesField.value)
  : "");
const counterClassesPresentation = computed(() =>
  armyCounterSelectionPresentation(counterClasses.value, draft.value
    ? String(armyRuntimeDefaults(draft.value.definition).counterclasses) : undefined)
);
const availableCounterClasses = computed(() => [...new Set(rows.value.map(
  (row) => row.definition.attributes.attackclass?.trim()
).filter((value): value is string => Boolean(value)))]);
const countryNamesById = computed(() => {
  const names = new Map<string, string>();
  const add = (country: CanonicalScenarioCountry, preferredName = "") => {
    const id = countryRuntimeResourceKey(country);
    if (!names.has(id)) names.set(id, countryDisplayName(country, id, preferredName));
  };
  for (const profile of workspace.countryProfiles?.profiles ?? []) add(profile.country, profile.displayName);
  for (const artifact of workspace.importedScenarioArtifacts) {
    for (const country of artifact.scenario?.countries ?? []) add(country);
  }
  
  
  for (const resource of workspace.scenarioResources) {
    for (const { country } of resource.countries) add(country);
  }
  return names;
});
const countryIds = computed(() => {
  const ids = new Set(catalog.value?.groups.map((group) => group.countryId) ?? []);
  ids.add("others");
  for (const id of countryNamesById.value.keys()) ids.add(id);
  for (const atlas of workspace.countryVisuals?.atlases ?? []) {
    for (const sprite of atlas.sprites) {
      const match = /^flag_([a-z0-9_-]+)\.png$/iu.exec(sprite.name);
      if (match?.[1]) ids.add(match[1].toLowerCase());
    }
  }
  const explicit = new Set(catalog.value?.groups.map(group => group.countryId));
  for (const id of catalog.value?.removedCountryIds ?? []) {
    if (!explicit.has(id) && id !== "others") ids.delete(id);
  }
  return [...ids].sort((left, right) => {
    if (left === "others") return -1;
    if (right === "others") return 1;
    return left.localeCompare(right, "en-US");
  });
});
const countryLabels = computed(() => Object.fromEntries(countryIds.value.map((countryId) => [
  countryId,
  countryGroupLabel(countryId)
])));
const countryFilterOptions = computed(() => [
  {
    value: "all",
    label: locale.t("armies.workspace.all-countries"),
    description: "显示全部国家组"
  },
  ...countryIds.value.map((countryId) => ({
    value: countryId,
    label: countryFriendlyLabel(countryId),
    description: countryId === "others" ? "共享兵种" : countryId
  }))
]);
const existingKeys = computed(
  () => new Set(rows.value.map((row) => armyIdentityKey(row.identity)))
);
const rosterCountries = computed(() => countryFilterOptions.value.filter(option => !["all", "others"].includes(option.value)));
const visibleRows = computed(() => {
  const values = rows.value.filter(
    (row) =>
      (countryFilter.value === "all" || row.identity.countryId === countryFilter.value) &&
      armyMatchesSearch(row, fields.value, search.value, locale.locale)
  );
  return values.sort((left, right) => {
    if (sort.value === "strength" || sort.value === "movement") {
      return right.definition[sort.value] - left.definition[sort.value]
        || compareIdentity(left, right);
    }
    if (sort.value === "country") {
      return left.identity.countryId.localeCompare(right.identity.countryId, "en-US")
        || left.identity.armyType.localeCompare(right.identity.armyType, "en-US");
    }
    return left.identity.armyType.localeCompare(right.identity.armyType, "en-US")
      || left.identity.countryId.localeCompare(right.identity.countryId, "en-US");
  });
});
const visibleRowGroups = computed(() => ([
  {
    id: "land" as const,
    label: locale.t("armies.workspace.domain.land"),
    icon: Shield,
    rows: visibleRows.value.filter((row) => armyDefinitionDomain(row.definition) === "land")
  },
  {
    id: "navy" as const,
    label: locale.t("armies.workspace.domain.navy"),
    icon: Ship,
    rows: visibleRows.value.filter((row) => armyDefinitionDomain(row.definition) === "navy")
  },
  {
    id: "air" as const,
    label: locale.t("armies.workspace.domain.air"),
    icon: Plane,
    rows: visibleRows.value.filter((row) => armyDefinitionDomain(row.definition) === "air")
  }
]).filter((group) => group.rows.length > 0));
const listRowHeight = computed(() => Math.max(64, 64 * shell.fontScalePercent / 100));
const listHeaderHeight = computed(() => Math.max(38, 38 * shell.fontScalePercent / 100));
const {
  containerRef: armyListRef, windows: armyListWindows, onScroll: onArmyListScroll,
  scrollToKey: scrollToArmyKey, onKeydown: onArmyListKeydown
} = useVirtualGroups(visibleRowGroups, group => group.id, group => group.rows,
  row => armyIdentityKey(row.identity), () => listRowHeight.value, () => listHeaderHeight.value);
watch(selectedKey, key => void nextTick(() => scrollToArmyKey(key)), { flush: "post" });
const selectedRow = computed(() => {
  const original = retainedDrafts.value.get(selectedKey.value)?.original;
  const key = original ? armyIdentityKey(original) : selectedKey.value;
  return rows.value.find(row => armyIdentityKey(row.identity) === key) ?? null;
});
const selectedIdentity = computed(() => selectedRow.value?.identity ?? null);
const dirty = computed(
  () => draft.value !== null && armyDefinitionFingerprint(draft.value) !== baseline.value
);
useWorkspaceLeaveGuard({
  id: "armies.definition-draft",
  moduleId: "armies",
  label: "Army definition draft",
  labelKey: "armies.unsaved.title",
  description: "Army definition changes have not been written to the controlled working copy.",
  descriptionKey: "armies.unsaved.description",
  isBlocking: () => dirty.value || retainedDrafts.value.size > 0,
  canSave: () => !mutationBusy.value && (dirty.value && !formInvalid.value
    || [...retainedDrafts.value.values()].some(canSaveRetainedDraft)),
  save: saveDefinition,
  saveWhileEditing: true,
  discard: () => { retainedDrafts.value = new Map(); resetDraft(); }
});
const validation = computed(() => validateArmyPlacement(draft.value, fields.value));
const fieldErrors = computed(() => {
  const errors: Record<string, string> = {};
  for (const issue of validation.value.fields) {
    const field = issue.contribution;
    const label = field.labelKey ? locale.t(field.labelKey, {}, field.label) : field.label;
    errors[field.id] = issue.code === "range"
      ? locale.t("armies.validation.range", {
          label,
          min: field.min ?? "-∞",
          max: field.max ?? "∞"
        })
      : locale.t(`armies.validation.${issue.code}`, { label });
  }
  if (validation.value.minMaxOrder) {
    errors["min-attack"] = locale.t("armies.validation.attack-order");
    errors["max-attack"] = locale.t("armies.validation.attack-order");
  }
  for (const [fieldId, rule] of Object.entries(validation.value.runtimeFieldErrors)) {
    errors[fieldId] = locale.t(`armies.validation.runtime.${rule}`);
  }
  if (draft.value && !validArmyCode(draft.value.definition.armyType, baselinePlacement.value?.definition.armyType)) {
    errors["army-type"] = "代码须以英文字母或下划线开头，仅使用英文字母、数字、下划线和连字符。";
  }
  const name = draft.value?.definition.attributes.name ?? "";
  if (name !== (baselinePlacement.value?.definition.attributes.name ?? "") && !validArmyDisplayName(name)) {
    errors["display-name"] = "显示名称最多 128 个字符，不能包含换行或控制字符。";
  }
  return errors;
});
const draftIdentity = computed(() => draft.value ? armyPlacementIdentity(draft.value) : null);
const identityInvalid = computed(() => {
  const identity = draftIdentity.value;
  return identity ? !validArmyKey(identity.countryId)
    || !validArmyCode(identity.armyType, baselinePlacement.value?.definition.armyType) : false;
});
const identityDuplicate = computed(() => {
  const identity = draftIdentity.value;
  return identity
    ? hasArmyIdentity(catalog.value, identity, selectedIdentity.value)
    : false;
});
const matchupInvalid = computed(() => Object.keys(validation.value.matchupIndexes).length > 0);
const formInvalid = computed(
  () =>
    Object.keys(fieldErrors.value).length > 0 ||
    identityInvalid.value ||
    identityDuplicate.value ||
    matchupInvalid.value
);
const mutationBusy = computed(
  () => (workspace.busyAction?.includes("army-definition") ?? false)
    || workspace.busyAction === "put-country-visual-sprite"
);
const saveBusy = computed(() => workspace.busyAction === "put-army-definition");
const draftEditBusy = computed(() => mutationBusy.value && !saveBusy.value);
const definitionWrites = new Map<string, {
  fingerprint: string;
  identity: ArmyDefinitionIdentity;
  placement: CanonicalArmyDefinitionPlacement;
  promise: Promise<boolean>;
}>();
const acknowledgedDraftIdentities = new Map<string, ArmyDefinitionIdentity>();
watch(() => workspace.projectSessionGeneration, () => acknowledgedDraftIdentities.clear());
watch(() => workspace.displayHistoryEpoch, () => {
  const submitted = definitionWrites.get(selectedKey.value);
  const reload = !dirty.value || Boolean(submitted && armyDefinitionFingerprint(draft.value) === submitted.fingerprint);
  retainedDrafts.value = new Map([...retainedDrafts.value].filter(([key, entry]) =>
    armyDefinitionFingerprint(entry.placement) !== definitionWrites.get(key)?.fingerprint));
  definitionWrites.clear();
  acknowledgedDraftIdentities.clear();
  if (reload) resetDraft();
});
const localizedError = computed(() =>
  workspace.armyDefinitionEditMessage
    ? locale.localizeMessage(workspace.armyDefinitionEditMessage)
    : ""
);
const availableCountries = computed(() =>
  selectedIdentity.value
    ? armyDefinitionCountries(catalog.value, selectedIdentity.value.armyType)
    : []
);
const armyVisualAtlas = computed(() => workspace.countryVisuals?.atlases.find(
  (atlas) => atlas.descriptorFile === "army_hd.xml"
) ?? null);
const resolvedArmyVisualTarget = computed(() => draft.value
  ? resolveArmyVisualTarget(
      armyVisualAtlas.value,
      draft.value.definition.armyType,
      draft.value.countryId,
      draft.value.definition.attributes.sprite
    )
  : null
);

const countrySpriteName = ref("");
watch([() => draft.value?.countryId, () => draft.value?.definition.armyType, armyPage],
  async ([countryId, armyType, page], _, onCleanup) => {
    let current = true;
    onCleanup(() => { current = false; });
    countrySpriteName.value = "";
    if (!countryId || !armyType || page !== "country") return;
    try {
      const name = await boundedCountryArmySpriteName(countryId, armyType);
      if (current) countrySpriteName.value = name;
    } catch {
      if (current) workspace.errorMessage = "无法生成国家专属兵模资源名，请重新选择该兵种。";
    }
  }, { immediate: true });




const fallbackArmyTemplate = computed(() => {
  const sprites = armyVisualAtlas.value?.sprites ?? [];
  return sprites.find(sprite => sprite.name.toLocaleLowerCase("en-US") === "infantry_others.png")
    ?? sprites.find(sprite => /_others\.png$/iu.test(sprite.name))
    ?? sprites[0] ?? null;
});

const armyVisualTarget = computed(() => {
  const target = resolvedArmyVisualTarget.value;
  if (!draft.value || armyPage.value !== "country") return target;
  const spriteName = countrySpriteName.value;
  if (!spriteName) return null;
  const templateSpriteName = target?.templateSpriteName ?? target?.spriteName ?? fallbackArmyTemplate.value?.name;
  return templateSpriteName ? { spriteName, templateSpriteName } : null;
});

async function openArmyModelPicker(): Promise<void> {
  activeEditorSection.value = "identity";
  await nextTick();
  const button = document.querySelector<HTMLButtonElement>(".army-editor-primary .country-visual-sprite-editor button:not(:disabled)");
  button?.scrollIntoView({ block: "nearest" });
  button?.click();
}

async function switchArmyPage(page: "catalog" | "country"): Promise<void> {
  rememberCurrentDraft();
  armyPage.value = page;
  if (page === "country") {
    const countryId = rosterCountries.value.find(option => option.value === rosterCountry.value)?.value
      ?? rosterCountries.value[0]?.value;
    if (countryId) {
      await selectRosterCountry(countryId);
      return;
    }
  }
  if (page === "catalog" && !selectedIdentity.value && rows.value[0]) loadRow(rows.value[0]);
  void saveDefinition();
}

async function selectRosterCountry(value: string): Promise<void> {
  rememberCurrentDraft();
  rosterCountry.value = value;
  const entries = countryArmyRoster(catalog.value, value);
  const entry = entries.find(item => item.definition.armyType === draft.value?.definition.armyType) ?? entries[0];
  if (entry) await editCountryArmy(value, entry.definition);
  else void saveDefinition();
}

async function editCountryArmy(countryId: string, definition: CanonicalArmyDefinition): Promise<void> {
  if (!countryId) return;
  rememberCurrentDraft();
  rosterBusy.value = true;
  try {
    const identity = { countryId, armyType: definition.armyType };
    const row = rows.value.find(item => armyIdentityKey(item.identity) === armyIdentityKey(identity));
    if (row) loadRow(row);
    else {
      
      selectedKey.value = armyIdentityKey(identity);
      draft.value = { countryId, definition: cloneArmyDefinition(definition) };
      baseline.value = armyDefinitionFingerprint(draft.value);
      restoreRetainedDraft(selectedKey.value);
      saved.value = false;
      cancelArmyNameEdit();
    }
    activeEditorSection.value = "identity";
  } finally { rosterBusy.value = false; }
  void saveDefinition();
}

const spriteBinding = computed(() => {
  if (armyPage.value !== "country" || !draft.value) return undefined;
  const identity = armyPlacementIdentity(draft.value);
  const key = selectedKey.value;
  const allowCreate = !findArmyDefinition(catalog.value, identity);
  const session = workspace.projectSessionGeneration;
  
  return async (spriteName: string): Promise<boolean> => {
    if (session !== workspace.projectSessionGeneration) return false;
    const target = definitionWrites.get(key)?.identity ?? acknowledgedDraftIdentities.get(key) ?? identity;
    if (!await workspace.setArmyDefinitionSprite(target, spriteName, allowCreate)) return false;
    const targetKey = armyIdentityKey(target);
    if (session === workspace.projectSessionGeneration
      && (selectedKey.value === key || selectedKey.value === targetKey) && !dirty.value) {
      const row = rows.value.find(item => armyIdentityKey(item.identity) === targetKey);
      if (row) loadRow(row);
    }
    return true;
  };
});

watch(
  rows,
  (currentRows) => {
    if (definitionWrites.size) return;
    if (currentRows.length === 0) {
      selectedKey.value = "";
      draft.value = null;
      baseline.value = "";
      return;
    }
    const current = currentRows.find((row) => armyIdentityKey(row.identity) === selectedKey.value);
    if (!current) {
      if (armyPage.value === "country" && draft.value?.countryId === rosterCountry.value) return;
      if (!dirty.value) loadRow(currentRows[0]!);
      return;
    }
    if (!dirty.value) loadRow(current);
  },
  { immediate: true }
);

useModuleNavigation("armies", (target) => {
  if (target.kind !== "army-definition") return;
  const { countryId, armyType } = target.params;
  if (typeof countryId !== "string" || typeof armyType !== "string") return;
  const row = rows.value.find(
    (candidate) => candidate.identity.countryId === countryId &&
      candidate.identity.armyType === armyType
  );
  if (!row) return;
  armyPage.value = "catalog";
  search.value = "";
  countryFilter.value = "all";
  requestSelection(row);
});

function compareIdentity(left: ArmyDefinitionRow, right: ArmyDefinitionRow): number {
  return left.identity.armyType.localeCompare(right.identity.armyType, "en-US")
    || left.identity.countryId.localeCompare(right.identity.countryId, "en-US");
}

function draftKeyForRow(row: ArmyDefinitionRow): string {
  const key = armyIdentityKey(row.identity);
  if (retainedDrafts.value.has(key)) return key;
  
  
  return [...retainedDrafts.value].find(([, entry]) =>
    entry.original && armyIdentityKey(entry.original) === key)?.[0] ?? key;
}

function loadRow(row: ArmyDefinitionRow): void {
  selectedKey.value = draftKeyForRow(row);
  const placement = {
    countryId: row.identity.countryId,
    definition: cloneArmyDefinition(row.definition)
  };
  draft.value = placement;
  baseline.value = armyDefinitionFingerprint(placement);
  restoreRetainedDraft(selectedKey.value);
  saved.value = false;
  cancelArmyNameEdit();
  pendingSelectionKey.value = "";
}

async function requestSelection(row: ArmyDefinitionRow): Promise<void> {
  const key = draftKeyForRow(row);
  if (key === selectedKey.value) return;
  rememberCurrentDraft();
  loadRow(row);
  void saveDefinition();
}

function discardAndSwitch(): void {
  const row = rows.value.find((candidate) =>
    armyIdentityKey(candidate.identity) === pendingSelectionKey.value
  );
  if (row) loadRow(row);
  else pendingSelectionKey.value = "";
}

function updateField(field: ArmyFieldContribution, value: string): void {
  if (!draft.value || field.readOnly) return;
  draft.value = {
    ...draft.value,
    definition: updateArmyField(draft.value.definition, field, value)
  };
  saved.value = false;
}

function updateCounterClasses(value: string): void {
  if (!counterClassesField.value) return;
  updateField(counterClassesField.value, value);
}

function resetDraft(): void {
  const retained = new Map(retainedDrafts.value);
  retained.delete(selectedKey.value);
  retainedDrafts.value = retained;
  if (selectedRow.value) loadRow(selectedRow.value);
  else if (draft.value && armyPage.value === "country") {
    const entry = countryArmyRoster(catalog.value, draft.value.countryId)
      .find(item => armyIdentityKey({ countryId: draft.value!.countryId, armyType: item.definition.armyType }) === selectedKey.value);
    if (entry) {
      draft.value = { countryId: draft.value.countryId, definition: cloneArmyDefinition(entry.definition) };
      baseline.value = armyDefinitionFingerprint(draft.value);
    }
  }
}

function addMatchup(): void {
  if (!draft.value) return;
  draft.value = {
    ...draft.value,
    definition: {
      ...draft.value.definition,
      matchups: [
        ...draft.value.definition.matchups,
        { target: "", attackBonus: "0", damageReduction: "0", attributes: {} }
      ]
    }
  };
  saved.value = false;
}

function updateMatchup(
  index: number,
  field: "target" | "attackBonus" | "damageReduction",
  value: string
): void {
  if (!draft.value?.definition.matchups[index]) return;
  const matchups = draft.value.definition.matchups.map((matchup, candidateIndex) =>
    candidateIndex === index ? { ...matchup, [field]: value } : matchup
  );
  draft.value = {
    ...draft.value,
    definition: { ...draft.value.definition, matchups }
  };
  saved.value = false;
}

function removeMatchup(index: number): void {
  if (!draft.value?.definition.matchups[index]) return;
  draft.value = {
    ...draft.value,
    definition: {
      ...draft.value.definition,
      matchups: draft.value.definition.matchups.filter((_, candidateIndex) => candidateIndex !== index)
    }
  };
  saved.value = false;
}

function rememberCurrentDraft(): void {
  if (!draft.value || !dirty.value || !selectedKey.value) return;
  const retained = new Map(retainedDrafts.value);
  retained.set(selectedKey.value, {
    placement: { countryId: draft.value.countryId, definition: cloneArmyDefinition(draft.value.definition) },
    original: retained.get(selectedKey.value)?.original ?? selectedIdentity.value,
    baseline: baseline.value
  });
  retainedDrafts.value = retained;
}

function restoreRetainedDraft(key: string): void {
  const retained = retainedDrafts.value.get(key);
  if (!retained) return;
  draft.value = { countryId: retained.placement.countryId, definition: cloneArmyDefinition(retained.placement.definition) };
  baseline.value = retained.baseline;
}

function canSaveRetainedDraft(entry: RetainedArmyDraft): boolean {
  const identity = armyPlacementIdentity(entry.placement);
  const checked = validateArmyPlacement(entry.placement, fields.value);
  const original = JSON.parse(entry.baseline) as CanonicalArmyDefinitionPlacement;
  const name = entry.placement.definition.attributes.name ?? "";
  return validArmyKey(identity.countryId) && validArmyCode(identity.armyType, original.definition.armyType)
    && (name === (original.definition.attributes.name ?? "") || validArmyDisplayName(name))
    && !hasArmyIdentity(catalog.value, identity, entry.original)
    && checked.fields.length === 0 && !checked.minMaxOrder
    && Object.keys(checked.runtimeFieldErrors).length === 0
    && Object.keys(checked.matchupIndexes).length === 0;
}

function saveDefinition(): Promise<boolean> {
  rememberCurrentDraft();
  const session = workspace.projectSessionGeneration;
  const epoch = workspace.displayHistoryEpoch;
  for (const [key, entry] of retainedDrafts.value) {
    const preceding = definitionWrites.get(key);
    const submitted = armyDefinitionFingerprint(entry.placement);
    if (preceding?.fingerprint === submitted) continue;
    
    
    const original = preceding?.identity ?? entry.original;
    if (!canSaveRetainedDraft({ ...entry, original })) continue;
    const identity = armyPlacementIdentity(entry.placement);
    const write = {
      fingerprint: submitted,
      identity,
      placement: entry.placement,
      promise: Promise.resolve(false)
    };
    const submittedBaseline = preceding?.placement
      ?? JSON.parse(entry.baseline) as CanonicalArmyDefinitionPlacement;
    write.promise = workspace.putArmyDefinition(original, entry.placement, submittedBaseline).then(success => {
      if (!success || session !== workspace.projectSessionGeneration) return false;
      if (epoch !== workspace.displayHistoryEpoch) return true;
      rememberCurrentDraft();
      const published = findArmyDefinition(workspace.acknowledgedArmyDefinitions, identity) ?? entry.placement;
      const persisted = armyDefinitionFingerprint(published);
      for (const [draftKey, acknowledged] of acknowledgedDraftIdentities) {
        if (original && armyIdentityKey(acknowledged) === armyIdentityKey(original)) {
          acknowledgedDraftIdentities.set(draftKey, identity);
        }
      }
      acknowledgedDraftIdentities.set(key, identity);
      const retained = new Map(retainedDrafts.value);
      const current = retained.get(key);
      const pending = definitionWrites.get(key);
      const latest = pending === write;
      const rebase = (placement: CanonicalArmyDefinitionPlacement) => ({
        countryId: placement.countryId,
        definition: mergeArmyDefinitionDraft(published.definition, entry.placement.definition, placement.definition)
      });
      if (pending && !latest) {
        pending.placement = rebase(pending.placement);
        pending.fingerprint = armyDefinitionFingerprint(pending.placement);
      }
      const publishedKey = latest ? armyIdentityKey(identity) : key;
      retained.delete(key);
      const remaining = current ? rebase(current.placement) : null;
      if (current && remaining && (!latest || armyDefinitionFingerprint(remaining) !== persisted)) {
        retained.set(publishedKey, { ...current, placement: remaining, original: identity, baseline: persisted });
      }
      retainedDrafts.value = retained;
      if (selectedKey.value === key) {
        selectedKey.value = publishedKey;
        if (draft.value) draft.value = rebase(draft.value);
        baseline.value = persisted;
        saved.value = !dirty.value;
      }
      return true;
    }).finally(async () => {
      await nextTick();
      if (definitionWrites.get(key) === write) definitionWrites.delete(key);
    });
    definitionWrites.set(key, write);
  }
  return Promise.all([...definitionWrites.values()].map(write => write.promise))
    .then(results => results.every(Boolean));
}

function openIdentityDialog(mode: IdentityDialogMode): void {
  if (dirty.value || mutationBusy.value || (mode === "clone" && !selectedIdentity.value)) return;
  identityDialogMode.value = mode;
}

async function confirmIdentity(identity: ArmyDefinitionIdentity): Promise<void> {
  const mode = identityDialogMode.value;
  if (!mode) return;
  const sourceKey = selectedKey.value;
  const session = workspace.projectSessionGeneration;
  const placement = createArmyPlacement(identity.countryId, identity.armyType);
  placement.definition.attributes.name = "新兵种";
  const succeeded = mode === "clone" && selectedIdentity.value
    ? await workspace.cloneArmyDefinition(selectedIdentity.value, identity)
    : await workspace.putArmyDefinition(null, placement);
  if (!succeeded) return;
  if (session !== workspace.projectSessionGeneration) return;
  identityDialogMode.value = null;
  if (selectedKey.value !== sourceKey || dirty.value) return;
  selectedKey.value = armyIdentityKey(identity);
  const published = rows.value.find((row) => armyIdentityKey(row.identity) === selectedKey.value);
  if (published) loadRow(published);
}

async function removeCountryGroup(id: string): Promise<boolean> {
  const session = workspace.projectSessionGeneration;
  const source = selectedIdentity.value;
  if (id === "others" || !countryIds.value.includes(id)) return false;
  if (dirty.value || [...retainedDrafts.value.values()].some(item => item.original?.countryId === id)) {
    workspace.setGlobalError("该国家还有未保存的兵种修改，请先保存或撤销。");
    return false;
  }
  if (!await workspace.removeArmyCountry(id) || session !== workspace.projectSessionGeneration) return false;
  if (countryFilter.value === id) countryFilter.value = "all";
  if (rosterCountry.value === id) {
    rosterCountry.value = "";
    armyPage.value = "catalog";
  }
  if (source?.countryId === id) {
    const common = rows.value.find(row => row.identity.countryId === "others" && row.identity.armyType === source.armyType);
    if (common) loadRow(common);
    else countriesDialogOpen.value = false;
  }
  return true;
}

async function confirmCountries(countryIds: string[]): Promise<void> {
  const source = selectedIdentity.value;
  const sourceKey = selectedKey.value;
  const session = workspace.projectSessionGeneration;
  if (!source || !await workspace.setArmyDefinitionCountries(source, countryIds)) return;
  if (session !== workspace.projectSessionGeneration || selectedKey.value !== sourceKey || dirty.value) return;
  const published = rows.value.find((row) => armyIdentityKey(row.identity) === selectedKey.value);
  if (published) loadRow(published);
}

async function confirmDelete(): Promise<void> {
  const identity = selectedIdentity.value;
  const sourceKey = selectedKey.value;
  const session = workspace.projectSessionGeneration;
  if (!identity || !await workspace.removeArmyDefinition(identity)) return;
  if (session !== workspace.projectSessionGeneration) return;
  deleteDialogOpen.value = false;
  if (selectedKey.value !== sourceKey || dirty.value) return;
  selectedKey.value = "";
  const first = rows.value[0];
  if (first) loadRow(first);
  else {
    draft.value = null;
    baseline.value = "";
  }
}

function fieldGroupLabel(group: ArmyFieldGroup): string {
  return locale.t(`armies.group.${group}`);
}

function fieldValue(field: ArmyFieldContribution): string {
  return draft.value ? armyFieldValue(draft.value.definition, field) : "";
}

function countryGroupLabel(countryId: string): string {
  if (countryId === "others") return "通用兵种 · others";
  return `${countryFriendlyLabel(countryId)} · ${countryId}`;
}

function countryFriendlyLabel(countryId: string): string {
  if (countryId === "others") return "通用";
  return countryNamesById.value.get(countryId) || standardCountryName(countryId) || `国家 ${countryId}`;
}

function beginArmyNameEdit(): void {
  if (!draft.value || draftEditBusy.value || !workspace.armyDefinitionEditSupported) return;
  armyNameEditValue.value = displayArmyName(draft.value.definition);
  armyNameEditError.value = "";
  armyNameEditing.value = true;
  void nextTick(() => {
    armyNameInputRef.value?.focus();
    armyNameInputRef.value?.select();
  });
}

function commitArmyNameEdit(): void {
  const current = draft.value;
  if (!armyNameEditing.value || !current) return;
  const value = armyNameEditValue.value.trim();
  if (!validArmyDisplayName(value)) {
    armyNameEditError.value = "显示名称最多 128 个字符，不能包含换行或控制字符。";
    refocusArmyNameInput();
    return;
  }
  if (value !== displayArmyName(current.definition)) {
    const field = fields.value.find((candidate) => candidate.id === "display-name");
    if (!field) {
      armyNameEditError.value = "显示名称字段当前不可用。";
      refocusArmyNameInput();
      return;
    }
    updateField(field, value);
  }
  cancelArmyNameEdit();
}

function cancelArmyNameEdit(): void {
  armyNameEditing.value = false;
  armyNameEditValue.value = "";
  armyNameEditError.value = "";
}

function refocusArmyNameInput(): void {
  void nextTick(() => armyNameInputRef.value?.focus());
}
</script>

<template>
  <section ref="workspaceRoot" class="army-workspace solid-surface" :aria-busy="mutationBusy">
    <header class="army-workspace-header">
      <div>
        <p class="eyebrow">{{ locale.t("armies.workspace.eyebrow") }}</p>
        <h1>{{ locale.t("armies.workspace.title") }}</h1>
        <p v-if="catalog">
          {{ rows.length }} 个兵种 · {{ catalog.groups.length }} 个国家组
        </p>
        <p v-else>{{ locale.t("armies.workspace.empty-description") }}</p>
      </div>
      <div class="army-workspace-actions">
        <nav class="army-page-switch" aria-label="兵种页面">
          <button type="button" :aria-pressed="armyPage === 'catalog'" @click="switchArmyPage('catalog')">兵种目录</button>
          <button type="button" :aria-pressed="armyPage === 'country'" @click="switchArmyPage('country')">国家兵模</button>
        </nav>
        <label v-if="catalog && armyPage === 'catalog'" class="workspace-search">
          <Search :size="17" aria-hidden="true" />
          <span class="visually-hidden">{{ locale.t("armies.workspace.search") }}</span>
          <input v-model="search" type="search" :placeholder="locale.t('armies.workspace.search-placeholder')" />
        </label>
        <button
          class="button button--primary"
          type="button"
          :disabled="dirty || mutationBusy || !workspace.armyDefinitionEditSupported"
          @click="openIdentityDialog('create')"
        >
          <Plus :size="17" aria-hidden="true" />{{ locale.t("armies.workspace.create") }}
        </button>
      </div>
    </header>

    <div v-if="!catalog" class="army-empty-state">
      <FileCode2 :size="32" aria-hidden="true" />
      <strong>{{ locale.t("armies.workspace.empty-title") }}</strong>
      <span>{{ locale.t("armies.workspace.empty-description") }}</span>
    </div>

    <template v-else>
      <div class="army-workspace-layout" :class="{ 'is-sidebar-collapsed': sidebarCollapsed && armyPage === 'catalog', 'is-country-page': armyPage === 'country' }" :style="sidebarLayoutStyle">
        <CountryArmyRoster v-if="armyPage === 'country'" :countries="rosterCountries" :country-id="rosterCountry" :selected-type="draft?.countryId === rosterCountry ? draft.definition.armyType : ''" :busy="mutationBusy || rosterBusy" @country="selectRosterCountry" @edit="editCountryArmy" />
        <aside v-show="!sidebarCollapsed && armyPage === 'catalog'" class="army-list-pane" :aria-label="locale.t('armies.workspace.list')">
          <div class="army-list-toolbar">
            <VisualResourceSelect
              class="army-country-filter"
              v-model="countryFilter"
              :options="countryFilterOptions"
              :ariaLabel="locale.t('armies.workspace.country-filter')"
              compact
            >
              <template #visual="{ option, selected }">
                <CountryFlagThumbnail v-if="option && option.value !== 'all'" :country-id="option.value" :alt="`${option.label} 旗帜`" :eager="selected" />
                <Globe2 v-else :size="16" aria-hidden="true" />
              </template>
            </VisualResourceSelect>
            <button
              class="army-list-collapse-button icon-button"
              type="button"
              aria-label="折叠兵种列表"
              title="折叠兵种列表"
              @click="toggleSidebar"
            >
              <PanelLeftClose :size="18" aria-hidden="true" />
            </button>
            <label>
              <SlidersHorizontal :size="15" aria-hidden="true" />
              <span class="visually-hidden">{{ locale.t("armies.workspace.sort") }}</span>
              <select v-model="sort" :aria-label="locale.t('armies.workspace.sort')">
                <option value="type">{{ locale.t("armies.workspace.sort.type") }}</option>
                <option value="country">{{ locale.t("armies.workspace.sort.country") }}</option>
                <option value="strength">{{ locale.t("armies.workspace.sort.strength") }}</option>
                <option value="movement">{{ locale.t("armies.workspace.sort.movement") }}</option>
              </select>
            </label>
          </div>
          <div ref="armyListRef" v-if="visibleRows.length" class="army-list army-list--virtual" role="listbox" :aria-label="locale.t('armies.workspace.list')" :style="{ '--catalog-row-height': `${listRowHeight}px`, '--catalog-header-height': `${listHeaderHeight}px` }" @scroll="onArmyListScroll" @keydown="onArmyListKeydown">
            <section
              v-for="{ group, items, before, after } in armyListWindows"
              :key="group.id"
              class="army-list-group"
              role="group"
              :aria-label="group.label"
              :data-domain="group.id"
            >
              <header class="army-list-group-header">
                <component :is="group.icon" :size="15" aria-hidden="true" />
                <strong>{{ group.label }}</strong>
                <span>{{ group.rows.length }}</span>
              </header>
              <div :style="{ height: `${before}px` }" aria-hidden="true" />
              <button
                v-for="{ item: row, index: rowIndex } in items"
                :key="armyIdentityKey(row.identity)"
                class="army-list-row"
                :class="{ 'is-selected': selectedRow === row }"
                type="button"
                role="option"
                :data-virtual-key="armyIdentityKey(row.identity)"
                :tabindex="selectedRow === row ? 0 : -1"
                :aria-posinset="rowIndex + 1"
                :aria-setsize="group.rows.length"
                :aria-selected="selectedRow === row"
                @click="requestSelection(row)"
              >
                <ArmyDefinitionThumbnail :country-id="row.identity.countryId" :definition="row.definition" />
                <span class="army-list-copy">
                  <strong>{{ displayArmyName(row.definition) }}</strong>
                  <small>{{ row.identity.armyType }} · {{ countryGroupLabel(row.identity.countryId) }}</small>
                </span>
                <span class="army-list-stats">
                  <small>{{ locale.t("armies.workspace.stat.strength", { value: row.definition.strength }) }}</small>
                  <small>{{ locale.t("armies.workspace.stat.attack", { min: row.definition.minAttack, max: row.definition.maxAttack }) }}</small>
                </span>
              </button>
              <div :style="{ height: `${after}px` }" aria-hidden="true" />
            </section>
          </div>
          <div v-else class="army-list-empty">{{ locale.t("armies.workspace.no-match") }}</div>
        </aside>

        <button
          v-show="!sidebarCollapsed && armyPage === 'catalog'"
          class="workspace-sidebar-resizer"
          type="button"
          aria-label="拖动调整兵种列表宽度"
          title="拖动调整列表宽度"
          @pointerdown="beginSidebarResize"
        />

        <button
          v-if="sidebarCollapsed && armyPage === 'catalog'"
          class="workspace-sidebar-toggle"
          type="button"
          :aria-label="sidebarCollapsed ? '展开兵种列表' : '折叠兵种列表'"
          :title="sidebarCollapsed ? '展开兵种列表' : '折叠兵种列表'"
          @click="toggleSidebar"
        >
          <PanelLeftOpen :size="18" aria-hidden="true" />
        </button>

        <main class="army-editor-pane">
          <template v-if="draft && (armyPage === 'catalog' ? selectedIdentity : draft.countryId === rosterCountry)">
            <header class="army-editor-header">
              <div>
                <button v-if="armyVisualTarget" class="army-editor-model-button" type="button" title="设置兵模图片" aria-label="设置兵模图片" :disabled="dirty || mutationBusy" @click="openArmyModelPicker">
                  <ArmyDefinitionThumbnail :country-id="draft.countryId" :definition="draft.definition" />
                </button>
                <ArmyDefinitionThumbnail v-else :country-id="draft.countryId" :definition="draft.definition" />
                <div class="army-editor-title-block">
                  <input
                    v-if="armyNameEditing"
                    ref="armyNameInputRef"
                    v-model="armyNameEditValue"
                    class="army-editor-name-input"
                    type="text"
                    maxlength="128"
                    aria-label="兵种显示名称"
                    placeholder="显示名称，可使用中文"
                    :aria-invalid="armyNameEditError ? 'true' : undefined"
                    :aria-describedby="armyNameEditError ? 'army-editor-name-error' : undefined"
                    @blur="commitArmyNameEdit"
                    @keydown.enter.stop.prevent="commitArmyNameEdit"
                    @keydown.esc.stop.prevent="cancelArmyNameEdit"
                  />
                  <h2
                    v-else
                    class="army-editor-name"
                    tabindex="0"
                    :aria-disabled="draftEditBusy || !workspace.armyDefinitionEditSupported"
                    role="button"
                    title="修改显示名称，不改变兵种代码"
                    aria-label="修改兵种显示名称"
                    @click="beginArmyNameEdit"
                    @keydown.enter.prevent="beginArmyNameEdit"
                    @keydown.space.prevent="beginArmyNameEdit"
                    @keydown.f2.prevent="beginArmyNameEdit"
                  >{{ displayArmyName(draft.definition) }} <Pencil :size="14" aria-hidden="true" /></h2>
                  <small v-if="armyNameEditError" id="army-editor-name-error" class="army-editor-name-error" role="alert">{{ armyNameEditError }}</small>
                  <span class="army-editor-title-meta">{{ draft.definition.armyType }} · {{ countryGroupLabel(draft.countryId) }} · {{ availableCountries.length }} 个可用国家</span>
                </div>
              </div>
              <div class="army-editor-actions">
                <button class="button button--quiet" type="button" :disabled="dirty || mutationBusy || !selectedIdentity" @click="countriesDialogOpen = true">
                  <Globe2 :size="17" aria-hidden="true" />设置可用国家
                </button>
                <button class="button button--quiet" type="button" :disabled="dirty || mutationBusy || !selectedIdentity" @click="openIdentityDialog('clone')">
                  <Copy :size="17" aria-hidden="true" />{{ locale.t("armies.workspace.clone") }}
                </button>
                <button class="icon-button" type="button" title="删除兵种" aria-label="删除兵种" :disabled="dirty || mutationBusy || !selectedIdentity" @click="deleteDialogOpen = true">
                  <Trash2 :size="17" aria-hidden="true" />
                </button>
              </div>
            </header>

            <nav class="army-editor-sections" aria-label="兵种详情分区">
              <button v-for="section in editorSections" :key="section.id" type="button" :aria-current="activeEditorSection === section.id ? 'page' : undefined" :class="{ 'is-active': activeEditorSection === section.id }" @click="activeEditorSection = section.id">
                <component :is="section.icon" :size="16" aria-hidden="true" />{{ section.label }}
                <span v-if="section.groups.some(group => fieldsByGroup[group].some(field => fieldErrors[field.id])) || (section.id === 'matchups' && Object.keys(validation.matchupIndexes).length)" class="army-section-error" aria-label="包含无效字段">!</span>
              </button>
            </nav>
            <div class="army-editor-scroll">
              <form class="army-editor-form" @submit.prevent="saveDefinition">
                <div class="army-editor-primary" :class="{ 'has-visual': armyVisualTarget && activeEditorSection === 'identity', 'is-properties-only': !armyVisualTarget || activeEditorSection !== 'identity' }">
                  <CountryVisualSpriteEditor
                    v-if="armyVisualTarget && activeEditorSection === 'identity'"
                    descriptor-file="army_hd.xml"
                    :sprite-name="armyVisualTarget.spriteName"
                    :template-sprite-name="armyVisualTarget.templateSpriteName"
                    :title="locale.t('armies.visual.title')"
                    :action-label="locale.t('armies.visual.replace')"
                    :picker-title="locale.t('armies.visual.import')"
                    :disabled="dirty || mutationBusy"
                    :show-copy="false"
                    :show-export="armyPage === 'country'"
                    center-reference-x
                    allow-resize
                    :bind-sprite="spriteBinding"
                  />
                  <div class="army-editor-primary-fields">
                    <fieldset v-for="group in visibleFieldGroups" :key="group" class="army-field-group" :data-group="group">
                      <legend>{{ fieldGroupLabel(group) }}</legend>
                      <p v-if="group === 'production'">{{ productionSummary }} 自定义建筑等级用于陆军招募卡片，海军与空军仍受港口、机场及行动规则约束。</p>
                      <div class="army-field-grid">
                        <button v-if="group === 'behavior' && counterClassesField" class="army-counter-summary" type="button" :disabled="draftEditBusy || !workspace.armyDefinitionEditSupported" @click="counterClassesDialogOpen = true">
                          <span>设置反击类别</span><strong>{{ counterClassesPresentation.title }}</strong><small>{{ counterClassesPresentation.description }}</small>
                        </button>
                        <ArmyFieldControl
                          v-for="field in fieldsByGroup[group]"
                          :key="field.id"
                          :contribution="field"
                          :model-value="fieldValue(field)"
                          :inherited-value="field.binding.kind === 'attribute' ? armyRuntimeDefaults(draft.definition)[field.binding.name] : undefined"
                          :inherited-label="field.id === 'production-rule' ? productionSummary : undefined"
                          :disabled="draftEditBusy || !workspace.armyDefinitionEditSupported"
                          :error="fieldErrors[field.id]"
                          @update="updateField(field, $event)"
                        />
                      </div>
                    </fieldset>
                  </div>
                </div>

              </form>

              <ArmyGlobalCombatRules v-show="activeEditorSection === 'matchups'" />
              <ArmyMatchupTable
                v-if="activeEditorSection === 'matchups'"
                :matchups="draft.definition.matchups"
                :disabled="draftEditBusy || !workspace.armyDefinitionEditSupported"
                :errors="validation.matchupIndexes"
                @add="addMatchup"
                @update="updateMatchup"
                @remove="removeMatchup"
              />
            </div>

            <div v-if="localizedError" class="army-editor-error" role="alert">
              <AlertTriangle :size="17" aria-hidden="true" />{{ localizedError }}
            </div>
            <footer class="army-editor-footer">
              <div>
                <button class="button button--quiet" type="button" :disabled="!dirty || mutationBusy" @click="resetDraft">
                  <RotateCcw :size="17" aria-hidden="true" />{{ locale.t("armies.workspace.reset") }}
                </button>
              </div>
            </footer>
          </template>
          <div v-else class="army-editor-empty">
            <FileCode2 :size="30" aria-hidden="true" />
            <strong>{{ locale.t("armies.workspace.select-title") }}</strong>
            <span>{{ locale.t("armies.workspace.select-description") }}</span>
          </div>
        </main>
      </div>
    </template>

    <DiscardChangesDialog
      v-if="pendingSelectionKey"
      :title="locale.t('armies.unsaved.title')"
      :description="locale.t('armies.unsaved.description')"
      :keep-label="locale.t('armies.unsaved.keep')"
      :discard-label="locale.t('armies.unsaved.discard')"
      @keep="pendingSelectionKey = ''"
      @discard="discardAndSwitch"
    />
    <ArmyIdentityDialog
      v-if="identityDialogMode"
      :mode="identityDialogMode"
      :source="selectedIdentity"
      :country-ids="countryIds"
      :country-labels="countryLabels"
      :existing-keys="existingKeys"
      :busy="mutationBusy"
      @close="identityDialogMode = null"
      @confirm="confirmIdentity"
    />
    <ArmyCounterClassesDialog
      v-if="counterClassesDialogOpen"
      :model-value="counterClasses"
      :default-classes="draft ? String(armyRuntimeDefaults(draft.definition).counterclasses) : undefined"
      :available-classes="availableCounterClasses"
      :disabled="mutationBusy"
      @close="counterClassesDialogOpen = false"
      @confirm="updateCounterClasses"
    />
    <ArmyCountriesDialog
      v-if="countriesDialogOpen && selectedIdentity"
      :source="selectedIdentity"
      :country-ids="countryIds"
      :country-labels="countryLabels"
      :selected-country-ids="availableCountries"
      :groups="catalog?.groups ?? []"
      :remove-country="removeCountryGroup"
      :busy="mutationBusy"
      @close="countriesDialogOpen = false"
      @confirm="confirmCountries"
      :persist="confirmCountries"
    />
    <ArmyDeleteDialog
      v-if="deleteDialogOpen && selectedIdentity"
      :identity="selectedIdentity"
      :busy="mutationBusy"
      @close="deleteDialogOpen = false"
      @confirm="confirmDelete"
    />
  </section>
</template>
