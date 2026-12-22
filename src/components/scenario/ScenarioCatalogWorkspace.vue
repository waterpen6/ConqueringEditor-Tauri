<script setup lang="ts">
import {
  ArrowDown,
  ArrowUp,
  ChevronDown,
  ChevronRight,
  CircleDollarSign,
  CloudFog,
  EllipsisVertical,
  Factory,
  FileCode2,
  GripVertical,
  Image as ImageIcon,
  ImagePlus,
  LoaderCircle,
  Map as MapIcon,
  PencilLine,
  Music2,
  RotateCcw,
  Search,
  SlidersHorizontal,
  Target,
  Trash2,
  Volume2,
  X
} from "@lucide/vue";
import { computed, nextTick, onBeforeUnmount, onDeactivated, onMounted, ref, watch, type CSSProperties } from "vue";
import { useCampaignSeriesAliases } from "../../composables/use-campaign-series-aliases";
import { useScenarioDisplayAliases } from "../../composables/use-scenario-display-aliases";
import {
  campaignSeriesDisplayName,
  isCampaignSeries
} from "../../features/campaign-series/model";
import {
  fogOfWarForScenario,
  withFogOfWarOverride
} from "../../features/fog-of-war/model";
import {
  scenarioDisplayIdentity,
  type ScenarioDisplaySource
} from "../../features/scenario-display/model";
import { effectiveVictoryGroups, victoryGroupSummary } from '../../features/gameplay/victory-display';
import { selectAssetSource } from "../../services/asset-source-picker";
import { selectBattleMusicFile } from "../../services/native-dialog";
import { useLocaleStore } from "../../stores/locale";
import { useShellStore } from "../../stores/shell";
import { useWorkspaceStore } from "../../stores/workspace";
import type {
  CampaignCardAtlasImagePreviewPayload,
  BattleMusicAudioPreviewPayload,
  BattleEntryTitleLocale,
  CanonicalBattlePresentation,
  CanonicalFogOfWarOverride,
  CanonicalScenarioGlobalRules,
  CampaignCardSeries,
  ImportPreview,
  ScenarioMode
} from "../../types/contracts";
import CampaignGlobalRulesBar from "../campaign/CampaignGlobalRulesBar.vue";
import ManagedImageThumbnail from "../common/ManagedImageThumbnail.vue";
import ManagedAudioPreviewSource from "../common/ManagedAudioPreviewSource.vue";
import ScenarioThumbnail from "../common/ScenarioThumbnail.vue";
import ConfirmDialog from "../ui/ConfirmDialog.vue";
import ConquestButtonVisualPanel from "./ConquestButtonVisualPanel.vue";
import ScenarioRenameDialog from "./ScenarioRenameDialog.vue";
import ScenarioFogOfWarDialog from "./ScenarioFogOfWarDialog.vue";
import ScenarioRuleHost from "./ScenarioRuleHost.vue";
import ScenarioLlmRuleDialog from "./ScenarioLlmRuleDialog.vue";
import ScenarioWorkspaceActionHost from "./ScenarioWorkspaceActionHost.vue";
import CountrySelectInterfacePanel from "../interface/CountrySelectInterfacePanel.vue";
import CountrySelectContentEditor from "../interface/CountrySelectContentEditor.vue";
import CampaignVictoryConditionsDialog from "../campaign/CampaignVictoryConditionsDialog.vue";
import ScenarioVictoryDialog from '../gameplay/ScenarioVictoryDialog.vue';
import ResourceManagerDialog from '../gameplay/ResourceManagerDialog.vue';

interface OptimisticScenarioRuleState {
  worldWrap?: boolean;
  standaloneMaintenance?: boolean;
  moneyEnabled?: boolean;
  moneyRate?: number;
  industryEnabled?: boolean;
  industryRate?: number;
}

const props = withDefaults(defineProps<{
  mode: ScenarioMode;
  streamlined?: boolean;
}>(), {
  streamlined: false
});
const workspace = useWorkspaceStore();
const shell = useShellStore();
const locale = useLocaleStore();
const search = ref("");
const renameTarget = ref<ScenarioDisplaySource | null>(null);
const deleteTarget = ref<ScenarioDisplaySource | null>(null);
const deleting = ref(false);
const contextMenu = ref<{
  artifact: ScenarioDisplaySource;
  x: number;
  y: number;
} | null>(null);
const ruleSection = ref<HTMLElement | null>(null);
const loadingEntryId = ref("");
const replacingEntryId = ref("");
const replacingTitleEntryId = ref("");
const replacingBackgroundEntryId = ref("");
const selectedEntryId = ref("");
const draggedEntryId = ref("");
const dropTargetEntryId = ref("");
const dropTargetAfter = ref(false);
const reorderPointer = ref<{
  pointerId: number;
  sourceEntryId: string;
  sourceLabel: string;
  startX: number;
  startY: number;
  x: number;
  y: number;
  width: number;
  active: boolean;
} | null>(null);
const pendingRuleEntryIds = ref<ReadonlySet<string>>(new Set());
const optimisticRuleStates = ref<Record<string, OptimisticScenarioRuleState>>({});
const previewingBgmEntryId = ref("");
const replacingBgmEntryId = ref("");
const bgmTarget = ref<ScenarioDisplaySource | null>(null);
const bgmDialog = ref<HTMLDialogElement | null>(null);
const fogTarget = ref<ScenarioDisplaySource | null>(null);
const pendingFogEntryIds = ref<ReadonlySet<string>>(new Set());
const optimisticFog = ref<Record<string, CanonicalFogOfWarOverride>>({});
const thumbnailError = ref("");
const backgroundTarget = ref<ScenarioDisplaySource | null>(null);
const backgroundDialog = ref<HTMLDialogElement | null>(null);
const countryContentEditor = ref<InstanceType<typeof CountrySelectContentEditor> | null>(null);
const countrySelectTarget = ref<ScenarioDisplaySource | null>(null);
const countrySelectDialog = ref<HTMLDialogElement | null>(null);
const countrySelectPanel = ref<InstanceType<typeof CountrySelectInterfacePanel> | null>(null);
const countrySelectLoadPending = ref(false);
const countrySelectLoading = ref(false);
const countrySelectError = ref("");
const victoryTarget = ref<ScenarioDisplaySource | null>(null);
const llmTarget = ref<ScenarioDisplaySource | null>(null);
const dialogRuleId = ref<'llm' | 'spectator'>('llm');
let llmOpenRequest = 0;
const resourceManagerOpen = ref(false);
const collapsedSeriesIds = ref<ReadonlySet<string>>(new Set());
const seriesContextMenu = ref<{
  series: CampaignCardSeries;
  x: number;
  y: number;
} | null>(null);
const renameSeries = ref<CampaignCardSeries | null>(null);
const imagePreviewRevision = ref<number>();
const audioPreviewRevision = ref<number>();
const DEFAULT_SCENARIO_COLUMN_WIDTHS = Object.freeze([42, 184, 210, 112, 230, 520]);
const LEGACY_SCENARIO_COLUMN_WIDTHS = Object.freeze([42, 184, 210, 112, 230, 640]);
const scenarioColumnWidths = ref<number[]>([...DEFAULT_SCENARIO_COLUMN_WIDTHS]);
const columnResizeState = ref<{
  index: number;
  pointerId: number;
  startX: number;
  startWidth: number;
} | null>(null);
const scenarioColumns = Object.freeze([
  { id: "order", label: "排序", min: 38, max: 110 },
  { id: "visual", label: "剧本缩略图", min: 130, max: 420 },
  { id: "scenario", label: "剧本", min: 150, max: 520 },
  { id: "metrics", label: "概况", min: 96, max: 280 },
  { id: "bgm", label: "专属 BGM", min: 170, max: 520 },
  { id: "rules", label: "剧本规则", min: 520, max: 1_120 }
] as const);
const scenarioColumnStyle = computed<CSSProperties>(() => {
  const widths = scenarioColumnWidths.value;
  return {
    "--scenario-order-width": `${widths[0]}px`,
    "--scenario-visual-width": `${widths[1]}px`,
    "--scenario-copy-width": `${widths[2]}px`,
    "--scenario-metrics-width": `${widths[3]}px`,
    "--scenario-bgm-width": `${widths[4]}px`,
    "--scenario-rules-width": `${widths[5]}px`,
    "--scenario-table-width": `${widths.reduce((total, width) => total + width, 0)}px`
  } as CSSProperties;
});
const configurableRuleIds = computed(() => props.streamlined
  ? ["world-wrap", "maintenance", "spectator", "llm"] as const
  : ["world-wrap", "maintenance", "tax", "spectator", "llm"] as const
);
const { aliases, setAlias } = useScenarioDisplayAliases(() => workspace.summary?.rootPath);
const {
  aliases: campaignSeriesAliases,
  setAlias: setCampaignSeriesAlias
} = useCampaignSeriesAliases(() => workspace.summary?.rootPath);
const runtimeEntries = computed(() => workspace.scenarioRuntimeIdentity?.entries ?? []);
const ruleHostModuleId = computed(() => props.mode === "battle" ? "campaign" : "conquest");
const allScenarios = computed<ScenarioDisplaySource[]>(() => {
  const imported = workspace.importedScenarioArtifacts.filter(
    (artifact): artifact is ImportPreview & { scenario: NonNullable<ImportPreview["scenario"]> } =>
      artifact.scenario?.mode === props.mode
  );
  const importedByPath = new Map(
    imported.map((artifact) => [normalizedPath(artifact.artifactPath), artifact] as const)
  );
  const entries: ScenarioDisplaySource[] = workspace.scenarioResources
    .filter((resource) => resource.mode === props.mode)
    .map((resource) => importedByPath.get(normalizedPath(resource.artifactPath)) ?? resource);
  for (const artifact of imported) {
    if (entries.some((entry) => normalizedPath(entry.artifactPath) === normalizedPath(artifact.artifactPath))) {
      continue;
    }
    entries.push(artifact);
  }
  return entries;
});
const scenarios = computed(() => {
  const query = search.value.trim().toLocaleLowerCase();
  return allScenarios.value.filter((artifact) => {
    if (!query) return true;
    const identity = displayIdentity(artifact);
    const sourceId = "importId" in artifact
      ? artifact.scenario?.id ?? artifact.importId
      : artifact.resourceId;
    return `${identity.displayName} ${identity.xmlFileName} ${sourceId}`
      .toLocaleLowerCase()
      .includes(query);
  });
});
const scenarioGroups = computed(() => {
  if (props.mode !== "battle") {
    return [{
      id: "conquest",
      label: "征服剧本",
      entries: [...scenarios.value].sort((left, right) =>
        conquestDisplayOrder(left) - conquestDisplayOrder(right)
        || displayIdentity(left).xmlFileName.localeCompare(displayIdentity(right).xmlFileName, locale.locale)
      )
    }];
  }
  const grouped = new Map<string, ScenarioDisplaySource[]>();
  for (const artifact of scenarios.value) {
    const series = battleIdentity(artifact)?.series ?? "other";
    const entries = grouped.get(series) ?? [];
    entries.push(artifact);
    grouped.set(series, entries);
  }
  const seriesOrder = new Map(["axis", "allies", "wto", "nato"].map((id, index) => [id, index]));
  return [...grouped.entries()]
    .sort(([left], [right]) =>
      (seriesOrder.get(left) ?? 99) - (seriesOrder.get(right) ?? 99)
      || left.localeCompare(right, locale.locale)
    )
    .map(([id, entries]) => ({
      id,
      label: id === "other"
        ? "其它"
        : campaignSeriesDisplayName(id, campaignSeriesAliases.value, id.toLocaleUpperCase()),
      entries: [...entries].sort((left, right) =>
        battleDisplayOrder(left) - battleDisplayOrder(right)
        || displayIdentity(left).xmlFileName.localeCompare(displayIdentity(right).xmlFileName, locale.locale)
      )
    }));
});
const activeRuleArtifact = computed(() => {
  const artifact = workspace.importedScenarioArtifacts.find(
    (candidate) => scenarioEntryId(candidate) === selectedEntryId.value
  );
  if (!artifact?.scenario || artifact.scenario.mode !== props.mode) return null;
  return artifact as ImportPreview & { scenario: NonNullable<ImportPreview["scenario"]> };
});
const victoryBattle = computed(() =>
  victoryTarget.value ? battlePresentation(victoryTarget.value) : null
);
const victoryScenarioArtifact = computed(() =>
  victoryTarget.value ? loadedArtifact(victoryTarget.value) : null
);
const llmScenarioArtifact = computed(() =>
  llmTarget.value ? loadedArtifact(llmTarget.value) : null
);
function closeLlmRules(): void {
  llmOpenRequest++;
  llmTarget.value = null;
}
watch(() => workspace.projectSessionGeneration, closeLlmRules);
onDeactivated(closeLlmRules);
const fallbackGlobalRules: CanonicalScenarioGlobalRules = Object.freeze({
  worldWrap: false,
  maintenanceMoneyEnabled: false,
  maintenanceMoneyRate: 10,
  maintenanceIndustryEnabled: false,
  maintenanceIndustryRate: 10
});
const globalRules = computed(() => props.mode === "battle"
  ? workspace.battlePresentation?.globalRules ?? fallbackGlobalRules
  : workspace.conquestList?.globalRules ?? fallbackGlobalRules
);

