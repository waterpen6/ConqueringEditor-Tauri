<script setup lang="ts">
import "pixi.js/unsafe-eval";
import {
  FolderOpen,
  LoaderCircle,
  Maximize2,
  Minimize2,
  PanelLeftClose,
  PanelLeftOpen,
  Pin,
  PinOff,
  Shield,
  UsersRound,
  X
} from "@lucide/vue";
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { useScenarioDisplayAliases } from "../../composables/use-scenario-display-aliases";
import { useMapLoadingCancellation } from "../../composables/use-map-loading-cancellation";
import {
  useDraggableResizablePanel,
  type FloatingPanelResizeHandle
} from "../../composables/use-draggable-resizable-panel";
import { extensionRuntimeDiagnostics } from "../../extension-diagnostics";
import {
  scenarioDisplayIdentity,
  type ScenarioDisplaySource
} from "../../features/scenario-display/model";
import {
  MAP_LOADING_OVERLAY_TASK
} from "../../features/map-loading";
import {
  registerMapWorkspaceCommandHost,
  type MapWorkspaceCommandAction
} from "../../features/map-navigation/commands";
import {
  buildMapInventoryOptions,
  mapInventoryKey
} from "../../features/map-navigation/map-inventory";
import { useLocaleStore } from "../../stores/locale";
import { useLoadingOverlayStore } from "../../stores/loading-overlay";
import { useShellStore } from "../../stores/shell";
import { useWorkspaceStore } from "../../stores/workspace";
import type { CanonicalMapObjectScaleProject, ScenarioMode } from "../../types/contracts";
import { workspaceLeaveGuardRegistry } from "../../workspace-leave-guards";
import ScenarioRenameDialog from "../scenario/ScenarioRenameDialog.vue";
import ScenarioWorkspace from "../scenario/ScenarioWorkspace.vue";
import ResourceDashboardWorkspace from "../dashboard/ResourceDashboardWorkspace.vue";
import DiscardChangesDialog from "../ui/DiscardChangesDialog.vue";
import ConfirmDialog from "../ui/ConfirmDialog.vue";
import MapHierarchyNavigator from "./MapHierarchyNavigator.vue";
import MapScalePanel from "./MapScalePanel.vue";
import MapCanvas from "./MapCanvas.vue";
import MapAreaLinksPanel from "./MapAreaLinksPanel.vue";

type PendingSelection =
  | { kind: "mode"; mode: ScenarioMode }
  | { kind: "scenario"; key: string }
  | { kind: "country"; countryId: string };
type SituationView = "countries" | "alliances";

interface ScenarioWorkspaceControls {
  commitTaxIncomeEditor(): void;
  submitDrafts(): boolean;
}

