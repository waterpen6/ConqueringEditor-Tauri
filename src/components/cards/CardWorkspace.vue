<script setup lang="ts">
import {
  AlertTriangle,
  ChevronDown,
  ChevronRight,
  Copy,
  CreditCard,
  Globe2,
  GripVertical,
  Hammer,
  Lightbulb,
  Link2,
  PanelLeftClose,
  PanelLeftOpen,
  Plane,
  Plus,
  RotateCcw,
  Save,
  Search,
  Shield,
  Ship,
  Trash2
} from "@lucide/vue";
import { computed, nextTick, onBeforeUnmount, ref, shallowRef, watch } from "vue";
import { useWorkspaceLeaveGuard } from "../../composables/use-workspace-leave-guard";
import { useResizableSidebar } from "../../composables/use-resizable-sidebar";
import { cardFieldRegistry, type CardFieldContribution, type CardFieldGroup } from "../../card-fields";
import { armyDefinitionRows, sameRuntimeArmyType } from "../../features/armies/model";
import { countryDisplayName, countryRuntimeResourceKey } from "../../features/countries/model";
import { useArmyDisplayNames } from "../../composables/use-army-display-names";
import { entryValue } from "../../features/string-tables/model";
import {
  cardDefinitionCountries,
  cardDefinitionFingerprint,
  cardDefinitionRows,
  cardFieldValue,
  cardIdentity,
  cardIdentityKey,
  cardMatchesSearch,
  cloneCardDefinition,
  createCardPlacement,
  findCardDefinition,
  updateCardField,
  validCardKey,
  validCardRelatedArmyId,
  validCardRuntimeId,
  validateCardPlacement,
  type CardDefinitionRow
} from "../../features/cards/model";
import { useModuleNavigation } from "../../composables/use-module-navigation";
import { useLocaleStore } from "../../stores/locale";
import { useWorkspaceStore } from "../../stores/workspace";
import type { CanonicalCardDefinitionPlacement, CardDefinitionIdentity } from "../../types/contracts";
import DiscardChangesDialog from "../ui/DiscardChangesDialog.vue";
import CardCountriesDialog from "./CardCountriesDialog.vue";
import CardAvailabilityEditor from "./CardAvailabilityEditor.vue";
import { cardAvailabilityLabel } from "../../features/cards/availability";
import CardArmyPickerDrawer from "./CardArmyPickerDrawer.vue";
import CardDeleteDialog from "./CardDeleteDialog.vue";
import CardFieldControl from "./CardFieldControl.vue";
import CardIdentityDialog from "./CardIdentityDialog.vue";
import CardVisualEditor from "./CardVisualEditor.vue";
import CardResourceCosts from './CardResourceCosts.vue';
import ResourceBuildingEditor from '../gameplay/ResourceBuildingEditor.vue';
import ResourceManagerDialog from '../gameplay/ResourceManagerDialog.vue';
import ResourceBuildingCard from '../gameplay/ResourceBuildingCard.vue';
import ConstructionVisualEditor from './ConstructionVisualEditor.vue';
import type { ResourceBuildingDefinition } from '../../types/gameplay-rules';
import ArmyDefinitionThumbnail from "../common/ArmyDefinitionThumbnail.vue";
import { useVirtualGroups } from "../../composables/use-virtual-groups";
import { useShellStore } from "../../stores/shell";
import CardDefinitionThumbnail from "../common/CardDefinitionThumbnail.vue";
import CountryFlagThumbnail from "../common/CountryFlagThumbnail.vue";
import VisualResourceSelect from "../ui/VisualResourceSelect.vue";

type IdentityMode = "create" | "clone";
type CardDropPosition = "before" | "after";
interface CardPointerDrag {
  pointerId: number;
  sourceKey: string;
  captureElement: HTMLElement;
  startX: number;
  startY: number;
  clientX: number;
  clientY: number;
  width: number;
  label: string;
  meta: string;
  active: boolean;
}
const GROUPS: readonly CardFieldGroup[] = ["identity", "availability", "cost", "content"];
const CARD_GROUP_COLLAPSE_STORAGE_KEY = "conquering-editor.cards.collapsed-groups";
const VISUAL_FIELD_IDS = new Set([
  "id",
  "name",
  "title",
  "intro",
  "related-army-id",
  "image",
  "base-image",
  "intro-image"
]);
const CARD_TYPE_LABELS: Readonly<Record<string, string>> = {
  army: "陆军",
  navy: "海军",
  airforce: "空军",
  development: "建设",
  strategy: "策略"
};
const CARD_TYPE_GROUPS = [
  { id: "army", label: "陆军", icon: Shield },
  { id: "navy", label: "海军", icon: Ship },
  { id: "airforce", label: "空军", icon: Plane },
  { id: "development", label: "建设", icon: Hammer },
  { id: "strategy", label: "策略", icon: Lightbulb }
] as const;
const workspace = useWorkspaceStore();
const { displayArmyName } = useArmyDisplayNames();
const locale = useLocaleStore();
const search = ref("");
const countryFilter = ref("all");
const selectedKey = ref("");
const selectedBuildingId = ref('');
const resourceManagerOpen = ref(false);
const visibleBuildings = computed(() => (workspace.gameplayRules?.buildings ?? []).filter(b => `${b.name} ${b.cardId}`.toLowerCase().includes(search.value.trim().toLowerCase())));
watch(() => workspace.projectSessionGeneration, () => { selectedBuildingId.value = ''; resourceManagerOpen.value = false; });
function selectBuilding(id: string) { rememberCurrentDraft(); void saveDefinition(); selectedBuildingId.value = id; }
const pendingSelectionKey = ref("");
const draft = shallowRef<CanonicalCardDefinitionPlacement | null>(null);
const baseline = ref("");
type RetainedCardDraft = { placement: CanonicalCardDefinitionPlacement; identity: CardDefinitionIdentity; baseline: string };
const retainedDrafts = shallowRef(new Map<string, RetainedCardDraft>());
const definitionWrites = new Map<string, { fingerprint: string; identity: CardDefinitionIdentity; promise: Promise<boolean> }>();
const saved = ref(false);
const identityMode = ref<IdentityMode | null>(null);
const countriesOpen = ref(false);
const armyPickerOpen = ref(false);
const deleteOpen = ref(false);
const titleInputRef = ref<HTMLInputElement | null>(null);
const titleEditing = ref(false);
const titleEditValue = ref("");
const draggedCardKey = ref("");
const dragTargetKey = ref("");
const dragTargetPosition = ref<CardDropPosition>("before");
const cardPointerDrag = shallowRef<CardPointerDrag | null>(null);
const collapsedCardGroups = ref<ReadonlySet<string>>(readCollapsedCardGroups());
const {
  beginResize: beginSidebarResize,
  collapsed: sidebarCollapsed,
  layoutStyle: sidebarLayoutStyle,
  toggle: toggleSidebar
} = useResizableSidebar({
  storageKey: "conquering-editor.cards.sidebar-width",
  initialWidth: 320,
  minWidth: 250,
  maxWidth: 520
});

