<script setup lang="ts">
import ScenarioAllianceCreateDialog from "../scenario/ScenarioAllianceCreateDialog.vue";
import { ChevronLeft, ChevronRight } from "@lucide/vue";
import { allianceDisplayLabel } from "../../features/countries/alliance";
import { useContainedPopover } from "../../composables/use-contained-popover";
import {
  BookOpenText,
  Check,
  ChevronDown,
  Handshake,
  RefreshCw,
  Settings2,
  Shield,
  ShieldAlert,
  Swords
} from "@lucide/vue";
import { computed, nextTick, onBeforeUnmount, onMounted, ref, shallowRef, watch } from "vue";
import { useWorkspaceLeaveGuard } from "../../composables/use-workspace-leave-guard";
import { useScenarioDisplayAliases } from "../../composables/use-scenario-display-aliases";
import {
  diplomacyFingerprint,
  diplomacyPairKey,
  effectiveRelationState,
  normalizeDiplomacyAlliance,
  relationState,
  scenarioDiplomacyAlliances,
  serializeDiplomacyDraft,
  validateDiplomacyDraft,
  type DiplomacyCellState
} from "../../features/scenario-diplomacy/model";
import { useDiplomacyEditorStore } from "../../features/scenario-diplomacy/store";
import { countryDisplayName } from "../../features/countries/model";
import {
  countryProfile,
  resolveCountryProfileProject
} from "../../features/country-profiles/model";
import {
  scenarioDisplayIdentity,
  type ScenarioDisplaySource
} from "../../features/scenario-display/model";
import { scenarioArmyBaseHex } from "../../rendering/scenario-visuals";
import { useLocaleStore } from "../../stores/locale";
import { useShellStore } from "../../stores/shell";
import { useWorkspaceStore } from "../../stores/workspace";
import type {
  CanonicalScenarioCountry,
  DiplomacyBetrayalPolicy,
  ImportPreview,
  ScenarioMode
} from "../../types/contracts";
import CountryFlagThumbnail from "../common/CountryFlagThumbnail.vue";
import ScenarioThumbnail from "../common/ScenarioThumbnail.vue";
import DiscardChangesDialog from "../ui/DiscardChangesDialog.vue";

type ScenarioMenuKind = "mode" | "scenario";

interface AllianceGroup {
  code: string;
  countries: readonly CanonicalScenarioCountry[];
}

interface AllianceRelation {
  key: string;
  first: string;
  second: string;
  state: DiplomacyCellState;
}

interface CountryPointerDrag {
  pointerId: number;
  countryId: string;
  countryLabel: string;
  sourceAlliance: string;
  captureElement: HTMLElement;
  originX: number;
  originY: number;
  clientX: number;
  clientY: number;
  active: boolean;
}

const workspace = useWorkspaceStore();
const editor = useDiplomacyEditorStore();
const locale = useLocaleStore();
const shell = useShellStore();
const pendingImportId = ref<string | null>(null);
const rulesMenuRef = ref<HTMLElement | null>(null);
const rulesMenuOpen = ref(false);
const rulesMenuStyle = useContainedPopover(rulesMenuRef, () => rulesMenuOpen.value, ".diplomacy-workspace", 440, 8);
const scenarioSelectorRef = ref<HTMLElement | null>(null);
const openScenarioMenu = ref<ScenarioMenuKind | null>(null);
const requestedMode = ref<ScenarioMode>(
  workspace.importedScenarioArtifact?.scenario?.mode ?? "battle"
);
const draggedCountryId = ref("");
const interactionMessage = ref("");
const dragTargetAlliance = ref("");
const countryPointerDrag = shallowRef<CountryPointerDrag | null>(null);
const { aliases } = useScenarioDisplayAliases(() => workspace.summary?.rootPath);
const runtimeEntries = computed(() => workspace.scenarioRuntimeIdentity?.entries ?? []);
let scenarioMenuCloseTimer: ReturnType<typeof setTimeout> | null = null;
const relationOptions = Object.freeze([
  { value: "unset", label: "恢复默认关系" },
  { value: "alliance", label: "盟友" },
  { value: "peace", label: "和平" },
  { value: "war", label: "战争" }
] satisfies readonly { value: DiplomacyCellState; label: string }[]);