const workspace = useWorkspaceStore();
const shell = useShellStore();
const locale = useLocaleStore();
const loadingOverlay = useLoadingOverlayStore();
const { cancelMapLoadingToParent } = useMapLoadingCancellation();
const root = ref<HTMLElement | null>(null);
const situationDialog = ref<HTMLElement | null>(null);
const scenarioWorkspace = ref<ScenarioWorkspaceControls | null>(null);
const MAP_HIERARCHY_COLLAPSED_STORAGE_KEY = "conquering-editor.map.hierarchy-collapsed";
const requestedMode = ref<ScenarioMode>(
  workspace.importedScenarioArtifact?.scenario?.mode ?? "battle"
);
const selectedCountryId = ref<string | null>(null);
const hierarchyCollapsed = ref(readHierarchyCollapsed());
const situationOpen = ref(false);
const taxIncomeVisible = ref(false);
const scalePanelOpen = ref(false);
const mapObjectScalePreview = ref<CanonicalMapObjectScaleProject | null>(null);
const situationPinned = ref(false);
const situationView = ref<SituationView>("countries");
const situationChartsExpanded = ref(false);
const pendingSelection = ref<PendingSelection | null>(null);
const pendingMapSelection = ref<string | null>(null);
const pendingScenarioMap = ref<{ key: string; importId: string; mapId: number; session: number } | null>(null);
const switchingScenarioMap = ref(false);
const scenarioMapSwitchError = ref("");
const renameTarget = ref<ScenarioDisplaySource | null>(null);
const autoLoadAttempts = new Set<string>();
let selectionGeneration = 0;
const { aliases, setAlias } = useScenarioDisplayAliases(() => workspace.summary?.rootPath);
const runtimeEntries = computed(() => workspace.scenarioRuntimeIdentity?.entries ?? []);
const mapScenarioImportId = ref(workspace.mapPreviewRequest ? "" : workspace.importedScenarioArtifact?.importId ?? "");
const baseMapSelected = ref(Boolean(workspace.mapPreviewRequest));
const baseAreaId = ref<number | null>(null);
const baseLinkPreviewAreaId = ref<number | null>(null);
const baseLinkPreviewError = ref("");
watch(() => [workspace.projectSessionGeneration, workspace.importedArtifact?.importId, workspace.selectedImportedMap?.mapId, mapScenarioImportId.value], () => { baseAreaId.value = null; });
const activeArtifact = computed(() =>
  workspace.importedScenarioArtifacts.find(
    (artifact) => artifact.importId === mapScenarioImportId.value
  ) ?? null
);
const activeScenario = computed(() => {
  const scenario = activeArtifact.value?.scenario;
  return scenario?.mode === requestedMode.value ? scenario : null;
});
const mapInventoryOptions = computed(() =>
  buildMapInventoryOptions(workspace.mapNavigationArtifacts)
);
const activeMapInventoryKey = computed(() => {
  if (activeScenario.value && activeArtifact.value) {
    const source = workspace.projectArtifactForScenario(activeArtifact.value);
    if (source) return mapInventoryKey(source.importId, activeScenario.value.mapId);
  }
  const artifact = workspace.importedArtifact;
  const map = workspace.selectedImportedMap;
  return artifact && map ? mapInventoryKey(artifact.importId, map.mapId) : "";
});
const appearanceArtifact = computed(() => {
  const mapId = activeScenario.value?.mapId ?? workspace.selectedImportedMap?.mapId;
  const active = workspace.importedArtifact;
  if (active && (mapId === undefined || active.maps.some((map) => map.mapId === mapId))) {
    return active;
  }
  return workspace.importedProjectArtifacts.find((artifact) =>
    mapId !== undefined && artifact.maps.some((map) => map.mapId === mapId)
  ) ?? active ?? null;
});
const appearanceMap = computed(() => {
  const artifact = appearanceArtifact.value;
  if (!artifact) return null;
  const scenarioMapId = activeScenario.value?.mapId;
  return artifact.maps.find((map) => map.mapId === scenarioMapId)
    ?? artifact.maps.find((map) => map.mapId === workspace.selectedImportedMap?.mapId)
    ?? artifact.maps[0]
    ?? null;
});
const activeImportId = computed(() => activeScenario.value ? activeArtifact.value?.importId ?? "" : "");
const mapModuleActive = computed(() =>
  shell.activeModuleId === "map"
);
const activeMapFrameKey = computed(() => {
  const scenario = activeScenario.value;
  const importId = activeImportId.value;
  if (!scenario || !importId) {
    const artifact = workspace.importedArtifact;
    const map = workspace.selectedImportedMap;
    return artifact && map ? `${artifact.importId}:${map.mapId}` : "";
  }
  const mapSource = activeArtifact.value ? workspace.projectArtifactForScenario(activeArtifact.value) : null;
  return mapSource ? `${importId}:${mapSource.importId}:${scenario.mapId}` : "";
});
const countries = computed(() => activeScenario.value?.countries ?? []);
const countryNames = computed<Record<string, string>>(() => Object.fromEntries(
  (workspace.countryProfiles?.profiles ?? []).map((profile) => [profile.country.id, profile.displayName])
));
const loadingWorkspaceData = computed(() =>
  ((workspace.summary?.mapCount ?? 0) > 0
    && (workspace.mapResourceLoadState === "idle" || workspace.mapResourceLoadState === "loading"))
  || workspace.workspacePreloadProgress !== null
  || workspace.busyAction?.startsWith("autoload-module-") === true
  || workspace.busyAction === "import-scenario-resource"
  || workspace.backgroundOperationActive
);
watch(
  [scalePanelOpen, () => workspace.mapObjectScale, () => workspace.summary?.rootPath] as const,
  ([open, configuration, rootPath], [, , previousRootPath]) => {
    if (rootPath !== previousRootPath) {
      mapObjectScalePreview.value = null;
      return;
    }
    if (open) return;
    const preview = mapObjectScalePreview.value;
    if (!preview || (configuration
      && preview.armyScalePercent === configuration.armyScalePercent
      && preview.flagScalePercent === configuration.flagScalePercent
      && Boolean(preview.flagsOnlyWithArmies) === Boolean(configuration.flagsOnlyWithArmies)
      && preview.buildingScalePercent === configuration.buildingScalePercent
      && preview.constructionScalePercent === (configuration.constructionScalePercent ?? configuration.buildingScalePercent))) {
      mapObjectScalePreview.value = null;
    }
  },
  { flush: "post" }
);
let mapEntryLoadingTaskId: string | null = null;
watch(() => workspace.interfaceEditMessage, message => {
  if (message && !scalePanelOpen.value) mapObjectScalePreview.value = null;
});
let awaitedMapFrameKey = "";
let renderedMapFrameKey = "";
const SITUATION_RESIZE_HANDLES: readonly FloatingPanelResizeHandle[] = [
  "n",
  "ne",
  "e",
  "se",
  "s",
  "sw",
  "w",
  "nw"
];
const {
  beginDrag: beginSituationPanelDrag,
  beginResize: beginSituationPanelResize,
  ensureVisible: ensureSituationPanelVisible,
  isInteracting: situationPanelInteracting,
  panelStyle: floatingSituationPanelStyle
} = useDraggableResizablePanel({
  initialWidth: 1120,
  initialHeight: 760,
  minWidth: 180,
  minHeight: 240,
  viewportMargin: 12
});
const situationPanelStyle = computed(() => situationChartsExpanded.value
  ? {
      top: "8px",
      left: "8px",
      width: "calc(100vw - 16px)",
      height: "calc(100vh - 16px)"
    }
  : floatingSituationPanelStyle.value
);