onMounted(() => {
  document.addEventListener("pointerdown", closeContextMenu);
  document.addEventListener("keydown", onDocumentKeydown);
  restoreScenarioColumnWidths();
  if (props.streamlined && !workspace.busyAction && !workspace.backgroundOperationActive) {
    void workspace.loadScenarioModeResources(props.mode);
  }
});

watch(
  [
    () => workspace.summary?.rootPath,
    () => workspace.battleEntryAtlases,
    () => workspace.campaignCardAtlases
  ],
  () => {
    imagePreviewRevision.value = workspace.summary?.revision;
  },
  { immediate: true, flush: "post" }
);

watch(
  [() => workspace.summary?.rootPath, () => workspace.battleMusic],
  () => {
    audioPreviewRevision.value = workspace.summary?.revision;
  },
  { immediate: true, flush: "post" }
);

watch(allScenarios, (entries) => {
  if (entries.some((entry) => scenarioEntryId(entry) === selectedEntryId.value)) return;
  selectedEntryId.value = entries[0] ? scenarioEntryId(entries[0]) : "";
}, { immediate: true });

onBeforeUnmount(() => {
  document.removeEventListener("pointerdown", closeContextMenu);
  document.removeEventListener("keydown", onDocumentKeydown);
  stopColumnResize();
  cancelScenarioReorder();
});

function scenarioColumnStorageKey(): string {
  return `scenario-catalog-column-widths:${props.mode}`;
}

function restoreScenarioColumnWidths(): void {
  try {
    const stored = window.localStorage.getItem(scenarioColumnStorageKey());
    const parsed: unknown = stored ? JSON.parse(stored) : null;
    if (!Array.isArray(parsed) || parsed.length !== scenarioColumns.length) return;
    if (parsed.every((value, index) => value === LEGACY_SCENARIO_COLUMN_WIDTHS[index])) {
      scenarioColumnWidths.value = [...DEFAULT_SCENARIO_COLUMN_WIDTHS];
      persistScenarioColumnWidths();
      return;
    }
    scenarioColumnWidths.value = parsed.map((value, index) => {
      const column = scenarioColumns[index]!;
      const width = typeof value === "number" && Number.isFinite(value)
        ? value
        : scenarioColumnWidths.value[index]!;
      return Math.round(Math.max(column.min, Math.min(column.max, width)));
    });
  } catch {
    window.localStorage.removeItem(scenarioColumnStorageKey());
  }
}

function persistScenarioColumnWidths(): void {
  window.localStorage.setItem(
    scenarioColumnStorageKey(),
    JSON.stringify(scenarioColumnWidths.value)
  );
}

function beginColumnResize(index: number, event: PointerEvent): void {
  if (event.button !== 0) return;
  const handle = event.currentTarget as HTMLElement;
  columnResizeState.value = {
    index,
    pointerId: event.pointerId,
    startX: event.clientX,
    startWidth: scenarioColumnWidths.value[index]!
  };
  handle.setPointerCapture(event.pointerId);
  window.addEventListener("pointermove", resizeScenarioColumn);
  window.addEventListener("pointerup", stopColumnResize);
  window.addEventListener("pointercancel", stopColumnResize);
  event.preventDefault();
  event.stopPropagation();
}

function resizeScenarioColumn(event: PointerEvent): void {
  const state = columnResizeState.value;
  if (!state || event.pointerId !== state.pointerId) return;
  const column = scenarioColumns[state.index]!;
  const width = Math.round(Math.max(
    column.min,
    Math.min(column.max, state.startWidth + event.clientX - state.startX)
  ));
  const next = [...scenarioColumnWidths.value];
  next[state.index] = width;
  scenarioColumnWidths.value = next;
}

function stopColumnResize(): void {
  if (!columnResizeState.value) return;
  columnResizeState.value = null;
  window.removeEventListener("pointermove", resizeScenarioColumn);
  window.removeEventListener("pointerup", stopColumnResize);
  window.removeEventListener("pointercancel", stopColumnResize);
  persistScenarioColumnWidths();
}

function resizeScenarioColumnByKeyboard(index: number, event: KeyboardEvent): void {
  if (event.key !== "ArrowLeft" && event.key !== "ArrowRight") return;
  const column = scenarioColumns[index]!;
  const delta = (event.shiftKey ? 24 : 8) * (event.key === "ArrowLeft" ? -1 : 1);
  const next = [...scenarioColumnWidths.value];
  next[index] = Math.round(Math.max(
    column.min,
    Math.min(column.max, next[index]! + delta)
  ));
  scenarioColumnWidths.value = next;
  persistScenarioColumnWidths();
  event.preventDefault();
}

function toggleScenarioGroup(groupId: string): void {
  const next = new Set(collapsedSeriesIds.value);
  if (next.has(groupId)) next.delete(groupId);
  else next.add(groupId);
  collapsedSeriesIds.value = next;
}

function scenarioGroupExpanded(groupId: string): boolean {
  return !collapsedSeriesIds.value.has(groupId);
}

function openSeriesContextMenu(groupId: string, event: MouseEvent): void {
  if (!isCampaignSeries(groupId)) return;
  contextMenu.value = null;
  const width = 188;
  const height = 46;
  seriesContextMenu.value = {
    series: groupId,
    x: Math.max(8, Math.min(event.clientX, window.innerWidth - width - 8)),
    y: Math.max(8, Math.min(event.clientY, window.innerHeight - height - 8))
  };
}

function beginSeriesRename(): void {
  const series = seriesContextMenu.value?.series;
  closeContextMenu();
  if (series) renameSeries.value = series;
}

function seriesFallbackName(series: CampaignCardSeries): string {
  return series.toLocaleUpperCase();
}

function seriesDisplayName(series: CampaignCardSeries): string {
  return campaignSeriesDisplayName(
    series,
    campaignSeriesAliases.value,
    seriesFallbackName(series)
  );
}

function saveSeriesRename(name: string): void {
  const series = renameSeries.value;
  if (!series) return;
  setCampaignSeriesAlias(series, name);
}

function displayIdentity(artifact: ScenarioDisplaySource) {
  return scenarioDisplayIdentity(artifact, runtimeEntries.value, aliases.value);
}

function battleIdentity(artifact: ScenarioDisplaySource): { series: string; level: number } | null {
  const runtime = displayIdentity(artifact).runtime;
  if (runtime?.mode === "battle" && runtime.series && runtime.level !== undefined) {
    return { series: runtime.series, level: runtime.level };
  }
  const request = displayIdentity(artifact).thumbnailRequest;
  return request?.resourceId === "project-battle-entry-atlases"
    && request.selector.kind === "button"
    ? request.selector.identity
    : null;
}

function battlePresentation(artifact: ScenarioDisplaySource): CanonicalBattlePresentation | null {
  const identity = battleIdentity(artifact);
  return identity
    ? workspace.battlePresentation?.battles.find(
        (battle) => battle.series === identity.series && battle.level === identity.level
      ) ?? null
    : null;
}

function battleVictorySummary(artifact: ScenarioDisplaySource): string {
  const scenario = displayArtifact(artifact)?.scenario ?? null;
  const groups = effectiveVictoryGroups(workspace.gameplayRules, scenario?.fileName ?? displayIdentity(artifact).xmlFileName, battlePresentation(artifact));
  return `胜利 ${victoryGroupSummary(groups.victory, workspace.gameplayRules?.resources, scenario)}${groups.greatVictory ? ` · 重大 ${victoryGroupSummary(groups.greatVictory, workspace.gameplayRules?.resources, scenario)}` : ''}`;
}

async function openVictoryConditions(artifact: ScenarioDisplaySource): Promise<void> {
  if (workspace.busyAction) return;
  selectedEntryId.value = scenarioEntryId(artifact);
  if (!await loadEntry(artifact)) return;
  if (props.mode === 'battle' && !battlePresentation(artifact)) {
    thumbnailError.value = "无法读取该剧本的战役胜利条件。";
    return;
  }
  closeContextMenu();
  victoryTarget.value = artifact;
}

function openVictoryFromContextMenu(): void {
  const target = contextMenu.value?.artifact;
  closeContextMenu();
  if (target) void openVictoryConditions(target);
}

function battleDisplayOrder(artifact: ScenarioDisplaySource): number {
  const battle = battlePresentation(artifact);
  const value = Number(battle?.displayOrder);
  return Number.isFinite(value) ? value : (battle?.level ?? battleIdentity(artifact)?.level ?? 0) * 1_000;
}

function conquestDisplayOrder(artifact: ScenarioDisplaySource): number {
  const index = conquestIndex(artifact);
  if (index === null) return Number.MAX_SAFE_INTEGER;
  const entry = workspace.conquestList?.entries.find(
    (candidate) => candidate.displayIndex === index
  );
  const value = Number(entry?.displayOrder);
  return Number.isFinite(value) ? value : index * 1_000;
}

function scenarioBgmAssignment(artifact: ScenarioDisplaySource) {
  const fileName = displayIdentity(artifact).xmlFileName;
  return workspace.battleMusic?.assignments.find(
    (assignment) => assignment.scopeKind === "scenario" && assignment.scopeId === fileName
  ) ?? null;
}

function scenarioBgmRequest(artifact: ScenarioDisplaySource): BattleMusicAudioPreviewPayload | null {
  const assignment = scenarioBgmAssignment(artifact);
  return assignment ? {
    resourceId: "project-battle-music",
    selector: {
      scopeKind: "scenario",
      scopeId: assignment.scopeId
    }
  } : null;
}

function audioFileName(path: string): string {
  return path.replace(/\\/gu, "/").split("/").pop() || path;
}

function scenarioBgmLabel(artifact: ScenarioDisplaySource): string {
  const assignment = scenarioBgmAssignment(artifact);
  return assignment ? audioFileName(assignment.path) : "无";
}

async function openBgmDialog(artifact: ScenarioDisplaySource): Promise<void> {
  bgmTarget.value = artifact;
  previewingBgmEntryId.value = "";
  await nextTick();
  if (bgmDialog.value && !bgmDialog.value.open) bgmDialog.value.showModal();
}

function closeBgmDialog(): void {
  bgmDialog.value?.close();
  bgmTarget.value = null;
  previewingBgmEntryId.value = "";
}

async function replaceScenarioBgm(artifact: ScenarioDisplaySource): Promise<void> {
  const entryId = scenarioEntryId(artifact);
  if (replacingBgmEntryId.value || workspace.busyAction || !workspace.battleMusicEditSupported) return;
  replacingBgmEntryId.value = entryId;
  thumbnailError.value = "";
  try {
    const name = displayIdentity(artifact).displayName;
    const sourcePath = await selectBattleMusicFile(`“${name}”的专属战斗音乐`);
    if (!sourcePath) return;
    if (!await workspace.putScopedBattleMusic(
      "scenario",
      displayIdentity(artifact).xmlFileName,
      sourcePath
    )) {
      thumbnailError.value = workspace.interfaceEditMessage
        ? locale.localizeMessage(workspace.interfaceEditMessage)
        : "专属剧本 BGM 替换失败。";
    } else {
      closeBgmDialog();
    }
  } catch (error) {
    thumbnailError.value = error instanceof Error ? error.message : String(error);
  } finally {
    if (replacingBgmEntryId.value === entryId) replacingBgmEntryId.value = "";
  }
}

async function removeScenarioBgm(artifact: ScenarioDisplaySource): Promise<void> {
  const assignment = scenarioBgmAssignment(artifact);
  if (!assignment || workspace.busyAction || !workspace.battleMusicEditSupported) return;
  replacingBgmEntryId.value = scenarioEntryId(artifact);
  thumbnailError.value = "";
  try {
    if (await workspace.removeScopedBattleMusic(assignment.scopeKind, assignment.scopeId)) {
      closeBgmDialog();
      return;
    }
    thumbnailError.value = workspace.interfaceEditMessage
      ? locale.localizeMessage(workspace.interfaceEditMessage)
      : "专属剧本 BGM 移除失败。";
  } finally {
    replacingBgmEntryId.value = "";
  }
}

function canReplaceThumbnail(artifact: ScenarioDisplaySource): boolean {
  const request = displayIdentity(artifact).thumbnailRequest;
  if (!request) return false;
  if (request.resourceId === "project-battle-entry-atlases") {
    return request.selector.kind === "button" && workspace.battleEntryAtlasEditSupported;
  }
  return "conquestIndex" in request.selector
    && workspace.canEditConquestButtonVisual(request.selector.conquestIndex);
}