const catalog = computed(() => workspace.cardDefinitions);
const shell = useShellStore();
const rows = computed(() => cardDefinitionRows(catalog.value));
const fields = computed(() => { void cardFieldRegistry.revision.value; return cardFieldRegistry.list(); });
const fieldsByGroup = computed<Record<CardFieldGroup, readonly CardFieldContribution[]>>(() => ({
  identity: fields.value.filter((field) => field.group === "identity" && !VISUAL_FIELD_IDS.has(field.id)),
  availability: fields.value.filter((field) => field.group === "availability" && !VISUAL_FIELD_IDS.has(field.id)),
  cost: fields.value.filter((field) => field.group === "cost" && !VISUAL_FIELD_IDS.has(field.id)),
  content: fields.value.filter((field) => field.group === "content" && !VISUAL_FIELD_IDS.has(field.id)),
  assets: []
}));
const visibleGroups = computed(() => GROUPS.filter(
  (group) => fieldsByGroup.value[group].length > 0
));
const countryIds = computed(() => {
  const ids = new Set(catalog.value?.groups.map((group) => group.countryId) ?? []);
  workspace.armyDefinitions?.groups.forEach((group) => ids.add(group.countryId));
  ids.add("others");
  workspace.importedScenarioArtifacts.forEach((artifact) => artifact.scenario?.countries.forEach((country) =>
    ids.add(countryRuntimeResourceKey(country))
  ));
  return [...ids].sort((a, b) => a === "others" ? -1 : b === "others" ? 1 : a.localeCompare(b, "en-US"));
});
const countryLabels = computed(() => Object.fromEntries(countryIds.value.map((countryId) => [countryId, countryLabel(countryId)])));
const countryFilterOptions = computed(() => [
  {
    value: "all",
    label: locale.t("cards.workspace.all-countries"),
    description: "显示全部国家组"
  },
  ...countryIds.value.map((countryId) => ({
    value: countryId,
    label: countryFriendlyLabel(countryId),
    description: countryId === "others" ? "共享卡片" : countryId
  }))
]);
const armyRows = computed(() => armyDefinitionRows(workspace.armyDefinitions));
const effectiveRelatedArmyId = computed(() => {
  const definition = draft.value?.definition;
  return definition ? definition.relatedArmyId || definition.id : "";
});
const relatedArmy = computed(() => {
  const current = draft.value;
  if (!current || !effectiveRelatedArmyId.value) return null;
  const matching = armyRows.value.filter(
    (row) => sameRuntimeArmyType(row.definition.armyType, effectiveRelatedArmyId.value, workspace.armyDefinitions?.runtimeProfile)
  );
  return matching.find((row) => row.identity.countryId === current.countryId)
    ?? matching.find((row) => row.identity.countryId === "others")
    ?? matching[0]
    ?? null;
});
const localizedTitle = computed(() => draft.value
  ? localizedCardEntry(draft.value.definition.title)
    || localizedCardEntry(draft.value.definition.name)
    || chineseLiteral(draft.value.definition.title)
    || chineseLiteral(draft.value.definition.name)
    || draft.value.definition.title.trim()
    || draft.value.definition.name.trim()
    || "未命名卡片"
  : "");
const editableIntro = computed(() => draft.value
  ? localizedCardText(draft.value.definition.intro)
  : "");
const visibleRows = computed(() => rows.value.filter((row) =>
  (countryFilter.value === "all" || row.identity.countryId === countryFilter.value) &&
  (cardMatchesSearch(row, fields.value, search.value, locale.locale) || cardLocalizedTextMatches(row, search.value))
));
const visibleCardGroups = computed(() => {
  const entriesFor = (rows: CardDefinitionRow[], development: boolean) => {
    const entries: { row: CardDefinitionRow | null; building: ResourceBuildingDefinition | null }[] = rows.map(row => ({ row, building: null }));
    if (development) {
      const lastConstruction = rows.reduce((last, row, index) => ['14','15'].includes(String(row.definition.id)) ? index : last, -1);
      entries.splice(lastConstruction + 1, 0, ...visibleBuildings.value.map(building => ({ row: null, building })));
    }
    return entries;
  };
  const groups = CARD_TYPE_GROUPS.map((group) => ({
    ...group,
    rows: visibleRows.value.filter((row) => cardTypeKey(row.definition.cardType) === group.id)
  })).map(group => ({ ...group, entries: entriesFor(group.rows, group.id === 'development') })).filter(group => group.entries.length > 0);
  const knownTypes = new Set(CARD_TYPE_GROUPS.map((group) => group.id as string));
  const otherRows = visibleRows.value.filter(
    (row) => !knownTypes.has(cardTypeKey(row.definition.cardType))
  );
  return otherRows.length
    ? [...groups, { id: "other", label: "其他", icon: CreditCard, rows: otherRows, entries: entriesFor(otherRows, false) }]
    : groups;
});
const selectedRow = computed(() => rows.value.find((row) => cardIdentityKey(row.identity) === selectedKey.value) ?? null);
const listRowHeight = computed(() => Math.max(80, 80 * shell.fontScalePercent / 100));
const listHeaderHeight = computed(() => Math.max(38, 38 * shell.fontScalePercent / 100));
const {
  containerRef: cardListRef, windows: cardListWindows, onScroll: onCardListScroll,
  scrollToKey: scrollToCardKey, onKeydown: onCardListKeydown
} = useVirtualGroups(visibleCardGroups, group => group.id,
  group => cardGroupCollapsed(group.id) ? [] : group.entries,
  entry => entry.row ? cardIdentityKey(entry.row.identity) : `resource:${entry.building!.id}`,
  () => listRowHeight.value, () => listHeaderHeight.value);