const mapWorkspaceCommandHost = registerMapWorkspaceCommandHost({
  canRun(action) {
    if (action === "select-battle") {
      return requestedMode.value !== "battle" && !pendingSelection.value && !pendingMapSelection.value;
    }
    if (action === "select-conquest") {
      return requestedMode.value !== "conquest" && !pendingSelection.value && !pendingMapSelection.value;
    }
    if (action === "toggle-hierarchy") return true;
    if (action === "toggle-scale") return Boolean(appearanceMap.value);
    if (action === "toggle-situation-pin" || action === "toggle-situation-expand") {
      return situationOpen.value;
    }
    return Boolean(activeScenario.value);
  },
  run: runMapWorkspaceCommand
});


onMounted(() => document.addEventListener("pointerdown", onDocumentPointerDown));
onBeforeUnmount(() => {
  document.removeEventListener("pointerdown", onDocumentPointerDown);
  endMapEntryLoading();
  mapWorkspaceCommandHost.dispose();
});

watch(
  [activeMapFrameKey, mapModuleActive],
  ([key, active]) => {
    if (!key) {
      awaitedMapFrameKey = "";
      renderedMapFrameKey = "";
      endMapEntryLoading();
      return;
    }
    if (!active || key === renderedMapFrameKey) {
      awaitedMapFrameKey = "";
      endMapEntryLoading();
      return;
    }
    if (key === awaitedMapFrameKey && mapEntryLoadingTaskId) return;
    awaitedMapFrameKey = key;
    endMapEntryLoading();
    mapEntryLoadingTaskId = loadingOverlay.begin({
      ...MAP_LOADING_OVERLAY_TASK,
      onCancel: cancelMapLoadingToParent
    });
  },
  { immediate: true, flush: "sync" }
);

const scenarioCatalogEntries = computed<ScenarioDisplaySource[]>(() => {
  const importedByPath = new Map(
    workspace.importedScenarioArtifacts.map((artifact) => [normalizedPath(artifact.artifactPath), artifact] as const)
  );
  const entries: ScenarioDisplaySource[] = [];
  for (const resource of workspace.scenarioResources) {
    if (resource.mode !== requestedMode.value) continue;
    entries.push(importedByPath.get(normalizedPath(resource.artifactPath)) ?? resource);
  }
  for (const artifact of workspace.importedScenarioArtifacts) {
    if (artifact.scenario?.mode !== requestedMode.value) continue;
    if (entries.some((entry) => normalizedPath(entry.artifactPath) === normalizedPath(artifact.artifactPath))) continue;
    entries.push(artifact);
  }
  return entries;
});

let lastWorkspaceScenarioId = mapScenarioImportId.value;
watch([
  mapModuleActive,
  () => workspace.importedScenarioArtifact,
  () => workspace.mapPreviewRequest,
  () => workspace.projectSessionGeneration
], ([active, incoming, preview, session], previous) => {
  if (previous[3] !== undefined && session !== previous[3]) {
    selectionGeneration += 1;
    lastWorkspaceScenarioId = "";
    mapScenarioImportId.value = "";
    baseMapSelected.value = false;
  }
  if (preview) {
    baseMapSelected.value = true;
    mapScenarioImportId.value = "";
    closeTaxIncomeMode();
    closeSituation(false, true);
    scalePanelOpen.value = false;
    return;
  }
  const importId = incoming?.importId;
  const returningToMap = active && previous[0] === false;
  const rememberedScenarioAvailable = Boolean(activeArtifact.value?.scenario);
  
  const followIncoming = (!returningToMap && importId !== lastWorkspaceScenarioId)
    || Boolean(previous[2])
    || (!rememberedScenarioAvailable && !baseMapSelected.value);
  if (active && incoming?.scenario && followIncoming) {
    lastWorkspaceScenarioId = importId ?? "";
    mapScenarioImportId.value = incoming.importId;
    requestedMode.value = incoming.scenario.mode;
    baseMapSelected.value = false;
  }
  if (!active || !mapScenarioImportId.value) return;
  const artifact = activeArtifact.value;
  if (!artifact?.scenario) return;
  requestedMode.value = artifact.scenario.mode;
  if (workspace.importedScenarioArtifact?.importId !== artifact.importId) {
    workspace.activateImportedScenario(artifact.importId);
  }
}, { immediate: true });

watch(hierarchyCollapsed, (collapsed) => {
  try {
    localStorage.setItem(MAP_HIERARCHY_COLLAPSED_STORAGE_KEY, String(collapsed));
  } catch {
    
  }
});

watch(
  [() => activeScenario.value?.id, countries],
  () => {
    const values = countries.value;
    if (selectedCountryId.value && values.some((country) => country.id === selectedCountryId.value)) {
      return;
    }
    selectedCountryId.value = values[0]?.id ?? null;
  },
  { immediate: true }
);

watch(
  [
    scenarioCatalogEntries,
    mapModuleActive,
    () => activeArtifact.value?.importId,
    () => workspace.importedArtifact?.importId,
    () => workspace.busyAction,
    () => workspace.backgroundOperationActive
  ],
  ([scenarios, active]) => {
    const firstScenario = scenarios[0];
    if (
      !active
      || !workspace.importedArtifact
      || workspace.busyAction
      || workspace.backgroundOperationActive
      || activeScenario.value
      || baseMapSelected.value
      || !firstScenario
      || pendingSelection.value
    ) return;
    selectScenarioEntry(firstScenario);
  },
  { immediate: true }
);