const scenarioArtifacts = computed(() => workspace.importedScenarioArtifacts.filter(
  (artifact): artifact is ImportPreview & { scenario: NonNullable<ImportPreview["scenario"]> } =>
    Boolean(artifact.scenario)
));
const scenarioCatalogEntries = computed<readonly ScenarioDisplaySource[]>(() => {
  const importedByPath = new Map(
    scenarioArtifacts.value.map((artifact) => [normalizedPath(artifact.artifactPath), artifact] as const)
  );
  const entries: ScenarioDisplaySource[] = workspace.scenarioResources.map((resource) =>
    importedByPath.get(normalizedPath(resource.artifactPath)) ?? resource
  );
  for (const artifact of scenarioArtifacts.value) {
    if (entries.some((entry) => normalizedPath(entry.artifactPath) === normalizedPath(artifact.artifactPath))) {
      continue;
    }
    entries.push(artifact);
  }
  return entries;
});
const modeScenarioEntries = computed(() => scenarioCatalogEntries.value.filter(
  (entry) => scenarioMode(entry) === requestedMode.value
));
const profileProject = computed(() =>
  resolveCountryProfileProject(workspace.countryProfiles, scenarioArtifacts.value)
);
const selectedArtifact = computed(() =>
  scenarioArtifacts.value.find((artifact) => artifact.importId === editor.selectedImportId) ?? null
);
const activeScenarioIdentity = computed(() => selectedArtifact.value
  ? displayIdentity(selectedArtifact.value)
  : null
);
const scenario = computed(() => selectedArtifact.value?.scenario ?? null);
const draft = computed(() => editor.draft);
const issues = computed(() => validateDiplomacyDraft(draft.value));
const alliances = computed(() =>
  scenario.value ? scenarioDiplomacyAlliances(scenario.value, draft.value) : []
);
const allianceGroups = computed<readonly AllianceGroup[]>(() => {
  const current = scenario.value;
  if (!current) return [];
  const groups = new Map<string, CanonicalScenarioCountry[]>();
  for (const country of current.countries) {
    const code = normalizeDiplomacyAlliance(country.alliance) || "n";
    const values = groups.get(code) ?? [];
    values.push(country);
    groups.set(code, values);
  }
  return [...groups.entries()]
    .sort(([left], [right]) => left === "n" ? 1 : right === "n" ? -1 : left.localeCompare(right))
    .map(([code, countries]) => ({ code, countries }));
});
const relationPage = ref(0);
const relationPageSize = 60;
const relationPageCount = computed(() => Math.max(1, Math.ceil(
  alliances.value.length * (alliances.value.length - 1) / 2 / relationPageSize
)));
watch(alliances, () => { relationPage.value = 0; });
const allianceRelations = computed<readonly AllianceRelation[]>(() => {
  const result: AllianceRelation[] = [];
  let skip = relationPage.value * relationPageSize;
  for (let row = 0; row < alliances.value.length; row += 1) {
    const rowSize = alliances.value.length - row - 1;
    if (skip >= rowSize) { skip -= rowSize; continue; }
    for (let column = row + 1; column < alliances.value.length; column += 1) {
      if (skip > 0) { skip -= 1; continue; }
      if (result.length === relationPageSize) return result;
      const first = alliances.value[row]!;
      const second = alliances.value[column]!;
      result.push({
        key: diplomacyPairKey(first, second),
        first,
        second,
        state: effectiveRelationState(draft.value, first, second)
      });
    }
  }
  return result;
});
const backendDirty = computed(() => editor.selectedImportId
  ? workspace.summary?.dirtyImportIds.includes(editor.selectedImportId) ?? false
  : false
);
const relationEditingSupported = computed(() => selectedArtifact.value?.capabilities.some(
  (entry) => entry.capability === "scenario-diplomacy-edit" && entry.status === "supported"
) ?? false);
const allianceEditingSupported = computed(() => selectedArtifact.value?.capabilities.some(
  (entry) => entry.capability === "scenario-country-alliance-edit" && entry.status === "supported"
) ?? false);
const allianceCreation = ref<{ countryId: string; importId: string } | null>(null);
watch(() => editor.selectedImportId, () => { allianceCreation.value = null; });
async function confirmAllianceCreation(code: string, countryId: string): Promise<void> {
  const request = allianceCreation.value;
  if (!request || request.importId !== editor.selectedImportId) return;
  if (await moveCountryToAlliance(countryId, code)) allianceCreation.value = null;
}
const anyBusy = computed(() => Boolean(workspace.busyAction));
const scenarioLoading = computed(() => workspace.busyAction === "import-scenario-resource");
const localizedError = computed(() => {
  const message = workspace.diplomacyEditMessage || workspace.countryEditMessage;
  return message ? locale.localizeMessage(message) : "";
});

onMounted(() => document.addEventListener("pointerdown", onDocumentPointerDown));
onBeforeUnmount(() => {
  document.removeEventListener("pointerdown", onDocumentPointerDown);
  cancelScenarioMenuClose();
  cancelCountryPointerDrag();
});