function canReplaceTitleImage(artifact: ScenarioDisplaySource): boolean {
  const request = displayIdentity(artifact).thumbnailRequest;
  return request?.resourceId === "project-battle-entry-atlases"
    && request.selector.kind === "button"
    && workspace.battleEntryAtlasEditSupported;
}

function currentTitleLocale(value: string): BattleEntryTitleLocale {
  const normalized = value.toLocaleLowerCase();
  if (normalized.startsWith("zh-tw") || normalized.startsWith("zh-hk")) return "zhTw";
  if (normalized.startsWith("zh")) return "zhCn";
  if (normalized.startsWith("ja")) return "ja";
  if (normalized.startsWith("ko")) return "ko";
  if (normalized.startsWith("ru")) return "ru";
  return "default";
}

function conquestIndex(artifact: ScenarioDisplaySource): number | null {
  const request = displayIdentity(artifact).thumbnailRequest;
  return request?.resourceId === "project-campaign-card-atlases"
    && "conquestIndex" in request.selector
    ? request.selector.conquestIndex
    : null;
}

function conquestCountrySelectStyle(artifact: ScenarioDisplaySource): "original" | "new" {
  const index = conquestIndex(artifact);
  if (index === null) return "original";
  const entry = workspace.conquestList?.entries.find(
    (candidate) => candidate.displayIndex === index
  );
  return entry?.countrySelectStyle
    ?? (entry?.sourceAttributes?.countryselectstyle === "new" ? "new" : "original");
}

function canEditCountrySelectStyle(artifact: ScenarioDisplaySource): boolean {
  return conquestIndex(artifact) !== null
    && workspace.conquestList?.initialized === true
    && !workspace.busyAction;
}

async function toggleCountrySelectStyle(artifact: ScenarioDisplaySource): Promise<void> {
  const index = conquestIndex(artifact);
  if (index === null || !canEditCountrySelectStyle(artifact)) return;
  const next = conquestCountrySelectStyle(artifact) === "new" ? "original" : "new";
  await workspace.replaceConquestCountrySelectStyle(index, next);
}

async function openCountrySelectDesigner(artifact: ScenarioDisplaySource): Promise<void> {
  if (conquestCountrySelectStyle(artifact) !== "new") return;
  contextMenu.value = null;
  countrySelectTarget.value = artifact;
  countrySelectLoading.value = false;
  countrySelectError.value = "";
  countrySelectLoadPending.value = true;
  await nextTick();
  if (countrySelectDialog.value && !countrySelectDialog.value.open) {
    countrySelectDialog.value.showModal();
  }
}

watch(
  [countrySelectLoadPending, () => workspace.busyAction, () => workspace.backgroundOperationActive],
  async () => {
    const target = countrySelectTarget.value;
    if (!target || !countrySelectLoadPending.value || workspace.busyAction || workspace.backgroundOperationActive) return;
    const session = workspace.projectSessionGeneration;
    countrySelectLoadPending.value = false;
    countrySelectLoading.value = true;
    countrySelectError.value = "";
    try {
      const loaded = loadedArtifact(target) || await loadEntry(target);
      if (session !== workspace.projectSessionGeneration || countrySelectTarget.value !== target) return;
      if (!loaded) {
        const failure = workspace.scenarioCatalogFailures.find((entry) =>
          "resourceId" in target && entry.resourceId === target.resourceId);
        countrySelectError.value = failure?.message || workspace.errorMessage || "剧本载入未完成，请重试。";
      } else if (!workspace.mainHudEditSupported) {
        countrySelectError.value = workspace.mainHudEditError || "选国页界面资源未成功载入，请查看工程资源错误后重新打开工程。";
      }
    } catch (error) {
      if (session === workspace.projectSessionGeneration && countrySelectTarget.value === target) {
        countrySelectError.value = error instanceof Error ? error.message : String(error);
      }
    } finally {
      if (session === workspace.projectSessionGeneration && countrySelectTarget.value === target) countrySelectLoading.value = false;
    }
  },
  { flush: "post" }
);

async function closeCountrySelectDesigner(): Promise<void> {
  if (countrySelectPanel.value && !await countrySelectPanel.value.save()) return;
  countrySelectLoadPending.value = false;
  countrySelectDialog.value?.close();
  countrySelectTarget.value = null;
}

watch(() => workspace.projectSessionGeneration, () => {
  countrySelectLoadPending.value = false;
  countrySelectLoading.value = false;
  countrySelectDialog.value?.close();
  countrySelectTarget.value = null;
});

function conquestBackgroundRequest(
  artifact: ScenarioDisplaySource
): CampaignCardAtlasImagePreviewPayload | null {
  const index = conquestIndex(artifact);
  return index === null
    ? null
    : {
        resourceId: "project-campaign-card-atlases",
        selector: { conquestBackgroundIndex: index }
      };
}

function canReplaceConquestBackground(artifact: ScenarioDisplaySource): boolean {
  const index = conquestIndex(artifact);
  return index !== null && workspace.canEditConquestBackground(index);
}

async function replaceThumbnail(artifact: ScenarioDisplaySource): Promise<void> {
  const session = workspace.projectSessionGeneration;
  const entryId = scenarioEntryId(artifact);
  const identity = displayIdentity(artifact);
  const request = identity.thumbnailRequest;
  if (
    !request
    || !canReplaceThumbnail(artifact)
    || replacingEntryId.value
    || workspace.busyAction
  ) return;

  replacingEntryId.value = entryId;
  thumbnailError.value = "";
  try {
    const sourcePath = await selectAssetSource({
      title: `替换“${identity.displayName}”剧本缩略图`,
      filterName: "图片文件",
      extensions: ["png", "jpg", "jpeg", "webp"],
      libraryKinds: ["image"],
      importKind: "image"
    });
    if (!sourcePath || session !== workspace.projectSessionGeneration) return;

    const replaced = request.resourceId === "project-battle-entry-atlases"
      ? request.selector.kind === "button"
        && await workspace.replaceBattleEntryButton(request.selector.identity, sourcePath)
      : "conquestIndex" in request.selector
        && await workspace.putConquestButtonVisual(request.selector.conquestIndex, sourcePath);
    if (!replaced) {
      thumbnailError.value = workspace.battleEntryAtlasEditMessage
        ? locale.localizeMessage(workspace.battleEntryAtlasEditMessage)
        : workspace.interfaceEditMessage
          ? locale.localizeMessage(workspace.interfaceEditMessage)
          : "剧本缩略图替换失败。";
    }
  } catch (error) {
    thumbnailError.value = error instanceof Error ? error.message : String(error);
  } finally {
    if (replacingEntryId.value === entryId) replacingEntryId.value = "";
  }
}

async function replaceTitleImage(artifact: ScenarioDisplaySource): Promise<void> {
  const session = workspace.projectSessionGeneration;
  const selectedLocale = currentTitleLocale(locale.locale);
  const entryId = scenarioEntryId(artifact);
  const identity = displayIdentity(artifact);
  const request = identity.thumbnailRequest;
  if (
    request?.resourceId !== "project-battle-entry-atlases"
    || request.selector.kind !== "button"
    || !canReplaceTitleImage(artifact)
    || replacingTitleEntryId.value
    || workspace.busyAction
  ) return;

  replacingTitleEntryId.value = entryId;
  thumbnailError.value = "";
  try {
    const sourcePath = await selectAssetSource({
      title: `替换“${identity.displayName}”标题图片`,
      filterName: "图片文件",
      extensions: ["png", "jpg", "jpeg", "webp"],
      libraryKinds: ["image"],
      importKind: "image"
    });
    if (!sourcePath || session !== workspace.projectSessionGeneration) return;
    if (!await workspace.replaceBattleEntryTitle(
      request.selector.identity,
      selectedLocale,
      sourcePath
    )) {
      thumbnailError.value = workspace.battleEntryAtlasEditMessage
        ? locale.localizeMessage(workspace.battleEntryAtlasEditMessage)
        : "战役标题图片替换失败。";
    }
  } catch (error) {
    thumbnailError.value = error instanceof Error ? error.message : String(error);
  } finally {
    if (replacingTitleEntryId.value === entryId) replacingTitleEntryId.value = "";
  }
}

async function replaceConquestBackground(artifact: ScenarioDisplaySource): Promise<void> {
  const index = conquestIndex(artifact);
  const entryId = scenarioEntryId(artifact);
  const identity = displayIdentity(artifact);
  if (
    index === null
    || !canReplaceConquestBackground(artifact)
    || replacingBackgroundEntryId.value
    || workspace.busyAction
  ) return;

  replacingBackgroundEntryId.value = entryId;
  thumbnailError.value = "";
  try {
    const sourcePath = await selectAssetSource({
      title: `替换“${identity.displayName}”内部背景图`,
      filterName: "图片文件",
      extensions: ["png", "jpg", "jpeg", "webp"],
      libraryKinds: ["image"],
      importKind: "image"
    });
    if (!sourcePath) return;

    if (!await workspace.putConquestBackground(index, sourcePath)) {
      thumbnailError.value = workspace.interfaceEditMessage
        ? locale.localizeMessage(workspace.interfaceEditMessage)
        : "征服内部背景图替换失败。";
    }
  } catch (error) {
    thumbnailError.value = error instanceof Error ? error.message : String(error);
  } finally {
    if (replacingBackgroundEntryId.value === entryId) replacingBackgroundEntryId.value = "";
  }
}

async function openMap(artifact: ScenarioDisplaySource): Promise<void> {
  if (!await loadEntry(artifact)) return;
  shell.activateModule("map");
}

async function configureRules(artifact: ScenarioDisplaySource): Promise<void> {
  selectedEntryId.value = scenarioEntryId(artifact);
  if (!await loadEntry(artifact)) return;
  void nextTick(() => ruleSection.value?.scrollIntoView({ block: "start" }));
}

async function openLlmRules(artifact: ScenarioDisplaySource, ruleId: 'llm' | 'spectator' = 'llm'): Promise<void> {
  const session = workspace.projectSessionGeneration;
  const request = ++llmOpenRequest;
  if (!await loadEntry(artifact) || session !== workspace.projectSessionGeneration || request !== llmOpenRequest) return;
  dialogRuleId.value = ruleId;
  llmTarget.value = artifact;
}

async function loadEntry(artifact: ScenarioDisplaySource): Promise<boolean> {
  const entryId = scenarioEntryId(artifact);
  if (loadedArtifact(artifact)) return true;
  if ("importId" in artifact) return false;
  if (loadingEntryId.value) return false;
  loadingEntryId.value = entryId;
  try {
    const loaded = await workspace.loadScenarioResource(artifact.resourceId, false);
    return loaded;
  } finally {
    if (loadingEntryId.value === entryId) loadingEntryId.value = "";
  }
}

async function selectScenarioCard(artifact: ScenarioDisplaySource): Promise<void> {
  if (workspace.busyAction || loadingEntryId.value) return;
  selectedEntryId.value = scenarioEntryId(artifact);
  await loadEntry(artifact);
}

function loadedArtifact(
  artifact: ScenarioDisplaySource
): (ImportPreview & { scenario: NonNullable<ImportPreview["scenario"]> }) | null {
  const path = normalizedPath(artifact.artifactPath);
  const imported = workspace.importedScenarioArtifacts.find(
    (candidate) => normalizedPath(candidate.artifactPath) === path && candidate.scenario?.mode === props.mode
  );
  return imported?.scenario
    ? imported as ImportPreview & { scenario: NonNullable<ImportPreview["scenario"]> }
    : null;
}

function displayArtifact(artifact: ScenarioDisplaySource) {
  const loaded = loadedArtifact(artifact);
  if (loaded) return loaded;
  if (!("catalogPreview" in artifact) || !artifact.catalogPreview) return null;
  return {
    scenario: artifact.catalogPreview.scenario,
    scenarioWorldWrapEligibility: artifact.catalogPreview.worldWrapEligibility
  };
}

function scenarioFogId(artifact: ScenarioDisplaySource): string {
  return displayIdentity(artifact).xmlFileName.toLocaleLowerCase("en-US");
}

function scenarioFog(artifact: ScenarioDisplaySource): CanonicalFogOfWarOverride {
  const entryId = scenarioEntryId(artifact);
  return optimisticFog.value[entryId]
    ?? fogOfWarForScenario(workspace.mapDisplay, scenarioFogId(artifact));
}

function fogPending(artifact: ScenarioDisplaySource): boolean {
  return pendingFogEntryIds.value.has(scenarioEntryId(artifact));
}