function requestMode(mode: ScenarioMode): void {
  baseMapSelected.value = false;
  if (mode === requestedMode.value) {
    if (!activeScenario.value && scenarioCatalogEntries.value[0]) selectScenarioEntry(scenarioCatalogEntries.value[0]);
    return;
  }
  requestSelection({ kind: "mode", mode });
}

function runMapWorkspaceCommand(action: MapWorkspaceCommandAction): void {
  if (action === "select-battle") requestMode("battle");
  else if (action === "select-conquest") requestMode("conquest");
  else if (action === "toggle-hierarchy") toggleHierarchy();
  else if (action === "toggle-situation") toggleSituation();
  else if (action === "toggle-tax-income") toggleTaxIncome();
  else if (action === "toggle-scale") toggleScalePanel();
  else if (action === "situation-countries") showSituationView("countries");
  else if (action === "situation-alliances") showSituationView("alliances");
  else if (action === "toggle-situation-pin") toggleSituationPinned();
  else toggleSituationCharts();
}

function onMapReady(): void {
  const key = activeMapFrameKey.value;
  if (!key) return;
  renderedMapFrameKey = key;
  if (!awaitedMapFrameKey || key !== awaitedMapFrameKey) return;
  awaitedMapFrameKey = "";
  endMapEntryLoading();
}

function onMapLoadError(message?: string): void {
  if (!awaitedMapFrameKey || activeMapFrameKey.value !== awaitedMapFrameKey) return;
  awaitedMapFrameKey = "";
  endMapEntryLoading();
  if (message) workspace.errorMessage = message;
}

function endMapEntryLoading(): void {
  if (!mapEntryLoadingTaskId) return;
  loadingOverlay.end(mapEntryLoadingTaskId);
  mapEntryLoadingTaskId = null;
}

function toggleHierarchy(): void {
  hierarchyCollapsed.value = !hierarchyCollapsed.value;
  if (hierarchyCollapsed.value) {
    closeSituation();
    scalePanelOpen.value = false;
  }
}

function toggleSituation(): void {
  closeTaxIncomeMode();
  if (situationOpen.value) {
    closeSituation(true);
    return;
  }
  scalePanelOpen.value = false;
  ensureSituationPanelVisible();
  situationOpen.value = true;
  void nextTick(() => {
    situationDialog.value?.focus();
  });
}

function toggleTaxIncome(): void {
  if (taxIncomeVisible.value) {
    closeTaxIncomeMode();
    return;
  }
  closeSituation(false, true);
  scalePanelOpen.value = false;
  taxIncomeVisible.value = true;
}

function showSituationView(view: SituationView): void {
  situationView.value = view;
  if (!situationOpen.value) toggleSituation();
}

function toggleScalePanel(): void {
  closeTaxIncomeMode();
  if (scalePanelOpen.value) {
    closeScalePanel(true);
    return;
  }
  closeSituation();
  scalePanelOpen.value = true;
}

function closeScalePanel(focusTrigger = false): void {
  scalePanelOpen.value = false;
  if (!focusTrigger) return;
  void nextTick(() => {
    root.value?.querySelector<HTMLButtonElement>("[data-map-scale-trigger]")?.focus();
  });
}

function closeTaxIncomeMode(): void {
  if (!taxIncomeVisible.value) return;
  scenarioWorkspace.value?.commitTaxIncomeEditor();
  taxIncomeVisible.value = false;
}

function closeSituation(focusTrigger = false, force = false): void {
  if (situationPinned.value && !force) {
    if (focusTrigger) situationDialog.value?.focus();
    return;
  }
  situationOpen.value = false;
  situationChartsExpanded.value = false;
  if (force) situationPinned.value = false;
  if (focusTrigger) {
    root.value?.querySelector<HTMLButtonElement>("[aria-controls='map-situation-popover']")?.focus();
  }
}

function onDocumentPointerDown(event: PointerEvent): void {
  const target = event.target as Node;
  const dock = root.value?.querySelector<HTMLElement>(".map-hierarchy-dock");
  if (scalePanelOpen.value && !dock?.contains(target)) scalePanelOpen.value = false;
  if (!situationOpen.value || situationPinned.value) return;
  if (dock?.contains(target) || situationDialog.value?.contains(target)) return;
  closeSituation();
}

function toggleSituationPinned(): void {
  situationPinned.value = !situationPinned.value;
  situationDialog.value?.focus();
}

function toggleSituationCharts(): void {
  situationChartsExpanded.value = !situationChartsExpanded.value;
  if (!situationChartsExpanded.value) {
    void nextTick(ensureSituationPanelVisible);
  }
}

function beginSituationDrag(event: PointerEvent): void {
  if (
    situationChartsExpanded.value
    || (event.target instanceof Element && event.target.closest(".map-situation-popover-actions"))
  ) return;
  beginSituationPanelDrag(event);
}

function beginSituationResize(event: PointerEvent, handle: FloatingPanelResizeHandle): void {
  if (situationChartsExpanded.value) return;
  beginSituationPanelResize(event, handle);
}