watch([selectedKey, selectedBuildingId], ([key, building]) => {
  void nextTick(() => scrollToCardKey(building ? `resource:${building}` : key));
}, { flush: "post" });
const selectedIdentity = computed(() => retainedDrafts.value.get(selectedKey.value)?.identity ?? selectedRow.value?.identity ?? null);
const dirty = computed(() => Boolean(draft.value) && cardDefinitionFingerprint(draft.value) !== baseline.value);
useWorkspaceLeaveGuard({
  id: "cards.definition-draft",
  moduleId: "cards",
  label: "Card definition draft",
  labelKey: "cards.unsaved.title",
  description: "Card definition changes have not been written to the controlled working copy.",
  descriptionKey: "cards.unsaved.description",
  isBlocking: () => dirty.value || retainedDrafts.value.size > 0,
  canSave: () => !mutationBusy.value && (!formInvalid.value || [...retainedDrafts.value.values()].some(canSaveRetainedDraft)),
  save: saveDefinition,
  saveWhileEditing: true,
  discard: resetDraft
});
const issues = computed(() => validateCardPlacement(draft.value, fields.value));
const fieldErrors = computed(() => Object.fromEntries(issues.value.map((issue) => {
  const field = issue.contribution;
  const label = field.labelKey ? locale.t(field.labelKey, {}, field.label) : field.label;
  return [field.id, issue.code === "range"
    ? locale.t("cards.validation.range", { label, min: field.min ?? 0, max: field.max ?? "∞" })
    : locale.t(`cards.validation.${issue.code}`, { label })];
})));
const currentIdentity = computed(() => draft.value ? cardIdentity(draft.value.countryId, draft.value.definition) : null);
const identityInvalid = computed(() => currentIdentity.value ?
  !validCardKey(currentIdentity.value.countryId) || !validCardRuntimeId(currentIdentity.value.id) ||
  !validCardKey(currentIdentity.value.name) || !validCardRelatedArmyId(currentIdentity.value.relatedArmyId) : false);
const identityDuplicate = computed(() => {
  const identity = currentIdentity.value;
  return Boolean(identity && cardIdentityKey(identity) !== cardIdentityKey(selectedIdentity.value!) && findCardDefinition(catalog.value, identity));
});
const mutationBusy = computed(() => workspace.busyAction?.includes("card-definition") ?? false);
const saveBusy = computed(() => workspace.busyAction === "put-card-definition");
const draftEditBusy = computed(() => mutationBusy.value && !saveBusy.value);
const extensionLocked = computed(() => Boolean(draft.value?.definition.extensionsPresent || selectedRow.value?.group.extensionsPresent));
const availableCountries = computed(() => selectedIdentity.value ? cardDefinitionCountries(catalog.value, selectedIdentity.value) : []);
const formInvalid = computed(() => identityInvalid.value || identityDuplicate.value || Object.keys(fieldErrors.value).length > 0 || extensionLocked.value);
const localizedError = computed(() => workspace.cardDefinitionEditMessage ? locale.localizeMessage(workspace.cardDefinitionEditMessage) : "");
const existingKeys = computed(() => new Set(rows.value.map((row) => cardIdentityKey(row.identity))));

watch(rows, (values) => {
  if (definitionWrites.size) return;
  if (!values.length) { selectedKey.value = ""; draft.value = null; baseline.value = ""; return; }
  const current = values.find((row) => cardIdentityKey(row.identity) === selectedKey.value);
  if (!current) { if (!dirty.value) loadRow(values[0]!); return; }
  if (!dirty.value) loadRow(current);
}, { immediate: true });

watch(() => workspace.displayHistoryEpoch, () => {
  const submitted = definitionWrites.get(selectedKey.value);
  const reload = !dirty.value || Boolean(submitted && cardDefinitionFingerprint(draft.value) === submitted.fingerprint);
  retainedDrafts.value = new Map([...retainedDrafts.value].filter(([key, entry]) =>
    cardDefinitionFingerprint(entry.placement) !== definitionWrites.get(key)?.fingerprint));
  definitionWrites.clear();
  if (reload) resetDraft();
});

onBeforeUnmount(cancelCardPointerDrag);

useModuleNavigation("cards", (target) => {
  if (target.kind !== "card-definition") return;
  const { countryId, id, relatedArmyId, name } = target.params;
  if (
    typeof countryId !== "string" ||
    typeof id !== "string" ||
    typeof relatedArmyId !== "string" ||
    typeof name !== "string"
  ) return;
  const row = rows.value.find((candidate) =>
    candidate.identity.countryId === countryId &&
    candidate.identity.id === id &&
    candidate.identity.relatedArmyId === relatedArmyId &&
    candidate.identity.name === name
  );
  if (!row) return;
  search.value = "";
  countryFilter.value = "all";
  requestSelection(row);
});