async function saveScenarioFog(
  artifact: ScenarioDisplaySource,
  value: CanonicalFogOfWarOverride
): Promise<boolean> {
  const entryId = scenarioEntryId(artifact);
  if (workspace.busyAction || pendingFogEntryIds.value.has(entryId)) return false;
  pendingFogEntryIds.value = new Set([...pendingFogEntryIds.value, entryId]);
  optimisticFog.value = { ...optimisticFog.value, [entryId]: value };
  try {
    return await workspace.replaceMapDisplay(
      workspace.mapDisplay?.globalScalePercent ?? 100,
      (workspace.mapDisplay?.scenarioOverrides ?? []).map((entry) => ({ ...entry })),
      withFogOfWarOverride(workspace.mapDisplay, value)
    );
  } finally {
    const nextPending = new Set(pendingFogEntryIds.value);
    nextPending.delete(entryId);
    pendingFogEntryIds.value = nextPending;
    const nextOptimistic = { ...optimisticFog.value };
    delete nextOptimistic[entryId];
    optimisticFog.value = nextOptimistic;
  }
}

async function toggleScenarioFog(artifact: ScenarioDisplaySource): Promise<void> {
  const current = scenarioFog(artifact);
  await saveScenarioFog(artifact, { ...current, enabled: !current.enabled });
}

function openFogDialog(artifact: ScenarioDisplaySource): void {
  if (workspace.busyAction) return;
  fogTarget.value = artifact;
}

async function saveFogDialog(value: CanonicalFogOfWarOverride): Promise<boolean> {
  const target = fogTarget.value;
  if (!target) return false;
  return saveScenarioFog(target, value);
}

function inheritsGlobalRule(
  artifact: { scenario: Pick<NonNullable<ImportPreview["scenario"]>, "ruleInheritance"> },
  rule: "worldWrap" | "maintenanceMoney" | "maintenanceIndustry"
): boolean {
  return artifact.scenario.ruleInheritance?.[rule] ?? true;
}

async function editableArtifact(
  artifact: ScenarioDisplaySource
): Promise<(ImportPreview & { scenario: NonNullable<ImportPreview["scenario"]> }) | null> {
  if (!await loadEntry(artifact)) return null;
  return loadedArtifact(artifact);
}

function effectiveWorldWrap(artifact: ScenarioDisplaySource): boolean | null {
  const optimistic = optimisticRuleState(artifact).worldWrap;
  if (optimistic !== undefined) return optimistic;
  const loaded = displayArtifact(artifact);
  if (!loaded) return null;
  
  if (loaded.scenario.ruleInheritance?.worldWrap) {
    return globalRules.value.worldWrap;
  }
  return loaded.scenario.worldWrap;
}

function effectiveMoneyEnabled(artifact: ScenarioDisplaySource): boolean | null {
  const optimistic = optimisticRuleState(artifact).moneyEnabled;
  if (optimistic !== undefined) return optimistic;
  const loaded = displayArtifact(artifact);
  if (!loaded) return null;
  return inheritsGlobalRule(loaded, "maintenanceMoney")
    ? globalRules.value.maintenanceMoneyEnabled
    : loaded.scenario.maintenance.moneyEnabled;
}

function effectiveMoneyRate(artifact: ScenarioDisplaySource): number | null {
  const optimistic = optimisticRuleState(artifact).moneyRate;
  if (optimistic !== undefined) return optimistic;
  const loaded = displayArtifact(artifact);
  if (!loaded) return null;
  return inheritsGlobalRule(loaded, "maintenanceMoney")
    ? globalRules.value.maintenanceMoneyRate
    : loaded.scenario.maintenance.moneyRate;
}

function effectiveIndustryEnabled(artifact: ScenarioDisplaySource): boolean | null {
  const optimistic = optimisticRuleState(artifact).industryEnabled;
  if (optimistic !== undefined) return optimistic;
  const loaded = displayArtifact(artifact);
  if (!loaded) return null;
  return inheritsGlobalRule(loaded, "maintenanceIndustry")
    ? globalRules.value.maintenanceIndustryEnabled
    : loaded.scenario.maintenance.industryEnabled;
}

function effectiveIndustryRate(artifact: ScenarioDisplaySource): number | null {
  const optimistic = optimisticRuleState(artifact).industryRate;
  if (optimistic !== undefined) return optimistic;
  const loaded = displayArtifact(artifact);
  if (!loaded) return null;
  return inheritsGlobalRule(loaded, "maintenanceIndustry")
    ? globalRules.value.maintenanceIndustryRate
    : loaded.scenario.maintenance.industryRate;
}

function ruleSource(
  artifact: ScenarioDisplaySource,
  rule: "worldWrap" | "maintenanceMoney" | "maintenanceIndustry"
): string {
  const loaded = displayArtifact(artifact);
  if (!loaded) return "读取";
  if (rule === "worldWrap") {
    const eligibility = loaded.scenarioWorldWrapEligibility;
    if (eligibility?.eligible && !eligibility.areasEnable) return "全部地块已开放";
    return eligibility?.areaCount != null && eligibility.enabledAreaCount === eligibility.areaCount
      ? "全部地块已开放"
      : `${eligibility?.enabledAreaCount ?? 0}/${eligibility?.areaCount ?? 0} 地块`;
  }
  const optimisticStandalone = optimisticRuleState(artifact).standaloneMaintenance;
  if (optimisticStandalone !== undefined) return optimisticStandalone ? "专属" : "全局";
  return inheritsGlobalRule(loaded, rule) ? "全局" : "专属";
}

function standaloneMaintenanceEnabled(artifact: ScenarioDisplaySource): boolean {
  const optimistic = optimisticRuleState(artifact).standaloneMaintenance;
  if (optimistic !== undefined) return optimistic;
  const loaded = displayArtifact(artifact);
  if (!loaded) return false;
  return !inheritsGlobalRule(loaded, "maintenanceMoney")
    || !inheritsGlobalRule(loaded, "maintenanceIndustry");
}

async function toggleStandaloneMaintenance(artifact: ScenarioDisplaySource): Promise<void> {
  if (workspace.busyAction || rulePending(artifact)) return;
  const loaded = await editableArtifact(artifact);
  if (!loaded) return;
  const scenario = loaded.scenario;
  const standalone = !inheritsGlobalRule(loaded, "maintenanceMoney")
    || !inheritsGlobalRule(loaded, "maintenanceIndustry");
  const nextStandalone = !standalone;
  await runScenarioRuleMutation(artifact, {
    standaloneMaintenance: nextStandalone,
    moneyEnabled: globalRules.value.maintenanceMoneyEnabled,
    moneyRate: globalRules.value.maintenanceMoneyRate,
    industryEnabled: globalRules.value.maintenanceIndustryEnabled,
    industryRate: globalRules.value.maintenanceIndustryRate
  }, () => workspace.setScenarioMaintenance({
    moneyEnabled: standalone
      ? scenario.maintenance.moneyEnabled
      : globalRules.value.maintenanceMoneyEnabled,
    moneyRate: standalone
      ? scenario.maintenance.moneyRate
      : globalRules.value.maintenanceMoneyRate,
    industryEnabled: standalone
      ? scenario.maintenance.industryEnabled
      : globalRules.value.maintenanceIndustryEnabled,
    industryRate: standalone
      ? scenario.maintenance.industryRate
      : globalRules.value.maintenanceIndustryRate
  }, loaded.importId, {
    money: !nextStandalone,
    industry: !nextStandalone
  }));
}

function optimisticRuleState(artifact: ScenarioDisplaySource) {
  return optimisticRuleStates.value[scenarioEntryId(artifact)] ?? {};
}

function rulePending(artifact: ScenarioDisplaySource): boolean {
  return pendingRuleEntryIds.value.has(scenarioEntryId(artifact));
}

function ruleControlDisabled(artifact: ScenarioDisplaySource): boolean {
  return loadingEntryId.value === scenarioEntryId(artifact);
}

async function runScenarioRuleMutation(
  artifact: ScenarioDisplaySource,
  optimistic: OptimisticScenarioRuleState,
  operation: () => Promise<boolean>
): Promise<boolean> {
  const entryId = scenarioEntryId(artifact);
  if (workspace.busyAction || pendingRuleEntryIds.value.has(entryId)) return false;
  pendingRuleEntryIds.value = new Set([...pendingRuleEntryIds.value, entryId]);
  optimisticRuleStates.value = {
    ...optimisticRuleStates.value,
    [entryId]: { ...optimisticRuleStates.value[entryId], ...optimistic }
  };
  thumbnailError.value = "";
  try {
    const accepted = await operation();
    if (!accepted) {
      const error = workspace.scenarioRuleMessageFor("worldWrap" in optimistic ? "world-wrap" : "maintenance");
      if (error) thumbnailError.value = locale.localizeMessage(error);
    }
    return accepted;
  } finally {
    const nextPending = new Set(pendingRuleEntryIds.value);
    nextPending.delete(entryId);
    pendingRuleEntryIds.value = nextPending;
    const nextOptimistic = { ...optimisticRuleStates.value };
    delete nextOptimistic[entryId];
    optimisticRuleStates.value = nextOptimistic;
  }
}

async function toggleWorldWrap(artifact: ScenarioDisplaySource): Promise<void> {
  if (workspace.busyAction || rulePending(artifact)) return;
  const loaded = await editableArtifact(artifact);
  if (!loaded) return;
  const enabled = effectiveWorldWrap(artifact) === true;
  await runScenarioRuleMutation(
    artifact,
    { worldWrap: !enabled },
    () => workspace.setScenarioWorldWrap(!enabled, loaded.importId, false)
  );
}

async function toggleMaintenance(
  artifact: ScenarioDisplaySource,
  kind: "money" | "industry"
): Promise<void> {
  if (workspace.busyAction || rulePending(artifact)) return;
  const loaded = await editableArtifact(artifact);
  if (!loaded) return;
  if (!standaloneMaintenanceEnabled(artifact)) return;
  const scenario = loaded.scenario;
  const moneyEnabled = inheritsGlobalRule(loaded, "maintenanceMoney")
    ? globalRules.value.maintenanceMoneyEnabled
    : scenario.maintenance.moneyEnabled;
  const industryEnabled = inheritsGlobalRule(loaded, "maintenanceIndustry")
    ? globalRules.value.maintenanceIndustryEnabled
    : scenario.maintenance.industryEnabled;
  const nextMoneyEnabled = kind === "money" ? !moneyEnabled : moneyEnabled;
  const nextIndustryEnabled = kind === "industry" ? !industryEnabled : industryEnabled;
  await runScenarioRuleMutation(artifact, {
    moneyEnabled: nextMoneyEnabled,
    industryEnabled: nextIndustryEnabled
  }, () => workspace.setScenarioMaintenance({
    moneyEnabled: kind === "money" ? !moneyEnabled : scenario.maintenance.moneyEnabled,
    moneyRate: kind === "money"
      ? (inheritsGlobalRule(loaded, "maintenanceMoney")
          ? globalRules.value.maintenanceMoneyRate
          : scenario.maintenance.moneyRate)
      : scenario.maintenance.moneyRate,
    industryEnabled: kind === "industry" ? !industryEnabled : scenario.maintenance.industryEnabled,
    industryRate: kind === "industry"
      ? (inheritsGlobalRule(loaded, "maintenanceIndustry")
          ? globalRules.value.maintenanceIndustryRate
          : scenario.maintenance.industryRate)
      : scenario.maintenance.industryRate
  }, loaded.importId, {
    money: kind === "money" ? false : scenario.ruleInheritance.maintenanceMoney,
    industry: kind === "industry" ? false : scenario.ruleInheritance.maintenanceIndustry
  }));
}

async function updateMaintenanceRate(
  artifact: ScenarioDisplaySource,
  kind: "money" | "industry",
  event: Event
): Promise<void> {
  event.stopPropagation();
  if (workspace.busyAction || rulePending(artifact)) return;
  const input = event.currentTarget as HTMLInputElement;
  const parsed = input.valueAsNumber;
  const loaded = await editableArtifact(artifact);
  if (!loaded || !standaloneMaintenanceEnabled(artifact) || !Number.isInteger(parsed)) {
    input.value = String(kind === "money"
      ? effectiveMoneyRate(artifact) ?? 10
      : effectiveIndustryRate(artifact) ?? 10);
    return;
  }
  const scenario = loaded.scenario;
  const rate = Math.max(0, Math.min(100, parsed));
  const changed = await runScenarioRuleMutation(artifact, kind === "money"
    ? { moneyRate: rate }
    : { industryRate: rate }, () => workspace.setScenarioMaintenance({
    moneyEnabled: kind === "money"
      ? effectiveMoneyEnabled(artifact) ?? scenario.maintenance.moneyEnabled
      : scenario.maintenance.moneyEnabled,
    moneyRate: kind === "money" ? rate : scenario.maintenance.moneyRate,
    industryEnabled: kind === "industry"
      ? effectiveIndustryEnabled(artifact) ?? scenario.maintenance.industryEnabled
      : scenario.maintenance.industryEnabled,
    industryRate: kind === "industry" ? rate : scenario.maintenance.industryRate
  }, loaded.importId, {
    money: kind === "money" ? false : scenario.ruleInheritance.maintenanceMoney,
    industry: kind === "industry" ? false : scenario.ruleInheritance.maintenanceIndustry
  }));
  if (!changed) {
    input.value = String(kind === "money"
      ? effectiveMoneyRate(artifact) ?? 10
      : effectiveIndustryRate(artifact) ?? 10);
  }
}

