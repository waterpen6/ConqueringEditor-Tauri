<script setup lang="ts">
import {
  computed,
  nextTick,
  onActivated,
  onDeactivated,
  onMounted,
  onScopeDispose,
  ref,
  shallowRef,
  watch
} from "vue";
import {
  FileCode2,
  FolderInput,
  Map as MapIcon,
  MousePointerClick,
  Swords,
  X
} from "@lucide/vue";
import { extensionRuntimeDiagnostics } from "../../extension-diagnostics";
import { appLogger } from "../../services/app-logger";
import { useResizableSidebar } from "../../composables/use-resizable-sidebar";
import {
  mapContextActionRegistry,
  useMapContextActionHost,
  type MapContextArmyEffect,
  type MapContextArmyEffectOperation,
  type MapContextArmyMoveSelection,
  type MapContextArmyPlacementSelection,
  type MapContextMenuRequest
} from "../../map-context-actions";
import {
  activateMapContextShortcutTarget,
  syncMapContextShortcutCommands,
  type MapContextShortcutTarget
} from "../../map-context-actions/shortcuts";
import {
  mapToolRegistry,
  registerScenarioPropertyPanelCommandHost,
  registerScenarioQuickPaintCommandHost,
  useMapToolHost,
  type MapCanvasInteractionMode,
  type MapToolTranslate
} from "../../map-tools";
import {
  SCENARIO_AREA_BRUSH_CLOSED,
  SCENARIO_AREA_BRUSH_OPEN,
  SCENARIO_AREA_BRUSH_NEUTRAL,
  type ScenarioAreaBrushToolController
} from "../../map-tools/controllers/scenario-area-brush";
import type { GameObjectArmyHitTarget } from "../../rendering/game-scene-render-plan";
import type { ViewportOverlayLayer } from "../../rendering/viewport-overlays";
import {
  SCENARIO_CLOSED_AREA_RGBA,
  SCENARIO_NEUTRAL_AREA_RGBA,
  SCENARIO_TRANSPARENT_AREA_RGBA,
  scenarioCountryRgba
} from "../../rendering/scenario-visuals";
import {
  createScenarioArmyDraftFromPreset,
  scenarioArmyPresetCardEnabled,
  setScenarioArmyPresetCard,
  type ScenarioArmyPreset
} from "../../features/scenario-army-presets";
import { countryDisplayName, createDefaultCountry } from "../../features/countries/model";
import { isFactionAlliance } from "../../features/countries/alliance";
import {
  resolveCountryProfileProject,
  withCountryProfile,
  type CountryScenarioReference
} from "../../features/country-profiles/model";
import { useArmyDisplayNames } from "../../composables/use-army-display-names";
import {
  cloneScenarioAreaObjectState,
  createScenarioAreaObjectState,
  MAX_AREA_ARMIES
} from "../../features/scenario-objects/model";
import { scenarioEditorRegistry } from "../../scenario-editors";
import type { ViewportArea, ViewportPoint } from "../../services/viewport-patch";
import { useLocaleStore } from "../../stores/locale";
import { useScenarioArmyPresetStore } from "../../stores/scenario-army-presets";
import { useShellStore } from "../../stores/shell";
import { useWorkspaceStore } from "../../stores/workspace";
import { provideMapObjectTuning } from '../../composables/use-map-object-tuning';
import { workspaceLeaveGuardRegistry } from "../../workspace-leave-guards";
import type {
  AreaType,
  CanonicalScenarioArea,
  CanonicalScenarioCountry,
  CanonicalMapObjectScaleProject,
  MapEconomyBatchOperation,
  ScenarioTaxBatchOperation,
  ScenarioTaxBatchSelector,
  ScenarioAreaObjectState,
  ScenarioArmyDraft,
  ScenarioMode,
  ViewportLayer
} from "../../types/contracts";
import MapCanvas from "../map/MapCanvas.vue";
import MapContextMenu from "../map/MapContextMenu.vue";
import ArmyTypeThumbnail from "../common/ArmyTypeThumbnail.vue";
import CountryFlagThumbnail from "../common/CountryFlagThumbnail.vue";
import ScenarioAreaEconomySection from "./ScenarioAreaEconomySection.vue";
import ScenarioResourceEconomy from "../gameplay/ScenarioResourceEconomy.vue";
import { useResourceBuildingOverlays } from '../../composables/use-resource-building-overlays';
import ScenarioAreaTerrainSection from "./ScenarioAreaTerrainSection.vue";
import ScenarioAreaPassageSection from "./ScenarioAreaPassageSection.vue";
import { areaPassageNeighbors } from "../../features/maps/area-passage";
import { enqueueMapEdit } from "../../features/maps/map-edit-queue";
import { mapEditState } from "../../features/maps/map-edit-state";
import type { AreaPassageMode } from "../../types/contracts";
import { resolveMapCapability } from "../../stores/workspace/shared";
import type { ScenarioTerrainBrushToolController } from "../../map-tools/controllers/scenario-terrain-brush";
import ScenarioAreaGlobalActions from "./ScenarioAreaGlobalActions.vue";
import ScenarioArmyEditDialog from "./ScenarioArmyEditDialog.vue";
import ScenarioArmyModelPreview from "./ScenarioArmyModelPreview.vue";
import ScenarioArmyPresetDialog from "./ScenarioArmyPresetDialog.vue";
import ScenarioAllianceCreateDialog from "./ScenarioAllianceCreateDialog.vue";
import ScenarioCountryAddDialog from "./ScenarioCountryAddDialog.vue";
import ScenarioObjectEditor from "./ScenarioObjectEditor.vue";
import ScenarioArmyStackRail from "./ScenarioArmyStackRail.vue";
import ScenarioCountryOverridePanel from "./ScenarioCountryOverridePanel.vue";
import ScenarioWorkspaceActionHost from "./ScenarioWorkspaceActionHost.vue";
import DiscardChangesDialog from "../ui/DiscardChangesDialog.vue";

interface MapCanvasControls {
  getArea(areaId: number): ViewportArea | null;
  clearAreaBrushPreview(): void;
  commitTaxIncomeEditor(): void;
  fitToView(): void;
  focusCanvas(): void;
  zoomIn(): void;
  zoomOut(): void;
}

type TaxIncomeTarget = "scenario" | "global";

interface TaxIncomeChange {
  readonly areaId: number;
  readonly field: "tax" | "industry";
  readonly value: number;
}

interface PendingTaxIncomeChange extends TaxIncomeChange {
  readonly target: TaxIncomeTarget;
  readonly scenarioImportId: string;
  readonly scenarioId: string;
  readonly mapImportId: string;
  readonly mapId: number;
}

interface ScenarioObjectEditorControls {
  submit(): boolean;
  discard(): void;
  flush(): Promise<boolean>;
  reorderArmy(from: number, to: number): boolean;
  addArmy(army: ScenarioArmyDraft): boolean;
  updateArmy(index: number, army: ScenarioArmyDraft): boolean;
  removeArmy(index: number): boolean;
  reveal(sectionId?: string): void;
  revealArmy(index: number): void;
}

interface ScenarioAreaEconomyControls {
  submit(): boolean;
  discard(): void;
  flush(): Promise<boolean>;
  setAreaType(value: AreaType): void;
}

interface AllianceCreationRequest {
  readonly countryId: string;
  readonly importId: string;
}

interface ScenarioCustomCountryRequest {
  readonly id: string;
  readonly displayName: string;
  readonly flagPath: string;
  readonly copyFrom?: string;
}

const props = withDefaults(defineProps<{
  mode: ScenarioMode;
  embedded?: boolean;
  hostModuleId?: string;
  countryId?: string | null;
  scenarioImportId?: string;
  showTaxIncome?: boolean;
  displayScalePreviewPercent?: number | null;
  mapObjectScalePreview?: CanonicalMapObjectScaleProject | null;
}>(), {
  embedded: false,
  hostModuleId: undefined,
  countryId: null,
  scenarioImportId: "",
  showTaxIncome: false,
  displayScalePreviewPercent: null,
  mapObjectScalePreview: null
});
const emit = defineEmits<{
  "map-ready": [];
  "map-load-error": [message: string];
  "tax-mode-close": [];
}>();
const workspaceModuleId = props.hostModuleId
  ?? (props.mode === "conquest" ? "conquest" : "campaign");
const areaTransitionGuardIds = Object.freeze([
  `${workspaceModuleId}.scenario-area-draft`,
  `${workspaceModuleId}.scenario-tax-draft`,
  `${workspaceModuleId}.scenario-country-override`
]);
const workspace = useWorkspaceStore();
const objectTuningSession = provideMapObjectTuning(workspaceModuleId);
const tuningPanelHost = ref<HTMLElement | null>(null);
const armyRailCollapsed = ref(false);
watch(tuningPanelHost, host => { objectTuningSession.panelHost.value = host; });
const { displayArmyName } = useArmyDisplayNames();
const locale = useLocaleStore();
const shell = useShellStore();
const selectedAreaId = ref<number | null>(null);
const areaObjectDraft = ref<ScenarioAreaObjectState | null>(null);
const areaObjectDraftAreaId = ref<number | null>(null);
const selectedArmyIndex = ref<number | null>(null);
const editingArmyIndex = ref<number | null>(null);
const detailsOpen = ref(false);
const countryDetailsOpen = ref(false);
const taxIncomeTarget = ref<TaxIncomeTarget>("scenario");
const customResourceScope = ref<'scenario'|'global'>('scenario');
const mapCanvas = ref<MapCanvasControls | null>(null);
const areaEditor = ref<ScenarioObjectEditorControls | null>(null);
const areaEconomyEditor = ref<ScenarioAreaEconomyControls | null>(null);
const countryEditor = ref<{ submit(): boolean } | null>(null);
const inspectorScroll = ref<HTMLElement | null>(null);
watch(selectedAreaId, (_next, _previous, onCleanup) => {
  const scroll = inspectorScroll.value;
  if (!scroll || !detailsOpen.value) return;
  const top = scroll.scrollTop;
  let cancelled = false;
  onCleanup(() => { cancelled = true; });
  void nextTick(() => {
    if (!cancelled && inspectorScroll.value === scroll) scroll.scrollTop = top;
  });
});
const selectedMapArea = ref<ViewportArea | null>(null);
const selectedUnitCapacity = computed(() => selectedAreaId.value === null ? MAX_AREA_ARMIES : areaUnitCapacity(selectedAreaId.value));
function areaUnitCapacity(areaId: number, area?: ViewportArea | null): number {
  const imported = mapArtifact.value;
  const map = scenarioMap.value;
  return terrainBrushController.value?.unitCapacityOverrides.value[areaId]
    ?? (imported && map ? workspace.mapAreaDisplayProperties(imported.importId, map.mapId)[areaId]?.unitCapacity : undefined)
    ?? (area ?? (selectedMapArea.value?.id === areaId ? selectedMapArea.value : mapCanvas.value?.getArea(areaId)))?.unitCapacity
    ?? MAX_AREA_ARMIES;
}
const selectedAreaType = ref<AreaType>("normal");
const pendingAreaId = ref<number | null>(null);
const pendingMapArea = ref<ViewportArea | null>(null);
const contextActionError = ref("");
const shortcutMenuActionId = ref<string | null>(null);
const armyPlacement = ref<MapContextArmyPlacementSelection | null>(null);
const armyBrushRadiusPercent = ref(6.25);
const presetDialogBrush = ref(false);
const armyMoveMode = ref(false);
const armyMove = ref<MapContextArmyMoveSelection | null>(null);
const armyMoveIds = ref<string[]>([]);
const armyMoveHoverAreaId = ref<number | null>(null);
const armyEffectMode = ref<MapContextArmyEffect | null>(null);
const armyEffectOperation = ref<MapContextArmyEffectOperation>("add");
const armyDeleteMode = ref(false);
const presetDialogCountryId = ref("");
const stackAddTarget = ref<{
  session: number;
  importId: string;
  fileName: string;
  areaId: number;
  countryId: string;
} | null>(null);
const stackAddError = ref("");
const allianceCreationRequest = ref<AllianceCreationRequest | null>(null);
const countryAdditionOpen = ref(false);
const countryAdditionError = ref("");
const countryMembershipSaving = ref(false);
const showBlockedEdges = ref(false);
const showPassage = ref(false);
const linkPreviewAreaId = ref<number | null>(null);
const linkPreviewError = ref("");
const blockedEdgeFlashBright = ref(true);
const restoringPassability = ref(false);
const armyPlacementBusy = ref(false);
const armyPlacementCursor = ref({ x: 0, y: 0, visible: false });
let areaSelectionRequestId = 0;
let armyPlacementRequestId = 0;
let areaSelectionTargetId: number | null = null;
const CONTEXT_ACTION_ERROR_VISIBLE_MS = 4_000;
let contextActionErrorTimer: ReturnType<typeof setTimeout> | null = null;
let blockedEdgeFlashTimer: ReturnType<typeof setInterval> | null = null;