function draftKeyForRow(row: CardDefinitionRow): string {
  const key = cardIdentityKey(row.identity);
  return retainedDrafts.value.has(key) ? key : [...retainedDrafts.value]
    .find(([, entry]) => cardIdentityKey(entry.identity) === key)?.[0] ?? key;
}
function loadRow(row: CardDefinitionRow): void {
  selectedKey.value = draftKeyForRow(row);
  draft.value = { countryId: row.identity.countryId, definition: cloneCardDefinition(row.definition) };
  baseline.value = cardDefinitionFingerprint(draft.value);
  const retained = retainedDrafts.value.get(selectedKey.value);
  if (retained) { draft.value = { ...retained.placement, definition: cloneCardDefinition(retained.placement.definition) }; baseline.value = retained.baseline; }
  saved.value = false;
  titleEditing.value = false;
  titleEditValue.value = "";
  pendingSelectionKey.value = "";
}
function requestSelection(row: CardDefinitionRow): void {
  selectedBuildingId.value = '';
  const key = draftKeyForRow(row);
  if (key === selectedKey.value) return;
  rememberCurrentDraft();
  void saveDefinition();
  loadRow(row);
}
function discardAndSwitch(): void {
  const row = rows.value.find((candidate) => cardIdentityKey(candidate.identity) === pendingSelectionKey.value);
  if (row) loadRow(row); else pendingSelectionKey.value = "";
}
function updateField(field: CardFieldContribution, value: string): void {
  if (!draft.value || extensionLocked.value) return;
  draft.value = { ...draft.value, definition: updateCardField(draft.value.definition, field, value) };
  saved.value = false;
}
function updateRelatedArmy(value: string): void {
  if (!draft.value || extensionLocked.value) return;
  draft.value = {
    ...draft.value,
    definition: { ...draft.value.definition, relatedArmyId: value }
  };
  saved.value = false;
  armyPickerOpen.value = false;
}
function updateAvailability(definition: CanonicalCardDefinitionPlacement["definition"]): void {
  if (!draft.value || draftEditBusy.value || extensionLocked.value) return;
  draft.value = { ...draft.value, definition };
  saved.value = false;
}
function beginTitleEdit(): void {
  if (!draft.value || draftEditBusy.value || extensionLocked.value) return;
  titleEditValue.value = localizedTitle.value;
  titleEditing.value = true;
  void nextTick(() => {
    titleInputRef.value?.focus();
    titleInputRef.value?.select();
  });
}
function commitTitleEdit(): void {
  const current = draft.value;
  if (!current) return;
  const value = titleEditValue.value.trim();
  titleEditing.value = false;
  if (!value || value === localizedTitle.value) return;
  draft.value = {
    ...current,
    definition: { ...current.definition, title: value }
  };
  saved.value = false;
}
function cancelTitleEdit(): void {
  titleEditing.value = false;
  titleEditValue.value = "";
}
function updateIntroText(event: Event): void {
  const current = draft.value;
  if (!current || extensionLocked.value) return;
  draft.value = {
    ...current,
    definition: {
      ...current.definition,
      intro: (event.currentTarget as HTMLTextAreaElement).value
    }
  };
  saved.value = false;
}
function fieldValue(field: CardFieldContribution): string { return draft.value ? cardFieldValue(draft.value.definition, field) : ""; }
function resetDraft(): void {
  retainedDrafts.value = new Map([...retainedDrafts.value].filter(([key]) => key !== selectedKey.value));
  if (selectedRow.value) loadRow(selectedRow.value);
}
function rememberCurrentDraft(): void {
  if (!dirty.value || !draft.value || !selectedIdentity.value) return;
  const retained = new Map(retainedDrafts.value);
  retained.set(selectedKey.value, { identity: selectedIdentity.value, baseline: baseline.value,
    placement: { ...draft.value, definition: cloneCardDefinition(draft.value.definition) } });
  retainedDrafts.value = retained;
}
function canSaveRetainedDraft(entry: RetainedCardDraft): boolean {
  const definition = entry.placement.definition;
  const identity = cardIdentity(entry.placement.countryId, definition);
  return !definition.extensionsPresent && validCardKey(identity.countryId) && validCardRuntimeId(identity.id)
    && validCardKey(identity.name) && validCardRelatedArmyId(identity.relatedArmyId)
    && !validateCardPlacement(entry.placement, fields.value).length
    && (cardIdentityKey(identity) === cardIdentityKey(entry.identity) || !findCardDefinition(catalog.value, identity));
}
function saveDefinition(): Promise<boolean> {
  rememberCurrentDraft();
  const session = workspace.projectSessionGeneration;
  const epoch = workspace.displayHistoryEpoch;
  for (const [key, entry] of retainedDrafts.value) {
    const definition = entry.placement.definition;
    const identity = cardIdentity(entry.placement.countryId, definition);
    const preceding = definitionWrites.get(key);
    const submitted = cardDefinitionFingerprint(entry.placement);
    if (preceding?.fingerprint === submitted || mutationBusy.value
      || !canSaveRetainedDraft({ ...entry, identity: preceding?.identity ?? entry.identity })) continue;
    const write = { fingerprint: submitted, identity, promise: Promise.resolve(false) };
    write.promise = workspace.putCardDefinition(preceding?.identity ?? entry.identity, entry.placement).then(success => {
      if (!success || session !== workspace.projectSessionGeneration) return false;
      if (epoch !== workspace.displayHistoryEpoch) return true;
      rememberCurrentDraft();
      const latest = definitionWrites.get(key) === write;
      const retained = new Map(retainedDrafts.value);
      const current = retained.get(key);
      const publishedKey = latest ? cardIdentityKey(identity) : key;
      retained.delete(key);
      if (current && (!latest || cardDefinitionFingerprint(current.placement) !== submitted)) {
        retained.set(publishedKey, { ...current, identity, baseline: submitted });
      }
      retainedDrafts.value = retained;
      if (selectedKey.value === key) { selectedKey.value = publishedKey; baseline.value = submitted; saved.value = !dirty.value; }
      return true;
    }).finally(() => { if (definitionWrites.get(key) === write) definitionWrites.delete(key); });
    definitionWrites.set(key, write);
  }
  return Promise.all([...definitionWrites.values()].map(write => write.promise))
    .then(results => results.every(Boolean));
}
function openIdentity(mode: IdentityMode): void { if (!dirty.value && !mutationBusy.value) identityMode.value = mode; }
async function confirmIdentity(identity: CardDefinitionIdentity): Promise<void> {
  const mode = identityMode.value;
  if (!mode) return;
  const ok = mode === "clone" && selectedIdentity.value
    ? await workspace.cloneCardDefinition(selectedIdentity.value, identity)
    : await workspace.putCardDefinition(
        null,
        createCardPlacement(identity.countryId, identity.id, identity.name, identity.relatedArmyId)
      );
  if (!ok) return;
  identityMode.value = null;
  selectedKey.value = cardIdentityKey(identity);
  const row = rows.value.find((candidate) => cardIdentityKey(candidate.identity) === selectedKey.value);
  if (row) loadRow(row);
}
async function confirmCountries(ids: string[]): Promise<void> {
  if (!selectedIdentity.value || !await workspace.setCardDefinitionCountries(selectedIdentity.value, ids)) return;
}
async function confirmDelete(): Promise<void> {
  if (!selectedIdentity.value || !await workspace.removeCardDefinition(selectedIdentity.value)) return;
  deleteOpen.value = false; selectedKey.value = "";
}
function canReorderRow(row: CardDefinitionRow): boolean {
  return workspace.cardDefinitionEditSupported
    && cardTypeDefinitions(row).length > 1
    && !dirty.value
    && !mutationBusy.value;
}