function beginScenarioReorder(artifact: ScenarioDisplaySource, event: PointerEvent): void {
  if (event.button !== 0 || workspace.busyAction || reorderPointer.value) return;
  const card = (event.currentTarget as HTMLElement).closest<HTMLElement>(".scenario-catalog-card");
  if (!card) return;
  const rect = card.getBoundingClientRect();
  const sourceEntryId = scenarioEntryId(artifact);
  reorderPointer.value = {
    pointerId: event.pointerId,
    sourceEntryId,
    sourceLabel: displayIdentity(artifact).displayName,
    startX: event.clientX,
    startY: event.clientY,
    x: event.clientX,
    y: event.clientY,
    width: rect.width,
    active: false
  };
  (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
  window.addEventListener("pointermove", trackScenarioReorder, true);
  window.addEventListener("pointerup", finishScenarioReorder, true);
  window.addEventListener("pointercancel", cancelScenarioReorder, true);
  event.preventDefault();
  event.stopPropagation();
}

function trackScenarioReorder(event: PointerEvent): void {
  const state = reorderPointer.value;
  if (!state || state.pointerId !== event.pointerId) return;
  const active = state.active
    || Math.hypot(event.clientX - state.startX, event.clientY - state.startY) >= 4;
  reorderPointer.value = { ...state, x: event.clientX, y: event.clientY, active };
  if (!active) return;
  draggedEntryId.value = state.sourceEntryId;
  const targetElement = scenarioCardAtPoint(event.clientX, event.clientY);
  const targetEntryId = targetElement?.dataset.scenarioEntryId ?? "";
  const target = allScenarios.value.find(
    (artifact) => scenarioEntryId(artifact) === targetEntryId
  );
  if (!target || !canDropScenarioOn(target, state.sourceEntryId)) {
    dropTargetEntryId.value = "";
    dropTargetAfter.value = false;
    return;
  }
  const rect = targetElement!.getBoundingClientRect();
  dropTargetEntryId.value = targetEntryId;
  const midpoint = rect.top + rect.height / 2;
  if (Math.abs(event.clientY - midpoint) <= 4) {
    const group = scenarioGroups.value.find((candidate) =>
      candidate.entries.some((entry) => scenarioEntryId(entry) === state.sourceEntryId)
    );
    const sourceIndex = group?.entries.findIndex(
      (entry) => scenarioEntryId(entry) === state.sourceEntryId
    ) ?? -1;
    const targetIndex = group?.entries.findIndex(
      (entry) => scenarioEntryId(entry) === targetEntryId
    ) ?? -1;
    dropTargetAfter.value = sourceIndex >= 0 && targetIndex > sourceIndex;
  } else {
    dropTargetAfter.value = event.clientY > midpoint;
  }
  event.preventDefault();
}

function scenarioCardAtPoint(clientX: number, clientY: number): HTMLElement | null {
  const cards = [...document.querySelectorAll<HTMLElement>(
    ".scenario-catalog-card[data-scenario-entry-id]"
  )];
  const exact = cards.find((card) => {
    const rect = card.getBoundingClientRect();
    return clientX >= rect.left && clientX <= rect.right
      && clientY >= rect.top && clientY <= rect.bottom;
  });
  if (exact) return exact;

  const nearest = cards
    .map((card) => {
      const rect = card.getBoundingClientRect();
      const insideColumn = clientX >= rect.left && clientX <= rect.right;
      const verticalDistance = clientY < rect.top
        ? rect.top - clientY
        : clientY > rect.bottom
          ? clientY - rect.bottom
          : 0;
      return { card, insideColumn, verticalDistance };
    })
    .filter((candidate) => candidate.insideColumn && candidate.verticalDistance <= 18)
    .sort((left, right) => left.verticalDistance - right.verticalDistance)[0];
  return nearest?.card ?? null;
}

async function finishScenarioReorder(event: PointerEvent): Promise<void> {
  const state = reorderPointer.value;
  if (!state || state.pointerId !== event.pointerId) return;
  const targetEntryId = dropTargetEntryId.value;
  const placeAfter = dropTargetAfter.value;
  const source = allScenarios.value.find(
    (artifact) => scenarioEntryId(artifact) === state.sourceEntryId
  );
  const target = allScenarios.value.find(
    (artifact) => scenarioEntryId(artifact) === targetEntryId
  );
  cancelScenarioReorder();
  if (state.active && source && target) await reorderScenario(source, target, placeAfter);
}

function cancelScenarioReorder(): void {
  window.removeEventListener("pointermove", trackScenarioReorder, true);
  window.removeEventListener("pointerup", finishScenarioReorder, true);
  window.removeEventListener("pointercancel", cancelScenarioReorder, true);
  reorderPointer.value = null;
  draggedEntryId.value = "";
  dropTargetEntryId.value = "";
  dropTargetAfter.value = false;
}

function canDropScenarioOn(target: ScenarioDisplaySource, sourceEntryId = draggedEntryId.value): boolean {
  const source = allScenarios.value.find(
    (artifact) => scenarioEntryId(artifact) === sourceEntryId
  );
  if (!source || scenarioEntryId(source) === scenarioEntryId(target)) return false;
  if (props.mode === "conquest") return true;
  return battleIdentity(source)?.series === battleIdentity(target)?.series;
}

async function moveScenario(
  artifact: ScenarioDisplaySource,
  direction: -1 | 1
): Promise<void> {
  const group = scenarioGroups.value.find((candidate) =>
    candidate.entries.some((entry) => scenarioEntryId(entry) === scenarioEntryId(artifact))
  );
  if (!group) return;
  const index = group.entries.findIndex(
    (entry) => scenarioEntryId(entry) === scenarioEntryId(artifact)
  );
  const target = group.entries[index + direction];
  if (!target) return;
  await reorderScenario(artifact, target, direction > 0);
}

function scenarioMoveDisabled(artifact: ScenarioDisplaySource, direction: -1 | 1): boolean {
  const group = scenarioGroups.value.find((candidate) =>
    candidate.entries.some((entry) => scenarioEntryId(entry) === scenarioEntryId(artifact))
  );
  if (!group) return true;
  const index = group.entries.findIndex(
    (entry) => scenarioEntryId(entry) === scenarioEntryId(artifact)
  );
  return Boolean(workspace.busyAction)
    || index < 0
    || index + direction < 0
    || index + direction >= group.entries.length;
}

async function reorderScenario(
  source: ScenarioDisplaySource,
  target: ScenarioDisplaySource,
  placeAfter: boolean
): Promise<void> {
  if (props.mode === "conquest") {
    const sourceIndex = conquestIndex(source);
    const targetIndex = conquestIndex(target);
    if (sourceIndex === null || targetIndex === null || workspace.busyAction) return;
    const group = scenarioGroups.value.find((candidate) => candidate.id === "conquest");
    if (!group) return;
    const arranged = group.entries.filter(
      (entry) => scenarioEntryId(entry) !== scenarioEntryId(source)
    );
    const targetPosition = arranged.findIndex(
      (entry) => scenarioEntryId(entry) === scenarioEntryId(target)
    );
    if (targetPosition < 0) return;
    arranged.splice(targetPosition + (placeAfter ? 1 : 0), 0, source);
    const nextPosition = arranged.findIndex(
      (entry) => scenarioEntryId(entry) === scenarioEntryId(source)
    );
    const before = arranged[nextPosition - 1];
    const after = arranged[nextPosition + 1];
    const beforeOrder = before ? conquestDisplayOrder(before) : null;
    const afterOrder = after ? conquestDisplayOrder(after) : null;
    const nextOrder = beforeOrder === null
      ? (afterOrder ?? 1_000) - 1_000
      : afterOrder === null
        ? beforeOrder + 1_000
        : beforeOrder + (afterOrder - beforeOrder) / 2;
    if (Number.isFinite(nextOrder)) {
      await workspace.replaceConquestDisplayOrder(sourceIndex, nextOrder);
    }
    return;
  }
  const sourceIdentity = battleIdentity(source);
  const targetIdentity = battleIdentity(target);
  const sourceBattle = battlePresentation(source);
  if (
    !sourceIdentity
    || !targetIdentity
    || sourceIdentity.series !== targetIdentity.series
    || !sourceBattle
    || workspace.busyAction
  ) return;
  const group = scenarioGroups.value.find((candidate) => candidate.id === sourceIdentity.series);
  if (!group) return;
  const arranged = group.entries.filter(
    (entry) => scenarioEntryId(entry) !== scenarioEntryId(source)
  );
  const targetIndex = arranged.findIndex(
    (entry) => scenarioEntryId(entry) === scenarioEntryId(target)
  );
  if (targetIndex < 0) return;
  arranged.splice(targetIndex + (placeAfter ? 1 : 0), 0, source);
  const nextIndex = arranged.findIndex(
    (entry) => scenarioEntryId(entry) === scenarioEntryId(source)
  );
  const before = arranged[nextIndex - 1];
  const after = arranged[nextIndex + 1];
  const beforeOrder = before ? battleDisplayOrder(before) : null;
  const afterOrder = after ? battleDisplayOrder(after) : null;
  const nextOrder = beforeOrder === null
    ? (afterOrder ?? 1_000) - 1_000
    : afterOrder === null
      ? beforeOrder + 1_000
      : beforeOrder + (afterOrder - beforeOrder) / 2;
  if (!Number.isFinite(nextOrder)) return;
  await workspace.replaceBattlePresentation({
    ...sourceBattle,
    displayOrder: String(nextOrder)
  });
}

async function restoreGlobalRules(artifact: ScenarioDisplaySource): Promise<void> {
  const loaded = await editableArtifact(artifact);
  if (!loaded) return;
  if (!await workspace.setScenarioWorldWrap(false, loaded.importId, true)) {
    const error = workspace.scenarioRuleMessageFor("world-wrap");
    if (error) thumbnailError.value = locale.localizeMessage(error);
    return;
  }
  await workspace.setScenarioMaintenance({
    moneyEnabled: false,
    moneyRate: 10,
    industryEnabled: false,
    industryRate: 10
  }, loaded.importId, {
    money: true,
    industry: true
  });
}

function scenarioEntryId(artifact: ScenarioDisplaySource): string {
  return `scenario:${normalizedPath(artifact.artifactPath)}`;
}

function isActiveEntry(artifact: ScenarioDisplaySource): boolean {
  return scenarioEntryId(artifact) === selectedEntryId.value;
}

function isActiveRuleEntry(artifact: ScenarioDisplaySource): boolean {
  return Boolean(activeRuleArtifact.value && isActiveEntry(artifact));
}

function scenarioMap(artifact: ScenarioDisplaySource): string {
  const scenario = displayArtifact(artifact)?.scenario;
  return scenario
    ? `#${scenario.mapId}`
    : "载入后显示";
}

function scenarioCountryCount(artifact: ScenarioDisplaySource): string | number {
  if ("scenario" in artifact && artifact.scenario) return artifact.scenario.countries.length;
  return "countries" in artifact ? artifact.countries.length : "载入后显示";
}

function scenarioAreaCount(artifact: ScenarioDisplaySource): string | number {
  const scenario = displayArtifact(artifact)?.scenario;
  if (scenario) return "areaCount" in scenario ? scenario.areaCount : Object.keys(scenario.areas).length;
  return "countries" in artifact
    ? artifact.countries.reduce((count, summary) => count + summary.areaCount, 0)
    : "载入后显示";
}

function normalizedPath(value: string): string {
  return value.replace(/\\/gu, "/").replace(/\/+$/gu, "").toLocaleLowerCase();
}

function saveRename(name: string): void {
  const target = renameTarget.value;
  if (!target) return;
  setAlias(displayIdentity(target).xmlFileName, name);
}

function openContextMenu(artifact: ScenarioDisplaySource, event: MouseEvent): void {
  if (!props.streamlined) {
    renameTarget.value = artifact;
    return;
  }
  positionContextMenu(artifact, event.clientX, event.clientY);
}

function openCardMenu(artifact: ScenarioDisplaySource, event: MouseEvent): void {
  event.stopPropagation();
  const rect = (event.currentTarget as HTMLElement).getBoundingClientRect();
  positionContextMenu(artifact, rect.right - 4, rect.bottom + 4);
}

function positionContextMenu(artifact: ScenarioDisplaySource, x: number, y: number): void {
  const width = 188;
  const height = 292;
  seriesContextMenu.value = null;
  contextMenu.value = {
    artifact,
    x: Math.max(8, Math.min(x, window.innerWidth - width - 8)),
    y: Math.max(8, Math.min(y, window.innerHeight - height - 8))
  };
}

function closeContextMenu(): void {
  contextMenu.value = null;
  seriesContextMenu.value = null;
}

function onDocumentKeydown(event: KeyboardEvent): void {
  if (event.key !== "Escape") return;
  closeContextMenu();
  cancelScenarioReorder();
}

function renameFromContextMenu(): void {
  const target = contextMenu.value?.artifact;
  closeContextMenu();
  if (target) renameTarget.value = target;
}

function replaceThumbnailFromContextMenu(): void {
  const target = contextMenu.value?.artifact;
  closeContextMenu();
  if (target) void replaceThumbnail(target);
}

function replaceTitleFromContextMenu(): void {
  const target = contextMenu.value?.artifact;
  closeContextMenu();
  if (target) void replaceTitleImage(target);
}

async function openBackgroundDialog(artifact: ScenarioDisplaySource): Promise<void> {
  selectedEntryId.value = scenarioEntryId(artifact);
  if (!await loadEntry(artifact)) return;
  backgroundTarget.value = artifact;
  await nextTick();
  if (backgroundDialog.value && !backgroundDialog.value.open) {
    backgroundDialog.value.showModal();
  }
}

async function closeBackgroundDialog(): Promise<void> {
  if (countryContentEditor.value && !await countryContentEditor.value.save()) return;
  backgroundDialog.value?.close();
  backgroundTarget.value = null;
}

function openBackgroundFromContextMenu(): void {
  const target = contextMenu.value?.artifact;
  closeContextMenu();
  if (target) void openBackgroundDialog(target);
}

function restoreGlobalRulesFromContextMenu(): void {
  const target = contextMenu.value?.artifact;
  closeContextMenu();
  if (target) void restoreGlobalRules(target);
}

function deleteFromContextMenu(): void {
  const target = contextMenu.value?.artifact;
  closeContextMenu();
  if (target) deleteTarget.value = target;
}

async function confirmDelete(): Promise<void> {
  const target = deleteTarget.value;
  if (!target || deleting.value || workspace.busyAction) return;
  deleting.value = true;
  try {
    if (!await loadEntry(target)) return;
    const active = loadedArtifact(target);
    if (!active || normalizedPath(active.artifactPath) !== normalizedPath(target.artifactPath)) {
      workspace.errorMessage = "无法确认待删除剧本的编辑副本，已取消删除。";
      return;
    }
    if (await workspace.deleteScenario(active.importId)) {
      setAlias(displayIdentity(target).xmlFileName, "");
      deleteTarget.value = null;
    }
  } finally {
    deleting.value = false;
  }
}

function closeDeleteDialog(): void {
  if (!deleting.value) deleteTarget.value = null;
}
</script>

<template>
  <section
    class="scenario-catalog-workspace solid-surface"
    :class="{ 'scenario-catalog-workspace--streamlined': streamlined }"
  >
    <header class="scenario-catalog-header">
      <div>
        <p class="eyebrow">{{ streamlined ? '总览' : mode === 'battle' ? '战役剧本' : '征服剧本' }}</p>
        <h2>{{ streamlined ? '剧本与规则' : mode === 'battle' ? '战役剧本目录' : '征服剧本目录' }}</h2>
        <p v-if="!streamlined">{{ mode === 'conquest'
          ? '这里管理征服入口图片、剧本资源与展示名称；地图内容统一在地图页编辑。'
          : '地图编辑已统一迁入地图页面；这里管理剧本资源与展示名称。' }}</p>
        <span v-else class="scenario-catalog-count">{{ allScenarios.length }} 个剧本</span>
      </div>
      <div class="scenario-catalog-actions">
        <label class="workspace-search">
          <Search :size="17" aria-hidden="true" />
          <span class="visually-hidden">搜索剧本</span>
          <input v-model="search" type="search" placeholder="搜索剧本名称" />
        </label>
        <ScenarioWorkspaceActionHost
          :mode="mode"
          :variant="streamlined ? 'create-only' : 'full'"
        />
      </div>
    </header>

    <div class="scenario-catalog-content">
      <CampaignGlobalRulesBar
        v-if="streamlined"
        :mode="mode"
      />
      <section v-if="mode === 'conquest' && !streamlined" class="scenario-catalog-visuals" aria-label="征服入口图片编辑">
        <ConquestButtonVisualPanel />
      </section>
      <section
        v-if="!streamlined && activeRuleArtifact"
        ref="ruleSection"
        class="scenario-catalog-rules"
        :aria-labelledby="`scenario-${mode}-rules-title`"
      >
        <header>
          <div>
            <p class="eyebrow">{{ streamlined ? '当前剧本' : mode === 'battle' ? '战役配置' : '征服配置' }}</p>
            <h3 :id="`scenario-${mode}-rules-title`">剧本规则</h3>
            <p>
              {{ displayIdentity(activeRuleArtifact).displayName }}
              · {{ activeRuleArtifact.scenario.fileName }}
            </p>
          </div>
          <span class="scenario-catalog-rule-map">
            <MapIcon :size="16" aria-hidden="true" />地图 #{{ activeRuleArtifact.scenario.mapId }}
          </span>
        </header>
        <ScenarioRuleHost
          v-if="!streamlined"
          :key="activeRuleArtifact.importId"
          :host-module-id="ruleHostModuleId"
          :mode="mode"
          :import-id="activeRuleArtifact.importId"
          :scenario="activeRuleArtifact.scenario"
          :eligibility="activeRuleArtifact.scenarioWorldWrapEligibility ?? null"
          :selected-map-area="null"
          :capabilities="activeRuleArtifact.capabilities ?? []"
          :rule-ids="configurableRuleIds"
        />
        <button class="button button--quiet" type="button" @click="resourceManagerOpen=true"><Plus :size="16"/>当前剧本资源</button>
      </section>
      <section
        v-else-if="!streamlined && allScenarios.length"
        class="scenario-catalog-rules scenario-catalog-rules--empty"
        aria-label="剧本规则配置"
      >
        <SlidersHorizontal :size="22" aria-hidden="true" />
        <div>
          <strong>选择剧本后配置规则</strong>
          <span>{{ streamlined ? '从剧本卡片打开规则设置。' : '从下方目录选择“配置规则”，在当前页面编辑运行、经济与收入规则。' }}</span>
        </div>
      </section>
      <div
        v-if="scenarios.length"
        class="scenario-catalog-list"
        :class="{ 'scenario-catalog-list--cards': streamlined }"
        :style="streamlined ? scenarioColumnStyle : undefined"
      >
        <template v-if="streamlined">
          <div
            class="scenario-catalog-column-header"
            :style="scenarioColumnStyle"
            aria-label="剧本列宽设置"
          >
            <div v-for="(column, index) in scenarioColumns" :key="column.id">
              <span>{{ column.label }}</span>
              <span
                class="scenario-catalog-column-resizer"
                role="separator"
                tabindex="0"
                aria-orientation="vertical"
                :aria-label="`调整${column.label}列宽`"
                :aria-valuemin="column.min"
                :aria-valuemax="column.max"
                :aria-valuenow="scenarioColumnWidths[index]"
                title="左右拖动调整列宽"
                @pointerdown="beginColumnResize(index, $event)"
                @keydown="resizeScenarioColumnByKeyboard(index, $event)"
              />
            </div>
          </div>
          <section
            v-for="group in scenarioGroups"
            :key="group.id"
            class="scenario-catalog-series"
            :aria-labelledby="`scenario-series-${group.id}`"
          >
            <header v-if="mode === 'battle'" class="scenario-catalog-series-header">
              <h3 :id="`scenario-series-${group.id}`">
                <button
                  type="button"
                  :aria-expanded="scenarioGroupExpanded(group.id)"
                  :aria-controls="`scenario-series-list-${group.id}`"
                  @click="toggleScenarioGroup(group.id)"
                  @contextmenu.prevent.stop="openSeriesContextMenu(group.id, $event)"
                >
                  <ChevronDown v-if="scenarioGroupExpanded(group.id)" :size="16" aria-hidden="true" />
                  <ChevronRight v-else :size="16" aria-hidden="true" />
                  {{ group.label }}
                </button>
              </h3>
              <span>{{ group.entries.length }} 个剧本</span>
            </header>
            <div
              v-show="mode !== 'battle' || scenarioGroupExpanded(group.id)"
              :id="`scenario-series-list-${group.id}`"
              class="scenario-catalog-series-list"
            >
              <article
                v-for="artifact in group.entries"
                :key="scenarioEntryId(artifact)"
                class="scenario-catalog-card"
                :class="{
                  'scenario-catalog-card--battle': mode === 'battle',
                  'scenario-catalog-card--conquest': mode === 'conquest',
                  'is-active': isActiveEntry(artifact),
                  'is-dragging': draggedEntryId === scenarioEntryId(artifact),
                  'is-drop-target': dropTargetEntryId === scenarioEntryId(artifact),
                  'is-drop-after': dropTargetEntryId === scenarioEntryId(artifact) && dropTargetAfter
                }"
                role="group"
                tabindex="0"
                :style="scenarioColumnStyle"
                :aria-current="isActiveEntry(artifact) ? 'true' : undefined"
                :aria-label="`选择剧本 ${displayIdentity(artifact).displayName}`"
                :data-scenario-entry-id="scenarioEntryId(artifact)"
                @click="selectScenarioCard(artifact)"
                @keydown.enter.self.prevent="selectScenarioCard(artifact)"
                @keydown.space.self.prevent="selectScenarioCard(artifact)"
                @contextmenu.prevent.stop="openContextMenu(artifact, $event)"
              >
                <div
                  class="scenario-catalog-order-controls"
                  @click.stop
                >
                  <button
                    class="scenario-catalog-drag-handle"
                    type="button"
                    :disabled="Boolean(workspace.busyAction)"
                    aria-label="按住并拖动调整剧本顺序"
                    title="按住并拖动调整顺序"
                    @click.stop.prevent
                    @pointerdown="beginScenarioReorder(artifact, $event)"
                  >
                    <GripVertical :size="17" aria-hidden="true" />
                  </button>
                  <button type="button" :disabled="scenarioMoveDisabled(artifact, -1)" aria-label="上移剧本" title="上移" @click="moveScenario(artifact, -1)">
                    <ArrowUp :size="15" aria-hidden="true" />
                  </button>
                  <button type="button" :disabled="scenarioMoveDisabled(artifact, 1)" aria-label="下移剧本" title="下移" @click="moveScenario(artifact, 1)">
                    <ArrowDown :size="15" aria-hidden="true" />
                  </button>
                </div>
                <div
                  class="scenario-catalog-card-visual"
                >
                  <ScenarioThumbnail
                    class="scenario-catalog-card-button-image"
                    :request="displayIdentity(artifact).thumbnailRequest"
                    :revision="imagePreviewRevision"
                    :alt="`${displayIdentity(artifact).displayName} 剧本缩略图`"
                  />
                  <span v-if="isActiveEntry(artifact)" class="scenario-catalog-card-active">当前</span>
                  <button class="icon-button scenario-catalog-card-menu" type="button" aria-label="剧本操作" title="剧本操作" @click="openCardMenu(artifact, $event)">
                    <EllipsisVertical :size="17" aria-hidden="true" />
                  </button>
                </div>
                <div class="scenario-catalog-card-copy">
                  <div class="scenario-catalog-card-title-row">
                    <strong :title="displayIdentity(artifact).displayName">{{ displayIdentity(artifact).displayName }}</strong>
                    <button
                      class="button button--quiet scenario-catalog-victory-button"
                      type="button"
                      :disabled="Boolean(workspace.busyAction) || (mode==='battle' && !battlePresentation(artifact))"
                      :aria-label="`调整 ${displayIdentity(artifact).displayName} 胜利条件`"
                      @click.stop="openVictoryConditions(artifact)"
                    >
                      <Target :size="14" aria-hidden="true" />胜利条件
                    </button>
                    <button
                      v-if="mode === 'conquest'"
                      class="button button--quiet scenario-catalog-country-style-button"
                      type="button"
                      :disabled="!canEditCountrySelectStyle(artifact)"
                      :aria-pressed="conquestCountrySelectStyle(artifact) === 'new'"
                      :title="conquestCountrySelectStyle(artifact) === 'new' ? '切换为原版选国页' : '启用欧三页面'"
                      @click.stop="toggleCountrySelectStyle(artifact)"
                    ><SlidersHorizontal :size="14" aria-hidden="true" />{{ conquestCountrySelectStyle(artifact) === 'new' ? '欧三页面' : '原版选国页' }}</button>
                    <button
                      v-if="mode === 'conquest' && conquestCountrySelectStyle(artifact) === 'new'"
                      class="icon-button scenario-catalog-country-design-button"
                      type="button"
                      aria-label="调整欧三页面"
                      title="调整欧三页面"
                      @click.stop="openCountrySelectDesigner(artifact)"
                    ><SlidersHorizontal :size="15" aria-hidden="true" /></button>
                    <button
                      v-if="mode === 'conquest'"
                      class="button button--quiet scenario-catalog-background-button"
                      type="button"
                      :disabled="conquestIndex(artifact) === null || Boolean(workspace.busyAction)"
                      @click.stop="openBackgroundDialog(artifact)"
                    ><ImageIcon :size="15" aria-hidden="true" />{{ conquestCountrySelectStyle(artifact) === 'new' ? '国家内容' : '背景图' }}</button>
                  </div>
                  <small :title="displayIdentity(artifact).xmlFileName">
                    <FileCode2 :size="13" aria-hidden="true" />{{ displayIdentity(artifact).xmlFileName }}
                  </small>
                  <small class="scenario-catalog-victory-summary" :title="battleVictorySummary(artifact)">
                    <Target :size="13" aria-hidden="true" />{{ battleVictorySummary(artifact) }}
                  </small>
                </div>
                <dl class="scenario-catalog-card-metrics">
                  <div><dt>国家</dt><dd>{{ scenarioCountryCount(artifact) }}</dd></div>
                  <div><dt>地块</dt><dd>{{ scenarioAreaCount(artifact) }}</dd></div>
                </dl>
                <div
                  class="scenario-catalog-card-bgm"
                  :class="{ 'is-empty': !scenarioBgmAssignment(artifact) }"
                  @click.stop
                >
                  <button
                    class="scenario-catalog-card-bgm-main"
                    type="button"
                    :aria-label="`设置 ${displayIdentity(artifact).displayName} 专属 BGM`"
                    @click="openBgmDialog(artifact)"
                  >
                    <Music2 :size="16" aria-hidden="true" />
                    <span>
                      <strong>专属 BGM</strong>
                      <small>{{ scenarioBgmLabel(artifact) }}</small>
                    </span>
                  </button>
                  <button
                    type="button"
                    :disabled="!scenarioBgmAssignment(artifact)"
                    :aria-pressed="previewingBgmEntryId === scenarioEntryId(artifact)"
                    aria-label="试听专属 BGM"
                    title="试听"
                    @click="previewingBgmEntryId = previewingBgmEntryId === scenarioEntryId(artifact) ? '' : scenarioEntryId(artifact)"
                  ><Volume2 :size="16" aria-hidden="true" /></button>
                </div>
                <footer class="scenario-catalog-card-rule-strip">
                  <div class="scenario-catalog-ai-actions">
                  <button
                    type="button"
                    :disabled="Boolean(workspace.busyAction) || (Boolean(loadingEntryId) && loadingEntryId !== scenarioEntryId(artifact))"
                    :aria-busy="loadingEntryId === scenarioEntryId(artifact)"
                    :aria-label="`设置 ${displayIdentity(artifact).displayName} 看海模式`"
                    @click.stop="openLlmRules(artifact, 'spectator')"
                  >
                    <span><strong>看海模式</strong><small>旁观 AI 对战</small></span>
                  </button>
                  <button
                    type="button"
                    :disabled="Boolean(workspace.busyAction) || (Boolean(loadingEntryId) && loadingEntryId !== scenarioEntryId(artifact))"
                    :aria-busy="loadingEntryId === scenarioEntryId(artifact)"
                    :aria-label="`设置 ${displayIdentity(artifact).displayName} 大模型指挥提示词`"
                    @click.stop="openLlmRules(artifact)"
                  >
                    <span><strong>大模型指挥</strong><small>提示词与人物</small></span>
                  </button>
                  </div>
                  <button
                    type="button"
                    :class="{ 'is-active': effectiveWorldWrap(artifact) === true }"
                    :disabled="ruleControlDisabled(artifact)"
                    :aria-busy="loadingEntryId === scenarioEntryId(artifact)"
                    :aria-pressed="effectiveWorldWrap(artifact) === true"
                    @click.stop="toggleWorldWrap(artifact)"
                  >
                    <span class="scenario-catalog-switch-indicator" aria-hidden="true"><span /></span>
                    <span><strong>地图循环</strong><small>{{ ruleSource(artifact, 'worldWrap') }}</small></span>
                  </button>
                  <button
                    class="scenario-catalog-maintenance-override"
                    type="button"
                    :class="{ 'is-active': standaloneMaintenanceEnabled(artifact) }"
                    :disabled="ruleControlDisabled(artifact)"
                    :aria-busy="rulePending(artifact)"
                    :aria-pressed="standaloneMaintenanceEnabled(artifact)"
                    @click.stop="toggleStandaloneMaintenance(artifact)"
                  >
                    <span class="scenario-catalog-switch-indicator" aria-hidden="true"><span /></span>
                    <span><strong>单独维护费</strong><small>{{ standaloneMaintenanceEnabled(artifact) ? '已覆盖全局' : '跟随全局' }}</small></span>
                  </button>
                  <div :class="{ 'is-active': effectiveMoneyEnabled(artifact) === true }">
                    <button
                      type="button"
                      :disabled="ruleControlDisabled(artifact) || !standaloneMaintenanceEnabled(artifact)"
                      :aria-busy="rulePending(artifact)"
                      :aria-pressed="effectiveMoneyEnabled(artifact) === true"
                      @click.stop="toggleMaintenance(artifact, 'money')"
                    ><CircleDollarSign :size="15" aria-hidden="true" /><span><strong>资金维护</strong><small>{{ ruleSource(artifact, 'maintenanceMoney') }}</small></span></button>
                    <label @click.stop>
                      <span class="visually-hidden">剧本资金维护费率</span>
                      <input type="number" min="0" max="100" step="1" :value="effectiveMoneyRate(artifact) ?? 10" :disabled="ruleControlDisabled(artifact) || !standaloneMaintenanceEnabled(artifact)" @change="updateMaintenanceRate(artifact, 'money', $event)" />
                      <span>%</span>
                    </label>
                  </div>
                  <div :class="{ 'is-active': effectiveIndustryEnabled(artifact) === true }">
                    <button
                      type="button"
                      :disabled="ruleControlDisabled(artifact) || !standaloneMaintenanceEnabled(artifact)"
                      :aria-busy="rulePending(artifact)"
                      :aria-pressed="effectiveIndustryEnabled(artifact) === true"
                      @click.stop="toggleMaintenance(artifact, 'industry')"
                    ><Factory :size="15" aria-hidden="true" /><span><strong>工业维护</strong><small>{{ ruleSource(artifact, 'maintenanceIndustry') }}</small></span></button>
                    <label @click.stop>
                      <span class="visually-hidden">剧本工业维护费率</span>
                      <input type="number" min="0" max="100" step="1" :value="effectiveIndustryRate(artifact) ?? 10" :disabled="ruleControlDisabled(artifact) || !standaloneMaintenanceEnabled(artifact)" @change="updateMaintenanceRate(artifact, 'industry', $event)" />
                      <span>%</span>
                    </label>
                  </div>
                  <div
                    class="scenario-catalog-fog-control"
                    :class="{ 'is-active': scenarioFog(artifact).enabled }"
                    @click.stop
                  >
                    <button
                      type="button"
                      :disabled="Boolean(workspace.busyAction) || fogPending(artifact) || !workspace.mapDisplayEditSupported"
                      :aria-busy="fogPending(artifact)"
                      :aria-pressed="scenarioFog(artifact).enabled"
                      @click="toggleScenarioFog(artifact)"
                    >
                      <span class="scenario-catalog-switch-indicator" aria-hidden="true"><span /></span>
                      <span><strong>战争迷雾</strong><small>{{ scenarioFog(artifact).enabled ? '已启用' : '未启用' }}</small></span>
                    </button>
                    <button
                      type="button"
                      :disabled="Boolean(workspace.busyAction) || fogPending(artifact) || !workspace.mapDisplayEditSupported"
                      :aria-label="`设置 ${displayIdentity(artifact).displayName} 战争迷雾颜色和透明度`"
                      @click="openFogDialog(artifact)"
                    >
                      <CloudFog :size="14" aria-hidden="true" />
                      {{ scenarioFog(artifact).color }} · {{ scenarioFog(artifact).opacityPercent }}%
                    </button>
                  </div>
                </footer>
                <ManagedAudioPreviewSource
                  v-if="previewingBgmEntryId === scenarioEntryId(artifact) && scenarioBgmAssignment(artifact)"
                  class="scenario-catalog-card-audio-preview"
                  :request="scenarioBgmRequest(artifact)"
                  :revision="audioPreviewRevision"
                  :label="`${displayIdentity(artifact).displayName} 专属 BGM`"
                  loading-label="正在读取专属 BGM"
                  unavailable-label="专属 BGM 不可用"
                  error-label="专属 BGM 读取失败"
                  @click.stop
                />
              </article>
            </div>
          </section>
        </template>
        <template v-else>
        <article
          v-for="artifact in scenarios"
          :key="scenarioEntryId(artifact)"
          class="scenario-catalog-row"
          :class="{ 'is-active': isActiveEntry(artifact) }"
          @contextmenu.prevent="openContextMenu(artifact, $event)"
        >
          <ScenarioThumbnail
            :request="displayIdentity(artifact).thumbnailRequest"
            :revision="imagePreviewRevision"
            :alt="`${displayIdentity(artifact).displayName} 剧本缩略图`"
            :replaceable="canReplaceThumbnail(artifact)"
            :replace-busy="replacingEntryId === scenarioEntryId(artifact)"
            replace-label="替换剧本缩略图"
            @replace="replaceThumbnail(artifact)"
          />
          <div class="scenario-catalog-copy">
            <strong>{{ displayIdentity(artifact).displayName }}</strong>
            <small><FileCode2 :size="13" aria-hidden="true" />{{ displayIdentity(artifact).xmlFileName }}</small>
          </div>
          <dl>
            <div><dt>地图</dt><dd>{{ scenarioMap(artifact) }}</dd></div>
            <div><dt>国家</dt><dd>{{ scenarioCountryCount(artifact) }}</dd></div>
            <div><dt>地块</dt><dd>{{ scenarioAreaCount(artifact) }}</dd></div>
          </dl>
          <div class="scenario-catalog-row-actions">
            <button
              class="button button--quiet"
              type="button"
              :disabled="Boolean(workspace.busyAction) || (mode === 'battle' && !battlePresentation(artifact))"
              :title="battleVictorySummary(artifact)"
              @click.stop="openVictoryConditions(artifact)"
            >
              <Target :size="17" aria-hidden="true" />胜利条件
            </button>
            <button
              class="button button--quiet"
              type="button"
              :disabled="Boolean(loadingEntryId) && loadingEntryId !== scenarioEntryId(artifact)"
              :aria-busy="loadingEntryId === scenarioEntryId(artifact)"
              :aria-pressed="isActiveRuleEntry(artifact)"
              @click="configureRules(artifact)"
            >
              <SlidersHorizontal :size="17" aria-hidden="true" />
              {{ loadingEntryId === scenarioEntryId(artifact)
                ? '正在读取'
                : isActiveRuleEntry(artifact) ? '正在配置' : '配置规则' }}
            </button>
            <button
              class="button button--primary"
              type="button"
              :disabled="Boolean(loadingEntryId) && loadingEntryId !== scenarioEntryId(artifact)"
              :aria-busy="loadingEntryId === scenarioEntryId(artifact)"
              @click="openMap(artifact)"
            >
              <MapIcon :size="17" aria-hidden="true" />在地图页编辑
            </button>
          </div>
        </article>
        </template>
      </div>
      <div v-else class="scenario-catalog-empty">
        <FileCode2 :size="28" aria-hidden="true" />
        <strong>{{ search ? '没有匹配的剧本' : '尚未载入剧本' }}</strong>
        <span>{{ search
          ? '尝试使用展示名称或剧本文件名搜索。'
          : '新建或载入剧本后，可在这里选择剧本并调整专属规则。' }}</span>
      </div>
      <p v-if="thumbnailError" class="scenario-catalog-thumbnail-error" role="alert">
        {{ thumbnailError }}
      </p>
    </div>

    <ScenarioRenameDialog
      v-if="renameTarget"
      :open="true"
      :current-name="displayIdentity(renameTarget).displayName"
      :xml-file-name="displayIdentity(renameTarget).xmlFileName"
      @close="renameTarget = null"
      @save="saveRename"
      :persist="saveRename"
    />
    <ScenarioRenameDialog
      v-if="renameSeries"
      :open="true"
      :current-name="seriesDisplayName(renameSeries)"
      :xml-file-name="renameSeries"
      title="重命名大战役"
      description="新的显示名称会同步到战役总览与界面页；系列资源代号保持不变。"
      field-label="大战役名称"
      source-label="系列代号"
      save-label="应用大战役名称"
      @close="renameSeries = null"
      @save="saveSeriesRename"
      :persist="saveSeriesRename"
    />
    <Teleport to="body">
      <div
        v-if="contextMenu"
        class="scenario-catalog-context-menu solid-surface"
        role="menu"
        :aria-label="`${displayIdentity(contextMenu.artifact).displayName} 剧本操作`"
        :style="{ left: `${contextMenu.x}px`, top: `${contextMenu.y}px` }"
        @pointerdown.stop
      >
        <button type="button" role="menuitem" @click="renameFromContextMenu">
          <PencilLine :size="16" aria-hidden="true" />重命名
        </button>
        <button
          v-if="canReplaceThumbnail(contextMenu.artifact)"
          type="button"
          role="menuitem"
          @click="replaceThumbnailFromContextMenu"
        >
          <ImagePlus :size="16" aria-hidden="true" />替换缩略图
        </button>
        <button
          v-if="canReplaceTitleImage(contextMenu.artifact)"
          type="button"
          role="menuitem"
          @click="replaceTitleFromContextMenu"
        >
          <ImagePlus :size="16" aria-hidden="true" />替换标题图片
        </button>
        <button
          v-if="mode === 'conquest' && conquestIndex(contextMenu.artifact) !== null"
          type="button"
          role="menuitem"
          @click="openBackgroundFromContextMenu"
        >
          <ImageIcon :size="16" aria-hidden="true" />{{ conquestCountrySelectStyle(contextMenu.artifact) === 'new' ? '编辑国家内容' : '查看或替换背景图' }}
        </button>
        <button
          v-if="mode === 'conquest' && conquestCountrySelectStyle(contextMenu.artifact) === 'new'"
          type="button"
          role="menuitem"
          @click="openCountrySelectDesigner(contextMenu.artifact)"
        >
          <SlidersHorizontal :size="16" aria-hidden="true" />调整欧三页面
        </button>
        <button
          type="button"
          role="menuitem"
          @click="openVictoryFromContextMenu"
        >
          <Target :size="16" aria-hidden="true" />调整胜利条件
        </button>
        <button
          v-if="streamlined"
          type="button"
          role="menuitem"
          @click="restoreGlobalRulesFromContextMenu"
        >
          <RotateCcw :size="16" aria-hidden="true" />恢复全局规则
        </button>
        <button class="is-danger" type="button" role="menuitem" @click="deleteFromContextMenu">
          <Trash2 :size="16" aria-hidden="true" />删除
        </button>
      </div>
    </Teleport>
    <Teleport to="body">
      <div
        v-if="seriesContextMenu"
        class="scenario-catalog-context-menu scenario-catalog-series-context-menu solid-surface"
        role="menu"
        :aria-label="`${seriesDisplayName(seriesContextMenu.series)} 大战役操作`"
        :style="{ left: `${seriesContextMenu.x}px`, top: `${seriesContextMenu.y}px` }"
        @pointerdown.stop
      >
        <button type="button" role="menuitem" @click="beginSeriesRename">
          <PencilLine :size="16" aria-hidden="true" />重命名大战役
        </button>
      </div>
    </Teleport>
    <Teleport to="body">
      <div
        v-if="reorderPointer?.active"
        class="scenario-catalog-reorder-ghost"
        :style="{
          left: `${reorderPointer.x + 12}px`,
          top: `${reorderPointer.y + 12}px`,
          width: `${Math.min(reorderPointer.width, 520)}px`
        }"
        role="status"
        aria-live="polite"
      >
        <GripVertical :size="17" aria-hidden="true" />
        <span>{{ reorderPointer.sourceLabel }}</span>
        <small>移动到目标位置后松开</small>
      </div>
    </Teleport>
    <Teleport to="body">
      <dialog
        ref="backgroundDialog"
        class="scenario-background-dialog solid-surface"
        aria-labelledby="scenario-background-dialog-title"
        @cancel.prevent="closeBackgroundDialog"
        @close="backgroundTarget = null"
      >
        <template v-if="backgroundTarget">
          <header>
            <div>
              <p class="eyebrow">{{ conquestCountrySelectStyle(backgroundTarget) === 'new' ? '欧三页面 · 国家内容' : '征服剧本背景' }}</p>
              <h2 id="scenario-background-dialog-title">
                {{ displayIdentity(backgroundTarget).displayName }}
              </h2>
            </div>
            <button
              class="icon-button"
              type="button"
              aria-label="关闭剧本内容窗口"
              title="关闭"
              @click="closeBackgroundDialog"
            >
              <X :size="18" aria-hidden="true" />
            </button>
          </header>
          <CountrySelectContentEditor
            v-if="conquestCountrySelectStyle(backgroundTarget) === 'new'"
            ref="countryContentEditor"
            :key="scenarioEntryId(backgroundTarget)"
            :scenario-import-id="loadedArtifact(backgroundTarget)?.importId ?? ''"
            :conquest-index="conquestIndex(backgroundTarget) ?? 0"
          />
          <template v-else>
          <div class="scenario-background-preview">
            <ManagedImageThumbnail
              :request="conquestBackgroundRequest(backgroundTarget)"
              :revision="imagePreviewRevision"
              :alt="`${displayIdentity(backgroundTarget).displayName} 内部背景图`"
              loading-label="正在读取背景图"
              unavailable-label="沿用游戏默认背景（未单独配置）"
              error-label="背景图读取失败"
            />
          </div>
          <footer>
            <span>未单独配置时沿用游戏默认背景；替换后仅应用于当前征服剧本。</span>
            <button
              class="button button--primary"
              type="button"
              :disabled="!canReplaceConquestBackground(backgroundTarget)
                || Boolean(replacingBackgroundEntryId)
                || Boolean(workspace.busyAction)"
              :aria-busy="replacingBackgroundEntryId === scenarioEntryId(backgroundTarget)"
              @click="replaceConquestBackground(backgroundTarget)"
            >
              <LoaderCircle
                v-if="replacingBackgroundEntryId === scenarioEntryId(backgroundTarget)"
                class="operation-spinner"
                :size="16"
                aria-hidden="true"
              />
              <ImagePlus v-else :size="16" aria-hidden="true" />
              替换背景图
            </button>
          </footer>
          </template>
        </template>
      </dialog>
    </Teleport>
    <Teleport to="body">
      <dialog
        ref="bgmDialog"
        class="scenario-bgm-dialog solid-surface"
        aria-labelledby="scenario-bgm-dialog-title"
        @cancel.prevent="closeBgmDialog"
        @close="bgmTarget = null"
      >
        <template v-if="bgmTarget">
          <header>
            <div>
              <p class="eyebrow">剧本专属 BGM</p>
              <h2 id="scenario-bgm-dialog-title">
                {{ displayIdentity(bgmTarget).displayName }}
              </h2>
            </div>
            <button
              class="icon-button"
              type="button"
              aria-label="关闭专属 BGM 窗口"
              title="关闭"
              @click="closeBgmDialog"
            >
              <X :size="18" aria-hidden="true" />
            </button>
          </header>
          <div class="scenario-bgm-dialog-content">
            <div class="scenario-bgm-current" :class="{ 'is-empty': !scenarioBgmAssignment(bgmTarget) }">
              <Music2 :size="22" aria-hidden="true" />
              <span>
                <small>当前专属音乐</small>
                <strong>{{ scenarioBgmLabel(bgmTarget) }}</strong>
              </span>
            </div>
            <ManagedAudioPreviewSource
              v-if="scenarioBgmAssignment(bgmTarget)"
              :request="scenarioBgmRequest(bgmTarget)"
              :revision="audioPreviewRevision"
              :label="`${displayIdentity(bgmTarget).displayName} 专属 BGM`"
              loading-label="正在读取专属 BGM"
              unavailable-label="专属 BGM 不可用"
              error-label="专属 BGM 读取失败"
            />
            <p v-else>
              当前没有设置专属 BGM，游戏会继续使用{{ mode === 'battle' ? '战役' : '征服' }}或全局音乐。
            </p>
          </div>
          <footer>
            <button
              v-if="scenarioBgmAssignment(bgmTarget)"
              class="button button--quiet is-danger"
              type="button"
              :disabled="Boolean(workspace.busyAction) || !workspace.battleMusicEditSupported"
              @click="removeScenarioBgm(bgmTarget)"
            >
              <Trash2 :size="16" aria-hidden="true" />移除专属 BGM
            </button>
            <span v-else />
            <div>
              <button class="button button--quiet" type="button" @click="closeBgmDialog">取消</button>
              <button
                class="button button--primary"
                type="button"
                :disabled="Boolean(workspace.busyAction) || !workspace.battleMusicEditSupported"
                :aria-busy="replacingBgmEntryId === scenarioEntryId(bgmTarget)"
                @click="replaceScenarioBgm(bgmTarget)"
              >
                <LoaderCircle
                  v-if="replacingBgmEntryId === scenarioEntryId(bgmTarget)"
                  class="operation-spinner"
                  :size="16"
                  aria-hidden="true"
                />
                <Music2 v-else :size="16" aria-hidden="true" />
                {{ scenarioBgmAssignment(bgmTarget) ? '选择音频并替换' : '选择专属音频' }}
              </button>
            </div>
          </footer>
        </template>
      </dialog>
    </Teleport>
    <Teleport to="body">
      <dialog
        ref="countrySelectDialog"
        class="scenario-country-select-dialog solid-surface"
        aria-labelledby="scenario-country-select-dialog-title"
        @cancel.prevent="closeCountrySelectDesigner"
        @close="countrySelectTarget = null"
      >
        <template v-if="countrySelectTarget">
          <header>
            <div>
              <p class="eyebrow">征服选国页面</p>
              <h2 id="scenario-country-select-dialog-title">
                {{ displayIdentity(countrySelectTarget).displayName }} · 欧三页面
              </h2>
            </div>
            <button
              class="icon-button"
              type="button"
              aria-label="关闭欧三页面调整窗口"
              title="关闭"
              @click="closeCountrySelectDesigner"
            ><X :size="18" aria-hidden="true" /></button>
          </header>
          <div class="scenario-country-select-dialog-content">
            <p v-if="countrySelectLoadPending || countrySelectLoading" role="status">正在载入选国页资源…</p>
            <div v-else-if="countrySelectError" role="alert">
              <p>{{ countrySelectError }}</p>
              <button class="button button--quiet" type="button" @click="countrySelectLoadPending = true">重新载入</button>
            </div>
            <CountrySelectInterfacePanel v-else ref="countrySelectPanel" new-only :scenario-import-id="loadedArtifact(countrySelectTarget)?.importId ?? ''" :conquest-index="conquestIndex(countrySelectTarget) ?? undefined" />
          </div>
        </template>
      </dialog>
    </Teleport>
    <ScenarioLlmRuleDialog
      v-if="llmTarget && llmScenarioArtifact"
      :artifact="llmScenarioArtifact"
      :title="displayIdentity(llmTarget).displayName"
      :module-id="ruleHostModuleId"
      :rule-id="dialogRuleId"
      @close="closeLlmRules"
    />
    <CampaignVictoryConditionsDialog
      v-if="mode === 'battle' && victoryBattle && victoryScenarioArtifact"
      :battle="victoryBattle"
      :scenario="victoryScenarioArtifact.scenario"
      :area-enable-state="victoryScenarioArtifact.scenarioAreaEnableState ?? null"
      @close="victoryTarget = null"
    />
    <ScenarioVictoryDialog v-if="mode === 'conquest' && victoryTarget && victoryScenarioArtifact" :scenario="victoryScenarioArtifact.scenario" :title="displayIdentity(victoryTarget).displayName" :module-id="ruleHostModuleId" @close="victoryTarget=null"/>
    <ResourceManagerDialog v-if="resourceManagerOpen && activeRuleArtifact" :scenario="activeRuleArtifact.scenario" :module-id="ruleHostModuleId" @close="resourceManagerOpen=false"/>
    <ConfirmDialog
      v-if="deleteTarget"
      title="删除剧本？"
      :description="`将删除“${displayIdentity(deleteTarget).displayName}”及其受控编辑副本。`"
      confirm-label="删除剧本"
      :busy="deleting"
      danger
      @close="closeDeleteDialog"
      @confirm="confirmDelete"
    />
    <Teleport to="body">
      <ScenarioFogOfWarDialog
        v-if="fogTarget"
        :scenario-id="scenarioFogId(fogTarget)"
        :scenario-name="displayIdentity(fogTarget).displayName"
        :value="scenarioFog(fogTarget)"
        :busy="fogPending(fogTarget) || Boolean(workspace.busyAction)"
        @close="fogTarget = null"
        @save="saveFogDialog"
        :persist="saveFogDialog"
      />
    </Teleport>
  </section>
</template>