function requestScenario(key: string): void {
  baseMapSelected.value = false;
  if (key === activeImportId.value) return;
  requestSelection({ kind: "scenario", key });
}

async function requestMap(key: string): Promise<void> {
  if (switchingScenarioMap.value || pendingScenarioMap.value || workspace.busyAction || workspace.backgroundOperationActive) return;
  const option = mapInventoryOptions.value.find((entry) => entry.key === key);
  if (!option) return;
  if (key === activeMapInventoryKey.value && (!activeScenario.value || activeScenario.value.mapId === option.mapId)) return;
  selectionGeneration += 1;
  if (scenarioWorkspace.value?.submitDrafts() === false) return;
  if (workspaceLeaveGuardRegistry.listBlocking("map").length) {
    if (!await workspace.captureDrafts()) return;
  }
  commitMapSelection(key);
}

function commitMapSelection(key: string): void {
  pendingMapSelection.value = null;
  const option = mapInventoryOptions.value.find((entry) => entry.key === key);
  if (!option) {
    workspace.errorMessage = locale.t("map.navigator.map.activation-failed");
    return;
  }
  closeTaxIncomeMode();
  if (activeScenario.value && activeArtifact.value) {
    const source = workspace.importedProjectArtifacts.find((artifact) => artifact.importId === option.importId);
    const rootPath = workspace.summary?.rootPath;
    const path = source && normalizedPath(source.artifactPath);
    if (!rootPath || !path || ![normalizedPath(rootPath), normalizedPath(`${rootPath}/app/src/main/assets`)].includes(path)) {
      workspace.errorMessage = "请先在地图管理中将外部地图追加至当前工程，再用于当前剧本。";
      return;
    }
    if (activeScenario.value.mapId === option.mapId) {
      workspace.activateImportedProjectArtifact(option.importId, option.mapId);
      return;
    }
    scenarioMapSwitchError.value = "";
    pendingScenarioMap.value = {
      key, importId: activeArtifact.value.importId, mapId: activeScenario.value.mapId,
      session: workspace.projectSessionGeneration,
    };
    return;
  }
  if (!workspace.previewImportedMap(option.importId, option.mapId)) {
    workspace.errorMessage = locale.t("map.navigator.map.activation-failed");
    return;
  }
  closeSituation(false, true);
  scalePanelOpen.value = false;
  baseMapSelected.value = true;
  mapScenarioImportId.value = "";
}

async function confirmScenarioMapSwitch(): Promise<void> {
  const pending = pendingScenarioMap.value;
  if (!pending || switchingScenarioMap.value) return;
  const option = mapInventoryOptions.value.find((entry) => entry.key === pending.key);
  if (!option || pending.session !== workspace.projectSessionGeneration
    || activeArtifact.value?.importId !== pending.importId || activeScenario.value?.mapId !== pending.mapId) {
    pendingScenarioMap.value = null;
    workspace.errorMessage = "当前剧本或地图已变化，请重新选择地图。";
    return;
  }
  if (workspaceLeaveGuardRegistry.listAllBlocking().length) {
    if (!await workspace.saveCheckpoint()) return;
  }
  switchingScenarioMap.value = true;
  scenarioMapSwitchError.value = "";
  try {
    if (!await workspace.ensureModuleResources("events", true)) {
      scenarioMapSwitchError.value = workspace.errorMessage || "关联事件资源载入失败，请重试。";
      return;
    }
    if (pending.session !== workspace.projectSessionGeneration
      || activeArtifact.value?.importId !== pending.importId || activeScenario.value?.mapId !== pending.mapId) {
      pendingScenarioMap.value = null;
      return;
    }
    if (!await workspace.switchScenarioMap(pending.importId, option.mapId)) {
      scenarioMapSwitchError.value = workspace.scenarioEditError || workspace.errorMessage || "地图替换未完成。";
      return;
    }
    if (pending.session !== workspace.projectSessionGeneration) return;
    baseMapSelected.value = false;
    workspace.activateImportedScenario(pending.importId);
    closeSituation(false, true);
    scalePanelOpen.value = false;
    pendingScenarioMap.value = null;
  } finally {
    switchingScenarioMap.value = false;
  }
}

function addMap(): void {
  workspace.openMapResourceDialog("import");
}

function requestCountry(countryId: string): void {
  if (countryId === selectedCountryId.value) return;
  requestSelection({ kind: "country", countryId });
}

async function requestSelection(selection: PendingSelection): Promise<void> {
  if (selection.kind !== "country") selectionGeneration += 1;
  if (scenarioWorkspace.value?.submitDrafts() === false) return;
  if (workspaceLeaveGuardRegistry.listBlocking("map").length) {
    if (!await workspace.captureDrafts()) return;
  }
  commitSelection(selection);
}

function commitSelection(selection: PendingSelection): void {
  pendingSelection.value = null;
  closeTaxIncomeMode();
  if (selection.kind === "country") {
    selectedCountryId.value = selection.countryId;
    return;
  }
  if (selection.kind === "mode") {
    requestedMode.value = selection.mode;
    const candidate = scenarioCatalogEntries.value.find((entry) =>
      ("mode" in entry ? entry.mode : entry.scenario?.mode) === selection.mode
    );
    if (candidate) void selectScenarioEntry(candidate);
    return;
  }
  const candidate = scenarioCatalogEntries.value.find((entry) => scenarioEntryId(entry) === selection.key);
  if (!candidate || !selectScenarioEntry(candidate)) {
    workspace.errorMessage = locale.t(
      "map.navigator.activation-failed",
      {},
      "无法切换到所选剧本，请检查已导入的剧本与地图资源。"
    );
  }
}