function beginCardPointerDrag(row: CardDefinitionRow, event: PointerEvent): void {
  if (event.button !== 0 || !event.isPrimary || !canReorderRow(row)) return;
  event.preventDefault();
  const handleElement = event.currentTarget as HTMLElement;
  const captureElement = cardListRef.value ?? handleElement;
  try {
    captureElement.setPointerCapture(event.pointerId);
  } catch {
    return;
  }
  const bounds = handleElement.closest<HTMLElement>(".card-list-row")?.getBoundingClientRect();
  cardPointerDrag.value = {
    pointerId: event.pointerId,
    sourceKey: cardIdentityKey(row.identity),
    captureElement,
    startX: event.clientX,
    startY: event.clientY,
    clientX: event.clientX,
    clientY: event.clientY,
    width: bounds?.width ?? 280,
    label: cardDisplayName(row),
    meta: `${countryLabel(row.identity.countryId)} · ${cardTypeLabel(row.definition.cardType)}`,
    active: false
  };
  window.addEventListener("pointermove", moveCardPointerDrag);
  window.addEventListener("pointerup", finishCardPointerDrag, { once: true });
  window.addEventListener("pointercancel", cancelCardPointerDrag, { once: true });
}

function moveCardPointerDrag(event: PointerEvent): void {
  const drag = cardPointerDrag.value;
  if (!drag || drag.pointerId !== event.pointerId) return;
  const active = drag.active
    || Math.hypot(event.clientX - drag.startX, event.clientY - drag.startY) >= 6;
  if (!active) return;
  event.preventDefault();
  cardPointerDrag.value = { ...drag, clientX: event.clientX, clientY: event.clientY, active };
  draggedCardKey.value = drag.sourceKey;
  document.documentElement.classList.add("is-dragging-card-row");
  updateCardPointerTarget(event.clientX, event.clientY);
}

function updateCardPointerTarget(clientX: number, clientY: number): void {
  const drag = cardPointerDrag.value;
  const source = drag
    ? rows.value.find((candidate) => cardIdentityKey(candidate.identity) === drag.sourceKey)
    : null;
  const targetElement = document.elementFromPoint(clientX, clientY)
    ?.closest<HTMLElement>(".card-list-row[data-card-key]");
  const target = targetElement
    ? rows.value.find((candidate) => cardIdentityKey(candidate.identity) === targetElement.dataset.cardKey)
    : null;
  if (
    !source
    || !target
    || source === target
    || source.identity.countryId !== target.identity.countryId
    || cardTypeKey(source.definition.cardType) !== cardTypeKey(target.definition.cardType)
  ) {
    dragTargetKey.value = "";
    return;
  }
  const bounds = targetElement!.getBoundingClientRect();
  dragTargetKey.value = cardIdentityKey(target.identity);
  dragTargetPosition.value = clientY < bounds.top + bounds.height / 2 ? "before" : "after";
}

function finishCardPointerDrag(event: PointerEvent): void {
  const drag = cardPointerDrag.value;
  if (!drag || drag.pointerId !== event.pointerId) return;
  if (drag.active) updateCardPointerTarget(event.clientX, event.clientY);
  const source = rows.value.find((candidate) => cardIdentityKey(candidate.identity) === drag.sourceKey);
  const target = rows.value.find((candidate) => cardIdentityKey(candidate.identity) === dragTargetKey.value);
  const position = dragTargetPosition.value;
  releaseCardPointerDrag(drag);
  if (drag.active && source && target) void reorderCardRelative(source, target, position);
}

function cancelCardPointerDrag(event?: PointerEvent): void {
  const drag = cardPointerDrag.value;
  if (!drag || (event && drag.pointerId !== event.pointerId)) return;
  releaseCardPointerDrag(drag);
}

function releaseCardPointerDrag(drag: CardPointerDrag): void {
  try {
    if (drag.captureElement.hasPointerCapture(drag.pointerId)) {
      drag.captureElement.releasePointerCapture(drag.pointerId);
    }
  } catch {
    
  }
  window.removeEventListener("pointermove", moveCardPointerDrag);
  window.removeEventListener("pointerup", finishCardPointerDrag);
  window.removeEventListener("pointercancel", cancelCardPointerDrag);
  cardPointerDrag.value = null;
  draggedCardKey.value = "";
  dragTargetKey.value = "";
  document.documentElement.classList.remove("is-dragging-card-row");
}
async function reorderCardRelative(
  source: CardDefinitionRow,
  target: CardDefinitionRow,
  position: CardDropPosition
): Promise<void> {
  if (
    !canReorderRow(source)
    || source.identity.countryId !== target.identity.countryId
    || cardTypeKey(source.definition.cardType) !== cardTypeKey(target.definition.cardType)
  ) return;
  const sourceKey = cardIdentityKey(source.identity);
  const targetKey = cardIdentityKey(target.identity);
  if (sourceKey === targetKey) return;
  const identities = source.group.definitions.map((definition) => cardIdentity(source.group.countryId, definition));
  const reordered = identities.filter((identity) => cardIdentityKey(identity) !== sourceKey);
  const targetIndex = reordered.findIndex((identity) => cardIdentityKey(identity) === targetKey);
  if (targetIndex < 0) return;
  reordered.splice(position === "after" ? targetIndex + 1 : targetIndex, 0, source.identity);
  if (identities.every((identity, index) => cardIdentityKey(identity) === cardIdentityKey(reordered[index]!))) return;
  await workspace.reorderCardDefinitions(source.identity.countryId, reordered);
}
function moveCardWithKeyboard(row: CardDefinitionRow, event: KeyboardEvent): void {
  if (!event.altKey || (event.key !== "ArrowUp" && event.key !== "ArrowDown") || !canReorderRow(row)) return;
  const definitions = cardTypeDefinitions(row);
  const index = definitions.findIndex((definition) => cardIdentityKey(cardIdentity(row.group.countryId, definition)) === cardIdentityKey(row.identity));
  const targetIndex = event.key === "ArrowUp" ? index - 1 : index + 1;
  const targetDefinition = definitions[targetIndex];
  if (index < 0 || !targetDefinition) return;
  event.preventDefault();
  const target: CardDefinitionRow = {
    identity: cardIdentity(row.group.countryId, targetDefinition),
    definition: targetDefinition,
    group: row.group
  };
  void reorderCardRelative(row, target, event.key === "ArrowUp" ? "before" : "after");
}
function cardTypeDefinitions(row: CardDefinitionRow) {
  const type = cardTypeKey(row.definition.cardType);
  return row.group.definitions.filter((definition) => cardTypeKey(definition.cardType) === type);
}

function cardGroupCollapsed(groupId: string): boolean {
  return collapsedCardGroups.value.has(groupId);
}