useWorkspaceLeaveGuard({
  id: "diplomacy.rules-draft",
  moduleId: "diplomacy",
  label: "外交关系草稿",
  description: "外交关系尚未保存。",
  isBlocking: () => editor.dirtySessions.length > 0,
  saveWhileEditing: true,
  canSave: () => !anyBusy.value && !editor.conflict && issues.value.length === 0,
  save: applyDraft,
  discard: reloadAuthoritative
});

watch(
  [scenarioArtifacts, () => workspace.importedScenarioArtifact?.importId],
  ([available, activeImportId]) => {
    if (available.some((artifact) => artifact.importId === editor.selectedImportId)) return;
    const preferred = available.find((artifact) => artifact.importId === activeImportId) ?? available[0];
    void selectScenario(preferred?.importId ?? "");
  },
  { immediate: true }
);

watch(
  selectedArtifact,
  (artifact) => {
    if (!artifact?.scenario) return;
    requestedMode.value = artifact.scenario.mode;
    editor.syncAuthoritative(artifact.importId, artifact.scenario.diplomacy);
  },
  { immediate: true }
);

watch(
  () => scenario.value?.diplomacy,
  (rules, previous) => {
    if (!selectedArtifact.value || diplomacyFingerprint(rules) === diplomacyFingerprint(previous)) return;
    editor.syncAuthoritative(selectedArtifact.value.importId, rules);
  }
);

async function requestScenario(key: string): Promise<void> {
  if (!key || key === editor.selectedImportId) return;
  if (editor.localDirty) {
    if (editor.conflict || issues.value.length) return;
    void applyDraft();
  }
  const entry = scenarioCatalogEntries.value.find((candidate) => scenarioEntryId(candidate) === key);
  const mode = entry ? scenarioMode(entry) : null;
  if (mode) requestedMode.value = mode;
  void selectScenario(key);
}

function requestScenarioMode(mode: ScenarioMode): void {
  closeScenarioMenus();
  const first = scenarioCatalogEntries.value.find((entry) => scenarioMode(entry) === mode);
  if (!first) return;
  requestScenario(scenarioEntryId(first));
}

async function selectScenario(key: string): Promise<void> {
  if (key.startsWith("catalog:")) {
    interactionMessage.value = "";
    const loaded = await workspace.loadScenarioResource(key.slice("catalog:".length), true);
    if (!loaded) {
      interactionMessage.value = "剧本读取失败，请检查工作区错误信息后重试。";
      return;
    }
    const artifact = workspace.importedScenarioArtifact;
    if (artifact?.scenario) {
      editor.selectImport(artifact.importId);
      editor.syncAuthoritative(artifact.importId, artifact.scenario.diplomacy);
    }
    return;
  }
  const importId = key;
  editor.selectImport(importId);
  interactionMessage.value = "";
  if (!importId) return;
  workspace.activateImportedScenario(importId);
  const artifact = scenarioArtifacts.value.find((candidate) => candidate.importId === importId);
  if (artifact?.scenario) editor.syncAuthoritative(importId, artifact.scenario.diplomacy);
}

function discardAndSwitch(): void {
  const key = pendingImportId.value;
  pendingImportId.value = null;
  if (!key) return;
  const entry = scenarioCatalogEntries.value.find((candidate) => scenarioEntryId(candidate) === key);
  const mode = entry ? scenarioMode(entry) : null;
  if (mode) requestedMode.value = mode;
  void selectScenario(key);
}

function countryName(country: CanonicalScenarioCountry): string {
  return countryDisplayName(
    country,
    country.id,
    countryProfile(profileProject.value, country.id)?.displayName ?? ""
  );
}

function displayIdentity(source: ScenarioDisplaySource) {
  return scenarioDisplayIdentity(source, runtimeEntries.value, aliases.value);
}

function scenarioEntryId(source: ScenarioDisplaySource): string {
  return "importId" in source ? source.importId : `catalog:${source.resourceId}`;
}

function scenarioMode(source: ScenarioDisplaySource): ScenarioMode | null {
  return "mode" in source ? source.mode : source.scenario?.mode ?? null;
}

function scenarioModeLabel(mode: ScenarioMode): string {
  return mode === "battle" ? "战役" : "征服";
}

function scenarioCountrySummary(source: ScenarioDisplaySource): string {
  return "scenario" in source && source.scenario
    ? `${source.scenario.countries.length} 个国家`
    : "点击后读取剧本内容";
}

function normalizedPath(value: string): string {
  return value.replace(/\\/gu, "/").replace(/\/+$/gu, "").toLocaleLowerCase();
}

function openScenarioMenuOnHover(kind: ScenarioMenuKind, available = true): void {
  if (!available) return;
  cancelScenarioMenuClose();
  openScenarioMenu.value = kind;
}

function toggleScenarioMenu(kind: ScenarioMenuKind, available = true): void {
  if (!available) return;
  cancelScenarioMenuClose();
  openScenarioMenu.value = kind;
}