watch(contextActionError, (message) => {
  if (contextActionErrorTimer) clearTimeout(contextActionErrorTimer);
  contextActionErrorTimer = null;
  if (message && workspace.errorMessage === message) {
    workspace.errorMessage = "";
  }
  if (!message) return;
  contextActionErrorTimer = setTimeout(() => {
    if (contextActionError.value === message) contextActionError.value = "";
    contextActionErrorTimer = null;
  }, CONTEXT_ACTION_ERROR_VISIBLE_MS);
});
onScopeDispose(() => {
  if (contextActionErrorTimer) clearTimeout(contextActionErrorTimer);
  if (blockedEdgeFlashTimer) clearInterval(blockedEdgeFlashTimer);
});
watch(showBlockedEdges, (visible) => {
  if (blockedEdgeFlashTimer) clearInterval(blockedEdgeFlashTimer);
  blockedEdgeFlashTimer = null;
  blockedEdgeFlashBright.value = true;
  if (!visible || window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;
  blockedEdgeFlashTimer = setInterval(() => {
    blockedEdgeFlashBright.value = !blockedEdgeFlashBright.value;
  }, 520);
});
const {
  adjust: adjustCountryPane,
  beginResize: beginCountryPaneResize,
  layoutStyle: countryPaneLayoutStyle,
  reset: resetCountryPane,
  width: countryPaneWidth
} = useResizableSidebar({
  storageKey: "conquering-editor.scenario.country-pane-width",
  initialWidth: 410,
  minWidth: 96,
  maxWidth: 10_000,
  cssVariable: "--scenario-country-pane-width",
  direction: 1
});
const {
  adjust: adjustInspectorPane,
  beginResize: beginInspectorPaneResize,
  layoutStyle: inspectorPaneLayoutStyle,
  reset: resetInspectorPane,
  width: inspectorPaneWidth
} = useResizableSidebar({
  storageKey: "conquering-editor.scenario.inspector-pane-width",
  initialWidth: 410,
  minWidth: 96,
  maxWidth: 10_000,
  cssVariable: "--scenario-inspector-pane-width",
  direction: -1
});
const scenarioLayoutStyle = computed(() => ({
  ...countryPaneLayoutStyle.value,
  ...inspectorPaneLayoutStyle.value
}));
const mapLayers: ViewportLayer[] = ["areas", "labels"];
const translate: MapToolTranslate = (key, params = {}, fallback) =>
  locale.t(key, params, fallback);
const toolHost = useMapToolHost(mapToolRegistry, {
  workspace,
  surface: {
    kind: "scenario",
    mode: props.mode,
    get scenarioImportId() { return props.scenarioImportId || undefined; },
    hostModuleId: workspaceModuleId
  },
  translate,
  localizeMessage: (message) => locale.localizeMessage(message)
});

const artifact = computed(() => props.scenarioImportId
  ? workspace.importedScenarioArtifacts.find(
      (candidate) => candidate.importId === props.scenarioImportId
    ) ?? null
  : workspace.importedScenarioArtifact
);
const scenario = computed(() => {
  const value = artifact.value?.scenario;
  return value?.mode === props.mode ? value : null;
});
const scenarioObjectEditable = computed(() => artifact.value?.capabilities.some(
  capability => capability.capability === "scenario-object-edit" && capability.status === "supported"
) ?? false);
const selectedAreaOwnerName = computed(() => {
  const owner = scenario.value?.countries.find(country => country.id === selectedArea.value?.countryId);
  return owner ? countryDisplayName(owner, owner.id,
    workspace.countryProfiles?.profiles.find(profile => profile.country.id === owner.id)?.displayName ?? '')
    : t("editor.no-country", {}, "无所属国家");
});
const taxIncomeOverrides = computed(() => {
  const imported = mapArtifact.value, map = scenarioMap.value;
  const shared = imported && map ? workspace.mapAreaDisplayProperties(imported.importId, map.mapId) : {};
  const overrides = taxIncomeTarget.value === "scenario" && scenario.value?.taxRules.mode === "independent"
    ? scenario.value.taxRules.overrides : {};
  const result: Record<string, { tax: number | null; industry: number | null }> = {};
  for (const [id, area] of Object.entries(shared)) result[id] = { tax: area.tax, industry: area.industry };
  for (const [id, area] of Object.entries(overrides)) result[id] = {
    tax: area.tax ?? result[id]?.tax ?? null, industry: area.industry ?? result[id]?.industry ?? null
  };
  return result;
});

function normalizedArtifactPath(value: string): string {
  return value.replace(/\\/gu, "/").replace(/\/+$/gu, "").toLocaleLowerCase();
}

const countryProfileReferences = computed<ReadonlyMap<string, readonly CountryScenarioReference[]>>(() => {
  const references = new Map<string, Map<string, CountryScenarioReference>>();
  const put = (countryId: string, scenarioKey: string, reference: CountryScenarioReference): void => {
    const countryReferences = references.get(countryId) ?? new Map<string, CountryScenarioReference>();
    countryReferences.set(scenarioKey, reference);
    references.set(countryId, countryReferences);
  };

  for (const resource of workspace.scenarioResources) {
    const scenarioKey = normalizedArtifactPath(resource.artifactPath);
    for (const summary of resource.countries) {
      put(summary.country.id, scenarioKey, {
        importId: "",
        scenarioFileName: resource.fileName,
        scenarioId: resource.fileName,
        country: { ...summary.country }
      });
    }
  }

  for (const candidate of workspace.importedScenarioArtifacts) {
    if (!candidate.scenario) continue;
    const scenarioKey = normalizedArtifactPath(candidate.artifactPath) || `import:${candidate.importId}`;
    for (const country of candidate.scenario.countries) {
      put(country.id, scenarioKey, {
        importId: candidate.importId,
        scenarioFileName: candidate.scenario.fileName || candidate.artifactPath,
        scenarioId: candidate.scenario.id,
        country: { ...country }
      });
    }
  }

  return new Map([...references].map(([countryId, entries]) => [
    countryId,
    [...entries.values()].sort((left, right) =>
      left.scenarioFileName.localeCompare(right.scenarioFileName, "zh-CN")
    )
  ]));
});
const countryProfileProject = computed(() => resolveCountryProfileProject(
  workspace.countryProfiles,
  workspace.importedScenarioArtifacts.flatMap((candidate) => candidate.scenario
    ? [{
        importId: candidate.importId,
        artifactPath: candidate.artifactPath,
        scenario: candidate.scenario
      }]
    : []),
  countryProfileReferences.value
));
const allianceCreationScenario = computed(() => {
  const request = allianceCreationRequest.value;
  if (!request) return null;
  return workspace.importedScenarioArtifacts.find(
    (candidate) => candidate.importId === request.importId
  )?.scenario ?? null;
});
const selectedArea = computed<CanonicalScenarioArea | null>(() => {
  const current = scenario.value;
  if (!current || selectedAreaId.value === null) return null;
  const configured = current.areas[String(selectedAreaId.value)];
  if (configured) return configured;
  if (selectedMapArea.value?.id !== selectedAreaId.value) return null;
  
  return {
    id: selectedAreaId.value,
    countryId: "",
    construction: { kind: "none", level: 0 },
    installation: "none",
    armies: []
  };
});
const selectedAreaObjectState = computed(() => {
  const area = selectedArea.value;
  if (!area) return null;
  return areaObjectDraftAreaId.value === area.id && areaObjectDraft.value
    ? areaObjectDraft.value
    : createScenarioAreaObjectState(area);
});
const editingArmy = computed(() => {
  const index = editingArmyIndex.value;
  return index === null ? null : selectedAreaObjectState.value?.armies[index] ?? null;
});
const previewScenario = scenario;
const selectedAreaCountry = computed(() => {
  const currentArea = selectedArea.value;
  if (!currentArea?.countryId) return null;
  return scenario.value?.countries.find((country) => country.id === currentArea.countryId) ?? null;
});
const countryPanelCountryId = computed(() => selectedArea.value?.countryId || "");
const busy = computed(() =>
  armyPlacementBusy.value
  || workspace.busyAction === "replace-scenario-area-objects"
  || workspace.busyAction === "set-scenario-area-country"
  || workspace.busyAction === "set-scenario-area-enabled"
  || workspace.busyAction === "set-scenario-countries-alliance"
  || workspace.busyAction === "paint-scenario-areas"
  || workspace.busyAction === "put-scenario-country"
  || workspace.busyAction === "replace-country-profiles"
  || workspace.busyAction === "set-scenario-tax-rules"
  || workspace.busyAction === "apply-scenario-tax-batch"
  || workspace.busyAction === "apply-map-economy-batch"
  || workspace.busyAction === "apply-scenario-area-batch"
);
const movingArmy = computed(() => {
  const selection = armyMove.value;
  const sourceArea = selection
    ? scenario.value?.areas[String(selection.sourceAreaId)]
    : null;
  return sourceArea?.armies.find(
    (army) => army.instanceId === selection?.sourceArmyInstanceId
  ) ?? null;
});
const movingArmyAlliance = computed(() => {
  const countryId = armyMove.value?.countryId;
  return scenario.value?.countries.find((country) => country.id === countryId)?.alliance || "n";
});
const activeArmyEffectLabel = computed(() => {
  switch (armyEffectMode.value) {
    case "attack": return "攻击增益";
    case "defense": return "防御增益";
    case "transport": return "运输船增益";
    case "rank": return "军衔";
    default: return "";
  }
});
const activeArmyEffectActionLabel = computed(() => {
  if (!armyEffectMode.value) return "";
  if (armyEffectMode.value === "rank") {
    return armyEffectOperation.value === "remove" ? "降低军衔" : "升级军衔";
  }
  return `${armyEffectOperation.value === "remove" ? "去除" : "添加"}${activeArmyEffectLabel.value}`;
});
const activeArmyCursor = computed(() => {
  if (armyPlacement.value) {
    return {
      kind: "placement" as const,
      countryId: armyPlacement.value.countryId,
      armyType: armyPlacement.value.preset.unitType,
      label: `正在连续放置${displayArmyName(armyPlacement.value.preset.unitType, armyPlacement.value.countryId)}`
    };
  }
  if (armyMove.value && movingArmy.value) {
    return {
      kind: "move" as const,
      countryId: armyMove.value.countryId,
      armyType: armyMove.value.armyType,
      label: armyMoveIds.value.length > 1 ? `正在移动 ${armyMoveIds.value.length} 个兵模`
        : `正在移动${displayArmyName(armyMove.value.armyType, armyMove.value.countryId)}`
    };
  }
  return null;
});
const prefix = computed(() => `${props.mode === "conquest" ? "conquest" : "campaign"}.scenario`);
const mapArtifact = computed(() => artifact.value
  ? workspace.projectArtifactForScenario(artifact.value) : null);
const scenarioMap = computed(() => {
  const currentScenario = scenario.value;
  if (!currentScenario) return null;
  return mapArtifact.value?.maps.find((map) => map.mapId === currentScenario.mapId) ?? null;
});
const blockedEdges = computed(() => scenarioMap.value?.blockedEdges ?? []);
const passageState = computed(() => mapEditState(workspace, workspace.projectSessionGeneration,
  `${workspace.projectSessionGeneration}:${mapArtifact.value?.importId}:${scenarioMap.value?.mapId}`));
const passageError = computed(() => passageState.value.passageError.value);
const passageNeighbors = computed(() => {
  const areaId = selectedAreaId.value;
  if (areaId === null) return [];
  const neighbors = areaPassageNeighbors(scenarioMap.value, areaId, artifact.value?.scenarioAreaEnableState?.enabledAreas);
  const imported = mapArtifact.value;
  const map = scenarioMap.value;
  const projected = imported && map ? workspace.mapAreaDisplayProperties(imported.importId, map.mapId) : {};
  return neighbors.map(neighbor => ({ ...neighbor,
    outgoingCost: neighbor.outgoingOverride ? neighbor.outgoingCost : projected[neighbor.areaId]?.movementCost ?? neighbor.outgoingCost,
    incomingCost: neighbor.incomingOverride ? neighbor.incomingCost : projected[areaId]?.movementCost ?? neighbor.incomingCost
  }));
});
const passageDisabled = computed(() => passageCapability.value?.status !== "supported"
  || Boolean(workspace.busyAction && !["apply-map-economy-batch", "set-area-passage", "set-area-link"].includes(workspace.busyAction)));
const linkCapability = computed(() => mapArtifact.value && scenarioMap.value
  ? resolveMapCapability(mapArtifact.value, scenarioMap.value, "topology-physical-edit") : null);
const linkAreaIds = computed(() => Object.keys(scenarioMap.value?.adjacency ?? {}).map(Number));
const passageCapability = computed(() => mapArtifact.value && scenarioMap.value
  ? resolveMapCapability(mapArtifact.value, scenarioMap.value, "topology-block-edit") : null);
async function updateAreaLink(neighborId: number, mode: AreaPassageMode | null): Promise<void> {
  const map = scenarioMap.value, imported = mapArtifact.value, areaId = selectedAreaId.value;
  if (!map || !imported || areaId === null || passageDisabled.value || linkCapability.value?.status !== "supported") return;
  const editState = passageState.value, session = workspace.projectSessionGeneration;
  editState.passageError.value = "";
  showPassage.value = true;
  try {
    const saved = await workspace.setAreaLink(imported.importId, map.mapId, areaId, neighborId, mode);
    if (!saved && session === workspace.projectSessionGeneration) editState.passageError.value = workspace.topologyEditError || "地块链接保存失败，修改未写入。";
  } catch (cause) {
    if (session === workspace.projectSessionGeneration) editState.passageError.value = cause instanceof Error ? cause.message : "地块链接保存失败";
  }
}
async function updatePassageCost(fromAreaId: number, toAreaId: number, cost: number | null): Promise<void> {
  const map = scenarioMap.value;
  const imported = mapArtifact.value;
  if (!map || !imported || passageDisabled.value) return;
  const editState = passageState.value;
  const session = workspace.projectSessionGeneration;
  editState.passageError.value = "";
  try {
    const saved = await workspace.updateSelectedArea({ entryCost: { fromAreaId, cost } },
      { importId: imported.importId, mapId: map.mapId, areaId: toAreaId });
    if (!saved && session === workspace.projectSessionGeneration) editState.passageError.value = workspace.areaEditError || "方向行动力费用保存失败";
  } catch (cause) {
    if (session === workspace.projectSessionGeneration) editState.passageError.value = cause instanceof Error ? cause.message : "方向行动力费用保存失败";
  }
}
async function updatePassage(neighborId: number, mode: AreaPassageMode): Promise<void> {
  const map = scenarioMap.value;
  const imported = mapArtifact.value;
  const areaId = selectedAreaId.value;
  if (!map || !imported || areaId === null || passageDisabled.value) return;
  const session = workspace.projectSessionGeneration;
  const editState = passageState.value;
  editState.passageError.value = "";
  try {
    const saved = await enqueueMapEdit(workspace,
      () => workspace.setAreaPassage(imported.importId, map.mapId, areaId, neighborId, mode));
    if (!saved && session === workspace.projectSessionGeneration) {
      editState.passageError.value = workspace.topologyEditError || "通行关系保存失败，已恢复保存前的状态，请重试。";
    }
  } catch (cause) {
    if (session === workspace.projectSessionGeneration) {
      editState.passageError.value = cause instanceof Error ? cause.message : "通行关系保存失败，请重试。";
    }
  }
}
const scenarioTaxEditable = computed(() => {
  const capabilities = artifact.value?.capabilities ?? [];
  return capabilities.some(
    (entry) => entry.capability === "scenario-tax-edit" && entry.status === "supported"
  );
});
const scenarioIncomeEditable = computed(() => {
  const capabilities = artifact.value?.capabilities ?? [];
  return scenarioTaxEditable.value && capabilities.some(
    (entry) => entry.capability === "scenario-tax-override-edit" && entry.status === "supported"
  );
});
const scenarioCountryEditable = computed(() => (artifact.value?.capabilities ?? []).some(
  (entry) => entry.capability === "scenario-area-country-edit" && entry.status === "supported"
));
const scenarioAreaEnableEditable = computed(() => (artifact.value?.capabilities ?? []).some(
  (entry) => entry.capability === "scenario-area-enable-edit" && entry.status === "supported"
));
const globalIncomeEditable = computed(() => {
  const importedMap = mapArtifact.value;
  const map = scenarioMap.value;
  if (!importedMap?.artifactKind.startsWith("native-package-") || !map) return false;
  return Boolean(
    importedMap
    && workspace.mapCapability(importedMap.importId, map.mapId, "area-property-edit")?.status
      === "supported"
  );
});
const taxIncomeTargetAvailable = computed(() =>
  taxIncomeTarget.value === "scenario"
    ? scenarioIncomeEditable.value
    : globalIncomeEditable.value
);
const taxIncomeWriteActive = computed(() =>
  workspace.busyAction === "apply-scenario-tax-batch"
  || workspace.busyAction === "apply-map-economy-batch"
);
const taxIncomeBlockedByBusy = computed(() =>
  workspace.busyAction !== null && !taxIncomeWriteActive.value
);
const mapInteractionMode = computed<MapCanvasInteractionMode>(() => {
  if (armyPlacement.value) return armyPlacement.value.brush ? "area-brush" : "area-target";
  if (armyEffectMode.value || armyDeleteMode.value) return "army-select";
  if (armyMoveMode.value) return armyMove.value ? "area-target" : "army-select";
  if (props.showTaxIncome) return "navigate";
  return toolHost.interactionMode.value;
});
const mapInteractionDisabled = computed(() => {
  if (armyPlacement.value) return Boolean(workspace.busyAction
    && workspace.busyAction !== "place-scenario-armies") || !scenarioObjectEditable.value;
  if (props.showTaxIncome && !armyEffectMode.value && !armyDeleteMode.value && !armyMoveMode.value) {
    return armyPlacementBusy.value
      || taxIncomeBlockedByBusy.value
      || (!scenarioIncomeEditable.value && !globalIncomeEditable.value);
  }
  return toolHost.interactionDisabled.value || armyPlacementBusy.value;
});

function normalizeTaxIncomeTarget(): void {
  if (taxIncomeTargetAvailable.value) return;
  const nextTarget = scenarioIncomeEditable.value
    ? "scenario"
    : globalIncomeEditable.value
      ? "global"
      : "scenario";
  if (nextTarget === taxIncomeTarget.value) return;
  mapCanvas.value?.commitTaxIncomeEditor();
  taxIncomeTarget.value = nextTarget;
}

function setTaxIncomeTarget(target: TaxIncomeTarget): void {
  if (target === "scenario" && !scenarioIncomeEditable.value) return;
  if (target === "global" && !globalIncomeEditable.value) return;
  mapCanvas.value?.commitTaxIncomeEditor();
  taxIncomeTarget.value = target;
}
const areaTypeDisabled = computed(() =>
  !selectedMapArea.value
  || busy.value
  || (!scenarioIncomeEditable.value && !globalIncomeEditable.value)
);
const scenarioDisplayScale = computed(() => {
  if (props.displayScalePreviewPercent !== null) {
    return props.displayScalePreviewPercent / 100;
  }
  const mapDisplay = workspace.mapDisplay;
  const current = scenario.value;
  if (!mapDisplay || !current) return 1;
  const override = mapDisplay.scenarioOverrides.find(
    (entry) => entry.scenarioId === current.fileName
  );
  return (override?.scalePercent ?? mapDisplay.globalScalePercent) / 100;
});
const objectAtlas = computed(() => workspace.countryVisuals?.atlases.find(
  (atlas) => atlas.descriptorFile === "army_hd.xml"
) ?? null);
const gameScene = computed(() => ({
  scenarioIdentity: artifact.value?.importId,
  visualResourceError: !objectAtlas.value
    ? workspace.projectCapabilities.find((entry) => entry.capability === "country-visual-working-copy" && entry.status !== "supported")?.message
      || "兵模、建筑与旗帜图集 army_hd.xml 尚未载入，请检查工程资源后重新载入。"
    : !workspace.armyDefinitions && Object.values(previewScenario.value?.areas ?? {}).some((area) => area.armies.length > 0)
      ? "兵种定义尚未载入，请检查 armydef.xml 后重新载入。" : resourceBuildingOverlays.errors.value[0],
  visualResourcesPending: resourceBuildingOverlays.pending.value,
  areaProperties: mapArtifact.value && scenarioMap.value
    ? workspace.mapAreaDisplayProperties(mapArtifact.value.importId, scenarioMap.value.mapId) : undefined,
  objectAtlas: objectAtlas.value,
  flagAtlas: workspace.countryVisuals?.atlases.find(atlas => atlas.descriptorFile === "flag_hd.xml") ?? null,
  resourceBuildingAreaIds: resourceBuildingOverlays.areaIds.value,
  resourceBuildingMarkers: resourceBuildingOverlays.layoutMarkers.value,
  resourceBuildingIds: resourceBuildingOverlays.layoutIds.value,
  mapObjectScale: props.mapObjectScalePreview ?? workspace.mapObjectScale,
  scenario: previewScenario.value,
  areaEnableState: artifact.value?.scenarioAreaEnableState ?? null,
  adjacency: scenarioMap.value?.adjacency ?? null,
  passageDisplay: showPassage.value && selectedAreaId.value !== null
    ? { selectedId: selectedAreaId.value, neighbors: passageNeighbors.value, wrapX: scenarioMap.value?.wrapX === true } : null,
  armyDefinitions: workspace.armyDefinitions,
  
  fogOfWar: null,
  viewerCountryId: null
}));
const resourceBuildingOverlays = useResourceBuildingOverlays(previewScenario, () => artifact.value?.scenarioAreaEnableState?.enabledAreas, () => props.mapObjectScalePreview ?? workspace.mapObjectScale);
const scenarioOverlayState = computed(() => {
  void scenarioEditorRegistry.revision.value;
  const currentScenario = previewScenario.value;
  const resources = resourceBuildingOverlays.layer.value;
  const layers: ViewportOverlayLayer[] = [objectTuningSession.isVisible('construction') ? resources : { ...resources, markers: [] }];
  const errors: string[] = [...resourceBuildingOverlays.errors.value];
  if (!currentScenario) return { layers, errors, markerCount: 0 };
  const countries = new Map(
    currentScenario.countries.map((country) => [country.id, country] as const)
  );
  const enabledAreas = artifact.value?.scenarioAreaEnableState?.enabledAreas;
  layers.push({
    id: `scenario-${props.mode}-country-ownership`,
    order: -1_000,
    markers: [],
    areaFills: Object.values(currentScenario.areas).map((area) => {
      const country = countries.get(area.countryId);
      return {
        areaId: area.id,
        rgba: enabledAreas?.[area.id] === false
          ? SCENARIO_CLOSED_AREA_RGBA
          : !area.countryId
            ? SCENARIO_NEUTRAL_AREA_RGBA
            : country
              ? scenarioCountryRgba(country)
              : SCENARIO_TRANSPARENT_AREA_RGBA
      };
    })
  });
  if (showBlockedEdges.value && blockedEdges.value.length) {
    const areaIds = new Set<number>();
    for (const edge of blockedEdges.value) {
      areaIds.add(edge.left);
      areaIds.add(edge.right);
    }
    layers.push({
      id: `scenario-${props.mode}-blocked-edges`,
      order: 9_000,
      markers: [],
      areaFills: [...areaIds].map((areaId) => ({
        areaId,
        rgba: blockedEdgeFlashBright.value ? 0xff3e2c9c : 0xffb13a46
      })),
      boundaryEdges: blockedEdges.value.map((edge) => ({
        id: `blocked-${edge.left}-${edge.right}`,
        leftAreaId: edge.left,
        rightAreaId: edge.right,
        tone: blockedEdgeFlashBright.value ? "crimson" as const : "brass" as const,
        label: `地块 ${edge.left} 与 ${edge.right} 通行已阻断`
      }))
    });
  }
  for (const contribution of scenarioEditorRegistry.list(props.mode)) {
    if (objectAtlas.value && ["structure", "armies"].includes(contribution.id)) continue;
    if (!contribution.viewportMarkers) continue;
    try {
      const markers = contribution.viewportMarkers(currentScenario);
      if (!Array.isArray(markers)) {
        throw new Error("viewportMarkers 必须返回 marker 数组。");
      }
      layers.push({
        id: `scenario-${props.mode}-${contribution.id}`,
        order: contribution.order,
        markers
      });
    } catch (error) {
      errors.push(
        `${contribution.label}: ${error instanceof Error ? error.message : String(error)}`
      );
    }
  }
  return {
    layers,
    errors,
    markerCount: layers.reduce((count, layer) => count + layer.markers.length, 0)
  };
});
const contextMenu = useMapContextActionHost({
  registry: mapContextActionRegistry,
  createContext: (request, signal) => ({
    workspace,
    surface: {
      kind: "scenario",
      importId: artifact.value?.importId ?? "",
      scenarioId: scenario.value?.id ?? "",
      mode: props.mode,
      mapId: scenario.value?.mapId ?? -1,
      hostModuleId: workspaceModuleId
    },
    area: request.area,
    point: request.point,
    activeToolId: toolHost.activeToolId.value,
    signal,
    translate,
    getToolState: (id) => {
      const tool = toolHost.tools.value.find((entry) => entry.contribution.id === id);
      return tool
        ? {
            active: toolHost.activeToolId.value === id,
            disabled: tool.controller.disabled.value,
            disabledReason: tool.controller.disabledReason.value
          }
        : null;
    },
    selectArea: (area) => onMapAreaActivate(area),
    revealAreaDetails: revealSelectedAreaDetails,
    beginArmyPlacement,
    beginArmyMove,
    beginArmyEffect,
    beginArmyDelete,
    beginObjectTuning: () => {
      stopArmyInteraction();
      toolHost.reset();
      detailsOpen.value = false;
      objectTuningSession.surface.value = 'map';
      objectTuningSession.active.value = true;
    },
    activeArmyEffect: armyEffectMode.value,
    activeArmyEffectOperation: armyEffectOperation.value,
    configureArmyPreset,
    configureAllianceCreation,
    configureCountryAddition,
    activateTool: (id, restart = false) =>
      restart ? toolHost.restart(id) : toolHost.activate(id),
    readToolOption: (id, optionId) => toolHost.readOption(id, optionId),
    configureTool: (id, optionId, value) => toolHost.configure(id, optionId, value),
    activateArea: (area) => toolHost.onAreaActivate(area),
    fitToView: () => mapCanvas.value?.fitToView(),
    zoomIn: () => mapCanvas.value?.zoomIn(),
    zoomOut: () => mapCanvas.value?.zoomOut()
  }),
  onIssue: (issue) => {
    extensionRuntimeDiagnostics.report({
      ownerId: issue.actionId === "<context>"
        ? "core:scenario-map-context-host"
        : mapContextActionRegistry.ownerOf(issue.actionId) ?? "unknown-owner",
      contributionId: issue.actionId,
      phase: issue.phase === "execute" ? "map-context-execute" : "map-context-resolve",
      reason: "failure",
      message: issue.message
    });
    contextActionError.value = locale.t(
      "map.context.action.failed",
      { action: issue.actionId, error: issue.message },
      `地图快捷操作 ${issue.actionId} 失败：${issue.message}`
    );
  }
});
const shortcutTarget: MapContextShortcutTarget = {
  canInvoke(actionId, choiceId) {
    const action = contextMenu.actions.value.find(
      (candidate) => candidate.contribution.id === actionId
    );
    if (!action || action.disabled) return false;
    if (choiceId === undefined) return true;
    return action.choices.some((choice) => choice.id === choiceId && !choice.disabled);
  },
  invoke(actionId, choiceId) {
    const action = contextMenu.actions.value.find(
      (candidate) => candidate.contribution.id === actionId
    );
    if (!action || action.disabled) return;
    if (choiceId === undefined && action.choices.length > 0) {
      const request = currentShortcutRequest();
      if (!request) return;
      shortcutMenuActionId.value = actionId;
      contextMenu.open(request);
      return;
    }
    if (
      choiceId !== undefined
      && !action.choices.some((choice) => choice.id === choiceId && !choice.disabled)
    ) return;
    void invokeContextAction(actionId, choiceId);
  }
};
let disposeShortcutTarget: (() => void) | null = null;

watch(
  () => contextMenu.actions.value,
  (actions) => syncMapContextShortcutCommands(actions),
  { immediate: true, deep: true }
);

watch(
  [
    () => artifact.value?.importId,
    () => scenario.value?.id,
    () => selectedMapArea.value,
    () => workspace.summary?.revision,
    () => workspace.busyAction,
    () => workspace.countryProfiles,
    () => toolHost.activeToolId.value
  ],
  () => {
    if (contextMenu.request.value) contextMenu.refresh();
    else refreshShortcutContext();
  },
  { immediate: true, flush: "post" }
);

function currentShortcutRequest(): MapContextMenuRequest | null {
  if (!scenario.value || !artifact.value) return null;
  const area = selectedMapArea.value;
  const point = workspace.viewportPointer ?? (area
    ? {
        x: area.bounds.x + area.bounds.width / 2,
        y: area.bounds.y + area.bounds.height / 2
      }
    : { x: 0, y: 0 });
  return { x: 24, y: 24, point, area };
}

function refreshShortcutContext(): void {
  const request = currentShortcutRequest();
  if (request) contextMenu.prepare(request);
  else if (contextMenu.request.value || contextMenu.actions.value.length > 0) contextMenu.close();
}

function enableShortcutTarget(): void {
  if (!disposeShortcutTarget) {
    disposeShortcutTarget = activateMapContextShortcutTarget(shortcutTarget);
  }
}

function disableShortcutTarget(): void {
  disposeShortcutTarget?.();
  disposeShortcutTarget = null;
}

onMounted(enableShortcutTarget);
onActivated(enableShortcutTarget);
onDeactivated(disableShortcutTarget);
onScopeDispose(disableShortcutTarget);
const quickPaintToolId = `quick-paint-${props.mode}`;
const terrainBrushToolId = `terrain-brush-${props.mode}`;
const terrainBrushController = computed(() => toolHost.tools.value.find(
  entry => entry.contribution.id === terrainBrushToolId
)?.controller as ScenarioTerrainBrushToolController | undefined);

function toggleTerrainBrush(): void {
  hideContextMenu();
  stopArmyInteraction();
  if (toolHost.activeToolId.value === terrainBrushToolId) toolHost.reset();
  else toolHost.activate(terrainBrushToolId);
  void nextTick(() => mapCanvas.value?.focusCanvas());
}

const activeQuickPaintController = computed<ScenarioAreaBrushToolController | null>(() => {
  const active = toolHost.activeTool.value;
  return active?.contribution.id === quickPaintToolId
    ? active.controller as ScenarioAreaBrushToolController
    : null;
});
const quickPaintRgba = computed<number | null>(() => {
  if (toolHost.activeToolId.value === `structure-brush-${props.mode}`) return 0xe7ba6850;
  if (toolHost.activeToolId.value === terrainBrushToolId) {
    return terrainBrushController.value?.terrain.value === "sea" ? 0x509bc850 : 0x87b06a50;
  }
  const controller = activeQuickPaintController.value;
  if (!controller) return null;
  if (controller.countryId.value === SCENARIO_AREA_BRUSH_OPEN) {
    return 0x70a78050;
  }
  if (controller.countryId.value === SCENARIO_AREA_BRUSH_NEUTRAL) {
    return SCENARIO_NEUTRAL_AREA_RGBA;
  }
  if (controller.countryId.value === SCENARIO_AREA_BRUSH_CLOSED) {
    return SCENARIO_CLOSED_AREA_RGBA;
  }
  const country = controller.countries.value.find(
    (candidate) => candidate.id === controller.countryId.value
  );
  return country ? scenarioCountryRgba(country) : null;
});
const activeContextModeStatus = computed(() => {
  if (toolHost.activeToolId.value === `structure-brush-${props.mode}`) {
    return { kind: "paint" as const, label: "建筑与设施", detail: toolHost.interactionMode.value === "area-target"
      ? "点击单个地块添加或清除；可切换为圆形笔刷" : "按住左键涂抹；[ / ] 调整笔刷大小",
      shortcuts: [{ key: "Esc", label: "退出" }] };
  }
  if (armyDeleteMode.value) {
    return {
      kind: "delete" as const,
      label: "快速删除兵模",
      detail: "左键点击兵模删除",
      shortcuts: [{ key: "Esc", label: "退出" }]
    };
  }
  if (armyEffectMode.value) {
    return {
      kind: "effect" as const,
      label: activeArmyEffectActionLabel.value,
      detail: "左键点击兵模应用",
      shortcuts: [{ key: "Esc", label: "退出" }]
    };
  }
  if (armyMoveMode.value) {
    return {
      kind: "move" as const,
      label: "移动兵模",
      detail: armyMoveIds.value.length
        ? `已选 ${armyMoveIds.value.length} 个兵模，点击目标地块移动，点击原地块取消`
        : "请选择新的兵模，可点击地图兵模或在右侧勾选",
      shortcuts: [{ key: "Esc", label: "退出" }]
    };
  }
  if (armyPlacement.value) {
    return {
      kind: "placement" as const,
      label: armyPlacement.value.brush ? "快速添加部队" : "添加部队",
      detail: armyPlacement.value.brush ? "按住左键涂抹，每笔每格添加一支部队；[ / ] 调整大小" : "左键点击目标地块添加",
      shortcuts: [{ key: "Esc", label: "退出" }]
    };
  }
  if (toolHost.activeToolId.value === terrainBrushToolId) {
    return {
      kind: "paint" as const,
      label: "海陆快速修改",
      detail: `修改为${terrainBrushController.value?.terrain.value === "sea" ? "海洋" : "陆地"} · 按住左键涂抹，松开保存`,
      shortcuts: [{ key: "Esc", label: "退出" }]
    };
  }
  if (toolHost.activeToolId.value === quickPaintToolId) {
    const target = activeQuickPaintController.value?.countryId.value;
    const availabilityOnly = target === SCENARIO_AREA_BRUSH_OPEN || target === SCENARIO_AREA_BRUSH_CLOSED;
    return {
      kind: "paint" as const,
      label: availabilityOnly ? (target === SCENARIO_AREA_BRUSH_OPEN ? "批量开放地块" : "批量关闭地块") : "快速填色",
      detail: availabilityOnly ? "按住左键涂抹，保留国家、建筑与驻军" : "按住左键扫过地块连续写入",
      shortcuts: [{ key: "Esc", label: "退出" }]
    };
  }
  return null;
});
const armyStackActivationLabel = computed(() => {
  if (armyMoveMode.value) return "勾选移动兵模";
  if (armyDeleteMode.value) return "删除兵模";
  return armyEffectMode.value ? activeArmyEffectActionLabel.value : undefined;
});
const activeToolPanel = computed(() => {
  const active = toolHost.activeTool.value;
  if (
    !active
    || props.showTaxIncome
    || (
      workspaceModuleId === "map"
      && active.contribution.id === `income-brush-${props.mode}`
    )
  ) return null;
  return active.contribution.panel ?? null;
});
const brushPanelAtBottom = computed(() =>
  [quickPaintToolId, terrainBrushToolId, `structure-brush-${props.mode}`].includes(toolHost.activeToolId.value)
  && activeToolPanel.value !== null
);
const quickPaintCommandHost = registerScenarioQuickPaintCommandHost(workspaceModuleId, {
  canActivate: () => {
    const tool = toolHost.tools.value.find(
      (entry) => entry.contribution.id === quickPaintToolId
    );
    return Boolean(scenario.value && !busy.value && tool && !tool.controller.disabled.value);
  },
  activate: () => {
    hideContextMenu();
    stopArmyInteraction();
    const activated = toolHost.activate(quickPaintToolId);
    if (activated) void nextTick(() => mapCanvas.value?.focusCanvas());
    return activated;
  }
});
onScopeDispose(() => quickPaintCommandHost.dispose());
const propertyPanelCommandHost = registerScenarioPropertyPanelCommandHost(workspaceModuleId, {
  canToggle: () => Boolean(
    scenario.value
    && selectedArea.value
  ),
  toggle: (kind) => {
    if (kind === "area") {
      if (!selectedArea.value) return false;
      toggleAreaDetails();
    } else {
      if (!selectedArea.value) return false;
      toggleCountryDetails();
    }
    return true;
  }
});
onScopeDispose(() => propertyPanelCommandHost.dispose());

watch(
  [
    () => props.showTaxIncome,
    () => scenario.value?.id
  ] as const,
  ([visible]) => {
    if (visible) {
      stopArmyInteraction();
      detailsOpen.value = false;
      countryDetailsOpen.value = false;
      editingArmyIndex.value = null;
      presetDialogCountryId.value = "";
      allianceCreationRequest.value = null;
      countryAdditionOpen.value = false;
      countryAdditionError.value = "";
      pendingAreaId.value = null;
      pendingMapArea.value = null;
      showBlockedEdges.value = false;
      contextActionError.value = "";
      hideContextMenu();
      normalizeTaxIncomeTarget();
      if (toolHost.activeToolId.value !== "select") toolHost.reset();
      void nextTick(() => mapCanvas.value?.focusCanvas());
    }
  },
  { immediate: true }
);

watch(
  [scenarioIncomeEditable, globalIncomeEditable],
  normalizeTaxIncomeTarget,
  { immediate: true }
);

function closeActiveToolPanel(): void {
  toolHost.reset();
}

async function onAreaStroke(areaIds: number[]): Promise<void> {
  if (toolHost.activeToolId.value === terrainBrushToolId && terrainBrushController.value) {
    
    void terrainBrushController.value.applyTerrain(areaIds, terrainBrushController.value.terrain.value);
    mapCanvas.value?.clearAreaBrushPreview();
    return;
  }
  if (armyPlacement.value?.brush) {
    void placeArmiesAtAreas(areaIds);
    mapCanvas.value?.clearAreaBrushPreview();
    return;
  }
  const pending = toolHost.onAreaStroke(areaIds);
  mapCanvas.value?.clearAreaBrushPreview();
  await pending;
}

function adjustArmyBrushRadius(direction: -1 | 1): void {
  if (!armyPlacement.value?.brush) { toolHost.adjustAreaBrushRadius(direction); return; }
  armyBrushRadiusPercent.value = Math.min(50, Math.max(0.25, armyBrushRadiusPercent.value + direction * 1.25));
}

function resetInactiveWorkspaceTools(): void {
  mapCanvas.value?.clearAreaBrushPreview();
  if (toolHost.activeToolId.value !== "select") toolHost.reset();
}

watch(
  () => shell.activeModuleId,
  (moduleId) => {
    if (moduleId !== workspaceModuleId) resetInactiveWorkspaceTools();
  }
);
onDeactivated(resetInactiveWorkspaceTools);

watch(
  [
    () => artifact.value?.importId,
    () => scenario.value?.fileName,
    () => scenario.value?.id,
    () => props.mode
  ],
  () => {
    areaSelectionRequestId += 1;
    areaSelectionTargetId = null;
    selectedMapArea.value = null;
    customResourceScope.value = 'scenario';
    if (inspectorScroll.value) inspectorScroll.value.scrollTop = 0;
    pendingAreaId.value = null;
    pendingMapArea.value = null;
    const current = scenario.value;
    const existing = selectedAreaId.value;
    selectedAreaId.value =
      current && existing !== null && current.areas[String(existing)]
        ? existing
        : Object.values(current?.areas ?? {}).sort((left, right) => left.id - right.id)[0]?.id ?? null;
    detailsOpen.value = false;
    countryDetailsOpen.value = false;
    editingArmyIndex.value = null;
    presetDialogCountryId.value = "";
    stopArmyInteraction();
    toolHost.reset();
  },
  { immediate: true }
);

watch(
  () => [artifact.value?.importId, scenario.value?.fileName, selectedArea.value, workspace.displayHistoryEpoch] as const,
  (_, previous) => {
    areaObjectDraftAreaId.value = selectedArea.value?.id ?? null;
    areaObjectDraft.value = selectedArea.value
      ? createScenarioAreaObjectState(selectedArea.value)
      : null;
    const count = areaObjectDraft.value?.armies.length ?? 0;
    selectedArmyIndex.value = count ? previous?.[2]?.id === selectedArea.value?.id
      ? Math.min(selectedArmyIndex.value ?? 0, count - 1) : 0 : null;
  },
  { immediate: true }
);

watch(
  [() => props.countryId, () => scenario.value?.id],
  ([countryId]) => {
    if (!countryId || !scenario.value?.countries.some((country) => country.id === countryId)) return;
    toolHost.configure(`quick-paint-${props.mode}`, "countryId", countryId);
  },
  { immediate: true }
);

watch(
  () => [artifact.value?.importId, scenario.value?.id, scenario.value?.mapId] as const,
  hideContextMenu
);

watch(
  () => toolHost.activeToolId.value,
  (toolId) => {
    if (props.showTaxIncome && toolId !== "select") {
      requestTaxIncomeModeClose();
      return;
    }
    if (
      (armyPlacement.value || armyMoveMode.value || armyEffectMode.value || armyDeleteMode.value)
      && toolId !== "select"
    ) stopArmyInteraction();
  }
);

watch(
  () => scenarioMap.value?.mapId,
  (mapId) => {
    if (mapId === undefined || workspace.selectedImportedMap?.mapId === mapId) return;
    workspace.selectImportedMap(mapId);
  },
  { immediate: true }
);

function beginArmyPlacement(selection: MapContextArmyPlacementSelection): void {
  toolHost.reset();
  armyMoveMode.value = false;
  armyMove.value = null;
  armyEffectMode.value = null;
  armyDeleteMode.value = false;
  armyPlacement.value = {
    countryId: selection.countryId,
    preset: { ...selection.preset },
    brush: selection.brush === true
  };
  armyPlacementCursor.value.visible = false;
  contextActionError.value = "";
}

function beginArmyMove(): void {
  if (!submitAreaDrafts()) return;
  toolHost.reset();
  armyPlacement.value = null;
  armyEffectMode.value = null;
  armyDeleteMode.value = false;
  armyMoveMode.value = true;
  armyMove.value = null;
  selectMovingArmies(selectedArea.value?.armies.slice(0, 1).map(army => army.instanceId) ?? []);
  armyPlacementCursor.value.visible = false;
  contextActionError.value = "";
  void nextTick(() => mapCanvas.value?.focusCanvas());
}

function beginArmyEffect(
  effect: MapContextArmyEffect,
  operation: MapContextArmyEffectOperation = "add"
): void {
  toolHost.reset();
  stopArmyPlacement();
  stopArmyMove();
  armyDeleteMode.value = false;
  armyEffectMode.value = effect;
  armyEffectOperation.value = operation;
  contextActionError.value = "";
  void nextTick(() => mapCanvas.value?.focusCanvas());
}

function beginArmyDelete(): void {
  toolHost.reset();
  stopArmyPlacement();
  stopArmyMove();
  armyEffectMode.value = null;
  armyDeleteMode.value = true;
  contextActionError.value = "";
  void nextTick(() => mapCanvas.value?.focusCanvas());
}

function configureArmyPreset(countryId: string, brush = false): void {
  stopArmyInteraction();
  stackAddTarget.value = null;
  stackAddError.value = "";
  presetDialogBrush.value = brush;
  presetDialogCountryId.value = countryId;
}

function configureAllianceCreation(countryId: string): void {
  const currentArtifact = artifact.value;
  const currentScenario = scenario.value;
  if (
    !currentArtifact
    || !currentScenario?.countries.some((country) => country.id === countryId)
  ) return;
  stopArmyInteraction();
  allianceCreationRequest.value = {
    countryId,
    importId: currentArtifact.importId
  };
}

function configureCountryAddition(): void {
  if (!artifact.value || !scenario.value || workspace.busyAction) return;
  if (!submitAreaDrafts()) return;
  stopArmyInteraction();
  countryAdditionError.value = "";
  countryAdditionOpen.value = true;
}

function closeCountryAdditionDialog(): void {
  if (workspace.busyAction) return;
  countryAdditionOpen.value = false;
  countryAdditionError.value = "";
  void nextTick(() => mapCanvas.value?.focusCanvas());
}

async function addCountryToScenario(
  country: CanonicalScenarioCountry,
  closeOnSuccess = true
): Promise<boolean> {
  const currentArtifact = artifact.value;
  const currentScenario = scenario.value;
  if (!currentArtifact || !currentScenario || workspace.busyAction) return false;
  if (currentScenario.countries.some((candidate) => candidate.id === country.id)) {
    countryAdditionError.value = `国家 ${country.id} 已在当前剧本中。`;
    return false;
  }
  countryAdditionError.value = "";
  if (!await workspace.addScenarioCountry(country, currentArtifact.importId)) {
    countryAdditionError.value = workspace.countryEditMessage
      ? locale.localizeMessage(workspace.countryEditMessage)
      : workspace.countryEditError || "新增国家失败。";
    return false;
  }
  if (closeOnSuccess) countryAdditionOpen.value = false;
  countryAdditionError.value = "";
  if (closeOnSuccess) void nextTick(() => mapCanvas.value?.focusCanvas());
  return true;
}

async function addCountriesToScenario(countries: readonly CanonicalScenarioCountry[], removedIds: readonly string[]): Promise<void> {
  const target = artifact.value;
  if (!target || countryMembershipSaving.value || workspace.busyAction || !submitAreaDrafts()) return;
  const session = workspace.projectSessionGeneration;
  const stillCurrent = () => workspace.projectSessionGeneration === session && artifact.value?.importId === target.importId;
  const uniqueCountries = [...new Map(countries.map((country) => [country.id, country])).values()];
  if (!uniqueCountries.length && !removedIds.length) return;
  countryMembershipSaving.value = true;
  try {
    let completed = 0;
    for (const countryId of new Set(removedIds)) {
      if (!stillCurrent()) return;
      if (!await workspace.removeScenarioCountry(countryId, target.importId)) {
        const detail = workspace.countryEditError || `国家 ${countryId} 移除失败。`;
        countryAdditionError.value = completed ? `已应用 ${completed} 项更改；${detail}` : detail;
        return;
      }
      completed += 1;
    }
    for (const country of uniqueCountries) {
      if (!stillCurrent()) return;
      if (!await addCountryToScenario(country, false)) {
        const detail = countryAdditionError.value || `国家 ${country.id} 加入失败。`;
        countryAdditionError.value = completed ? `已应用 ${completed} 项更改；${detail}` : detail;
        return;
      }
      completed += 1;
    }
    if (!stillCurrent()) return;
    countryAdditionOpen.value = false;
    countryAdditionError.value = "";
    void nextTick(() => mapCanvas.value?.focusCanvas());
  } finally {
    countryMembershipSaving.value = false;
  }
}

async function createCustomCountry(request: ScenarioCustomCountryRequest): Promise<void> {
  const currentArtifact = artifact.value;
  const currentScenario = scenario.value;
  if (!currentArtifact || !currentScenario || workspace.busyAction) return;
  const id = request.id.trim();
  const displayName = request.displayName.trim();
  const used = new Set(countryProfileProject.value.profiles.map(
    (profile) => profile.country.id.toLocaleLowerCase("en-US")
  ));
  if (!/^[A-Za-z0-9]{1,7}$/u.test(id) || used.has(id.toLocaleLowerCase("en-US"))) {
    countryAdditionError.value = "资源代号无效或已经存在。";
    return;
  }
  const country = createDefaultCountry(id, displayName);
  countryAdditionError.value = "";
  const nextProfiles = withCountryProfile(countryProfileProject.value, {
    displayName,
    country
  });
  if (!await workspace.createCountry(id, request.flagPath, nextProfiles, {
    importId: currentArtifact.importId,
    copyFrom: request.copyFrom,
    scenarioId: currentScenario.id
  })) {
    countryAdditionError.value = workspace.countryEditMessage
      ? locale.localizeMessage(workspace.countryEditMessage)
      : "国家创建失败，未写入国家、国旗或剧本关联资源。";
    return;
  }
  countryAdditionOpen.value = false;
  void nextTick(() => mapCanvas.value?.focusCanvas());
}

function closeAllianceCreationDialog(): void {
  if (workspace.busyAction === "set-scenario-countries-alliance") return;
  allianceCreationRequest.value = null;
  void nextTick(() => mapCanvas.value?.focusCanvas());
}

async function confirmAllianceCreation(alliance: string): Promise<void> {
  const request = allianceCreationRequest.value;
  const currentScenario = allianceCreationScenario.value;
  if (!request || !currentScenario) return;
  const countryExists = currentScenario.countries.some(
    (country) => country.id === request.countryId
  );
  const codeAvailable = isFactionAlliance(alliance)
    && !currentScenario.countries.some((country) => country.alliance === alliance);
  if (!countryExists || !codeAvailable) {
    contextActionError.value = "目标国家或阵营底座颜色已失效，请重新打开快捷菜单。";
    return;
  }
  const changed = await workspace.setScenarioCountriesAlliance(
    [request.countryId],
    alliance,
    request.importId
  );
  if (!changed) return;
  allianceCreationRequest.value = null;
  void nextTick(() => mapCanvas.value?.focusCanvas());
}

function closeArmyPresetDialog(): void {
  if (armyPlacementBusy.value) return;
  presetDialogCountryId.value = "";
  stackAddTarget.value = null;
  stackAddError.value = "";
  void nextTick(() => mapCanvas.value?.focusCanvas());
}

function confirmArmyPreset(preset: ScenarioArmyPreset): void {
  if (stackAddTarget.value) {
    confirmStackArmy(preset);
    return;
  }
  const countryId = presetDialogCountryId.value;
  if (!countryId) return;
  const presetStore = useScenarioArmyPresetStore();
  presetStore.initialize();
  presetStore.replacePreset(preset);
  presetDialogCountryId.value = "";
  beginArmyPlacement({ countryId, preset, brush: presetDialogBrush.value });
  void nextTick(() => mapCanvas.value?.focusCanvas());
}

function stopArmyPlacement(): void {
  armyPlacement.value = null;
  armyPlacementCursor.value.visible = false;
}

function stopArmyMove(): void {
  armyMoveMode.value = false;
  clearArmyMoveSelection();
}

function clearArmyMoveSelection(): void {
  armyMove.value = null;
  armyMoveIds.value = [];
  armyMoveHoverAreaId.value = null;
  armyPlacementCursor.value.visible = false;
}

function selectMovingArmies(ids: readonly string[]): void {
  const area = selectedArea.value;
  const selected = area?.armies.filter(army => ids.includes(army.instanceId)) ?? [];
  armyMoveIds.value = selected.map(army => army.instanceId);
  const first = selected[0];
  if (!first) {
    armyMoveHoverAreaId.value = null;
    armyPlacementCursor.value.visible = false;
  }
  armyMove.value = first && area ? {
    sourceAreaId: area.id, sourceArmyInstanceId: first.instanceId,
    countryId: area.countryId, armyType: first.unitType
  } : null;
  contextActionError.value = "";
}

function toggleMovingArmy(index: number, checked: boolean): void {
  if (!armyMoveMode.value || !submitAreaDrafts()) return;
  const army = selectedArea.value?.armies[index];
  if (!army) return;
  selectMovingArmies(checked ? [...armyMoveIds.value, army.instanceId]
    : armyMoveIds.value.filter(id => id !== army.instanceId));
}

function selectAllMovingArmies(checked: boolean): void {
  if (!armyMoveMode.value || !submitAreaDrafts()) return;
  selectMovingArmies(checked ? selectedArea.value?.armies.map(army => army.instanceId) ?? [] : []);
}

watch(() => [selectedAreaId.value, selectedArea.value?.armies.map(army => army.instanceId)] as const,
  ([areaId, ids]) => {
    if (!armyMoveMode.value) return;
    
    const selected = armyMove.value?.sourceAreaId === areaId
      ? armyMoveIds.value.filter(id => ids?.includes(id)) : [];
    selectMovingArmies(selected);
  });

function onMapAreaHover(area: ViewportArea | null): void {
  armyMoveHoverAreaId.value = armyMove.value ? area?.id ?? null : null;
}

function stopArmyInteraction(): void {
  stopArmyPlacement();
  stopArmyMove();
  armyEffectMode.value = null;
  armyEffectOperation.value = "add";
  armyDeleteMode.value = false;
}

function onMapPanePointerMove(event: PointerEvent): void {
  const target = event.target instanceof Element ? event.target : null;
  const overCanvas = Boolean(target?.closest(".scenario-map-canvas"));
  armyPlacementCursor.value.visible = Boolean(activeArmyCursor.value && overCanvas);
  if (!(event.currentTarget instanceof HTMLElement)) return;
  const bounds = event.currentTarget.getBoundingClientRect();
  armyPlacementCursor.value.x = event.clientX - bounds.left;
  armyPlacementCursor.value.y = event.clientY - bounds.top;
}

function hideArmyPlacementCursor(): void {
  armyPlacementCursor.value.visible = false;
}

async function onMapAreaToolActivate(area: ViewportArea | null): Promise<void> {
  if (props.showTaxIncome) return;
  if (armyEffectMode.value || armyDeleteMode.value) return;
  if (armyMoveMode.value) {
    if (armyMove.value && area) await moveArmyToArea(area);
    return;
  }
  if (!armyPlacement.value) {
    await toolHost.onAreaActivate(area);
    return;
  }
  if (!area) return;
  void placeArmiesAtAreas([area.id]);
}

async function onMapArmyActivate(
  target: GameObjectArmyHitTarget | null,
  mapArea: ViewportArea | null
): Promise<void> {
  if (armyDeleteMode.value) {
    if (armyPlacementBusy.value) return;
    if (!target) {
      contextActionError.value = "当前位置没有可删除的兵模。";
      return;
    }
    await deleteArmyTarget({
      areaId: target.areaId,
      armyInstanceId: target.armyInstanceId,
      fallbackIndex: -1
    });
    return;
  }
  if (armyEffectMode.value) {
    if (armyPlacementBusy.value) return;
    if (!target) {
      contextActionError.value = `当前位置没有可${activeArmyEffectActionLabel.value}的兵模。`;
      return;
    }
    if (!await selectStackedArmyArea(target, mapArea)) return;
    await applyArmyEffect({
      areaId: target.areaId,
      armyInstanceId: target.armyInstanceId,
      fallbackIndex: -1
    });
    return;
  }
  if (!armyMoveMode.value || armyPlacementBusy.value) return;
  if (!target) {
    contextActionError.value = "当前位置没有可移动的兵模，请直接点击地图上的兵模。";
    return;
  }
  const sourceArea = scenario.value?.areas[String(target.areaId)];
  const sourceArmyIndex = sourceArea?.armies.findIndex(
    (army) => army.instanceId === target.armyInstanceId
  ) ?? -1;
  const sourceArmy = sourceArea?.armies[sourceArmyIndex];
  if (!sourceArea || !sourceArmy || sourceArmyIndex < 0) {
    contextActionError.value = "该兵模已发生变化，请重新点击地图上的兵模。";
    clearArmyMoveSelection();
    return;
  }
  if (!mapArea || mapArea.id !== sourceArea.id) return;
  await requestAreaSelection(mapArea);
  if (!armyMoveMode.value || selectedAreaId.value !== sourceArea.id) return;
  selectMovingArmies(selectedArea.value?.armies.slice(0, 1).map(army => army.instanceId) ?? []);
  armyPlacementCursor.value.visible = true;
  contextActionError.value = "";
}

async function selectStackedArmyArea(
  target: GameObjectArmyHitTarget,
  mapArea: ViewportArea | null
): Promise<boolean> {
  const targetArea = scenario.value?.areas[String(target.areaId)];
  if (!targetArea || targetArea.armies.length <= 1 || selectedAreaId.value === target.areaId) {
    return true;
  }
  if (!mapArea || mapArea.id !== target.areaId) {
    contextActionError.value = "目标兵模所在的地块视图已失效，请重新点击。";
    return false;
  }
  await requestAreaSelection(mapArea);
  return selectedAreaId.value === target.areaId;
}

async function applyArmyEffect(target: {
  readonly areaId: number;
  readonly armyInstanceId: string | null;
  readonly fallbackIndex: number;
}): Promise<void> {
  const effect = armyEffectMode.value;
  if (!effect || armyPlacementBusy.value) return;
  const operation = armyEffectOperation.value;
  const operationLabel = operation === "remove" ? "去除" : "添加";
  if (workspace.busyAction !== null) {
    contextActionError.value = `另一项编辑仍在执行，请稍后再${operationLabel}增益效果。`;
    return;
  }
  if (!submitAreaDrafts()) return;
  const currentScenario = scenario.value;
  const currentArtifact = artifact.value;
  const targetArea = currentScenario?.areas[String(target.areaId)];
  if (!currentScenario || !currentArtifact || !targetArea) {
    contextActionError.value = "目标兵模所在的地块已失效，请重新点击。";
    return;
  }
  const sourceState = createScenarioAreaObjectState(targetArea);
  const armyIndex = target.armyInstanceId
    ? sourceState.armies.findIndex((army) => army.instanceId === target.armyInstanceId)
    : target.fallbackIndex;
  const sourceArmy = sourceState.armies[armyIndex];
  if (!sourceArmy || armyIndex < 0) {
    contextActionError.value = "目标兵模已发生变化，请重新点击。";
    return;
  }
  const updatedArmy = armyWithEffect(sourceArmy, effect, operation);
  if (!updatedArmy) {
    contextActionError.value = "";
    if (selectedAreaId.value === targetArea.id) selectedArmyIndex.value = armyIndex;
    return;
  }
  const next = cloneScenarioAreaObjectState(sourceState);
  next.armies[armyIndex] = updatedArmy;
  contextActionError.value = "";
  if (selectedAreaId.value === targetArea.id) selectedArmyIndex.value = armyIndex;
  try {
    const changed = await workspace.replaceScenarioAreaObjects(
      targetArea.id,
      next,
      currentArtifact.importId
    );
    if (!changed) {
      contextActionError.value = workspace.scenarioEditError || `兵模增益${operationLabel}写回失败。`;
      return;
    }
  } catch (error) {
    contextActionError.value = error instanceof Error ? error.message : String(error);
  }
}

function armyWithEffect(
  army: ScenarioArmyDraft,
  effect: MapContextArmyEffect,
  operation: MapContextArmyEffectOperation
): ScenarioArmyDraft | null {
  if (effect === "rank") {
    if (operation === "remove") {
      if (army.level <= 0) return null;
      return { ...army, level: Math.max(0, army.level - 1) };
    }
    if (army.level >= 4) return null;
    return { ...army, level: Math.min(4, army.level + 1) };
  }
  const bit = effect === "attack" ? 0 : effect === "defense" ? 1 : 2;
  const enabled = scenarioArmyPresetCardEnabled(army.cards, bit);
  if ((operation === "add" && enabled) || (operation === "remove" && !enabled)) return null;
  return {
    ...army,
    cards: setScenarioArmyPresetCard(army.cards, bit, operation === "add")
  };
}

async function deleteArmyTarget(target: {
  readonly areaId: number;
  readonly armyInstanceId: string | null;
  readonly fallbackIndex: number;
}): Promise<void> {
  if (!armyDeleteMode.value || armyPlacementBusy.value) return;
  if (workspace.busyAction !== null) {
    contextActionError.value = "另一项编辑仍在执行，请稍后再删除兵模。";
    return;
  }
  if (!submitAreaDrafts()) return;
  const currentScenario = scenario.value;
  const currentArtifact = artifact.value;
  const targetArea = currentScenario?.areas[String(target.areaId)];
  if (!currentScenario || !currentArtifact || !targetArea) {
    contextActionError.value = "目标兵模所在的地块已失效，请重新点击。";
    return;
  }
  const sourceState = createScenarioAreaObjectState(targetArea);
  const armyIndex = target.armyInstanceId
    ? sourceState.armies.findIndex((army) => army.instanceId === target.armyInstanceId)
    : target.fallbackIndex;
  if (armyIndex < 0 || !sourceState.armies[armyIndex]) {
    contextActionError.value = "目标兵模已发生变化，请重新点击。";
    return;
  }
  const next = cloneScenarioAreaObjectState(sourceState);
  next.armies.splice(armyIndex, 1);
  contextActionError.value = "";
  if (selectedAreaId.value === targetArea.id) updateArmyIndexesAfterRemoval(armyIndex, next.armies.length);
  try {
    const changed = await workspace.replaceScenarioAreaObjects(
      targetArea.id,
      next,
      currentArtifact.importId
    );
    if (!changed) {
      contextActionError.value = workspace.scenarioEditError || "兵模删除写回失败。";
      return;
    }
  } catch (error) {
    contextActionError.value = error instanceof Error ? error.message : String(error);
  }
}

function submitAreaDrafts(): boolean {
  const objectsAccepted = areaEditor.value?.submit() ?? true;
  const economyAccepted = areaEconomyEditor.value?.submit() ?? true;
  if (objectsAccepted && economyAccepted && areaTransitionBlockers().length === 0) return true;
  contextActionError.value = "当前输入无效或上次保存失败，请修正后继续。";
  return false;
}

async function moveArmyToArea(mapArea: ViewportArea): Promise<void> {
  const selection = armyMove.value;
  if (selection?.sourceAreaId === mapArea.id) {
    clearArmyMoveSelection();
    contextActionError.value = "";
    return;
  }
  const selectedIds = [...armyMoveIds.value];
  if (workspace.busyAction !== null || !submitAreaDrafts()) return;
  const currentScenario = scenario.value;
  const currentArtifact = artifact.value;
  if (!selection || !currentScenario || !currentArtifact || armyPlacementBusy.value) return;
  const sourceArea = currentScenario.areas[String(selection.sourceAreaId)];
  const targetArea = currentScenario.areas[String(mapArea.id)];
  if (!sourceArea || !selectedIds.length || selectedIds.some(id => !sourceArea.armies.some(army => army.instanceId === id))) {
    contextActionError.value = "待移动兵模已失效，请重新选择。";
    clearArmyMoveSelection();
    return;
  }
  if (!targetArea) {
    contextActionError.value = "目标地块没有场景数据，无法接收部队。";
    return;
  }
  if (!targetArea.countryId) {
    contextActionError.value = "兵模只能移动到有国家归属的地块。";
    return;
  }
  if (targetArea.armies.length + selectedIds.length > areaUnitCapacity(mapArea.id, mapArea)) {
    contextActionError.value = `已选 ${selectedIds.length} 个兵模，目标地块仅余 ${Math.max(0, areaUnitCapacity(mapArea.id, mapArea) - targetArea.armies.length)} 个位置；未移动任何兵模。`;
    return;
  }
  contextActionError.value = "";
  try {
    const result = workspace.applyScenarioAreaBatch(
      {
        type: "moveArmies",
        sourceAreaId: sourceArea.id,
        sourceArmyInstanceIds: selectedIds,
        targetAreaId: targetArea.id
      },
      currentArtifact.importId
    );
    clearArmyMoveSelection();
    commitAreaSelection(targetArea.id, mapArea);
    const changed = await result;
    if (!changed) {
      contextActionError.value = workspace.scenarioEditError || "移动兵模失败。";
      return;
    }
  } catch (error) {
    contextActionError.value = error instanceof Error ? error.message : String(error);
  }
}

async function placeArmiesAtAreas(areaIds: number[]): Promise<void> {
  const selection = armyPlacement.value;
  if (!selection || armyPlacementBusy.value) return;
  if (!submitAreaDrafts()) {
    appLogger.warn("scenario-army-brush", "部队笔划被未完成的表单阻止", { importId: artifact.value?.importId, count: areaIds.length });
    return;
  }
  
  const currentScenario = previewScenario.value;
  const currentArtifact = artifact.value;
  if (!currentScenario || !currentArtifact) return;
  const requestId = ++armyPlacementRequestId;
  const session = workspace.projectSessionGeneration;
  const placements: { areaId: number; army: ScenarioArmyDraft }[] = [];
  const skipped = { missing: 0, closed: 0, unowned: 0, full: 0, unavailable: 0 };
  for (const areaId of new Set(areaIds)) {
    const area = currentScenario.areas[String(areaId)];
    if (!area) { skipped.missing += 1; continue; }
    if (!area.countryId) { skipped.unowned += 1; continue; }
    if (currentArtifact.scenarioAreaEnableState?.enabledAreas[areaId] !== true) { skipped.closed += 1; continue; }
    if (area.armies.length >= areaUnitCapacity(areaId)) { skipped.full += 1; continue; }
    const army = createScenarioArmyDraftFromPreset(selection.preset, workspace.armyDefinitions, area.countryId);
    if (army) placements.push({ areaId, army });
    else skipped.unavailable += 1;
  }
  const details = { requestId, importId: currentArtifact.importId, scenarioId: currentScenario.id,
    requested: new Set(areaIds).size, submitted: placements.length, skipped };
  appLogger.info("scenario-army-brush", "部队笔划提交", details);
  const reasons = [skipped.missing && `${skipped.missing} 个无剧本配置`, skipped.closed && `${skipped.closed} 个未启用`,
    skipped.unowned && `${skipped.unowned} 个无归属`, skipped.full && `${skipped.full} 个驻军已满`,
    skipped.unavailable && `${skipped.unavailable} 个兵种不可用`].filter(Boolean);
  contextActionError.value = reasons.length ? `已跳过：${reasons.join("、")}。` : "";
  if (!placements.length) return;
  try {
    const saved = await workspace.applyScenarioAreaBatch({ type: "placeArmies", placements }, currentArtifact.importId);
    if (saved) appLogger.info("scenario-army-brush", "部队笔划完成", details);
    else {
      const message = workspace.scenarioEditError || "部队笔划未能保存。";
      appLogger.warn("scenario-army-brush", message, details);
      if (session === workspace.projectSessionGeneration && requestId === armyPlacementRequestId) contextActionError.value = message;
    }
  } catch (error) {
    appLogger.error("scenario-army-brush", "部队笔划保存失败", error, details);
    if (session === workspace.projectSessionGeneration && requestId === armyPlacementRequestId) {
      contextActionError.value = error instanceof Error ? error.message : String(error);
    }
  }
}

function onMapAreaActivate(area: ViewportArea | null): void {
  if (
    !area
    || !scenario.value
    || armyPlacement.value
    || armyMoveMode.value
    || armyEffectMode.value
  ) return;
  if (objectTuningSession.active.value && scenario.value.areas[String(area.id)]?.armies.length) armyRailCollapsed.value = false;
  void requestAreaSelection(area);
}

async function requestAreaSelection(area: ViewportArea): Promise<void> {
  const areaId = area.id;
  if (areaId === selectedAreaId.value) {
    selectedMapArea.value = area;
    if (areaSelectionTargetId !== null) {
      areaSelectionRequestId += 1;
      areaSelectionTargetId = null;
      pendingAreaId.value = null;
      pendingMapArea.value = null;
    }
    return;
  }
  if (areaId === areaSelectionTargetId) {
    pendingMapArea.value = area;
    return;
  }
  if (submitAreaDrafts()) {
    commitAreaSelection(areaId, area);
    return;
  }
}

function commitAreaSelection(areaId: number, mapArea: ViewportArea | null): void {
  areaSelectionRequestId += 1;
  areaSelectionTargetId = null;
  editingArmyIndex.value = null;
  const nextArea = scenario.value?.areas[String(areaId)] ?? null;
  areaObjectDraftAreaId.value = nextArea?.id ?? null;
  areaObjectDraft.value = nextArea ? createScenarioAreaObjectState(nextArea) : null;
  selectedArmyIndex.value = areaObjectDraft.value?.armies.length ? 0 : null;
  selectedAreaId.value = areaId;
  selectedMapArea.value = mapArea?.id === areaId ? mapArea : null;
  if (selectedMapArea.value) {
    const override = scenario.value?.taxRules.mode === "independent"
      ? scenario.value.taxRules.overrides[String(areaId)]
      : null;
    selectedAreaType.value = override?.areaType ?? selectedMapArea.value.areaType;
  }
  pendingAreaId.value = null;
  pendingMapArea.value = null;
}

function discardAreaDraftAndSelect(): void {
  const areaId = pendingAreaId.value;
  if (areaId === null) return;
  const mapArea = pendingMapArea.value?.id === areaId ? pendingMapArea.value : null;
  const issues = workspaceLeaveGuardRegistry.discardBlocking(
    workspaceModuleId,
    areaTransitionGuardIds
  );
  issues.forEach((issue) => extensionRuntimeDiagnostics.report({
    ownerId: issue.ownerId,
    contributionId: issue.contributionId,
    phase: "workspace-leave",
    reason: "failure",
    message: issue.message
  }));
  if (issues.length || areaTransitionBlockers().length) {
    workspace.errorMessage = issues[0]?.message
      ?? t("workspace.unsaved.failed", {}, "局部草稿无法安全丢弃，已保留当前地块。");
    return;
  }
  commitAreaSelection(areaId, mapArea);
}

function keepAreaDraft(): void {
  pendingAreaId.value = null;
  pendingMapArea.value = null;
}

function areaTransitionBlockers() {
  const selected = new Set(areaTransitionGuardIds);
  return workspaceLeaveGuardRegistry
    .listBlocking(workspaceModuleId)
    .filter((blocker) => selected.has(blocker.contribution.id));
}

function onMapContextMenu(request: MapContextMenuRequest): void {
  if (!scenario.value || !artifact.value) return;
  requestTaxIncomeModeClose();
  hideArmyPlacementCursor();
  contextActionError.value = "";
  if (request.area) void requestAreaSelection(request.area);
  shortcutMenuActionId.value = null;
  contextMenu.open(request);
}

function closeContextMenu(): void {
  hideContextMenu();
  mapCanvas.value?.focusCanvas();
}

function hideContextMenu(): void {
  shortcutMenuActionId.value = null;
  contextMenu.close();
  void nextTick(refreshShortcutContext);
}

async function invokeContextAction(id: string, choiceId?: string): Promise<void> {
  contextActionError.value = "";
  if (!submitAreaDrafts()) return;
  if (id !== `tune-map-objects-${props.mode}`) objectTuningSession.active.value = false;
  const addArmyActionId = props.mode === "conquest" ? "add-conquest-army" : "add-battle-army";
  const armyEffectActionId = props.mode === "conquest"
    ? "add-conquest-army-effect"
    : "add-battle-army-effect";
  const armyEffectRemovalActionId = props.mode === "conquest"
    ? "remove-conquest-army-effect"
    : "remove-battle-army-effect";
  const moveArmyActionId = props.mode === "conquest" ? "move-conquest-army" : "move-battle-army";
  const deleteArmyActionId = props.mode === "conquest"
    ? "quick-delete-conquest-army"
    : "quick-delete-battle-army";
  const continuesArmyInteraction = (
    (id === addArmyActionId || id === addArmyActionId.replace("add-", "brush-"))
    && (choiceId?.startsWith("army:") || choiceId === "army-preset:default")
  ) || id === armyEffectActionId
    || id === armyEffectRemovalActionId
    || id === moveArmyActionId
    || id === deleteArmyActionId;
  if (!continuesArmyInteraction) stopArmyInteraction();
  const focusTarget = mapContextActionRegistry.get(id)?.focusTarget ?? "canvas";
  const executed = await contextMenu.execute(id, choiceId);
  shortcutMenuActionId.value = null;
  void nextTick(refreshShortcutContext);
  if (presetDialogCountryId.value || allianceCreationRequest.value || countryAdditionOpen.value) return;
  if (!executed || focusTarget === "canvas") mapCanvas.value?.focusCanvas();
}

function revealSelectedAreaDetails(sectionId?: string): void {
  requestTaxIncomeModeClose();
  detailsOpen.value = true;
  void nextTick(() => areaEditor.value?.reveal(sectionId));
}

function onWorkspaceEscape(): void {
  if (toolHost.activeToolId.value === terrainBrushToolId) {
    toolHost.reset();
    mapCanvas.value?.focusCanvas();
    return;
  }
  if (armyPlacement.value || armyMoveMode.value || armyEffectMode.value || armyDeleteMode.value) {
    stopArmyInteraction();
    mapCanvas.value?.focusCanvas();
    return;
  }
  if (props.showTaxIncome) {
    requestTaxIncomeModeClose();
    mapCanvas.value?.focusCanvas();
    return;
  }
  if (detailsOpen.value) {
    detailsOpen.value = false;
    mapCanvas.value?.focusCanvas();
    return;
  }
  if (countryDetailsOpen.value) {
    countryDetailsOpen.value = false;
    mapCanvas.value?.focusCanvas();
    return;
  }
  toolHost.reset();
}

function onMapViewChange(value: { zoom: number; chunkCount: number }): void {
  workspace.updateViewportView(value);
}

function onMapPointerCoordinate(point: ViewportPoint | null): void {
  workspace.updateViewportPointer(point);
}

function onTaxIncomeChange(change: TaxIncomeChange): void {
  if (
    !props.showTaxIncome
    || !Number.isInteger(change.value)
    || change.value < -9999
    || change.value > 9999
  ) return;
  const target = taxIncomeTarget.value;
  if (target === "scenario" && !scenarioIncomeEditable.value) {
    contextActionError.value = "当前剧本不支持剧本收入写回，请切换到全局设置。";
    return;
  }
  if (target === "global" && !globalIncomeEditable.value) {
    contextActionError.value = "当前共享地图不支持全局收入写回，请切换到剧本设置。";
    return;
  }
  if (taxIncomeBlockedByBusy.value) {
    contextActionError.value = "另一项编辑仍在执行，当前税收输入尚未写回。";
    return;
  }
  const currentArtifact = artifact.value;
  const currentScenario = scenario.value;
  const currentMapArtifact = mapArtifact.value;
  const currentMap = scenarioMap.value;
  if (!currentArtifact || !currentScenario || !currentMapArtifact || !currentMap) {
    contextActionError.value = "目标地块已失效，请重新点击地图后再修改税收。";
    return;
  }
  const pending: PendingTaxIncomeChange = {
    ...change,
    target,
    scenarioImportId: currentArtifact.importId,
    scenarioId: currentScenario.id,
    mapImportId: currentMapArtifact.importId,
    mapId: currentMap.mapId
  };
  void persistTaxIncomeChange(pending);
}

async function persistTaxIncomeChange(change: PendingTaxIncomeChange): Promise<boolean> {
  if (change.target === "scenario" && !scenarioIncomeEditable.value) {
    contextActionError.value = "当前剧本不支持剧本收入写回，请切换到全局设置。";
    return false;
  }
  if (change.target === "global" && !globalIncomeEditable.value) {
    contextActionError.value = "当前共享地图不支持全局收入写回，请切换到剧本设置。";
    return false;
  }
  if (!submitAreaDrafts()) return false;

  const currentArtifact = artifact.value;
  const currentScenario = scenario.value;
  const currentMapArtifact = mapArtifact.value;
  const currentMap = scenarioMap.value;
  const targetArea = currentScenario?.areas[String(change.areaId)];
  if (
    !currentArtifact
    || !currentScenario
    || !currentMapArtifact
    || !currentMap
    || !targetArea
    || currentArtifact.importId !== change.scenarioImportId
    || currentScenario.id !== change.scenarioId
    || currentMapArtifact.importId !== change.mapImportId
    || currentMap.mapId !== change.mapId
  ) {
    contextActionError.value = "目标地块已失效，请重新点击地图后再修改税收。";
    return false;
  }

  const selector: ScenarioTaxBatchSelector = {
    type: "areaIds",
    areaIds: [change.areaId]
  };
  const scenarioOperation: ScenarioTaxBatchOperation = {
    type: "patch",
    areaType: { action: "keep" },
    tax: change.field === "tax"
      ? { action: "set", value: change.value }
      : { action: "keep" },
    industry: change.field === "industry"
      ? { action: "set", value: change.value }
      : { action: "keep" }
  };
  const mapOperation: MapEconomyBatchOperation = {
    type: "patch",
    areaType: { action: "keep" },
    tax: change.field === "tax"
      ? { action: "set", value: change.value }
      : { action: "keep" },
    industry: change.field === "industry"
      ? { action: "set", value: change.value }
      : { action: "keep" }
  };
  contextActionError.value = "";
  const accepted = change.target === "scenario"
    ? await workspace.applyScenarioTaxBatch(
        change.scenarioImportId,
        change.scenarioId,
        change.mapImportId,
        change.mapId,
        selector,
        scenarioOperation
      )
    : await workspace.applyMapEconomyBatch(
        change.scenarioImportId,
        change.scenarioId,
        change.mapImportId,
        change.mapId,
        selector,
        mapOperation
      );
  if (accepted) return true;
  const remoteMessage = workspace.scenarioRuleMessageFor("tax");
  contextActionError.value = remoteMessage
    ? locale.localizeMessage(remoteMessage)
    : workspace.scenarioRuleError
      || workspace.scenarioEditError
      || "税收写回失败，请检查当前地图和场景的编辑权限。";
  return false;
}

async function saveArea(areaId: number, state: ScenarioAreaObjectState): Promise<boolean> {
  const importId = artifact.value?.importId;
  if (!importId || !scenario.value?.areas[String(areaId)]) return false;
  return workspace.replaceScenarioAreaObjects(areaId, state, importId);
}

function onAreaObjectStateChange(areaId: number, state: ScenarioAreaObjectState): void {
  if (areaId !== selectedAreaId.value) return;
  areaObjectDraftAreaId.value = areaId;
  areaObjectDraft.value = state;
  if (state.armies.length === 0) {
    selectedArmyIndex.value = null;
    editingArmyIndex.value = null;
    return;
  }
  selectedArmyIndex.value = Math.min(
    selectedArmyIndex.value ?? 0,
    state.armies.length - 1
  );
  if (editingArmyIndex.value !== null && editingArmyIndex.value >= state.armies.length) {
    editingArmyIndex.value = null;
  }
}

let workspaceEscapeListenerActive = false;

function onWindowWorkspaceKeydown(event: KeyboardEvent): void {
  if (shell.activeModuleId !== workspaceModuleId || event.defaultPrevented || event.isComposing) return;
  const target = event.target instanceof Element ? event.target : null;
  const editingText = Boolean(
    target?.closest("input:not([type='range']), textarea, select, [contenteditable='true']")
  );
  if (editingText || target?.closest("dialog, [role='dialog'], .map-context-menu-shell, .scenario-army-stack-remove-menu, .map-tuning, .map-tuning-panel")) return;
  if (!event.ctrlKey && !event.metaKey && !event.altKey
    && (armyPlacement.value?.brush || toolHost.areaBrushRadius.value > 0)
    && (event.code === "BracketLeft" || event.code === "BracketRight" || event.key === "[" || event.key === "]")) {
    event.preventDefault();
    event.stopPropagation();
    adjustArmyBrushRadius(event.code === "BracketLeft" || event.key === "[" ? -1 : 1);
    return;
  }
  if (
    event.key !== "Escape"
    || editingText
    || !(props.showTaxIncome || armyPlacement.value || armyMoveMode.value || armyEffectMode.value || armyDeleteMode.value
      || toolHost.activeToolId.value === terrainBrushToolId)
    || target?.closest("[role='dialog'], .map-context-menu-shell, .scenario-army-stack-remove-menu")
  ) return;
  event.preventDefault();
  event.stopPropagation();
  onWorkspaceEscape();
}

function enableWorkspaceEscapeListener(): void {
  if (workspaceEscapeListenerActive) return;
  window.addEventListener("keydown", onWindowWorkspaceKeydown, { capture: true });
  workspaceEscapeListenerActive = true;
}

function disableWorkspaceEscapeListener(): void {
  if (!workspaceEscapeListenerActive) return;
  window.removeEventListener("keydown", onWindowWorkspaceKeydown, { capture: true });
  workspaceEscapeListenerActive = false;
}

onMounted(enableWorkspaceEscapeListener);
onActivated(enableWorkspaceEscapeListener);
onDeactivated(disableWorkspaceEscapeListener);
onScopeDispose(disableWorkspaceEscapeListener);

function onAreaTypeDraftChange(value: AreaType): void {
  selectedAreaType.value = value;
}

function updateSelectedAreaType(value: AreaType): void {
  selectedAreaType.value = value;
  areaEconomyEditor.value?.setAreaType(value);
}

async function restoreAllPassability(): Promise<void> {
  const edges = [...blockedEdges.value];
  const imported = mapArtifact.value;
  const map = scenarioMap.value;
  const session = workspace.projectSessionGeneration;
  if (!edges.length || !imported || !map || restoringPassability.value || workspace.busyAction) return;
  restoringPassability.value = true;
  showBlockedEdges.value = false;
  contextActionError.value = "";
  try {
    const results = await Promise.all(edges.map(edge =>
      workspace.setAreaPassage(imported.importId, map.mapId, edge.left, edge.right, "both")));
    if (session !== workspace.projectSessionGeneration) return;
    const failed = results.findIndex(result => !result);
    if (failed >= 0) {
      showBlockedEdges.value = true;
      contextActionError.value = workspace.topologyEditMessage
        ? locale.localizeMessage(workspace.topologyEditMessage)
        : `恢复地块 ${edges[failed]!.left} 与 ${edges[failed]!.right} 的通行失败。`;
    }
  } finally {
    restoringPassability.value = false;
  }
}

function addArmyToStack(): void {
  const area = selectedArea.value;
  const state = selectedAreaObjectState.value;
  if (
    !area?.countryId
    || !state || !artifact.value || !scenario.value
    || state.armies.length >= selectedUnitCapacity.value
    || !scenarioObjectEditable.value
    || busy.value
  ) return;
  configureArmyPreset(area.countryId);
  stackAddTarget.value = {
    session: workspace.projectSessionGeneration,
    importId: artifact.value.importId,
    fileName: scenario.value.fileName,
    areaId: area.id,
    countryId: area.countryId
  };
  editingArmyIndex.value = null;
  hideContextMenu();
}

function confirmStackArmy(preset: ScenarioArmyPreset): void {
  const target = stackAddTarget.value;
  const area = selectedArea.value;
  const state = selectedAreaObjectState.value;
  if (!target || !area || !state || target.session !== workspace.projectSessionGeneration
    || target.importId !== artifact.value?.importId || target.fileName !== scenario.value?.fileName
    || target.areaId !== area.id || target.countryId !== area.countryId) {
    stackAddError.value = "目标地块已变化，请关闭弹窗后重新添加。";
    return;
  }
  if (!scenarioObjectEditable.value || busy.value || state.armies.length >= selectedUnitCapacity.value) {
    stackAddError.value = state.armies.length >= selectedUnitCapacity.value
      ? "当前地块的部队槽位已满。" : "当前地块暂时无法编辑，请稍后再试。";
    return;
  }
  const army = createScenarioArmyDraftFromPreset(preset, workspace.armyDefinitions, target.countryId);
  if (!army || !areaEditor.value?.addArmy(army)) {
    stackAddError.value = "未能添加部队，请检查兵种定义和地块编辑状态。";
    return;
  }
  useScenarioArmyPresetStore().replacePreset(preset);
  selectedArmyIndex.value = state.armies.length;
  contextActionError.value = "";
  closeArmyPresetDialog();
}

function editArmy(index: number): void {
  if (!selectedAreaObjectState.value?.armies[index]) return;
  selectedArmyIndex.value = index;
  editingArmyIndex.value = index;
  hideContextMenu();
}

function activateArmyStackItem(index: number): void {
  const area = selectedArea.value;
  const army = selectedAreaObjectState.value?.armies[index];
  if (armyMoveMode.value && army) {
    toggleMovingArmy(index, !armyMoveIds.value.includes(army.instanceId ?? ""));
    return;
  }
  if (armyDeleteMode.value && area && army) {
    void deleteArmyTarget({
      areaId: area.id,
      armyInstanceId: army.instanceId,
      fallbackIndex: index
    });
    return;
  }
  if (!armyEffectMode.value || !area || !army) {
    editArmy(index);
    return;
  }
  void applyArmyEffect({
    areaId: area.id,
    armyInstanceId: army.instanceId,
    fallbackIndex: index
  });
}

function removeArmyFromStack(index: number): void {
  const state = selectedAreaObjectState.value;
  if (!state || index < 0 || index >= state.armies.length) return;
  if (!areaEditor.value?.removeArmy(index)) return;
  updateArmyIndexesAfterRemoval(index, state.armies.length - 1);
  contextActionError.value = "";
}

function updateArmyIndexesAfterRemoval(removed: number, nextLength: number): void {
  const selected = selectedArmyIndex.value;
  const editing = editingArmyIndex.value;
  selectedArmyIndex.value = indexAfterArmyRemoval(selected, removed, nextLength);
  editingArmyIndex.value = editing === removed
    ? null
    : indexAfterArmyRemoval(editing, removed, nextLength);
}

function indexAfterArmyRemoval(
  current: number | null,
  removed: number,
  nextLength: number
): number | null {
  if (current === null || nextLength <= 0) return null;
  if (current > removed) return current - 1;
  if (current === removed) return Math.min(removed, nextLength - 1);
  return current;
}

function updateEditingArmy(army: ScenarioArmyDraft): void {
  const index = editingArmyIndex.value;
  if (index === null) return;
  areaEditor.value?.updateArmy(index, army);
}

function closeArmyEditor(): void {
  editingArmyIndex.value = null;
  void nextTick(() => mapCanvas.value?.focusCanvas());
}

function toggleCountryDetails(): void {
  requestTaxIncomeModeClose();
  countryDetailsOpen.value = !countryDetailsOpen.value;
  if (!countryDetailsOpen.value) mapCanvas.value?.focusCanvas();
}

function toggleAreaDetails(): void {
  requestTaxIncomeModeClose();
  detailsOpen.value = !detailsOpen.value;
  if (!detailsOpen.value) mapCanvas.value?.focusCanvas();
}

function closeCountryDetails(): void {
  countryDetailsOpen.value = false;
  mapCanvas.value?.focusCanvas();
}

function closeAreaDetails(): void {
  detailsOpen.value = false;
  mapCanvas.value?.focusCanvas();
}

function reorderArmy(from: number, to: number): void {
  const areaId = selectedAreaId.value;
  const state = selectedAreaObjectState.value;
  if (
    areaId === null
    || !state
    || !scenarioObjectEditable.value
    || busy.value
    || from === to
    || from < 0
    || to < 0
    || from >= state.armies.length
    || to >= state.armies.length
  ) return;
  if (!areaEditor.value?.reorderArmy(from, to)) return;
  const selected = selectedArmyIndex.value;
  if (selected !== null) selectedArmyIndex.value = reorderedIndex(selected, from, to);
  const editing = editingArmyIndex.value;
  if (editing !== null) editingArmyIndex.value = reorderedIndex(editing, from, to);
}

function reorderedIndex(index: number, from: number, to: number): number {
  if (index === from) return to;
  if (from < index && index <= to) return index - 1;
  if (to <= index && index < from) return index + 1;
  return index;
}

function t(
  key: string,
  params: Readonly<Record<string, string | number>> = {},
  fallback = key
): string {
  return locale.t(`${prefix.value}.${key}`, params, fallback);
}

function onPaneResizeKeydown(event: KeyboardEvent, pane: "country" | "area"): void {
  if (event.key === "Home") {
    event.preventDefault();
    if (pane === "country") resetCountryPane();
    else resetInspectorPane();
    return;
  }
  const direction = event.key === "ArrowRight" ? 1 : event.key === "ArrowLeft" ? -1 : 0;
  if (!direction) return;
  event.preventDefault();
  const delta = direction * (event.shiftKey ? 32 : 8);
  if (pane === "country") adjustCountryPane(delta);
  else adjustInspectorPane(-delta);
}

function commitTaxIncomeEditor(): void {
  mapCanvas.value?.commitTaxIncomeEditor();
}

function requestTaxIncomeModeClose(): void {
  if (!props.showTaxIncome) return;
  commitTaxIncomeEditor();
  emit("tax-mode-close");
}

function submitDrafts(): boolean {
  commitTaxIncomeEditor();
  const areasAccepted = submitAreaDrafts();
  const countryAccepted = countryEditor.value?.submit() ?? true;
  return areasAccepted && countryAccepted;
}

defineExpose({ commitTaxIncomeEditor, submitDrafts });
</script>

<template>
  <section
    class="scenario-workspace solid-surface"
    :class="{ 'scenario-workspace--embedded': embedded }"
    :aria-busy="busy"
    @keydown.esc.stop="onWorkspaceEscape"
  >
    <header v-if="!embedded" class="scenario-workspace-header">
      <div>
        <p class="eyebrow">
          {{ t(`workspace.eyebrow.${mode}`, {}, mode === "conquest" ? "征服剧本" : "战役剧本") }}
        </p>
        <h1>
          {{ scenario?.id ?? t(`workspace.default-title.${mode}`, {}, mode === "conquest" ? "征服编成" : "战役编成") }}
        </h1>
        <p v-if="scenario">
          {{ t("workspace.summary", { mapId: scenario.mapId, count: Object.keys(scenario.areas).length, fileName: scenario.fileName }, `地图 #${scenario.mapId} · ${Object.keys(scenario.areas).length} 个配置地块 · ${scenario.fileName}`) }}
        </p>
        <p v-else>{{ t("workspace.empty-description", {}, "尚未载入当前类型的剧本") }}</p>
      </div>
      <div class="scenario-workspace-actions">
        <ScenarioWorkspaceActionHost :mode="mode" />
      </div>
    </header>

    <div v-if="!scenario" class="scenario-empty-state">
      <FileCode2 :size="28" aria-hidden="true" />
      <div>
        <strong>
          {{ t(`workspace.empty-import.${mode}`, {}, mode === "conquest" ? "导入 conquest_*.xml" : "导入 battle_*.xml") }}
        </strong>
        <span>{{ t("workspace.safe-copy", {}, "修改会自动保存到编辑副本。") }}</span>
      </div>
    </div>

    <template v-else>
      <div v-if="!embedded" class="scenario-fact-strip" :aria-label="t('workspace.facts', {}, '场景摘要')">
        <span><Swords :size="16" aria-hidden="true" />{{ t("workspace.armies", { count: workspace.summary?.armyCount ?? 0 }, `${workspace.summary?.armyCount ?? 0} 驻军`) }}</span>
        <span>{{ t("workspace.countries", { count: scenario.countries.length }, `${scenario.countries.length} 个国家`) }}</span>
        <span>{{ scenario.worldWrap ? t("workspace.world-wrap", {}, "水平循环") : t("workspace.no-world-wrap", {}, "非循环地图") }}</span>
        <span>{{ t("workspace.revision", { revision: workspace.summary?.revision ?? 0 }, `Revision ${workspace.summary?.revision ?? 0}`) }}</span>
      </div>
      <div
        class="scenario-workspace-layout"
        :class="{
          'is-inspector-open': detailsOpen && !showTaxIncome,
          'is-country-open': countryDetailsOpen && !showTaxIncome
        }"
        :style="scenarioLayoutStyle"
      >
        <section
          class="scenario-map-pane"
          :class="{ 'is-army-placement': activeArmyCursor }"
          :aria-label="t('map.title', {}, '剧本地图')"
          @pointermove="onMapPanePointerMove"
          @pointerleave="hideArmyPlacementCursor"
        >
          <header
            class="scenario-map-heading"
            :class="{ 'scenario-map-heading--embedded-controls': embedded && Boolean($slots['map-heading']) }"
          >
            <slot name="map-heading">
              <div v-if="!embedded" class="scenario-map-heading__summary">
                <strong><MapIcon :size="16" aria-hidden="true" />{{ t("map.title", {}, "剧本地图") }}</strong>
                <span v-if="scenarioMap">
                  {{ t("map.summary", { mapId: scenarioMap.mapId, count: scenarioOverlayState.markerCount }, `地图 #${scenarioMap.mapId} · ${scenarioOverlayState.markerCount} 个地块标记`) }}
                </span>
              </div>
            </slot>
          </header>
          <div v-if="scenarioOverlayState.errors.length" class="scenario-map-errors" role="alert">
            <span v-for="error in scenarioOverlayState.errors" :key="error">{{ error }}</span>
          </div>
          <component
            :is="activeToolPanel"
            v-if="activeToolPanel && !brushPanelAtBottom"
            :controller="toolHost.activeTool.value?.controller"
            :translate="translate"
            @close="closeActiveToolPanel"
          />
          <MapCanvas
            allow-object-tuning
            v-if="scenarioMap && mapArtifact"
            ref="mapCanvas"
            class="scenario-map-canvas"
            :import-id="mapArtifact.importId"
            :map="scenarioMap"
            :revision="workspace.summary?.revision ?? 0"
            :map-data-revision="workspace.mapDataRevision(scenarioMap.mapId)"
            :map-geometry-revision="workspace.mapGeometryRevision(scenarioMap.mapId)"
            :map-visual-revision="workspace.mapVisualRevision(scenarioMap.mapId)"
            :layers="mapLayers"
            :selected-area-id="selectedAreaId"
            :preview-area-id="detailsOpen && !showTaxIncome ? linkPreviewAreaId : null"
            @preview-error="linkPreviewError = $event"
            :highlighted-area-ids="armyMoveHoverAreaId === null ? [] : [armyMoveHoverAreaId]"
            :overlays="scenarioOverlayState.layers"
            :interaction-mode="mapInteractionMode"
            :interaction-disabled="mapInteractionDisabled"
            :brush-size="toolHost.brushSize.value"
            :area-brush-radius="armyPlacement?.brush && scenarioMap ? Math.min(scenarioMap.width, scenarioMap.height) * armyBrushRadiusPercent / 100 : toolHost.areaBrushRadius.value"
            :area-brush-rgba="armyPlacement?.brush ? 0xffffff30 : quickPaintRgba"
            :area-brush-closed="!armyPlacement?.brush && activeQuickPaintController?.countryId.value === SCENARIO_AREA_BRUSH_CLOSED"
            :translate="translate"
            :localize-message="locale.localizeMessage"
            :display-scale="scenarioDisplayScale"
            :game-scene="gameScene"
            :show-tax-income="showTaxIncome"
            :tax-income-overrides="taxIncomeOverrides"
            continuous-coverage
            retain-on-deactivate
            @ready="emit('map-ready')"
            @data-ready="terrainBrushController?.reconcileTerrain($event)"
            @load-error="emit('map-load-error', $event)"
            @retry-resources="resourceBuildingOverlays.retry"
            @view-change="onMapViewChange"
            @selection-change="onMapAreaActivate"
            @area-activate="onMapAreaToolActivate"
            @tax-income-change="onTaxIncomeChange"
            @army-activate="onMapArmyActivate"
            @pointer-coordinate="onMapPointerCoordinate"
            @area-hover="onMapAreaHover"
            @context-menu="onMapContextMenu"
            @raster-stroke="toolHost.onRasterStroke"
            @area-stroke="onAreaStroke"
            @area-brush-radius-step="adjustArmyBrushRadius"
          />
          <div v-else class="scenario-map-empty">
            <MapIcon :size="26" aria-hidden="true" />
            <div>
              <strong>{{ t("map.empty-title", {}, "缺少匹配地图") }}</strong>
              <span>{{ t("map.empty-description", { mapId: scenario.mapId }, `导入地图 #${scenario.mapId} 后可查看地块详情。`) }}</span>
            </div>
            <button class="button button--quiet" type="button" @click="workspace.openMapResourceDialog('import')">
              <FolderInput :size="17" aria-hidden="true" />{{ t("map.open-import", {}, "导入地图") }}
            </button>
          </div>
          <div
            v-if="showTaxIncome && scenarioMap && mapArtifact"
            class="scenario-tax-scope-popover"
            role="group"
            :aria-label="t('editor.economy.scope', {}, '税收设置范围')"
          >
            <button
              type="button"
              data-tax-income-scope="scenario"
              :class="{ 'is-active': taxIncomeTarget === 'scenario' }"
              :aria-pressed="taxIncomeTarget === 'scenario'"
              :disabled="!scenarioIncomeEditable || taxIncomeBlockedByBusy"
              @click="setTaxIncomeTarget('scenario')"
            >{{ t("editor.economy.scenario", {}, "剧本设置") }}</button>
            <button
              type="button"
              data-tax-income-scope="global"
              :class="{ 'is-active': taxIncomeTarget === 'global' }"
              :aria-pressed="taxIncomeTarget === 'global'"
              :disabled="!globalIncomeEditable || taxIncomeBlockedByBusy"
              @click="setTaxIncomeTarget('global')"
            >{{ t("editor.economy.global", {}, "全局设置") }}</button>
          </div>
          <div
            v-if="activeArmyCursor && !armyPlacement?.brush && armyPlacementCursor.visible"
            class="scenario-army-placement-cursor"
            :class="{ 'is-army-move': activeArmyCursor.kind === 'move' }"
            :style="{
              left: `${armyPlacementCursor.x}px`,
              top: `${armyPlacementCursor.y}px`
            }"
            aria-hidden="true"
          >
            <ScenarioArmyModelPreview
              v-if="activeArmyCursor.kind === 'move' && movingArmy"
              :army="movingArmy"
              :country-id="activeArmyCursor.countryId"
              :alliance="movingArmyAlliance"
            />
            <ArmyTypeThumbnail
              v-else
              :country-id="activeArmyCursor.countryId"
              :army-type="activeArmyCursor.armyType"
              :interactive="false"
            />
          </div>
          <div
            v-if="brushPanelAtBottom"
            class="scenario-batch-tool-dock glass-map-tool"
            @pointerdown.stop
            @wheel.stop
          >
            <component
              :is="activeToolPanel"
              :controller="toolHost.activeTool.value?.controller"
              :translate="translate"
              @close="closeActiveToolPanel"
            />
          </div>
          <div
            v-else-if="activeContextModeStatus"
            class="scenario-context-mode-status"
            :class="`scenario-context-mode-status--${activeContextModeStatus.kind}`"
            role="status"
            aria-live="polite"
            aria-atomic="true"
            @pointerdown.stop
            @wheel.stop
          >
            <MousePointerClick :size="18" aria-hidden="true" />
            <span class="scenario-context-mode-status__copy">
              <strong>{{ activeContextModeStatus.label }}</strong>
              <small>{{ activeContextModeStatus.detail }}</small>
            </span>
            <span class="scenario-context-mode-status__shortcuts">
              <span v-for="shortcut in activeContextModeStatus.shortcuts" :key="`${shortcut.key}:${shortcut.label}`">
                <kbd>{{ shortcut.key }}</kbd>
                <span>{{ shortcut.label }}</span>
              </span>
            </span>
            <label v-if="armyPlacement?.brush" class="scenario-army-brush-size">
              半径
              <input v-model.number="armyBrushRadiusPercent" type="range" min="0.25" max="50" step="0.25" aria-label="快速添加部队笔刷半径" />
              <output>{{ armyBrushRadiusPercent }}%</output>
            </label>
            <button v-if="armyPlacement" type="button" class="icon-button" aria-label="退出添加部队" @click="stopArmyPlacement"><X :size="16" /></button>
          </div>
          <MapContextMenu
            v-if="contextMenu.request.value"
            :request="contextMenu.request.value"
            :actions="contextMenu.actions.value"
            :initial-action-id="shortcutMenuActionId"
            @close="closeContextMenu"
            @invoke="invokeContextAction"
          />
          <p v-if="contextActionError" class="map-context-action-error" role="alert">
            {{ contextActionError }}
          </p>
        </section>
        <aside
          v-if="selectedArea && !showTaxIncome"
          id="scenario-country-inspector"
          class="scenario-country-drawer"
          :class="{ 'is-open': countryDetailsOpen }"
          :inert="countryDetailsOpen ? undefined : true"
          :aria-hidden="countryDetailsOpen ? undefined : 'true'"
          :aria-label="t('workspace.country-details', {}, '国家属性')"
        >
          <button
            class="scenario-pane-resizer scenario-pane-resizer--country"
            type="button"
            role="separator"
            aria-orientation="vertical"
            aria-valuemin="96"
            :aria-valuenow="countryPaneWidth"
            :aria-label="t('workspace.resize-country-details', {}, '调整国家属性宽度')"
            :title="t('workspace.resize-country-details-help', {}, '拖动调整宽度；双击复位')"
            @pointerdown="beginCountryPaneResize"
            @dblclick="resetCountryPane"
            @keydown="onPaneResizeKeydown($event, 'country')"
          />
          <button
            class="icon-button scenario-panel-close"
            type="button"
            data-tooltip-disabled="true"
            :aria-label="t('workspace.close-country-details', {}, '关闭国家属性')"
            @click="closeCountryDetails"
          >
            <X :size="19" aria-hidden="true" />
          </button>
          <div class="scenario-country-drawer-scroll">
            <ScenarioCountryOverridePanel
              v-if="countryPanelCountryId"
              ref="countryEditor"
              :country-id="countryPanelCountryId"
              :scenario-import-id="artifact?.importId"
              :host-module-id="workspaceModuleId"
              :disabled="!scenarioObjectEditable || busy"
            />
            <section v-else class="scenario-inspector-heading" aria-label="国家属性">
              <div>
                <p class="eyebrow">国家属性</p>
                <h2>无所属国家</h2>
                <p>地块 #{{ selectedArea.id }}</p>
              </div>
            </section>
          </div>
        </aside>
        <button
          v-if="selectedArea && !countryDetailsOpen && !showTaxIncome"
          class="scenario-side-panel-toggle scenario-side-panel-toggle--country glass-map-tool"
          type="button"
          aria-controls="scenario-country-inspector"
          :aria-expanded="false"
          :aria-label="t('workspace.open-country-details', {}, '打开国家属性')"
          @click="toggleCountryDetails"
        >
          <span>{{ t("workspace.country-details", {}, "国家属性") }}</span>
        </button>
        <div v-show="!showTaxIncome" class="scenario-map-object-dock" :class="{ 'is-tuning': objectTuningSession.active.value }">
        <div v-show="objectTuningSession.active.value" ref="tuningPanelHost" class="scenario-map-tuning-panel-host" />
        <ScenarioArmyStackRail
          v-if="!showTaxIncome && selectedMapArea && selectedAreaObjectState?.armies.length"
          :key="`${artifact?.importId}:${scenario.fileName}:${selectedArea?.id ?? 'none'}`"
          :armies="selectedAreaObjectState.armies"
          v-model:collapsed="armyRailCollapsed"
          :map-id="scenario.mapId"
          :area-id="selectedMapArea.id"
          :country-id="selectedAreaCountry?.name || selectedArea?.countryId || 'others'"
          :alliance="selectedAreaCountry?.alliance || 'n'"
          :selected-index="selectedArmyIndex"
          :reorder-disabled="!scenarioObjectEditable || busy"
          :add-disabled="!scenarioObjectEditable || busy || !selectedArea?.countryId || selectedAreaObjectState.armies.length >= selectedUnitCapacity"
          :activation-label="armyStackActivationLabel"
          :move-selection="armyMoveMode"
          :checked-army-ids="armyMoveIds"
          @select-all="selectAllMovingArmies"
          @activate="activateArmyStackItem"
          @select="selectedArmyIndex = $event"
          @edit="editArmy"
          @remove="removeArmyFromStack"
          @reorder="reorderArmy"
          @add="addArmyToStack"
        />
        </div>
        <aside
          v-show="selectedArea && !showTaxIncome"
          id="scenario-area-inspector"
          class="scenario-inspector-drawer"
          :class="{ 'is-open': detailsOpen }"
          :inert="detailsOpen ? undefined : true"
          :aria-hidden="detailsOpen ? undefined : 'true'"
          :aria-labelledby="selectedArea ? `scenario-area-${selectedArea.id}-title` : undefined"
        >
          <button
            class="scenario-pane-resizer scenario-pane-resizer--inspector"
            type="button"
            role="separator"
            aria-orientation="vertical"
            aria-valuemin="96"
            :aria-valuenow="inspectorPaneWidth"
            :aria-label="t('workspace.resize-area-details', {}, '调整地块详情宽度')"
            :title="t('workspace.resize-area-details-help', {}, '拖动调整宽度；双击复位')"
            @pointerdown="beginInspectorPaneResize"
            @dblclick="resetInspectorPane"
            @keydown="onPaneResizeKeydown($event, 'area')"
          />
          <button
            class="icon-button scenario-panel-close"
            type="button"
            data-tooltip-disabled="true"
            :aria-label="t('workspace.close-area-details', {}, '关闭地块属性')"
            @click="closeAreaDetails"
          >
            <X :size="19" aria-hidden="true" />
          </button>
          <div ref="inspectorScroll" class="scenario-inspector-scroll">
          <header v-if="selectedArea" class="scenario-inspector-heading">
            <div>
              <p class="eyebrow">{{ t("editor.eyebrow", {}, "地块详情") }}</p>
              <div class="scenario-inspector-heading__identity">
                <h2 :id="`scenario-area-${selectedArea.id}-title`">
                  {{ t("editor.area-title", { id: selectedArea.id }, `地块 #${selectedArea.id}`) }}
                </h2>
                <CountryFlagThumbnail v-if="selectedArea.countryId" :country-id="selectedArea.countryId"
                  :alt="`${selectedAreaOwnerName} 旗帜`" :title="selectedAreaOwnerName" :interactive="false" />
                <span v-else class="scenario-inspector-heading__unowned">{{ selectedAreaOwnerName }}</span>
              </div>
            </div>
          </header>
            <ScenarioAreaEconomySection
              v-if="selectedMapArea && artifact && mapArtifact"
              ref="areaEconomyEditor"
              :key="`${artifact.importId}:${scenario.fileName}:${selectedMapArea.id}:economy`"
              :host-module-id="workspaceModuleId"
              :mode="mode"
              :scenario-import-id="artifact.importId"
              :map-import-id="mapArtifact.importId"
              :scenario="scenario"
              :map-area="selectedMapArea"
              :scenario-editable="scenarioIncomeEditable"
              :global-editable="globalIncomeEditable"
              :initial-scope="customResourceScope"
              @area-type-change="onAreaTypeDraftChange"
              @scope-change="customResourceScope=$event"
            />
            <ScenarioResourceEconomy v-if="scenario" v-show="selectedMapArea" :scenario="scenario" :area-id="selectedMapArea?.id ?? -1" :scope="customResourceScope" :module-id="workspaceModuleId" />
            <ScenarioAreaTerrainSection
              v-if="selectedMapArea && terrainBrushController"
              :key="`${artifact?.importId}:${scenario.fileName}:${selectedMapArea.id}:terrain`"
              :controller="terrainBrushController"
              :map-area="selectedMapArea"
              :active="toolHost.activeToolId.value === terrainBrushToolId"
              @quick-edit="toggleTerrainBrush"
            />
            <ScenarioAreaPassageSection
              v-if="selectedMapArea && mapArtifact"
              :key="`${mapArtifact.importId}:${scenarioMap?.mapId}`"
              :area-id="selectedMapArea.id" :visible="showPassage" :neighbors="passageNeighbors"
              :disabled="passageDisabled"
              :area-ids="linkAreaIds" :link-disabled="passageDisabled || linkCapability?.status !== 'supported'"
              :reason="passageCapability?.status !== 'supported' ? (passageCapability?.message ?? '当前地图不支持通行编辑') : ''"
              :error="passageError || linkPreviewError"
              @toggle="showPassage = $event" @change="updatePassage" @cost="updatePassageCost"
              @link="updateAreaLink"
              @preview="linkPreviewAreaId = $event"
            />
            <ScenarioObjectEditor
              v-if="selectedArea"
              :unit-capacity="selectedUnitCapacity"
              ref="areaEditor"
              :key="`${artifact?.importId}:${scenario.fileName}:${selectedArea.id}`"
              :mode="mode"
              :host-module-id="workspaceModuleId"
              :area="selectedArea"
              :scenario="scenario"
              :terrain="selectedMapArea?.terrain"
              :disabled="!scenarioObjectEditable"
              :busy="busy"
              :error-message="workspace.scenarioEditMessage"
              :area-type="selectedAreaType"
              :area-type-disabled="areaTypeDisabled"
              :update-area-type="updateSelectedAreaType"
              :hidden-section-ids="['armies']"
              :save="saveArea"
              @state-change="onAreaObjectStateChange"
            />
            <ScenarioAreaGlobalActions
              v-if="artifact && mapArtifact"
              :scenario="scenario"
              :scenario-import-id="artifact.importId"
              :area-enable-state="artifact.scenarioAreaEnableState ?? null"
              :blocked-edge-count="blockedEdges.length"
              :show-blocked-edges="showBlockedEdges"
              :object-editable="scenarioObjectEditable"
              :country-editable="scenarioCountryEditable"
              :enable-editable="scenarioAreaEnableEditable"
              :disabled="busy"
              @restore-passability="restoreAllPassability"
              @toggle-blocked="showBlockedEdges = !showBlockedEdges"
            />
          </div>
        </aside>
        <button
          v-if="selectedArea && !detailsOpen && !showTaxIncome"
          class="scenario-side-panel-toggle scenario-side-panel-toggle--area glass-map-tool"
          type="button"
          aria-controls="scenario-area-inspector"
          :aria-expanded="false"
          :aria-label="t('workspace.open-area-details', {}, '打开地块属性')"
          @click="toggleAreaDetails"
        >
          <span>{{ t("workspace.area-details", {}, "地块属性") }}</span>
        </button>
      </div>
    </template>
  </section>
  <ScenarioArmyEditDialog
    v-if="!showTaxIncome && editingArmy && editingArmyIndex !== null"
    :army="editingArmy"
    :index="editingArmyIndex"
    :count="selectedAreaObjectState?.armies.length ?? 0"
    :mode="mode"
    :country-id="selectedAreaCountry?.name || selectedArea?.countryId || 'others'"
    :alliance="selectedAreaCountry?.alliance || 'n'"
    :disabled="!scenarioObjectEditable || (busy && workspace.busyAction !== 'replace-scenario-area-objects')"
    @close="closeArmyEditor"
    @update="updateEditingArmy"
  />
  <ScenarioArmyPresetDialog
    v-if="!showTaxIncome && presetDialogCountryId"
    :mode="mode"
    :country-id="presetDialogCountryId"
    :disabled="armyPlacementBusy || Boolean(workspace.busyAction)"
    :confirm-label="stackAddTarget ? '确定并添加' : undefined"
    :error-message="stackAddError"
    @close="closeArmyPresetDialog"
    @confirm="confirmArmyPreset"
  />
  <ScenarioAllianceCreateDialog
    v-if="!showTaxIncome && allianceCreationRequest && allianceCreationScenario"
    :scenario="allianceCreationScenario"
    :country-id="allianceCreationRequest.countryId"
    :disabled="Boolean(workspace.busyAction)"
    @close="closeAllianceCreationDialog"
    @confirm="confirmAllianceCreation"
  />
  <ScenarioCountryAddDialog
    v-if="!showTaxIncome && countryAdditionOpen && scenario"
    :scenario="scenario"
    :profiles="countryProfileProject.profiles"
    :disabled="Boolean(workspace.busyAction) || countryMembershipSaving"
    :error-message="countryAdditionError"
    @close="closeCountryAdditionDialog"
    @apply="addCountriesToScenario"
    @create="createCustomCountry"
  />
  <DiscardChangesDialog
    v-if="!showTaxIncome && pendingAreaId !== null"
    :title="t('workspace.unsaved.area-title', {}, '放弃地块草稿？')"
    :description="t('workspace.unsaved.area-description', {}, '当前地块的建筑、设施或驻军修改尚未保存。')"
    :keep-label="t('workspace.unsaved.keep', {}, '继续编辑')"
    :discard-label="t('workspace.unsaved.discard-area', {}, '放弃并切换地块')"
    @keep="keepAreaDraft"
    @discard="discardAreaDraftAndSelect"
  />
</template>