function toggleCardGroup(groupId: string): void {
  const next = new Set(collapsedCardGroups.value);
  if (next.has(groupId)) next.delete(groupId);
  else next.add(groupId);
  collapsedCardGroups.value = next;
  try {
    window.localStorage.setItem(CARD_GROUP_COLLAPSE_STORAGE_KEY, JSON.stringify([...next]));
  } catch {
    
  }
}

function readCollapsedCardGroups(): ReadonlySet<string> {
  try {
    const parsed: unknown = JSON.parse(
      window.localStorage.getItem(CARD_GROUP_COLLAPSE_STORAGE_KEY) ?? "[]"
    );
    return new Set(Array.isArray(parsed) ? parsed.filter((value): value is string => typeof value === "string") : []);
  } catch {
    return new Set();
  }
}
function countryLabel(countryId: string): string {
  if (countryId === "others") return "通用卡片 · others";
  for (const artifact of workspace.importedScenarioArtifacts) {
    const country = artifact.scenario?.countries.find((candidate) =>
      candidate.id === countryId || countryRuntimeResourceKey(candidate) === countryId
    );
    if (country) return `${countryDisplayName(country, countryId)} · ${countryId}`;
  }
  return `国家组 · ${countryId}`;
}
function countryFriendlyLabel(countryId: string): string {
  if (countryId === "others") return "通用";
  for (const artifact of workspace.importedScenarioArtifacts) {
    const country = artifact.scenario?.countries.find((candidate) =>
      candidate.id === countryId || countryRuntimeResourceKey(candidate) === countryId
    );
    if (country) return countryDisplayName(country, countryId);
  }
  return `国家 ${countryId}`;
}
function localizedCardText(value: string): string {
  if (!value) return "";
  return entryValue(workspace.stringTables, "cn", "desktop", value) || value;
}
function localizedCardEntry(value: string): string {
  return value ? entryValue(workspace.stringTables, "cn", "desktop", value) || "" : "";
}
function chineseLiteral(value: string): string {
  return /[\u3400-\u9fff]/u.test(value) ? value : "";
}
function cardDisplayName(row: CardDefinitionRow): string {
  return localizedCardEntry(row.definition.title)
    || localizedCardEntry(row.definition.name)
    || chineseLiteral(row.definition.title)
    || chineseLiteral(row.definition.name)
    || row.definition.title.trim()
    || row.definition.name.trim()
    || "未命名卡片";
}
function cardLocalizedTextMatches(row: CardDefinitionRow, query: string): boolean {
  const normalized = query.trim().toLocaleLowerCase("zh-CN");
  if (!normalized) return true;
  return [cardDisplayName(row), localizedCardText(row.definition.intro), countryLabel(row.identity.countryId)]
    .some((value) => value.toLocaleLowerCase("zh-CN").includes(normalized));
}
function cardTypeLabel(value: string): string {
  return CARD_TYPE_LABELS[cardTypeKey(value)]
    || chineseLiteral(value)
    || "其他";
}
function cardTypeKey(value: string): string {
  return value.trim().toLocaleLowerCase("en-US");
}
</script>