function scenarioEntryId(entry: ScenarioDisplaySource): string {
  return "importId" in entry ? entry.importId : `catalog:${entry.resourceId}`;
}

function selectScenarioEntry(entry: ScenarioDisplaySource): boolean {
  const generation = ++selectionGeneration;
  if ("importId" in entry) {
    mapScenarioImportId.value = entry.importId;
    requestedMode.value = entry.scenario?.mode ?? requestedMode.value;
    return workspace.activateImportedScenario(entry.importId);
  }
  if (autoLoadAttempts.has(entry.resourceId)) return false;
  const session = workspace.projectSessionGeneration;
  autoLoadAttempts.add(entry.resourceId);
  void workspace.loadScenarioResource(entry.resourceId, false).then((loaded) => {
    if (!loaded || generation !== selectionGeneration
      || session !== workspace.projectSessionGeneration || !mapModuleActive.value) return;
    const artifact = workspace.importedScenarioArtifacts.find(
      (candidate) => normalizedPath(candidate.artifactPath) === normalizedPath(entry.artifactPath)
    );
    if (!artifact?.scenario) return;
    mapScenarioImportId.value = artifact.importId;
    requestedMode.value = artifact.scenario.mode;
    if (mapModuleActive.value) workspace.activateImportedScenario(artifact.importId);
  }).finally(() => autoLoadAttempts.delete(entry.resourceId));
  return true;
}

function normalizedPath(value: string): string {
  return value.replace(/\\/gu, "/").replace(/\/+$/gu, "").toLocaleLowerCase();
}

function discardDraftAndSwitch(): void {
  const selection = pendingSelection.value;
  if (!selection) return;
  if (!discardBlockingMapDrafts()) return;
  commitSelection(selection);
}

function discardDraftAndSwitchMap(): void {
  const key = pendingMapSelection.value;
  if (!key) return;
  if (!discardBlockingMapDrafts()) return;
  commitMapSelection(key);
}

function discardBlockingMapDrafts(): boolean {
  const issues = workspaceLeaveGuardRegistry.discardBlocking("map");
  issues.forEach((issue) => extensionRuntimeDiagnostics.report({
    ownerId: issue.ownerId,
    contributionId: issue.contributionId,
    phase: "workspace-leave",
    reason: "failure",
    message: issue.message
  }));
  if (issues.length || workspaceLeaveGuardRegistry.listBlocking("map").length) {
    workspace.errorMessage = issues[0]?.message ?? "当前地图草稿无法安全丢弃，已保留原剧本。";
    return false;
  }
  return true;
}

function openRename(key: string): void {
  renameTarget.value = scenarioCatalogEntries.value.find((entry) => scenarioEntryId(entry) === key) ?? null;
}

function displayName(artifact: ScenarioDisplaySource): string {
  return scenarioDisplayIdentity(artifact, runtimeEntries.value, aliases.value).displayName;
}

function saveRename(name: string): void {
  const target = renameTarget.value;
  if (!target) return;
  setAlias(scenarioDisplayIdentity(target, runtimeEntries.value, aliases.value).xmlFileName, name);
}

function readHierarchyCollapsed(): boolean {
  try {
    return localStorage.getItem(MAP_HIERARCHY_COLLAPSED_STORAGE_KEY) === "true";
  } catch {
    return false;
  }
}
</script>