function scheduleScenarioMenuClose(): void {
  cancelScenarioMenuClose();
  scenarioMenuCloseTimer = setTimeout(closeScenarioMenus, 140);
}

function cancelScenarioMenuClose(): void {
  if (!scenarioMenuCloseTimer) return;
  clearTimeout(scenarioMenuCloseTimer);
  scenarioMenuCloseTimer = null;
}

function closeScenarioMenus(): void {
  cancelScenarioMenuClose();
  openScenarioMenu.value = null;
}

function onDocumentPointerDown(event: PointerEvent): void {
  if (!scenarioSelectorRef.value?.contains(event.target as Node)) closeScenarioMenus();
}

function selectScenarioFromMenu(key: string): void {
  closeScenarioMenus();
  requestScenario(key);
}

function allianceLabel(code: string): string {
  return allianceDisplayLabel(code);
}

function allianceColor(code: string): string {
  if (code === "n") return "#8b9096";
  return `#${scenarioArmyBaseHex({ alliance: code }).toString(16).padStart(6, "0")}`;
}

function relationLabel(state: DiplomacyCellState): string {
  if (state === "war") return "战争";
  if (state === "peace") return "和平";
  if (state === "alliance") return "盟友";
  return "未设定";
}

function beginCountryPointerDrag(
  country: CanonicalScenarioCountry,
  sourceAlliance: string,
  event: PointerEvent
): void {
  if (event.button !== 0 || !event.isPrimary) return;
  if (anyBusy.value || !allianceEditingSupported.value) {
    interactionMessage.value = allianceEditingSupported.value
      ? "当前正在处理其它操作，请稍后再拖动国家。"
      : "当前剧本不支持调整国家阵营。";
    return;
  }

  event.preventDefault();
  const captureElement = event.currentTarget as HTMLElement;
  try {
    captureElement.setPointerCapture(event.pointerId);
  } catch {
    interactionMessage.value = "无法开始拖动，请释放鼠标后重试。";
    return;
  }

  countryPointerDrag.value = {
    pointerId: event.pointerId,
    countryId: country.id,
    countryLabel: countryName(country),
    sourceAlliance,
    captureElement,
    originX: event.clientX,
    originY: event.clientY,
    clientX: event.clientX,
    clientY: event.clientY,
    active: false
  };
}

function moveCountryPointerDrag(event: PointerEvent): void {
  const drag = countryPointerDrag.value;
  if (!drag || drag.pointerId !== event.pointerId) return;

  const active = drag.active
    || Math.hypot(event.clientX - drag.originX, event.clientY - drag.originY) >= 6;
  if (!active) return;

  event.preventDefault();
  const targetAlliance = allianceAtPoint(event.clientX, event.clientY);
  countryPointerDrag.value = {
    ...drag,
    clientX: event.clientX,
    clientY: event.clientY,
    active
  };
  draggedCountryId.value = drag.countryId;
  dragTargetAlliance.value = targetAlliance === drag.sourceAlliance ? "" : targetAlliance;
  document.documentElement.classList.add("is-dragging-diplomacy-country");
}

async function finishCountryPointerDrag(event: PointerEvent): Promise<void> {
  const drag = countryPointerDrag.value;
  if (!drag || drag.pointerId !== event.pointerId) return;

  const targetAlliance = drag.active
    ? allianceAtPoint(event.clientX, event.clientY)
    : "";
  releaseCountryPointerDrag(drag);
  if (!drag.active) return;
  if (!targetAlliance || targetAlliance === drag.sourceAlliance) {
    interactionMessage.value = targetAlliance
      ? `${drag.countryLabel} 已在${allianceLabel(drag.sourceAlliance)}。`
      : `未移动 ${drag.countryLabel}：请在目标阵营内释放。`;
    return;
  }
  if (targetAlliance === "@new") {
    allianceCreation.value = { countryId: drag.countryId, importId: editor.selectedImportId };
    return;
  }
  await moveCountryToAlliance(drag.countryId, targetAlliance);
}

function cancelCountryPointerDrag(event?: PointerEvent): void {
  const drag = countryPointerDrag.value;
  if (!drag || (event && drag.pointerId !== event.pointerId)) return;
  const wasActive = drag.active;
  releaseCountryPointerDrag(drag);
  if (wasActive) interactionMessage.value = `已取消移动 ${drag.countryLabel}。`;
}

function releaseCountryPointerDrag(drag: CountryPointerDrag): void {
  try {
    if (drag.captureElement.hasPointerCapture(drag.pointerId)) {
      drag.captureElement.releasePointerCapture(drag.pointerId);
    }
  } catch {
    
  }
  countryPointerDrag.value = null;
  draggedCountryId.value = "";
  dragTargetAlliance.value = "";
  document.documentElement.classList.remove("is-dragging-diplomacy-country");
}