<template>
  <section class="card-workspace solid-surface" :aria-busy="mutationBusy">
    <header class="card-workspace-header">
      <div>
        <p class="eyebrow">{{ locale.t('cards.workspace.eyebrow') }}</p>
        <h1>{{ locale.t('cards.workspace.title') }}</h1>
        <p v-if="catalog">{{ rows.length + (workspace.gameplayRules?.buildings?.length ?? 0) }} 张卡片 · {{ catalog.groups.length }} 个国家组</p>
        <p v-else>{{ locale.t('cards.workspace.empty-description') }}</p>
      </div>
      <div class="card-workspace-actions">
        <label v-if="catalog" class="workspace-search">
          <Search :size="17" aria-hidden="true" />
          <span class="visually-hidden">{{ locale.t('cards.workspace.search') }}</span>
          <input v-model="search" type="search" :placeholder="locale.t('cards.workspace.search-placeholder')" />
        </label>
        <button
          class="button button--primary"
          type="button"
          :disabled="dirty || mutationBusy || !workspace.cardDefinitionEditSupported"
          @click="openIdentity('create')"
        >
          <Plus :size="17" aria-hidden="true" />
          {{ locale.t('cards.workspace.create') }}
        </button>
      </div>
    </header>
    <div v-if="!catalog" class="card-empty-state">
      <CreditCard :size="34" aria-hidden="true" />
      <strong>{{ locale.t('cards.workspace.empty-title') }}</strong>
      <span>{{ locale.t('cards.workspace.empty-description') }}</span>
    </div>
    <template v-else>
      <div class="card-workspace-layout" :class="{ 'is-sidebar-collapsed': sidebarCollapsed }" :style="sidebarLayoutStyle">
        <aside v-show="!sidebarCollapsed" class="card-list-pane" :aria-label="locale.t('cards.workspace.list')">
          <div class="card-list-toolbar">
            <VisualResourceSelect
              v-model="countryFilter"
              class="card-country-filter"
              :options="countryFilterOptions"
              :ariaLabel="locale.t('cards.workspace.country-filter')"
              compact
            >
              <template #visual="{ option, selected }">
                <CountryFlagThumbnail
                  v-if="option && option.value !== 'all'"
                  class="card-country-flag"
                  :country-id="option.value"
                  :alt="`${option.label} 旗帜`"
                  :eager="selected"
                />
                <Globe2 v-else :size="16" aria-hidden="true" />
              </template>
            </VisualResourceSelect>
            <button
              class="card-list-collapse-button icon-button"
              type="button"
              aria-label="折叠卡片列表"
              title="折叠卡片列表"
              @click="toggleSidebar"
            >
              <PanelLeftClose :size="18" aria-hidden="true" />
            </button>
          </div>
          <button class="button button--quiet" type="button" @click="resourceManagerOpen=true"><Plus :size="16"/>资源管理</button>
          <div ref="cardListRef" v-if="visibleRows.length || visibleBuildings.length" class="card-list card-list--virtual" role="listbox" :aria-label="locale.t('cards.workspace.list')" :style="{ '--catalog-row-height': `${listRowHeight}px`, '--catalog-header-height': `${listHeaderHeight}px` }" @scroll="onCardListScroll" @keydown="onCardListKeydown">
            <section
              v-for="{ group, items, before, after } in cardListWindows"
              :key="group.id"
              class="card-list-group"
              role="group"
              :aria-label="group.label"
              :data-card-type="group.id"
            >
              <header class="card-list-group-header">
                <button
                  class="card-list-group-toggle"
                  type="button"
                  :aria-expanded="!cardGroupCollapsed(group.id)"
                  :aria-controls="`card-list-group-${group.id}`"
                  @click="toggleCardGroup(group.id)"
                >
                  <component :is="group.icon" :size="15" aria-hidden="true" />
                  <strong>{{ group.label }}</strong>
                  <span>{{ group.entries.length }}</span>
                  <ChevronRight v-if="cardGroupCollapsed(group.id)" :size="15" aria-hidden="true" />
                  <ChevronDown v-else :size="15" aria-hidden="true" />
                </button>
              </header>
              <div v-show="!cardGroupCollapsed(group.id)" :id="`card-list-group-${group.id}`" class="card-list-group-rows">
                <div :style="{ height: `${before}px` }" aria-hidden="true" />
                <template v-for="{item: {row,building}, index: rowIndex} in items" :key="row ? cardIdentityKey(row.identity) : `resource:${building!.id}`">
                <article
                  v-if="row"
                  class="card-list-row"
                  :class="{
                    'is-selected': !selectedBuildingId && cardIdentityKey(row.identity) === selectedKey,
                    'is-dragging': cardIdentityKey(row.identity) === draggedCardKey,
                    'is-drop-before': cardIdentityKey(row.identity) === dragTargetKey && dragTargetPosition === 'before',
                    'is-drop-after': cardIdentityKey(row.identity) === dragTargetKey && dragTargetPosition === 'after'
                  }"
                  role="option"
                  :tabindex="!selectedBuildingId && cardIdentityKey(row.identity) === selectedKey ? 0 : -1"
                  :data-virtual-key="cardIdentityKey(row.identity)"
                  :aria-selected="!selectedBuildingId && cardIdentityKey(row.identity) === selectedKey"
                  :aria-posinset="rowIndex + 1"
                  :aria-setsize="group.entries.length"
                  :data-card-type="cardTypeKey(row.definition.cardType)"
                  :data-card-key="cardIdentityKey(row.identity)"
                  @click="requestSelection(row)"
                  @keydown.enter.self.prevent="requestSelection(row)"
                  @keydown.space.self.prevent="requestSelection(row)"
                  @keydown="moveCardWithKeyboard(row, $event)"
                >
                  <CardDefinitionThumbnail :definition="row.definition" :identity="row.identity" />
                  <span>
                    <strong>{{ cardDisplayName(row) }}</strong>
                    <small>{{ countryLabel(row.identity.countryId) }}</small>
                    <small v-if="cardAvailabilityLabel(row.definition)" class="card-availability-status">{{ cardAvailabilityLabel(row.definition) }}</small>
                  </span>
                  <small>{{ cardTypeLabel(row.definition.cardType) }} · {{ row.definition.price }}</small>
                  <button
                    class="card-list-drag-handle"
                    type="button"
                    :disabled="!canReorderRow(row)"
                    :aria-label="`调整 ${cardDisplayName(row)} 的游戏内顺序`"
                    :title="canReorderRow(row) ? '拖动调整游戏内顺序' : '同一国家和分类内至少需要两张卡片'"
                    @click.stop
                    @pointerdown.stop="beginCardPointerDrag(row, $event)"
                  ><GripVertical :size="17" aria-hidden="true" /></button>
                </article>
                <article v-else-if="building" class="card-list-row" :class="{'is-selected':selectedBuildingId===building.id}" data-card-type="development" role="option" :tabindex="selectedBuildingId===building.id ? 0 : -1" :data-virtual-key="`resource:${building.id}`" :aria-selected="selectedBuildingId===building.id" :aria-posinset="rowIndex+1" :aria-setsize="group.entries.length" @click="selectBuilding(building.id)" @keydown.enter.self.prevent="selectBuilding(building.id)" @keydown.space.self.prevent="selectBuilding(building.id)"><ResourceBuildingCard :building="building"/><span><strong>{{building.name}}</strong><small>通用卡片 · {{workspace.gameplayRules?.resources?.find(r=>r.id===building.resource)?.name}}</small></span><small>建设 · {{building.levels[0]?.money ?? 0}}</small><span aria-hidden="true"></span></article>
                </template>
                <div :style="{ height: `${after}px` }" aria-hidden="true" />
              </div>
            </section>
          </div>
          <div v-else class="card-list-empty">{{ locale.t('cards.workspace.no-match') }}</div>
        </aside>
        <button v-show="!sidebarCollapsed" class="workspace-sidebar-resizer" type="button" aria-label="拖动调整卡片列表宽度" title="拖动调整列表宽度" @pointerdown="beginSidebarResize" />
        <button
          v-if="sidebarCollapsed"
          class="workspace-sidebar-toggle"
          type="button"
          aria-label="展开卡片列表"
          title="展开卡片列表"
          @click="toggleSidebar"
        >
          <PanelLeftOpen :size="18" aria-hidden="true" />
        </button>
        <main class="card-editor-pane">
          <ResourceBuildingEditor v-show="selectedBuildingId" :building-id="selectedBuildingId" :disabled="mutationBusy" @select="selectedBuildingId=$event" />
          <div v-show="!selectedBuildingId" style="display:contents">
          <template v-if="draft && selectedIdentity">
            <header class="card-editor-header">
              <div>
                <span class="card-editor-mark" aria-hidden="true">{{ cardTypeLabel(draft.definition.cardType).slice(0, 2) }}</span>
                <div class="card-editor-heading">
                  <input
                    v-if="titleEditing"
                    ref="titleInputRef"
                    v-model="titleEditValue"
                    class="card-editor-title-input"
                    type="text"
                    maxlength="256"
                    aria-label="卡片标题"
                    @blur="commitTitleEdit"
                    @keydown.enter.prevent="commitTitleEdit"
                    @keydown.esc.prevent="cancelTitleEdit"
                  />
                  <h2
                    v-else
                    class="card-editor-title"
                    tabindex="0"
                    aria-label="重命名卡片"
                    @dblclick="beginTitleEdit"
                    @keydown.enter.prevent="beginTitleEdit"
                  >
                    {{ localizedTitle || locale.t('cards.workspace.unnamed') }}
                  </h2>
                  <span>{{ countryLabel(draft.countryId) }} · {{ availableCountries.length }} 个国家组</span>
                </div>
              </div>
              <div class="card-editor-actions">
                <button class="button button--quiet" type="button" :disabled="dirty || mutationBusy || extensionLocked" @click="countriesOpen = true">
                  <Globe2 :size="17" aria-hidden="true" />{{ locale.t('cards.workspace.countries') }}
                </button>
                <button class="button button--quiet" type="button" :disabled="dirty || mutationBusy || extensionLocked" @click="openIdentity('clone')">
                  <Copy :size="17" aria-hidden="true" />{{ locale.t('cards.workspace.clone') }}
                </button>
                <button class="button button--danger" type="button" :disabled="dirty || mutationBusy" @click="deleteOpen = true">
                  <Trash2 :size="17" aria-hidden="true" />{{ locale.t('cards.workspace.delete') }}
                </button>
              </div>
            </header>
          <div class="card-editor-scroll">
            <div v-if="extensionLocked" class="card-extension-notice is-locked" role="alert">
              <AlertTriangle :size="18" aria-hidden="true" />
              <span>{{ locale.t('cards.workspace.extensions-locked') }}</span>
            </div>
            <section class="card-visual-content" aria-label="卡面与卡片说明">
              <CardVisualEditor :identity="selectedIdentity" :definition="draft.definition" :disabled="dirty || mutationBusy || extensionLocked" />
              <label class="card-description-editor">
                <span>卡片说明</span>
                <textarea
                  :value="editableIntro"
                  maxlength="4096"
                  :disabled="draftEditBusy || extensionLocked"
                  aria-label="卡片说明"
                  @input="updateIntroText"
                />
              </label>
            </section>
            <button class="card-related-army" type="button" :disabled="draftEditBusy || extensionLocked" @click="armyPickerOpen = true">
              <ArmyDefinitionThumbnail v-if="relatedArmy" :country-id="relatedArmy.identity.countryId" :definition="relatedArmy.definition" />
              <span v-else class="card-related-army-empty"><Link2 :size="24" aria-hidden="true" /></span>
              <span>
                <small>关联兵种</small>
                <strong>{{ relatedArmy ? displayArmyName(relatedArmy.definition) : '未关联兵种' }}</strong>
                <em>{{ relatedArmy ? `${countryLabel(relatedArmy.identity.countryId)} · ${relatedArmy.definition.armyType}` : '点击从兵模库选择' }}</em>
              </span>
              <span>选择</span>
            </button>
            <form class="card-editor-form" @submit.prevent="saveDefinition">
              <ConstructionVisualEditor :card-id="draft.definition.id" :money="draft.definition.price" :industry="draft.definition.industry" :disabled="draftEditBusy || extensionLocked" />
              <CardAvailabilityEditor
                :key="selectedKey"
                :definition="draft.definition"
                :country-ids="countryIds"
                :country-labels="countryLabels"
                :disabled="draftEditBusy || extensionLocked"
                @update="updateAvailability"
              />
              <fieldset v-for="group in visibleGroups" :key="group" class="card-field-group">
                <legend>{{ locale.t(`cards.group.${group}`) }}</legend>
                <div class="card-field-grid">
                  <CardFieldControl
                    v-for="field in fieldsByGroup[group]"
                    :key="field.id"
                    :contribution="field"
                    :model-value="fieldValue(field)"
                    :disabled="draftEditBusy || extensionLocked"
                    :error="fieldErrors[field.id]"
                    @update="updateField(field, $event)"
                  />
                </div>
                <CardResourceCosts v-if="group === 'cost'" :identity="selectedIdentity" :disabled="draftEditBusy || extensionLocked" />
              </fieldset>
            </form>
          </div>
          <footer class="card-editor-footer">
            <div aria-live="polite">
              <span v-if="localizedError" class="card-editor-error" role="alert">{{ localizedError }}</span>
            </div>
            <div>
              <button class="button button--quiet" type="button" :disabled="!dirty || mutationBusy" @click="resetDraft">
                <RotateCcw :size="17" aria-hidden="true" />{{ locale.t('cards.workspace.reset') }}
              </button>
            </div>
          </footer>
        </template>
        <div v-else class="card-editor-empty">
          <CreditCard :size="31" aria-hidden="true" />
          <strong>{{ locale.t('cards.workspace.select-title') }}</strong>
          <span>{{ locale.t('cards.workspace.select-description') }}</span>
        </div>
          </div>
        </main>
      </div>
    </template>
    <Teleport to="body">
      <div
        v-if="cardPointerDrag?.active"
        class="card-reorder-ghost"
        :style="{
          left: `${cardPointerDrag.clientX + 12}px`,
          top: `${cardPointerDrag.clientY + 12}px`,
          width: `${Math.min(cardPointerDrag.width, 360)}px`
        }"
        aria-hidden="true"
      >
        <GripVertical :size="17" />
        <span><strong>{{ cardPointerDrag.label }}</strong><small>{{ cardPointerDrag.meta }}</small></span>
      </div>
    </Teleport>
    <ResourceManagerDialog v-if="resourceManagerOpen" module-id="cards" @close="resourceManagerOpen=false"/>
    <DiscardChangesDialog v-if="pendingSelectionKey" :title="locale.t('cards.unsaved.title')" :description="locale.t('cards.unsaved.description')" :keep-label="locale.t('cards.unsaved.keep')" :discard-label="locale.t('cards.unsaved.discard')" @keep="pendingSelectionKey = ''" @discard="discardAndSwitch" />
    <CardIdentityDialog v-if="identityMode" :mode="identityMode" :source="selectedIdentity" :country-ids="countryIds" :country-labels="countryLabels" :existing-keys="existingKeys" :busy="mutationBusy" @close="identityMode = null" @confirm="confirmIdentity" />
    <CardCountriesDialog v-if="countriesOpen" :country-ids="countryIds" :country-labels="countryLabels" :selected-country-ids="availableCountries" :busy="mutationBusy" @close="countriesOpen = false" :persist="confirmCountries" />
    <CardArmyPickerDrawer v-if="armyPickerOpen && draft" :model-value="draft.definition.relatedArmyId" :country-id="draft.countryId" :disabled="draftEditBusy || extensionLocked" @close="armyPickerOpen = false" @confirm="updateRelatedArmy" />
    <CardDeleteDialog v-if="deleteOpen && selectedIdentity" :identity="selectedIdentity" :busy="mutationBusy" @close="deleteOpen = false" @confirm="confirmDelete" />
  </section>
</template>