<template>
  <section ref="root" class="map-workspace" aria-labelledby="map-workspace-title">
    <h1 id="map-workspace-title" class="visually-hidden">地图编辑</h1>
    <template v-if="workspace.importedArtifact && workspace.selectedImportedMap">
      <ScenarioWorkspace
        v-if="activeScenario"
        ref="scenarioWorkspace"
        :key="`${workspace.projectSessionGeneration}:${requestedMode}`"
        :mode="requestedMode"
        :scenario-import-id="activeImportId"
        :country-id="selectedCountryId"
        :show-tax-income="taxIncomeVisible"
        :map-object-scale-preview="mapObjectScalePreview"
        embedded
        host-module-id="map"
        @map-ready="onMapReady"
        @map-load-error="onMapLoadError"
        @tax-mode-close="closeTaxIncomeMode"
      >
        <template #map-heading />
      </ScenarioWorkspace>
          <div class="map-hierarchy-dock map-workspace-navigation" :class="{ 'is-collapsed': hierarchyCollapsed }">
            <button
              class="icon-button map-hierarchy-collapse-toggle glass-map-tool"
              type="button"
              :aria-expanded="!hierarchyCollapsed"
              :aria-label="hierarchyCollapsed ? '展开模式、剧本与国家栏' : '折叠模式、剧本与国家栏'"
              @click="toggleHierarchy"
            >
              <PanelLeftOpen v-if="hierarchyCollapsed" :size="18" aria-hidden="true" />
              <PanelLeftClose v-else :size="18" aria-hidden="true" />
            </button>
            <MapHierarchyNavigator
              v-show="!hierarchyCollapsed"
              :mode="requestedMode"
              :maps="mapInventoryOptions"
              :active-map-key="activeMapInventoryKey"
              :scenarios="scenarioCatalogEntries"
              :scenario-import-id="activeImportId"
              :countries="countries"
              :country-names="countryNames"
              :country-id="selectedCountryId"
              :aliases="aliases"
              :runtime-entries="runtimeEntries"
              :revision="workspace.summary?.revision"
              :situation-open="situationOpen"
              :tax-income-visible="taxIncomeVisible"
              :scale-open="scalePanelOpen"
              @select-map="requestMap"
              @add-map="addMap"
              @select-mode="requestMode"
              @select-scenario="requestScenario"
              @select-country="requestCountry"
              @rename-scenario="openRename"
              @toggle-situation="toggleSituation"
              @toggle-tax-income="toggleTaxIncome"
              @toggle-scale="toggleScalePanel"
            />
            <MapScalePanel
              v-if="!taxIncomeVisible && scalePanelOpen && appearanceArtifact && appearanceMap"
              :key="workspace.projectSessionGeneration"
              :import-id="appearanceArtifact.importId"
              :map="appearanceMap"
              @close="closeScalePanel(true)"
              @preview-object-scale="mapObjectScalePreview = $event"
            />
          </div>
      <div v-show="!activeScenario" class="map-workspace-base-map">
        <MapCanvas
          :key="workspace.importedArtifact.importId"
          :import-id="workspace.importedArtifact.importId"
          :map="workspace.selectedImportedMap"
          :revision="workspace.summary?.revision ?? 0"
          :map-data-revision="workspace.mapDataRevision(workspace.selectedImportedMap.mapId)"
          :map-geometry-revision="workspace.mapGeometryRevision(workspace.selectedImportedMap.mapId)"
          :map-visual-revision="workspace.mapVisualRevision(workspace.selectedImportedMap.mapId)"
          :layers="['areas', 'labels']"
          :selected-area-id="baseAreaId"
          :preview-area-id="baseAreaId === null ? null : baseLinkPreviewAreaId"
          @preview-error="baseLinkPreviewError = $event"
          retain-on-deactivate
          :interaction-disabled="Boolean(workspace.busyAction) || workspace.backgroundOperationActive"
          @ready="onMapReady"
          @load-error="onMapLoadError"
          @area-activate="baseAreaId = $event?.id ?? null"
        />
        <MapAreaLinksPanel v-if="baseAreaId !== null" :key="`${workspace.importedArtifact.importId}:${workspace.selectedImportedMap.mapId}`"
          :import-id="workspace.importedArtifact.importId" :map="workspace.selectedImportedMap" :area-id="baseAreaId" :preview-error="baseLinkPreviewError" @close="baseAreaId = null" @preview="baseLinkPreviewAreaId = $event" />
      </div>

      <Teleport to="body">
        <section
          v-if="activeScenario && situationOpen && !taxIncomeVisible"
          id="map-situation-popover"
          ref="situationDialog"
          class="map-situation-popover glass-panel"
          :class="{
            'is-chart-expanded': situationChartsExpanded,
            'is-pinned': situationPinned,
            'is-interacting': situationPanelInteracting
          }"
          :style="situationPanelStyle"
          role="dialog"
          aria-modal="false"
          aria-labelledby="map-situation-popover-title"
          tabindex="-1"
          @keydown.esc.stop="closeSituation(true)"
        >
          <header class="map-situation-popover-header" @pointerdown="beginSituationDrag">
            <div class="map-situation-popover-title">
              <strong id="map-situation-popover-title">{{ locale.t("map.navigator.situation") }}</strong>
              <span>{{ activeScenario.fileName }}</span>
            </div>
            <div class="map-situation-popover-actions">
              <div class="resource-dashboard-view-switch map-situation-view-switch" role="group" aria-label="统计层级">
                <button type="button" :class="{ 'is-active': situationView === 'countries' }" :aria-pressed="situationView === 'countries'" aria-label="按国家查看态势" @click="situationView = 'countries'">
                  <UsersRound :size="17" aria-hidden="true" /><span>国家</span>
                </button>
                <button type="button" :class="{ 'is-active': situationView === 'alliances' }" :aria-pressed="situationView === 'alliances'" aria-label="按阵营查看态势" @click="situationView = 'alliances'">
                  <Shield :size="17" aria-hidden="true" /><span>阵营</span>
                </button>
              </div>
              <button
                class="icon-button map-situation-pin-button"
                :class="{ 'is-active': situationPinned }"
                type="button"
                :aria-pressed="situationPinned"
                :aria-label="situationPinned ? '取消固定态势窗口' : '固定态势窗口'"
                :title="situationPinned ? '取消固定' : '固定窗口'"
                @click="toggleSituationPinned"
              >
                <PinOff v-if="situationPinned" :size="18" aria-hidden="true" />
                <Pin v-else :size="18" aria-hidden="true" />
              </button>
              <button
                class="icon-button map-situation-expand-button"
                type="button"
                :aria-pressed="situationChartsExpanded"
                :aria-label="situationChartsExpanded ? '退出图表全屏' : '图表全屏'"
                @click="toggleSituationCharts"
              >
                <Minimize2 v-if="situationChartsExpanded" :size="18" aria-hidden="true" />
                <Maximize2 v-else :size="18" aria-hidden="true" />
              </button>
              <button
                class="icon-button"
                type="button"
                :aria-label="locale.t('app.panel.close')"
                @click="closeSituation(true, true)"
              >
                <X :size="17" aria-hidden="true" />
              </button>
            </div>
          </header>
          <ResourceDashboardWorkspace
            embedded
            :scenario-import-id="activeImportId"
            :view="situationView"
            :charts-expanded="situationChartsExpanded"
            @update:view="situationView = $event"
          />
          <template v-if="!situationChartsExpanded">
            <button
              v-for="handle in SITUATION_RESIZE_HANDLES"
              :key="handle"
              class="map-situation-resize-handle"
              :class="`map-situation-resize-handle--${handle}`"
              type="button"
              tabindex="-1"
              aria-hidden="true"
              @pointerdown.stop="beginSituationResize($event, handle)"
            />
          </template>
        </section>
      </Teleport>
    </template>

    <div v-else-if="workspace.mapResourceLoadState === 'failed' || workspace.mapResourceLoadState === 'paused'" class="map-empty-state">
      <h2>{{ workspace.mapResourceLoadState === 'paused' ? '地图加载已暂停' : '地图暂未载入' }}</h2>
      <p>工程中的地图仍然保留，可以继续载入。</p>
      <button class="button button--quiet" type="button" :disabled="workspace.backgroundOperationActive" @click="workspace.ensureModuleResources('map', true)">
        继续载入
      </button>
    </div>

    <div v-else-if="loadingWorkspaceData" class="map-empty-state" role="status" aria-live="polite">
      <span class="map-empty-icon" aria-hidden="true">
        <LoaderCircle class="operation-spinner" :size="24" />
      </span>
      <p class="eyebrow">正在准备</p>
      <h2>正在载入地图</h2>
      <p v-if="workspace.workspacePreloadProgress">
        已完成 {{ workspace.workspacePreloadProgress.completed }} / {{ workspace.workspacePreloadProgress.total }}
      </p>
    </div>

    <div v-else class="map-empty-state">
      <span class="map-empty-icon" aria-hidden="true"><FolderOpen :size="24" /></span>
      <p class="eyebrow">{{ locale.t("map.workspace.empty.eyebrow") }}</p>
      <h2>{{ locale.t("map.workspace.empty.title") }}</h2>
      <p>{{ locale.t("map.workspace.empty.description") }}</p>
      <div class="map-empty-actions">
        <button class="button button--quiet" type="button" @click="workspace.openMapResourceDialog('import')">
          <FolderOpen :size="17" />{{ locale.t("map.workspace.empty.open-import") }}
        </button>
      </div>
    </div>

    <ScenarioRenameDialog
      v-if="renameTarget"
      :open="true"
      :current-name="displayName(renameTarget)"
      :xml-file-name="scenarioDisplayIdentity(renameTarget, runtimeEntries, aliases).xmlFileName"
      @close="renameTarget = null"
      @save="saveRename"
      :persist="saveRename"
    />
    <DiscardChangesDialog
      v-if="pendingSelection"
      title="放弃当前地图草稿？"
      description="切换模式、剧本或国家会丢弃尚未保存的地块、国家或规则修改。"
      keep-label="继续编辑"
      discard-label="放弃并切换"
      @keep="pendingSelection = null"
      @discard="discardDraftAndSwitch"
    />
    <DiscardChangesDialog
      v-if="pendingMapSelection"
      :title="locale.t('map.navigator.map.switch-title')"
      :description="locale.t('map.navigator.map.switch-description')"
      :keep-label="locale.t('map.appearance.switch.keep')"
      :discard-label="locale.t('map.navigator.map.switch-discard')"
      @keep="pendingMapSelection = null"
      @discard="discardDraftAndSwitchMap"
    />
    <ConfirmDialog
      v-if="pendingScenarioMap"
      title="替换当前剧本的地图？"
      description="将替换当前剧本地图，清空原参战国家、外交、对话、归属、驻军、建筑、地块税收覆盖及当前剧本的全部事件，重建地块启用表。标题、共享素材和其他剧本不变。新地图需重新配置参战国家与领土后才能游玩；该操作可撤销恢复。"
      :busy="switchingScenarioMap"
      @close="pendingScenarioMap = null"
      @confirm="confirmScenarioMapSwitch"
    >
      <p v-if="scenarioMapSwitchError" class="form-error" role="alert">{{ scenarioMapSwitchError }}</p>
    </ConfirmDialog>
  </section>
</template>

<style scoped>
.map-workspace-base-map {
  position: relative;
  width: 100%;
  height: 100%;
  min-height: 0;
}

.map-workspace-map-picker {
  position: absolute;
  z-index: 7;
  top: 12px;
  left: 12px;
  display: flex;
  align-items: center;
  gap: 10px;
  max-width: calc(100% - 24px);
  padding: 8px 12px;
  border-radius: 8px;
  font-size: 0.8125rem;
}

.map-workspace-map-picker select {
  min-width: 0;
  min-height: 32px;
  max-width: 320px;
  color: var(--text-primary);
  background: var(--surface-solid);
}
</style>