function allianceAtPoint(clientX: number, clientY: number): string {
  const element = document.elementFromPoint(clientX, clientY);
  const zone = element?.closest<HTMLElement>(
    ".diplomacy-alliance-zone[data-alliance], .diplomacy-new-alliance-zone[data-alliance]"
  );
  return zone?.dataset.alliance ?? "";
}

async function moveCountryToAlliance(countryId: string, targetAlliance: string): Promise<boolean> {
  if (!countryId || anyBusy.value || !allianceEditingSupported.value) return false;
  const country = scenario.value?.countries.find((candidate) => candidate.id === countryId);
  if (!country) return false;
  if (normalizeDiplomacyAlliance(country.alliance) === targetAlliance) {
    interactionMessage.value = `${countryName(country)} 已在${allianceLabel(targetAlliance)}。`;
    return false;
  }
  const changed = await workspace.setScenarioCountriesAlliance(
    [countryId],
    targetAlliance,
    editor.selectedImportId
  );
  if (changed) {
    interactionMessage.value = `${countryName(country)} 已移动到${allianceLabel(targetAlliance)}。`;
  } else if (!localizedError.value) {
    interactionMessage.value = `${countryName(country)} 移动失败，请重试。`;
  }
  return changed;
}

async function mutateRules(mutate: () => void): Promise<boolean> {
  if (anyBusy.value || !relationEditingSupported.value) return false;
  mutate();
  return applyDraft();
}

async function setAllianceRelation(first: string, second: string, event: Event): Promise<void> {
  if (!relationEditingSupported.value) return;
  const requested = (event.target as HTMLSelectElement).value;
  const state = relationOptions.find((option) => option.value === requested)?.value;
  if (!state || (draft.value.enabled && relationState(draft.value, first, second) === state)) return;
  const changed = await mutateRules(() => {
    editor.updateDraft({ configured: true, enabled: true });
    editor.updateRelation(first, second, state);
  });
  if (changed) {
    interactionMessage.value = `${allianceLabel(first)} 与 ${allianceLabel(second)} 已设为${relationLabel(state)}。`;
  }
}

async function setEnabled(event: Event): Promise<void> {
  const enabled = (event.target as HTMLInputElement).checked;
  await mutateRules(() => editor.updateDraft({ configured: true, enabled }));
}

async function setAlliedAttack(event: Event): Promise<void> {
  const allowAlliedAttack = (event.target as HTMLInputElement).checked;
  await mutateRules(() => editor.updateDraft({ allowAlliedAttack }));
}

async function setBetrayalPolicy(policy: DiplomacyBetrayalPolicy): Promise<void> {
  await mutateRules(() => editor.updateDraft({ betrayalPolicy: policy }));
}

async function setAlliedOccupation(event: Event): Promise<void> {
  const allowAlliedOccupation = (event.target as HTMLInputElement).checked;
  await mutateRules(() => editor.updateDraft({ allowAlliedOccupation }));
}

async function setAlliedOccupationPolicy(policy: DiplomacyBetrayalPolicy): Promise<void> {
  await mutateRules(() => editor.updateDraft({ alliedOccupationPolicy: policy }));
}

const diplomacyWrites = new Map<string, { fingerprint: string; promise: Promise<boolean> }>();
function applyDraft(): Promise<boolean> {
  if (anyBusy.value) return Promise.resolve(false);
  for (const [importId, session] of editor.dirtySessions) {
    const artifact = scenarioArtifacts.value.find(candidate => candidate.importId === importId);
    if (session.conflict || !artifact?.scenario || !artifact.capabilities.some(
      entry => entry.capability === "scenario-diplomacy-edit" && entry.status === "supported")) continue;
    const rules = serializeDiplomacyDraft(session.draft);
    const fingerprint = diplomacyFingerprint(rules);
    if (diplomacyWrites.get(importId)?.fingerprint === fingerprint) continue;
    const epoch = workspace.displayHistoryEpoch;
    const write = { fingerprint, promise: Promise.resolve(false) };
    write.promise = workspace.replaceScenarioDiplomacy(rules, importId).then(success => {
      if (!success && diplomacyWrites.get(importId) === write && epoch === workspace.displayHistoryEpoch) {
        const current = scenarioArtifacts.value.find(candidate => candidate.importId === importId);
        editor.retainFailedDraft(importId, session.draft, current?.scenario?.diplomacy);
      }
      return success;
    }).finally(() => {
      if (diplomacyWrites.get(importId) === write) diplomacyWrites.delete(importId);
    });
    diplomacyWrites.set(importId, write);
  }
  return Promise.all([...diplomacyWrites.values()].map(write => write.promise)).then(results => results.every(Boolean));
}

function reloadAuthoritative(): void {
  editor.reloadAuthoritative();
  interactionMessage.value = "已恢复为当前剧本中的外交关系。";
}
</script>

<template>
  <section class="diplomacy-workspace diplomacy-visual-workspace" :aria-busy="scenarioLoading">
    <header class="diplomacy-header diplomacy-visual-header">
      <div class="diplomacy-heading">
        <span class="eyebrow">地缘沙盘</span>
        <div>
          <h1>外交与阵营</h1>
          <p>{{ scenario ? `${scenario.countries.length} 个国家 · ${alliances.length} 个阵营` : "选择一个剧本开始" }}</p>
        </div>
      </div>
      <div v-if="scenarioLoading" class="diplomacy-sync-state" role="status" aria-live="polite">
        <RefreshCw :size="16" class="is-spinning" aria-hidden="true" />
        正在载入剧本
      </div>
    </header>

    <nav
      ref="scenarioSelectorRef"
      class="diplomacy-scenario-chain"
      aria-label="剧本链式选择"
      @pointerleave="scheduleScenarioMenuClose"
    >
      <div
        class="diplomacy-scenario-segment"
        @pointerenter="openScenarioMenuOnHover('mode', scenarioCatalogEntries.length > 0)"
      >
        <button
          type="button"
          aria-haspopup="menu"
          :aria-expanded="openScenarioMenu === 'mode'"
          :disabled="anyBusy || !scenarioCatalogEntries.length"
          @click="toggleScenarioMenu('mode', scenarioCatalogEntries.length > 0)"
        >
          <BookOpenText v-if="requestedMode === 'battle'" :size="16" aria-hidden="true" />
          <Swords v-else :size="16" aria-hidden="true" />
          <span><small>类型</small><strong>{{ scenarioModeLabel(requestedMode) }}</strong></span>
          <ChevronDown :size="15" aria-hidden="true" />
        </button>
        <div v-if="openScenarioMenu === 'mode'" class="diplomacy-scenario-menu" role="menu">
          <button
            v-for="mode in (['battle', 'conquest'] as const)"
            :key="mode"
            type="button"
            role="menuitemradio"
            :aria-checked="requestedMode === mode"
            :disabled="!scenarioCatalogEntries.some((entry) => scenarioMode(entry) === mode)"
            @click="requestScenarioMode(mode)"
          >
            <BookOpenText v-if="mode === 'battle'" :size="16" aria-hidden="true" />
            <Swords v-else :size="16" aria-hidden="true" />
            <span><strong>{{ scenarioModeLabel(mode) }}</strong></span>
          </button>
        </div>
      </div>

      <div
        class="diplomacy-scenario-segment diplomacy-scenario-segment--scenario"
        @pointerenter="openScenarioMenuOnHover('scenario', modeScenarioEntries.length > 0)"
      >
        <button
          type="button"
          aria-haspopup="menu"
          :aria-expanded="openScenarioMenu === 'scenario'"
          :disabled="anyBusy || !modeScenarioEntries.length"
          @click="toggleScenarioMenu('scenario', modeScenarioEntries.length > 0)"
        >
          <ScenarioThumbnail
            v-if="selectedArtifact && activeScenarioIdentity && scenario?.mode === requestedMode"
            :request="activeScenarioIdentity.thumbnailRequest"
            :revision="workspace.summary?.revision"
            :alt="`${activeScenarioIdentity.displayName} 剧本缩略图`"
            eager
          />
          <BookOpenText v-else :size="16" aria-hidden="true" />
          <span>
            <small>剧本</small>
            <strong>{{ scenario?.mode === requestedMode ? activeScenarioIdentity?.displayName : "请选择剧本" }}</strong>
          </span>
          <ChevronDown :size="15" aria-hidden="true" />
        </button>
        <div v-if="openScenarioMenu === 'scenario'" class="diplomacy-scenario-menu diplomacy-scenario-menu--scenario" role="menu">
          <button
            v-for="entry in modeScenarioEntries"
            :key="scenarioEntryId(entry)"
            type="button"
            role="menuitemradio"
            :aria-checked="scenarioEntryId(entry) === editor.selectedImportId"
            @click="selectScenarioFromMenu(scenarioEntryId(entry))"
          >
            <ScenarioThumbnail
              :request="displayIdentity(entry).thumbnailRequest"
              :revision="workspace.summary?.revision"
              :alt="`${displayIdentity(entry).displayName} 剧本缩略图`"
            />
            <span>
              <strong>{{ displayIdentity(entry).displayName }}</strong>
              <small>{{ displayIdentity(entry).xmlFileName }} · {{ scenarioCountrySummary(entry) }}</small>
            </span>
          </button>
        </div>
      </div>

      <details
        v-if="scenario"
        ref="rulesMenuRef"
        class="diplomacy-rule-menu"
        @toggle="rulesMenuOpen = ($event.target as HTMLDetailsElement).open"
        @pointerenter="closeScenarioMenus"
      >
        <summary><Settings2 :size="17" aria-hidden="true" /><span>交战规则</span></summary>
        <div :style="rulesMenuStyle">
          <label><input type="checkbox" role="switch" :checked="draft.enabled" :disabled="anyBusy" @change="setEnabled" />启用外交关系</label>
          <label><input type="checkbox" role="switch" :checked="draft.allowAlliedAttack" :disabled="anyBusy || !draft.enabled" @change="setAlliedAttack" />允许攻击盟友</label>
          <fieldset :disabled="anyBusy || !draft.enabled || !draft.allowAlliedAttack">
            <legend>攻击盟友后</legend>
            <label><input type="radio" name="betrayal" :checked="draft.betrayalPolicy === 'war'" @change="setBetrayalPolicy('war')" />转为战争</label>
            <label><input type="radio" name="betrayal" :checked="draft.betrayalPolicy === 'none'" @change="setBetrayalPolicy('none')" />保持现状</label>
          </fieldset>
          <label><input type="checkbox" role="switch" :checked="draft.allowAlliedOccupation" :disabled="anyBusy || !draft.enabled" @change="setAlliedOccupation" />允许占领盟友地块</label>
          <p>玩家默认可占领盟友空地；开启此项后，跨阵营占领会应用下方的关系变化设置。有友军驻守的地块仍不能占领。</p>
          <fieldset :disabled="anyBusy || !draft.enabled || !draft.allowAlliedOccupation">
            <legend>占领盟友地块后</legend>
            <label><input type="radio" name="allied-occupation" :checked="draft.alliedOccupationPolicy === 'war'" @change="setAlliedOccupationPolicy('war')" />转为战争</label>
            <label><input type="radio" name="allied-occupation" :checked="draft.alliedOccupationPolicy === 'none'" @change="setAlliedOccupationPolicy('none')" />保持现状</label>
          </fieldset>
        </div>
      </details>
    </nav>

    <div v-if="!scenario" class="diplomacy-empty" role="status">
      <Handshake :size="30" aria-hidden="true" />
      <strong>{{ scenarioCatalogEntries.length ? "请选择剧本" : "没有可用剧本" }}</strong>
      <span>{{ scenarioCatalogEntries.length ? "只会读取当前选择的剧本内容。" : "导入剧本后即可在沙盘中编辑阵营与关系。" }}</span>
    </div>

    <template v-else>
      <div v-if="editor.conflict || localizedError || issues.length" class="diplomacy-alert diplomacy-alert--danger" role="alert">
        <ShieldAlert :size="19" aria-hidden="true" />
        <span>{{ localizedError || (editor.conflict ? "外交数据已在别处改变，请重新载入。" : "当前关系存在无法保存的冲突。") }}</span>
        <button v-if="editor.conflict" class="button button--quiet" type="button" @click="reloadAuthoritative">
          <RefreshCw :size="17" aria-hidden="true" />重新载入
        </button>
      </div>

      <main class="diplomacy-sandbox" aria-label="可拖拽外交关系沙盘">
        <section class="diplomacy-relation-network" aria-label="阵营关系连线">
          <article
            v-for="relation in allianceRelations"
            :key="relation.key"
            class="diplomacy-relation-link"
            :data-state="relation.state"
          >
            <span class="diplomacy-relation-endpoint">
              <i class="diplomacy-alliance-swatch" :style="{ background: allianceColor(relation.first) }" aria-hidden="true" />
              <span><strong>{{ relation.first.toUpperCase() }}</strong><small>{{ allianceLabel(relation.first) }}</small></span>
            </span>
            <span class="diplomacy-relation-line">
              <label class="diplomacy-relation-select">
                <span class="visually-hidden">{{ allianceLabel(relation.first) }} 与 {{ allianceLabel(relation.second) }}的关系</span>
                <select
                  :value="relation.state"
                  :disabled="anyBusy || !relationEditingSupported"
                  :aria-label="`${allianceLabel(relation.first)} 与 ${allianceLabel(relation.second)}的关系`"
                  @change="setAllianceRelation(relation.first, relation.second, $event)"
                >
                  <option v-for="option in relationOptions" :key="option.value" :value="option.value">{{ option.label }}</option>
                </select>
                <ChevronDown class="diplomacy-relation-select-chevron" :size="14" aria-hidden="true" />
              </label>
            </span>
            <span class="diplomacy-relation-endpoint">
              <i class="diplomacy-alliance-swatch" :style="{ background: allianceColor(relation.second) }" aria-hidden="true" />
              <span><strong>{{ relation.second.toUpperCase() }}</strong><small>{{ allianceLabel(relation.second) }}</small></span>
            </span>
          </article>
          <p v-if="!allianceRelations.length" class="diplomacy-relation-empty">至少需要两个阵营才能建立关系。</p>
          <nav v-if="relationPageCount > 1" class="diplomacy-relation-pager" aria-label="外交关系分页">
            <button class="icon-button" type="button" :disabled="relationPage === 0" title="上一页" aria-label="上一页" @click="relationPage--"><ChevronLeft :size="18" /></button>
            <span>{{ relationPage + 1 }} / {{ relationPageCount }}</span>
            <button class="icon-button" type="button" :disabled="relationPage + 1 >= relationPageCount" title="下一页" aria-label="下一页" @click="relationPage++"><ChevronRight :size="18" /></button>
          </nav>
        </section>

        <div
          class="diplomacy-alliance-grid"
          :class="{ 'is-dragging': countryPointerDrag?.active }"
        >
          <section
            v-for="group in allianceGroups"
            :key="group.code"
            class="diplomacy-alliance-zone"
            :class="{
              'is-neutral': group.code === 'n',
              'is-drop-target': dragTargetAlliance === group.code,
              'is-drop-available': countryPointerDrag?.active
                && countryPointerDrag.sourceAlliance !== group.code
            }"
            :data-alliance="group.code"
            :style="{ '--diplomacy-alliance-color': allianceColor(group.code) }"
          >
            <header>
              <span><i class="diplomacy-alliance-swatch" aria-hidden="true" /><Shield :size="17" aria-hidden="true" />{{ allianceLabel(group.code) }}</span>
              <small>{{ group.countries.length }}</small>
            </header>
            <div class="diplomacy-country-nodes">
              <article
                v-for="country in group.countries"
                :key="country.id"
                class="diplomacy-country-node"
                :class="{
                  'is-dragging': draggedCountryId === country.id,
                  'can-drag': allianceEditingSupported && !anyBusy
                }"
                :data-country="country.id"
                :aria-label="`${countryName(country)}，${allianceLabel(group.code)}`"
                :title="countryName(country)"
                @pointerdown="beginCountryPointerDrag(country, group.code, $event)"
                @pointermove="moveCountryPointerDrag"
                @pointerup="finishCountryPointerDrag"
                @pointercancel="cancelCountryPointerDrag"
              >
                <CountryFlagThumbnail :country-id="country.id" :interactive="false" />
                <span><strong>{{ countryName(country) }}</strong><small>{{ country.id }}</small></span>
              </article>
            </div>
          </section>

          <button
            v-if="allianceEditingSupported"
            class="diplomacy-new-alliance-zone"
            :class="{
              'is-drop-target': dragTargetAlliance === '@new',
              'is-drop-available': countryPointerDrag?.active
            }"
            type="button"
            data-alliance="@new"
            :disabled="anyBusy || !scenario?.countries.length"
            @click="scenario?.countries[0] && (allianceCreation = { countryId: scenario.countries[0].id, importId: editor.selectedImportId })"
          >
            <Shield :size="20" aria-hidden="true" />新增阵营
          </button>
        </div>
      </main>

      <footer class="diplomacy-visual-footer">
        <span role="status" aria-live="polite">{{ interactionMessage || "当前剧本外交关系已载入。" }}</span>
        <button class="button button--quiet" type="button" @click="shell.activateModule('countries')">打开国家资料</button>
      </footer>
    </template>

    <Teleport to="body">
      <div
        v-if="countryPointerDrag?.active"
        class="diplomacy-country-drag-preview"
        :style="{
          left: `${countryPointerDrag.clientX}px`,
          top: `${countryPointerDrag.clientY}px`
        }"
        aria-hidden="true"
      >
        <CountryFlagThumbnail :country-id="countryPointerDrag.countryId" :interactive="false" />
        <span>
          <strong>{{ countryPointerDrag.countryLabel }}</strong>
          <small>{{ countryPointerDrag.countryId }}</small>
        </span>
      </div>
    </Teleport>

    <DiscardChangesDialog
      v-if="pendingImportId"
      title="切换剧本？"
      description="当前外交关系尚未保存。"
      keep-label="继续编辑"
      discard-label="放弃并切换"
      @keep="pendingImportId = null"
      @discard="discardAndSwitch"
    />
    <ScenarioAllianceCreateDialog
      v-if="allianceCreation && scenario"
      :scenario="scenario"
      :country-id="allianceCreation.countryId"
      allow-country-selection
      :disabled="anyBusy"
      @close="allianceCreation = null"
      @confirm="confirmAllianceCreation"
    />
  </section>
</template>
