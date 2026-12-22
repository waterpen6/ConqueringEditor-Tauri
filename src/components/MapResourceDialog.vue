<script setup lang="ts">
import { computed, nextTick, ref, watch, type Component } from "vue";
import {
  ArrowLeft,
  ArrowRightLeft,
  CheckCircle2,
  Download,
  Eye,
  FileArchive,
  FolderInput,
  FolderOpen,
  FolderSearch,
  LoaderCircle,
  PackageOpen,
  ShieldAlert
} from "@lucide/vue";
import type { MapResourceDialogMode } from "../commands";
import { useDialogFocus } from "../composables/use-dialog-focus";
import {
  selectExportFile,
  selectLocalDirectory,
  selectLocalFile
} from "../services/native-dialog";
import { useLocaleStore } from "../stores/locale";
import { useShellStore } from "../stores/shell";
import { useWorkspaceStore } from "../stores/workspace";
import { useDeploymentRecoveryStore, recoveryItemKey } from "../stores/deployment-recovery";
import ConfirmDialog from "./ui/ConfirmDialog.vue";
import MapMigrationReportView from "./map/MapMigrationReport.vue";
import type {
  ExportResult,
  DeploymentRecoveryItem,
  ProjectMapCatalog,
  ImportedMapSummary,
  ProjectMapReplacementPlan,
  ProjectMapReplacementResult
} from "../types/contracts";

const workspace = useWorkspaceStore();
const locale = useLocaleStore();
const shell = useShellStore();
const recovery = useDeploymentRecoveryStore();
const checkingPrerequisites = ref(false);
const importPrerequisitesReady = ref(false);
const recoveryRequired = ref(false);
const recoveryConfirmation = ref<DeploymentRecoveryItem | null>(null);
const dialog = ref<HTMLElement | null>(null);
const firstWorkflowButton = ref<HTMLButtonElement | null>(null);
const sourcePathInput = ref<HTMLInputElement | null>(null);
const exportPathInput = ref<HTMLInputElement | null>(null);
type ImportWorkflow = "package" | "extract";
type ExtractionSourceMode = "game-project" | "apk";
type ExtractionOutcome = "replace";

const importWorkflow = ref<ImportWorkflow | null>(null);
const usingCurrentMapEdit = ref(false);
const extractionSourceMode = ref<ExtractionSourceMode>("game-project");
const extractionOutcome = ref<ExtractionOutcome | null>(null);
const sourcePath = ref("");
const importedSource = ref<{ importId: string; path: string } | null>(null);
const selectedMapIds = ref<number[]>([]);
const removeScenarios = ref(false);
const removeEvents = ref(false);
const replacementPlan = ref<ProjectMapReplacementPlan | null>(null);
const replacementConfirmed = ref(false);
const replacementResult = ref<ProjectMapReplacementResult | null>(null);
const completedMigrationReports = ref<NonNullable<ProjectMapReplacementPlan["migrationReports"]>>([]);
const savedResourceResult = ref<ExportResult | null>(null);
const saveDialogOpen = ref(false);
const exportPath = ref("");
const currentExportResult = ref<ExportResult | null>(null);
const inspectionError = ref("");
const checkingReplacement = ref(false);
const attemptedInspection = ref("");
const sourceReplacementChecked = ref(false);
const importingToProject = ref(false);
const importCatalog = ref<ProjectMapCatalog | null>(null);
const cleanupMode = ref<"keep" | "selected" | "all">("keep");
const cleanupMapIds = ref<number[]>([]);
const removeCountryProfiles = ref(false);
const cleanupConfirmed = ref(false);
const cleanupMaps = computed(() => (importCatalog.value?.maps ?? []).filter(map =>
  cleanupMode.value === "all" || (cleanupMode.value === "selected" && cleanupMapIds.value.includes(map.mapId))));
const cleanupScenarioFiles = computed(() => [...new Set(cleanupMaps.value.flatMap(map => map.scenarioFiles))]);
const cleanupReady = computed(() => cleanupMode.value === "keep" || (cleanupMaps.value.length > 0 && cleanupConfirmed.value));
watch(() => JSON.stringify([cleanupMode.value, cleanupMapIds.value, removeCountryProfiles.value, importCatalog.value?.fingerprint, selectedMapIds.value]),
  () => { cleanupConfirmed.value = false; }, { flush: "sync" });
watch(cleanupMode, mode => { if (mode === "keep") removeCountryProfiles.value = false; }, { flush: "sync" });
const compatibilityConfirmed = ref(true);

const mode = computed<MapResourceDialogMode>(
  () => workspace.mapResourceDialogMode ?? "import"
);
const isImport = computed(() => mode.value === "import");
const isExport = computed(() => mode.value === "export");
const isPackageWorkflow = computed(
  () => isImport.value && importWorkflow.value === "package"
);
const isExtractWorkflow = computed(
  () => isImport.value && importWorkflow.value === "extract"
);
const isReplacementFlow = computed(
  () => usingCurrentMapEdit.value
);
const operationLocked = computed(
  () => saveDialogOpen.value
    || checkingPrerequisites.value
    || Boolean(recoveryConfirmation.value)
    || importingToProject.value
    || Boolean(workspace.busyAction)
    || workspace.backgroundOperationActive
);
const closeLocked = computed(() => importingToProject.value || saveDialogOpen.value
  || Boolean(workspace.busyAction) || workspace.backgroundOperationActive);
const dialogIcon = computed<Component>(() => {
  if (isExport.value) return Download;
  return FolderInput;
});
const dialogTitle = computed(() =>
  locale.t(`deployment.map-dialog.${mode.value}.title`)
);
const dialogDescription = computed(() =>
  locale.t(`deployment.map-dialog.${mode.value}.description`)
);
const sourceSectionTitle = computed(() =>
  usingCurrentMapEdit.value
    ? locale.t(
        "deployment.map-workflow.current.source-title",
        {},
        localizedFallback("当前地图编辑副本", "Current map editing copy")
      )
    : locale.t(isExtractWorkflow.value
      ? "deployment.map-dialog.extract.source-title"
      : "deployment.map-dialog.import.source-title")
);
const sourceDescription = computed(() =>
  usingCurrentMapEdit.value
    ? locale.t(
        "deployment.map-workflow.current.source-description",
        {},
        localizedFallback(
          "来源已锁定为当前地图编辑副本，不会重新读取原 ZIP。",
          "The source is locked to the current map editing copy; the original ZIP will not be re-read."
        )
      )
    : locale.t(isExtractWorkflow.value
      ? "deployment.map-workflow.extract.source-description"
      : "deployment.map-workflow.package.source-description")
);
const sourcePathLabel = computed(() =>
  usingCurrentMapEdit.value
    ? locale.t(
        "deployment.map-workflow.current.source-path",
        {},
        localizedFallback("当前编辑副本", "Current editing copy")
      )
    : locale.t("deployment.map-exchange.source.path")
);
const currentMapEditTitle = computed(() =>
  locale.t(
    "deployment.map-workflow.current.title",
    {},
    localizedFallback("应用当前地图编辑", "Apply current map edits")
  )
);
const currentMapEditDescription = computed(() =>
  locale.t(
    "deployment.map-workflow.current.description",
    {},
    localizedFallback(
      "应用已修改的地图，保留当前剧本和事件。",
      "Apply edited maps and preserve current scenarios and events."
    )
  )
);
const currentMapEditReadyLabel = computed(() =>
  locale.t(
    "deployment.map-workflow.current.ready",
    {},
    localizedFallback(
      "当前地图编辑副本已载入，不会重新读取原 ZIP。",
      "The current map editing copy is loaded; the original ZIP will not be re-read."
    )
  )
);

const { trapFocus } = useDialogFocus(dialog, () =>
  isExport.value
    ? exportPathInput.value
    : importWorkflow.value
      ? sourcePathInput.value
      : firstWorkflowButton.value
);

const canImportSource = computed(
  () => Boolean(importWorkflow.value)
    && sourcePath.value.trim().length > 0
    && !usingCurrentMapEdit.value
    && !operationLocked.value
);
const currentMapEditArtifact = computed(() => {
  const project = workspace.summary;
  const artifact = workspace.importedArtifact;
  if (
    !project
    || !artifact
    || artifact.maps.length === 0
    || !project.pendingDeploymentImportIds.includes(artifact.importId)
  ) return null;
  const normalize = (path: string) => path.replaceAll("\\", "/").replace(/\/+$/u, "").toLocaleLowerCase("en-US");
  const root = normalize(project.rootPath);
  if (![root, `${root}/app/src/main/assets`].includes(normalize(artifact.artifactPath))) return null;
  return artifact;
});
const activeImportedArtifact = computed(() => {
  const source = importedSource.value;
  const artifact = workspace.importedProjectArtifacts.find(candidate => candidate.importId === source?.importId);
  if (
    !source
    || !artifact
    || artifact.importId !== source.importId
    || source.path !== sourcePath.value.trim()
  ) return null;
  return artifact;
});
const hasDirectImportMaps = computed(
  () => activeImportedArtifact.value?.maps.some(mapDeployable) ?? false
);
const canPrepareReplacement = computed(
  () => isReplacementFlow.value
    && Boolean(workspace.summary && activeImportedArtifact.value?.maps.length)
    && selectedMapIds.value.length > 0
    && selectedMapIds.value.every((id) => activeImportedArtifact.value?.maps.some(
      (map) => map.mapId === id && mapDeployable(map)
    ))
    && !operationLocked.value
);
const showReplacementOptions = computed(() =>
  isReplacementFlow.value && hasDirectImportMaps.value && sourceReplacementChecked.value
);
const inspectionKey = computed(() => JSON.stringify([
  isReplacementFlow.value,
  activeImportedArtifact.value?.importId,
  workspace.summary?.rootPath,
  workspace.summary?.revision,
  selectedMapIds.value,
  removeScenarios.value,
  removeEvents.value
]));
const canSaveImported = computed(
  () => isExtractWorkflow.value
    && Boolean(workspace.summary && activeImportedArtifact.value?.maps.length)
    && selectedMapIds.value.length > 0
    && !operationLocked.value
);
const sourceCapabilityNotices = computed(() =>
  (activeImportedArtifact.value?.capabilities ?? [])
    .filter((entry) =>
      entry.status !== "supported"
      && [
        "native-source-migration",
        "source-map-compatibility",
        "remake-deploy"
      ].includes(entry.capability)
    )
    .slice(0, 6)
);
const editingCapabilityNotices = computed(() =>
  (activeImportedArtifact.value?.capabilities ?? []).filter((entry) =>
    entry.status !== "supported"
    && ["topology-physical-edit", "raster-cell-edit"].includes(entry.capability)
  )
);
const canApplyReplacement = computed(
  () => Boolean(
    isReplacementFlow.value
    && replacementPlan.value
    && !replacementPlan.value.blocked
    && replacementConfirmed.value
    && !checkingReplacement.value
    && attemptedInspection.value === inspectionKey.value
    && !replacementResult.value
    && !operationLocked.value
  )
);
const canExportCurrent = computed(
  () => isExport.value
    && Boolean(workspace.summary)
    && exportPath.value.trim().toLowerCase().endsWith(".zip")
    && !operationLocked.value
);
const canImportIntoProject = computed(() => !usingCurrentMapEdit.value
  && Boolean(activeImportedArtifact.value) && selectedMapIds.value.length > 0
  && cleanupReady.value && compatibilityConfirmed.value
  && selectedMapIds.value.every((id) => activeImportedArtifact.value?.maps.some((map) => map.mapId === id && mapDeployable(map)))
  && importPrerequisitesReady.value && !recoveryRequired.value && !operationLocked.value && !replacementResult.value);

async function checkImportPrerequisites(): Promise<ProjectMapCatalog | null> {
  const project = workspace.summary;
  if (!project || checkingPrerequisites.value) return null;
  const session = workspace.projectSessionGeneration;
  checkingPrerequisites.value = true;
  importPrerequisitesReady.value = false;
  inspectionError.value = "";
  try {
    const overview = await recovery.scan(project.rootPath, project.revision);
    if (workspace.summary?.rootPath !== project.rootPath || workspace.projectSessionGeneration !== session) return null;
    recoveryRequired.value = !overview || overview.requiresAttention;
    if (!overview) inspectionError.value = recovery.errorMessage || "工程状态检查未完成，请重新检查后再提取地图。";
    if (!overview || overview.requiresAttention) return null;
    const catalog = await workspace.prepareMapImport(activeImportedArtifact.value?.importId, [...selectedMapIds.value]);
    if (workspace.summary?.rootPath !== project.rootPath || workspace.projectSessionGeneration !== session) return null;
    if (!catalog) inspectionError.value = workspace.errorMessage || "地图导入前置检查未完成，请重试。";
    importPrerequisitesReady.value = Boolean(catalog);
    importCatalog.value = catalog;
    return catalog;
  } finally {
    checkingPrerequisites.value = false;
  }
}

async function recoverImportTransaction(): Promise<void> {
  const item = recoveryConfirmation.value;
  if (!item) return;
  const restored = await workspace.recoverMapImportTransaction(item);
  recoveryConfirmation.value = null;
  if (!restored) {
    inspectionError.value = workspace.errorMessage || recovery.errorMessage;
    return;
  }
  await checkImportPrerequisites();
}

async function importIntoProject(): Promise<void> {
  if (!canImportIntoProject.value || !activeImportedArtifact.value || !workspace.summary) return;
  const reviewedFingerprint = importCatalog.value?.fingerprint;
  const removeMapIds = cleanupMaps.value.map(map => map.mapId);
  const removeProfiles = removeMapIds.length > 0 && removeCountryProfiles.value;
  const rootPath = workspace.summary.rootPath;
  const session = workspace.projectSessionGeneration;
  const importId = activeImportedArtifact.value.importId;
  const mapIds = [...selectedMapIds.value];
  const catalog = await checkImportPrerequisites();
  if (!catalog) return;
  if (workspace.summary?.rootPath !== rootPath || workspace.projectSessionGeneration !== session
    || activeImportedArtifact.value?.importId !== importId) return;
  if (removeMapIds.length && (catalog.fingerprint !== reviewedFingerprint || !cleanupConfirmed.value)) {
    inspectionError.value = "工程资源已更新，请重新核对下方清理范围并确认。";
    return;
  }
  importingToProject.value = true;
  inspectionError.value = "";
  try {
    if (workspace.summary?.rootPath !== rootPath || workspace.projectSessionGeneration !== session) return;
    const result = await workspace.manageProjectMap({
      action: "import", mapId: 0, rootPath, fingerprint: catalog.fingerprint,
      importId, sourceMapIds: mapIds, removeMapIds, removeBindings: removeMapIds.length > 0,
      removeCountryProfiles: removeProfiles, confirm: true
    });
    if (!result) inspectionError.value = workspace.errorMessage || "地图导入未完成";
    else {
      replacementResult.value = result;
      if (result.reloadError || workspace.errorMessage) {
        inspectionError.value = `地图导入已完成，但编辑副本重载未完成：${result.reloadError?.message ?? workspace.errorMessage}`;
      }
    }
  } catch (error) {
    inspectionError.value = error instanceof Error ? error.message : String((error as { message?: unknown })?.message ?? error);
  } finally { importingToProject.value = false; }
}

const replacementRemovedCount = computed(() => {
  const result = replacementResult.value;
  return result
    ? result.removedMapFileCount
      + result.removedScenarioFileCount
      + result.removedEventFileCount
      + result.removedRelatedFileCount
    : 0;
});

function mapDeployCapability(map: ImportedMapSummary) {
  return map.capabilities?.find((entry) => entry.capability === "remake-deploy") ?? null;
}

function mapSourceCompatibility(map: ImportedMapSummary) {
  return map.capabilities?.find(
    (entry) => entry.capability === "source-map-compatibility" && entry.status !== "supported"
  ) ?? null;
}

function mapDeployable(map: ImportedMapSummary): boolean {
  return mapDeployCapability(map)?.status === "supported";
}

function mapSelected(mapId: number): boolean {
  return selectedMapIds.value.includes(mapId);
}

function localizedFallback(zhCN: string, enUS: string): string {
  return locale.locale === "en-US" ? enUS : zhCN;
}

function mapStatusClass(map: ImportedMapSummary): string {
  if (isExtractWorkflow.value && !mapDeployable(map)) return "is-save-only";
  return mapDeployable(map) ? "is-ready" : "is-blocked";
}

function mapStatusLabel(map: ImportedMapSummary): string {
  if (isExtractWorkflow.value) {
    return locale.t(mapDeployable(map)
      ? "deployment.map-exchange.extract.deploy-ready"
      : "deployment.map-exchange.extract.save-only");
  }
  return locale.t(mapDeployable(map)
    ? "deployment.map-exchange.import.deploy-ready"
    : "deployment.map-exchange.import.edit-only");
}

function toggleMapSelection(mapId: number, selected: boolean): void {
  const next = new Set(selectedMapIds.value);
  if (selected) next.add(mapId);
  else next.delete(mapId);
  selectedMapIds.value = [...next].sort((left, right) => left - right);
}

function onMapSelectionChange(mapId: number, event: Event): void {
  toggleMapSelection(mapId, (event.currentTarget as HTMLInputElement).checked);
  if (!usingCurrentMapEdit.value) void checkImportPrerequisites();
}

function resetImportedSource(): void {
  cleanupMode.value = "keep";
  cleanupMapIds.value = [];
  removeCountryProfiles.value = false;
  cleanupConfirmed.value = false;
  usingCurrentMapEdit.value = false;
  importedSource.value = null;
  selectedMapIds.value = [];
  extractionOutcome.value = null;
  sourceReplacementChecked.value = false;
  removeScenarios.value = false;
  removeEvents.value = false;
  resetOutputState();
}

function resetOutputState(): void {
  completedMigrationReports.value = [];
  replacementPlan.value = null;
  replacementConfirmed.value = false;
  replacementResult.value = null;
  savedResourceResult.value = null;
  inspectionError.value = "";
  attemptedInspection.value = "";
}

async function selectImportWorkflow(nextWorkflow: ImportWorkflow): Promise<void> {
  if (importWorkflow.value === nextWorkflow || operationLocked.value) return;
  importWorkflow.value = nextWorkflow;
  extractionSourceMode.value = "game-project";
  sourcePath.value = "";
  resetImportedSource();
  await checkImportPrerequisites();
}

function selectCurrentMapEdit(): void {
  const artifact = currentMapEditArtifact.value;
  if (!artifact || operationLocked.value) return;
  importWorkflow.value = "package";
  extractionSourceMode.value = "game-project";
  extractionOutcome.value = null;
  sourcePath.value = "";
  resetImportedSource();
  usingCurrentMapEdit.value = true;
  const currentCopyPath = artifact.workingCopyPath;
  sourcePath.value = currentCopyPath;
  importedSource.value = { importId: artifact.importId, path: currentCopyPath };
  selectedMapIds.value = artifact.maps
    .filter(mapDeployable)
    .map((map) => map.mapId)
    .sort((left, right) => left - right);
  removeScenarios.value = false;
  removeEvents.value = false;
  resetOutputState();
}

function returnToImportChoice(): void {
  if (operationLocked.value) return;
  importWorkflow.value = null;
  extractionSourceMode.value = "game-project";
  sourcePath.value = "";
  resetImportedSource();
}

function selectExtractionSourceMode(nextMode: ExtractionSourceMode): void {
  if (extractionSourceMode.value === nextMode || operationLocked.value) return;
  extractionSourceMode.value = nextMode;
  sourcePath.value = "";
  resetImportedSource();
}

function selectExtractionOutcome(nextOutcome: ExtractionOutcome): void {
  const artifact = activeImportedArtifact.value;
  if (!isExtractWorkflow.value || !artifact || operationLocked.value) return;
  extractionOutcome.value = nextOutcome;
  selectedMapIds.value = artifact.maps
    .filter(mapDeployable)
    .map((map) => map.mapId)
    .sort((left, right) => left - right);
  resetOutputState();
}

function mapSelectionDisabled(map: ImportedMapSummary): boolean {
  return operationLocked.value || (isReplacementFlow.value && !mapDeployable(map));
}

function closeDialog(): void {
  if (closeLocked.value) return;
  workspace.openMapResourceDialog("manage");
}

function showMaps(): void {
  if (operationLocked.value || !activeImportedArtifact.value) return;
  shell.activateModule("map");
  workspace.closeMapResourceDialog();
}

function clearConflictingRelatedData(): void {
  if (operationLocked.value || checkingReplacement.value) return;
  removeScenarios.value = true;
  removeEvents.value = true;
}

async function chooseSource(): Promise<void> {
  if (operationLocked.value) return;
  const selected = isExtractWorkflow.value && extractionSourceMode.value === "game-project"
    ? await selectLocalDirectory(locale.t("deployment.map-exchange.source.project-picker"))
    : await selectLocalFile(locale.t(
        isPackageWorkflow.value
          ? "deployment.map-exchange.source.package-picker"
          : "deployment.map-exchange.source.apk-picker"
      ), [{
        name: locale.t(isPackageWorkflow.value
          ? "deployment.map-exchange.source.package-filter"
          : "deployment.map-exchange.source.apk-filter"),
        extensions: isPackageWorkflow.value ? ["zip"] : ["apk"]
      }]);
  if (selected) {
    sourcePath.value = selected;
    await nextTick();
    await importSource();
  }
}

async function importSource(): Promise<void> {
  if (!canImportSource.value) return;
  if (activeImportedArtifact.value) return;
  const path = sourcePath.value.trim();
  const rootPath = workspace.summary?.rootPath;
  const session = workspace.projectSessionGeneration;
  const workflow = importWorkflow.value;
  const isCurrent = () => workspace.summary?.rootPath === rootPath
    && workspace.projectSessionGeneration === session && importWorkflow.value === workflow
    && sourcePath.value.trim() === path;
  if (!await checkImportPrerequisites() || !isCurrent()) return;
  resetImportedSource();
  const imported = await workspace.importProjectArtifact(path, "native-source", { activateMap: isExtractWorkflow.value });
  if (!isCurrent()) return;
  if (!imported?.maps.length) {
    inspectionError.value = workspace.errorMessage || localizedFallback(
      "未发现可导入的地图，请重新选择地图包。",
      "No importable maps found. Choose another map package."
    );
    return;
  }
  importedSource.value = { importId: imported.importId, path };
  selectedMapIds.value = imported.maps
    .filter((map) => isExtractWorkflow.value || mapDeployable(map))
    .map((map) => map.mapId)
    .sort((left, right) => left - right);
  await checkImportPrerequisites();
  if (workflow === "package" && isCurrent()) {
    if (selectedMapIds.value.length !== imported.maps.length) {
      inspectionError.value = "地图包包含无法追加的地图，请查看对应地图的错误说明。";
      return;
    }
  }
}

async function chooseSaveTarget(): Promise<string | null> {
  const project = workspace.summary;
  if (!project || operationLocked.value) return null;
  const separator = project.rootPath.includes("\\") ? "\\" : "/";
  const root = project.rootPath.replace(/[\\/]+$/u, "");
  const lastSeparator = Math.max(root.lastIndexOf("\\"), root.lastIndexOf("/"));
  const parent = lastSeparator > 0 ? root.slice(0, lastSeparator) : root;
  const defaultPath = `${parent}${separator}${timestampedMapPackageName("extracted-map-resources")}`;
  saveDialogOpen.value = true;
  try {
    const selected = await selectExportFile(
      locale.t("deployment.map-exchange.save.picker"),
      defaultPath,
      [{
        name: locale.t("deployment.map-exchange.save.filter"),
        extensions: ["zip"]
      }]
    );
    if (!selected) return null;
    return selected.toLowerCase().endsWith(".zip") ? selected : `${selected}.zip`;
  } finally {
    saveDialogOpen.value = false;
  }
}

async function saveImportedMaps(): Promise<void> {
  if (!canSaveImported.value) return;
  const mapIds = [...selectedMapIds.value];
  savedResourceResult.value = null;
  const targetPath = await chooseSaveTarget();
  if (!targetPath) return;
  savedResourceResult.value = await workspace.exportImportedMapResources({
    mapIds,
    targetPath
  });
}

async function prepareReplacement(): Promise<void> {
  if (!canPrepareReplacement.value || checkingReplacement.value) return;
  checkingReplacement.value = true;
  attemptedInspection.value = inspectionKey.value;
  inspectionError.value = "";
  try {
    if (usingCurrentMapEdit.value && workspace.summary?.dirty) {
      if (!await workspace.saveCheckpoint()) {
        inspectionError.value = workspace.errorMessage;
        return;
      }
    }
    const key = inspectionKey.value;
    attemptedInspection.value = key;
    const plan = await workspace.prepareProjectMapReplacement({
      mapIds: [...selectedMapIds.value],
      removeScenarios: removeScenarios.value,
      removeEvents: removeEvents.value,
      preserveCountryResources: true
    });
    
    if (key !== inspectionKey.value) return;
    replacementPlan.value = plan;
    if (plan && !plan.blocked) sourceReplacementChecked.value = true;
    if (!plan) inspectionError.value = workspace.errorMessage || localizedFallback(
      "地图替换检查未完成，请重试。", "Map replacement check did not complete. Retry."
    );
  } finally {
    checkingReplacement.value = false;
  }
}

function retryInspection(): void {
  if (operationLocked.value || checkingReplacement.value) return;
  if (recoveryRequired.value || (activeImportedArtifact.value && !usingCurrentMapEdit.value)) void checkImportPrerequisites();
  else if (activeImportedArtifact.value) attemptedInspection.value = "";
  else void importSource();
}

async function applyReplacement(): Promise<void> {
  const plan = replacementPlan.value;
  if (!plan || !canApplyReplacement.value) return;
  const result = await workspace.applyProjectMapReplacement(plan, replacementConfirmed.value);
  if (!result) return;
  completedMigrationReports.value = plan.migrationReports ?? [];
  replacementResult.value = result;
  replacementPlan.value = null;
  replacementConfirmed.value = false;
}

async function chooseExportTarget(): Promise<void> {
  const project = workspace.summary;
  if (!project || operationLocked.value) return;
  const separator = project.rootPath.includes("\\") ? "\\" : "/";
  const defaultPath = `${project.rootPath.replace(/[\\/]+$/u, "")}${separator}${timestampedMapPackageName("current-map-resources")}`;
  const selected = await selectExportFile(
    locale.t("deployment.map-exchange.export.picker"),
    defaultPath,
    [{
      name: locale.t("deployment.map-exchange.export.filter"),
      extensions: ["zip"]
    }]
  );
  if (selected) exportPath.value = selected;
}

async function exportCurrentMap(): Promise<void> {
  if (!canExportCurrent.value) return;
  currentExportResult.value = await workspace.exportCurrentProjectMapResources(exportPath.value);
}

function timestampedMapPackageName(prefix: string): string {
  const now = new Date();
  const date = [now.getFullYear(), now.getMonth() + 1, now.getDate()].map((part) => String(part).padStart(2, "0")).join("");
  const time = [now.getHours(), now.getMinutes(), now.getSeconds()].map((part) => String(part).padStart(2, "0")).join("");
  return `${prefix}-${date}-${time}-${String(now.getMilliseconds()).padStart(3, "0")}.zip`;
}

watch(removeScenarios, (remove) => {
  if (remove) removeEvents.value = true;
});

watch(mode, () => {
  importWorkflow.value = null;
  extractionSourceMode.value = "game-project";
  extractionOutcome.value = null;
  sourcePath.value = "";
  exportPath.value = "";
  currentExportResult.value = null;
  resetImportedSource();
});

watch(
  inspectionKey,
  () => {
    replacementPlan.value = null;
    replacementConfirmed.value = false;
    savedResourceResult.value = null;
    inspectionError.value = "";
    attemptedInspection.value = "";
  },
  { flush: "sync" }
);

watch(
  [inspectionKey, operationLocked, checkingReplacement, attemptedInspection],
  () => {
    if (canPrepareReplacement.value && !checkingReplacement.value
      && !replacementResult.value && attemptedInspection.value !== inspectionKey.value) {
      void prepareReplacement();
    }
  }
);

watch(sourcePath, (nextPath) => {
  if (importedSource.value?.path !== nextPath.trim()) resetImportedSource();
});

watch(exportPath, () => {
  currentExportResult.value = null;
});

</script>

<template>
  <div
    class="modal-backdrop map-resource-dialog-backdrop"
    role="presentation"
    @mousedown.self="closeDialog"
  >
    <section
      ref="dialog"
      :class="[
        'map-resource-dialog',
        'glass-modal',
        `is-${mode}`,
        {
          'is-choosing': isImport && !importWorkflow,
          'is-inspecting': isImport && importWorkflow && !showReplacementOptions
        }
      ]"
      role="dialog"
      aria-modal="true"
      aria-labelledby="map-resource-dialog-title"
      aria-describedby="map-resource-dialog-description"
      tabindex="-1"
      @keydown="trapFocus"
      @keydown.esc="closeDialog"
    >
      <header class="map-resource-dialog__header">
        <span class="map-resource-dialog__mark" aria-hidden="true">
          <component :is="dialogIcon" :size="21" />
        </span>
        <div>
          <p class="eyebrow">{{ locale.t("deployment.map-dialog.eyebrow") }}</p>
          <h2 id="map-resource-dialog-title">{{ dialogTitle }}</h2>
          <p id="map-resource-dialog-description">{{ dialogDescription }}</p>
        </div>
        <button
          class="icon-button"
          type="button"
          aria-label="返回地图管理"
          title="返回地图管理"
          :disabled="closeLocked"
          @click="closeDialog"
        >
          <ArrowLeft :size="20" aria-hidden="true" />
        </button>
      </header>

      <div v-if="isExport" class="map-resource-dialog__body is-single">
        <section class="map-resource-pane map-resource-export-pane">
          <header class="map-resource-pane__header">
            <span class="map-resource-step">1</span>
            <div>
              <h3>{{ locale.t("deployment.map-exchange.export.title") }}</h3>
              <p>{{ locale.t("deployment.map-exchange.export.description") }}</p>
            </div>
          </header>

          <label class="map-resource-field">
            <span>{{ locale.t("deployment.map-exchange.export.path") }}</span>
            <div class="map-resource-path">
              <Download :size="18" aria-hidden="true" />
              <input
                ref="exportPathInput"
                v-model.trim="exportPath"
                type="text"
                autocomplete="off"
                :disabled="operationLocked"
                placeholder="F:\\...\\current-map-resources.zip"
                @keydown.enter="exportCurrentMap"
              />
              <button
                type="button"
                :title="locale.t('deployment.map-exchange.export.choose')"
                :aria-label="locale.t('deployment.map-exchange.export.choose')"
                :disabled="operationLocked"
                @click="chooseExportTarget"
              >
                <FolderOpen :size="18" aria-hidden="true" />
              </button>
            </div>
          </label>

          <button
            class="button button--primary map-resource-action"
            type="button"
            :disabled="!canExportCurrent"
            :aria-busy="workspace.busyAction === 'export-project-map'"
            @click="exportCurrentMap"
          >
            <LoaderCircle
              v-if="workspace.busyAction === 'export-project-map'"
              class="operation-spinner"
              :size="18"
            />
            <Download v-else :size="18" aria-hidden="true" />
            {{ workspace.busyAction === "export-project-map"
              ? locale.t("deployment.map-exchange.export.running")
              : locale.t("deployment.map-exchange.export.action") }}
          </button>

          <div v-if="currentExportResult" class="map-resource-result" role="status">
            <CheckCircle2 :size="19" aria-hidden="true" />
            <div>
              <strong>
                {{ locale.t("deployment.map-exchange.export.completed", {
                  count: currentExportResult.entryCount
                }) }}
              </strong>
              <small>{{ currentExportResult.artifactPath }}</small>
            </div>
          </div>
        </section>
      </div>

      <div v-else-if="!importWorkflow" class="map-resource-dialog__body is-single is-choice">
        <section class="map-resource-pane map-resource-choice-pane">
          <header class="map-resource-choice-pane__header">
            <h3>{{ locale.t("deployment.map-workflow.title") }}</h3>
            <p>{{ locale.t("deployment.map-workflow.description") }}</p>
          </header>

          <div
            class="map-import-workflows"
            role="radiogroup"
            :aria-label="locale.t('deployment.map-workflow.title')"
          >
            <button
              ref="firstWorkflowButton"
              type="button"
              role="radio"
              aria-checked="false"
              :disabled="operationLocked"
              @click="selectImportWorkflow('package')"
            >
              <span class="map-import-workflows__icon" aria-hidden="true">
                <FileArchive :size="20" />
              </span>
              <span>
                <strong>{{ locale.t("deployment.map-workflow.package.title") }}</strong>
                <small>{{ locale.t("deployment.map-workflow.package.description") }}</small>
              </span>
              <ArrowRightLeft :size="18" aria-hidden="true" />
            </button>
            <button
              type="button"
              role="radio"
              aria-checked="false"
              :disabled="operationLocked"
              @click="selectImportWorkflow('extract')"
            >
              <span class="map-import-workflows__icon" aria-hidden="true">
                <PackageOpen :size="20" />
              </span>
              <span>
                <strong>{{ locale.t("deployment.map-workflow.extract.title") }}</strong>
                <small>{{ locale.t("deployment.map-workflow.extract.description") }}</small>
              </span>
              <ArrowRightLeft :size="18" aria-hidden="true" />
            </button>
            <button
              v-if="currentMapEditArtifact"
              class="map-import-workflows__current"
              type="button"
              role="radio"
              aria-checked="false"
              :disabled="operationLocked"
              @click="selectCurrentMapEdit"
            >
              <span class="map-import-workflows__icon" aria-hidden="true">
                <CheckCircle2 :size="20" />
              </span>
              <span>
                <strong>{{ currentMapEditTitle }}</strong>
                <small>{{ currentMapEditDescription }}</small>
              </span>
              <ArrowRightLeft :size="18" aria-hidden="true" />
            </button>
          </div>
        </section>
      </div>

      <div
        v-else
        :class="['map-resource-dialog__body', { 'is-single': !showReplacementOptions }]"
      >
        <section class="map-resource-pane map-resource-source-pane">
          <header class="map-resource-pane__header">
            <span class="map-resource-step">1</span>
            <div>
              <h3>{{ sourceSectionTitle }}</h3>
              <p>{{ sourceDescription }}</p>
            </div>
          </header>

          <div
            v-if="isExtractWorkflow"
            class="map-resource-modes"
            role="radiogroup"
            :aria-label="locale.t('deployment.map-exchange.source.mode')"
          >
            <button
              type="button"
              role="radio"
              :aria-checked="extractionSourceMode === 'game-project'"
              :class="{ 'is-active': extractionSourceMode === 'game-project' }"
              :disabled="operationLocked"
              @click="selectExtractionSourceMode('game-project')"
            >
              <FolderSearch :size="17" aria-hidden="true" />
              {{ locale.t("deployment.map-exchange.source.project") }}
            </button>
            <button
              type="button"
              role="radio"
              :aria-checked="extractionSourceMode === 'apk'"
              :class="{ 'is-active': extractionSourceMode === 'apk' }"
              :disabled="operationLocked"
              @click="selectExtractionSourceMode('apk')"
            >
              <FileArchive :size="17" aria-hidden="true" />
              {{ locale.t("deployment.map-exchange.source.apk") }}
            </button>
          </div>

          <label class="map-resource-field">
            <span>{{ sourcePathLabel }}</span>
            <div class="map-resource-path">
              <FolderOpen :size="18" aria-hidden="true" />
              <input
                ref="sourcePathInput"
                v-model.trim="sourcePath"
                type="text"
                autocomplete="off"
                :disabled="operationLocked"
                :readonly="usingCurrentMapEdit"
                :placeholder="isPackageWorkflow
                  ? locale.t('deployment.map-exchange.source.package-placeholder')
                  : extractionSourceMode === 'game-project'
                    ? locale.t('deployment.map-exchange.source.project-placeholder')
                    : locale.t('deployment.map-exchange.source.apk-placeholder')"
                @keydown.enter="importSource"
                @change="importSource"
              />
              <button
                type="button"
                :title="locale.t('deployment.map-exchange.source.choose')"
                :aria-label="locale.t('deployment.map-exchange.source.choose')"
                :disabled="operationLocked || usingCurrentMapEdit"
                @click="chooseSource"
              >
                <FolderOpen :size="18" aria-hidden="true" />
              </button>
            </div>
          </label>

          <div v-if="recoveryRequired" class="map-resource-source-errors" role="alert">
            <strong>自动处理后仍有需要确认的工程部署事务</strong>
            <p>未提交的暂存残留会自动隔离保留；以下事务无法安全自动处理，确认完成后才能提取或导入地图。</p>
            <ul class="map-replacement-reasons">
              <li v-for="item in recovery.attentionEntries" :key="recoveryItemKey(item)">
                <strong>{{ item.operationId }}</strong>
                <p>{{ item.message }}</p>
                <code>{{ item.transactionPath }}</code>
                <button v-if="item.recoverable && item.manifestSha256" class="button button--quiet" type="button" :disabled="operationLocked" @click="recoveryConfirmation = item">恢复事务前版本</button>
                <p v-else>事务证据不完整，需要人工复核该目录；请勿直接删除事务文件或备份。</p>
              </li>
            </ul>
            <button class="button button--quiet" type="button" :disabled="operationLocked" @click="checkImportPrerequisites">重新检查</button>
          </div>
          <div v-if="workspace.busyAction === 'import' || checkingReplacement || checkingPrerequisites" class="map-resource-check" role="status">
            <LoaderCircle class="operation-spinner" :size="18" aria-hidden="true" />
            {{ checkingPrerequisites ? '正在检查工程并自动处理未提交事务…' : locale.t('deployment.map-exchange.import.checking') }}
          </div>
          <div v-if="inspectionError" class="map-resource-check is-error" role="alert">
            <ShieldAlert :size="18" aria-hidden="true" />
            <span>{{ inspectionError }}</span>
            <button class="button button--quiet" type="button" :disabled="operationLocked || checkingReplacement" @click="retryInspection">
              {{ locale.t('deployment.map-exchange.import.retry') }}
            </button>
          </div>

          <div v-if="activeImportedArtifact" class="map-resource-result" role="status">
            <CheckCircle2 v-if="hasDirectImportMaps" :size="19" aria-hidden="true" />
            <ShieldAlert v-else :size="19" aria-hidden="true" />
            <div>
              <strong>
                {{ usingCurrentMapEdit
                  ? currentMapEditReadyLabel
                  : locale.t("deployment.map-exchange.import.ready", {
                      count: activeImportedArtifact.mapCount,
                      format: activeImportedArtifact.artifactKind
                    }) }}
              </strong>
              <small>{{ usingCurrentMapEdit
                ? activeImportedArtifact.workingCopyPath
                : activeImportedArtifact.artifactPath }}</small>
            </div>
          </div>

          <div v-if="replacementPlan?.blocked && !showReplacementOptions" class="map-resource-source-errors" role="alert">
            <strong>{{ locale.t('deployment.map-exchange.replace.blocked') }}</strong>
            <ul class="map-replacement-reasons">
              <li v-for="reason in replacementPlan.reasons" :key="reason">{{ reason }}</li>
              <li v-for="conflict in replacementPlan.conflictSamples" :key="conflict">{{ conflict }}</li>
            </ul>
            <button
              v-if="replacementPlan.conflictingScenarioCount || replacementPlan.conflictingEventCount"
              class="button button--quiet map-resource-action"
              type="button"
              :disabled="operationLocked || checkingReplacement"
              @click="clearConflictingRelatedData"
            >{{ locale.t('deployment.map-exchange.replace.clear-conflicts') }}</button>
          </div>

          <details v-if="sourceCapabilityNotices.length" class="map-resource-edit-notices">
            <summary>兼容转换详情</summary>
          <ul class="map-resource-notices">
            <li v-for="entry in sourceCapabilityNotices" :key="entry.capability">
              {{ entry.message }}
            </li>
          </ul>
          </details>

          <details v-if="editingCapabilityNotices.length" class="map-resource-edit-notices">
            <summary>{{ locale.t('deployment.map-exchange.import.editing-limits') }}</summary>
            <ul class="map-resource-notices">
              <li v-for="entry in editingCapabilityNotices" :key="entry.capability">{{ entry.message }}</li>
            </ul>
          </details>

          <div v-if="activeImportedArtifact?.maps.length" class="map-resource-selection-heading">
            <h3>选择地图</h3><span>已选 {{ selectedMapIds.length }} / {{ activeImportedArtifact.maps.length }}</span>
          </div>
          <ul v-if="activeImportedArtifact?.maps.length" class="map-resource-map-list">
            <li v-for="map in activeImportedArtifact.maps" :key="map.mapId">
              <input
                type="checkbox"
                :checked="mapSelected(map.mapId)"
                :disabled="mapSelectionDisabled(map)"
                :aria-label="locale.t('deployment.map-exchange.import.select-map', { name: map.name })"
                @change="onMapSelectionChange(map.mapId, $event)"
              />
              <div>
                <strong>{{ map.name }}</strong>
                <small>
                  {{ locale.t("deployment.map-exchange.import.map-facts", {
                    width: map.width,
                    height: map.height,
                    areas: map.areaCount,
                    id: map.mapId
                  }) }}
                </small>
                <small v-if="!mapDeployable(map)" class="map-resource-map-list__notice">
                  {{ mapDeployCapability(map)?.message || locale.t('deployment.map-exchange.import.not-replaceable') }}
                </small>
              </div>
              <span :class="mapStatusClass(map)" :title="mapDeployCapability(map)?.message">
                {{ mapStatusLabel(map) }}
              </span>
            </li>
          </ul>

          <fieldset v-if="!usingCurrentMapEdit && activeImportedArtifact?.maps.length && !replacementResult" class="map-replacement-options">
            <legend>导入设置</legend>
            <p v-if="selectedMapIds.some((id) => activeImportedArtifact?.maps.some((map) => map.mapId === id && !mapDeployable(map)))" class="map-resource-notices">所选地图包含不能直接导入的资源，请取消勾选这些地图，或另存地图包。</p>
            <label class="map-cleanup-mode"><span>旧地图处理</span><select v-model="cleanupMode" :disabled="operationLocked">
              <option value="keep">保留全部旧地图</option><option value="selected">删除指定旧地图</option><option value="all">删除全部旧地图</option>
            </select></label>
            <div v-if="cleanupMode !== 'keep'" class="map-cleanup-panel">
              <p>同时删除所选地图的关联剧本及专属事件，自动清理列表与绑定。其它地图的共享资源会保留。</p>
              <div class="map-cleanup-list" aria-label="待删除旧地图">
                <label v-for="map in importCatalog?.maps ?? []" :key="map.mapId">
                  <input v-if="cleanupMode === 'selected'" v-model="cleanupMapIds" type="checkbox" :value="map.mapId" :disabled="operationLocked" />
                  <span><strong>{{ map.name }} · #{{ map.mapId }}</strong><small>{{ map.scenarioFiles.length }} 个关联剧本</small></span>
                </label>
              </div>
              <details v-if="cleanupScenarioFiles.length"><summary>将删除 {{ cleanupMaps.length }} 张地图、{{ cleanupScenarioFiles.length }} 个剧本及专属事件</summary>
                <ul><li v-for="file in cleanupScenarioFiles" :key="file">{{ file }}</li></ul>
              </details>
              <p v-else>已选择 {{ cleanupMaps.length }} 张旧地图，没有关联剧本。</p>
              <label class="map-cleanup-mode"><span>国家静态资料</span><select v-model="removeCountryProfiles" :disabled="operationLocked">
                <option :value="false">保留已有国家静态资料（默认）</option>
                <option :value="true">同时删除旧地图的国家静态资料</option>
              </select></label>
              <p>国家静态资料包括名称、颜色和默认参数。删除指定地图时只清理其关联资料；删除全部旧地图时清理已有资料。其它剧本仍使用的国家，以及国旗、兵模等共享素材会保留。</p>
              <label><input v-model="cleanupConfirmed" type="checkbox" :disabled="operationLocked || !cleanupMaps.length" /><span>确认上述清理范围；执行前自动备份，新地图导入失败时保留原工程。</span></label>
            </div>
            <label><input v-model="compatibilityConfirmed" type="checkbox" :disabled="operationLocked" required /><span>自动兼容转换，并分配空闲地图编号</span></label>
          </fieldset>
          <div v-if="!usingCurrentMapEdit && replacementResult" class="map-resource-result" role="status">
            <CheckCircle2 :size="19" /><div><strong>地图导入完成{{ replacementRemovedCount ? '，所选旧地图及关联资源已清理' : '' }}。</strong><small>原资源备份：{{ replacementResult.backupPath }}</small></div>
          </div>

          <div v-if="!usingCurrentMapEdit && activeImportedArtifact?.maps.length" class="map-resource-output-actions">
              <button
                v-if="isExtractWorkflow"
                class="button button--quiet"
                type="button"
                :disabled="!canSaveImported"
                :aria-busy="saveDialogOpen || workspace.busyAction === 'export-imported-map'"
                @click="saveImportedMaps"
              >
                <LoaderCircle
                  v-if="saveDialogOpen || workspace.busyAction === 'export-imported-map'"
                  class="operation-spinner"
                  :size="17"
                  aria-hidden="true"
                />
                <Download v-else :size="17" aria-hidden="true" />
                {{ saveDialogOpen || workspace.busyAction === "export-imported-map"
                  ? locale.t("deployment.map-exchange.save.running")
                  : locale.t("deployment.map-workflow.extract.save") }}
              </button>
              <button v-if="!replacementResult" class="button button--primary" type="button" :disabled="!canImportIntoProject" @click="importIntoProject">
                <LoaderCircle v-if="importingToProject" class="operation-spinner" :size="17" /><FolderInput v-else :size="17" />{{ importingToProject ? '正在导入工程…' : '导入当前工程' }}
              </button>
          </div>

          <div v-if="savedResourceResult" class="map-resource-result" role="status">
            <CheckCircle2 :size="19" aria-hidden="true" />
            <div>
              <strong>
                {{ locale.t("deployment.map-exchange.save.completed", {
                  maps: selectedMapIds.length,
                  count: savedResourceResult.entryCount
                }) }}
              </strong>
              <small>{{ savedResourceResult.artifactPath }}</small>
            </div>
          </div>
        </section>

        <section v-if="showReplacementOptions" class="map-resource-pane map-resource-output-pane">
          <header class="map-resource-pane__header">
            <span class="map-resource-step">2</span>
            <div>
              <h3>{{ locale.t("deployment.map-dialog.import.output-title") }}</h3>
              <p>{{ locale.t("deployment.map-exchange.replace.description") }}</p>
            </div>
          </header>

          <fieldset class="map-replacement-options">
            <legend>{{ locale.t("deployment.map-exchange.replace.options") }}</legend>
            <label>
              <input
                v-model="removeScenarios"
                type="checkbox"
                :disabled="operationLocked"
              />
              <span>
                <strong>{{ locale.t("deployment.map-exchange.replace.remove-scenarios") }}</strong>
                <small>{{ locale.t("deployment.map-exchange.replace.remove-scenarios-detail") }}</small>
              </span>
            </label>
            <label :class="{ 'is-disabled': removeScenarios }">
              <input
                v-model="removeEvents"
                type="checkbox"
                :disabled="removeScenarios || operationLocked"
              />
              <span>
                <strong>{{ locale.t("deployment.map-exchange.replace.remove-events") }}</strong>
                <small>{{ locale.t("deployment.map-exchange.replace.remove-events-detail") }}</small>
              </span>
            </label>
          </fieldset>

          <div v-if="replacementPlan" class="map-replacement-plan" aria-live="polite">
            <div class="map-replacement-plan__status">
              <strong>
                {{ locale.t("deployment.map-exchange.replace.plan-summary", {
                  maps: replacementPlan.mapIds.length,
                  writes: replacementPlan.replacementFileCount,
                  removals: replacementPlan.cleanupFileCount
                }) }}
              </strong>
              <span :class="replacementPlan.blocked ? 'is-blocked' : 'is-ready'">
                {{ replacementPlan.blocked
                  ? locale.t("deployment.map-exchange.replace.blocked")
                  : locale.t("deployment.map-exchange.replace.ready") }}
              </span>
            </div>
            <details class="map-replacement-samples">
              <summary>{{ locale.t('deployment.map-exchange.replace.details') }}</summary>
            <dl class="map-replacement-facts">
              <div>
                <dt>{{ locale.t("deployment.map-exchange.replace.old-maps") }}</dt>
                <dd>{{ replacementPlan.existingMapFileCount }}</dd>
              </div>
              <div>
                <dt>{{ locale.t("deployment.map-exchange.replace.scenarios") }}</dt>
                <dd>{{ replacementPlan.scenarioFileCount + replacementPlan.relatedFileCount }}</dd>
              </div>
              <div>
                <dt>{{ locale.t("deployment.map-exchange.replace.events") }}</dt>
                <dd>{{ replacementPlan.eventFileCount }}</dd>
              </div>
            </dl>
            </details>
            <ul v-if="replacementPlan.blocked" class="map-replacement-reasons" role="alert">
              <li v-for="reason in replacementPlan.reasons" :key="reason">{{ reason }}</li>
            </ul>
            <ul v-if="replacementPlan.notices.length" class="map-resource-notices">
              <li v-for="notice in replacementPlan.notices" :key="notice">{{ notice }}</li>
            </ul>
            <MapMigrationReportView :reports="replacementPlan.migrationReports ?? []" />
            <details
              v-if="replacementPlan.conflictSamples.length"
              class="map-replacement-samples map-replacement-samples--conflict"
            >
              <summary>
                {{ locale.t("deployment.map-exchange.replace.conflicts", {
                  scenarios: replacementPlan.conflictingScenarioCount,
                  events: replacementPlan.conflictingEventCount
                }) }}
              </summary>
              <code v-for="conflict in replacementPlan.conflictSamples" :key="conflict">
                {{ conflict }}
              </code>
            </details>
            <details v-else-if="replacementPlan.cleanupSamples.length" class="map-replacement-samples">
              <summary>{{ locale.t("deployment.map-exchange.replace.samples") }}</summary>
              <code v-for="path in replacementPlan.cleanupSamples" :key="path">{{ path }}</code>
            </details>
          </div>

          <label class="map-replacement-confirm" :class="{ 'is-disabled': replacementPlan?.blocked }">
            <input
              v-model="replacementConfirmed"
              type="checkbox"
              :disabled="!replacementPlan || replacementPlan.blocked || operationLocked"
            />
            <span>{{ locale.t("deployment.map-exchange.replace.confirm") }}</span>
          </label>

          <div class="map-replacement-actions">
          <button class="button button--quiet" type="button" :disabled="operationLocked" @click="showMaps">
            <Eye :size="18" aria-hidden="true" />
            {{ locale.t('deployment.map-exchange.replace.show') }}
          </button>
          <button
            class="button button--danger"
            type="button"
            :disabled="!canApplyReplacement"
            :aria-busy="workspace.busyAction === 'apply-map-replacement'"
            @click="applyReplacement"
          >
            <LoaderCircle
              v-if="workspace.busyAction === 'apply-map-replacement'"
              class="operation-spinner"
              :size="18"
            />
            <ArrowRightLeft v-else :size="18" aria-hidden="true" />
            {{ workspace.busyAction === "apply-map-replacement"
              ? locale.t("deployment.map-exchange.replace.running")
              : locale.t("deployment.map-exchange.replace.action") }}
          </button>
          </div>

          <div v-if="replacementResult" class="map-resource-result" role="status">
            <CheckCircle2 :size="19" aria-hidden="true" />
            <div>
              <strong>
                {{ locale.t("deployment.map-exchange.replace.completed", {
                  maps: replacementResult.mapIds.length,
                  removals: replacementRemovedCount
                }) }}
              </strong>
            </div>
          </div>
          <MapMigrationReportView v-if="replacementResult" :reports="completedMigrationReports" />
        </section>
      </div>

      <footer class="map-resource-dialog__footer">
        <button
          v-if="isImport && importWorkflow"
          class="button button--quiet map-resource-dialog__back"
          type="button"
          :disabled="operationLocked"
          @click="returnToImportChoice"
        >
          <ArrowLeft :size="17" aria-hidden="true" />
          {{ locale.t("deployment.map-workflow.back") }}
        </button>
        <button
          class="button button--quiet"
          type="button"
          :disabled="closeLocked"
          @click="closeDialog"
        >
          返回地图管理
        </button>
      </footer>
    </section>
  </div>
  <ConfirmDialog
    v-if="recoveryConfirmation"
    title="确认恢复工程部署事务"
    :description="`将事务 ${recoveryConfirmation.operationId} 的受管文件回滚到事务前版本。恢复目标：${recoveryConfirmation.targetRoot}。确认后将自动保存当前编辑、核对备份证据并重载工程。`"
    confirm-label="确认恢复"
    :busy="workspace.busyAction === 'recover-deployment'"
    @close="recoveryConfirmation = null"
    @confirm="recoverImportTransaction"
  />
</template>

<style scoped>
.map-cleanup-panel { display: grid; min-width: 0; gap: 10px; padding: 12px; border: 1px solid var(--border-subtle); border-radius: 8px; background: var(--surface-inset); }
.map-cleanup-panel p { margin: 0; color: var(--text-secondary); font-size: .8125rem; line-height: 1.5; }
.map-cleanup-list { display: grid; min-width: 0; gap: 4px; max-height: 180px; overflow: auto; }
.map-replacement-options .map-cleanup-list > label { display: flex; align-items: flex-start; min-width: 0; padding: 8px 6px; }
.map-cleanup-list input { flex: 0 0 auto; margin-top: 3px; }
.map-cleanup-list label span { display: grid; flex: 1; gap: 2px; min-width: 0; overflow-wrap: anywhere; }
.map-cleanup-list small { color: var(--text-muted); }
.map-cleanup-panel details { font-size: .8125rem; }
.map-cleanup-panel summary { cursor: pointer; }
.map-cleanup-panel ul { max-height: 160px; overflow: auto; overflow-wrap: anywhere; }
.map-resource-dialog-backdrop {
  place-items: center;
  padding: clamp(12px, 4vw, 32px);
}

.map-resource-dialog {
  width: min(1040px, calc(100vw - 48px));
  max-height: calc(100vh - 48px);
  display: grid;
  grid-template-rows: auto minmax(0, 1fr) auto;
  overflow: hidden;
  border-radius: var(--radius-modal);
}

.map-resource-dialog.is-export {
  width: min(700px, calc(100vw - 48px));
}

.map-resource-dialog.is-choosing,
.map-resource-dialog.is-inspecting {
  width: min(720px, calc(100vw - 48px));
}

.map-resource-dialog__header {
  min-height: 88px;
  display: grid;
  grid-template-columns: 44px minmax(0, 1fr) 44px;
  align-items: center;
  gap: 14px;
  padding: 16px 20px;
  border-bottom: 1px solid var(--border-subtle);
}

.map-resource-dialog__header h2 {
  margin-top: 2px;
  font-size: 1.125rem;
}

.map-resource-dialog__header p:last-child {
  margin-top: 4px;
  color: var(--text-secondary);
  font-size: 0.75rem;
  line-height: 1.5;
}

.map-resource-dialog__mark {
  width: 42px;
  height: 42px;
  display: grid;
  place-items: center;
  border-radius: 8px;
  background: var(--accent-soft);
  color: var(--accent);
}

.map-resource-dialog__body {
  min-height: 0;
  display: grid;
  grid-template-columns: minmax(0, 1.08fr) minmax(0, 0.92fr);
  overflow: auto;
  background: var(--surface-solid);
}

.map-resource-dialog__body.is-single {
  grid-template-columns: minmax(0, 1fr);
}

.map-resource-dialog__body.is-single .map-resource-source-pane {
  width: min(100%, 720px);
  margin-inline: auto;
  box-sizing: border-box;
}

.map-resource-output-pane {
  background: var(--surface-inset);
}

.map-resource-check {
  display: flex;
  align-items: center;
  gap: 10px;
  min-height: 44px;
  margin-top: 12px;
  color: var(--text-secondary);
  font-size: 0.8125rem;
  overflow-wrap: anywhere;
}

.map-resource-check > svg {
  flex-shrink: 0;
}

.map-resource-check.is-error {
  color: var(--danger);
}

.map-resource-source-errors {
  margin-top: 16px;
  padding-block: 12px;
  border-block: 1px solid var(--border-subtle);
  color: var(--danger);
  font-size: 0.8125rem;
  overflow-wrap: anywhere;
}

.map-resource-edit-notices {
  margin-top: 16px;
  color: var(--text-muted);
  font-size: 0.75rem;
}

.map-resource-edit-notices summary {
  cursor: pointer;
}

.map-replacement-actions {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 10px;
  margin-top: 20px;
}

.map-replacement-actions .button {
  min-width: 0;
  min-height: 44px;
  white-space: normal;
  overflow-wrap: anywhere;
  font-size: 0.8125rem;
}

.map-resource-dialog__body.is-choice {
  overflow: auto;
}

.map-resource-pane {
  min-width: 0;
  padding: 22px;
}

.map-resource-pane + .map-resource-pane {
  border-left: 1px solid var(--border-subtle);
}

.map-resource-choice-pane {
  width: min(100%, 680px);
  margin-inline: auto;
}

.map-resource-choice-pane__header {
  padding-bottom: 14px;
}

.map-resource-choice-pane__header h3 {
  font-size: 0.9375rem;
}

.map-resource-choice-pane__header p {
  margin-top: 5px;
  color: var(--text-muted);
  font-size: 0.6875rem;
  line-height: 1.5;
}

.map-import-workflows {
  border-top: 1px solid var(--border-subtle);
  border-bottom: 1px solid var(--border-subtle);
}

.map-import-workflows > button {
  width: 100%;
  min-height: 72px;
  display: grid;
  grid-template-columns: 40px minmax(0, 1fr) 20px;
  align-items: center;
  gap: 12px;
  padding: 12px 4px;
  border: 0;
  background: transparent;
  color: var(--text-muted);
  font: inherit;
  text-align: left;
  cursor: pointer;
  transition:
    background var(--motion-fast) ease,
    color var(--motion-fast) ease;
}

.map-import-workflows > button + button {
  border-top: 1px solid var(--border-subtle);
}

.map-import-workflows > button:hover:not(:disabled),
.map-import-workflows > button:focus-visible {
  background: var(--accent-soft);
  color: var(--accent);
}

.map-import-workflows > button:focus-visible {
  outline: 2px solid var(--accent);
  outline-offset: -2px;
}

.map-import-workflows > button > span:nth-child(2) {
  min-width: 0;
  display: grid;
  gap: 4px;
}

.map-import-workflows strong {
  color: var(--text-primary);
  font-size: 0.8125rem;
}

.map-import-workflows small {
  color: var(--text-muted);
  font-size: 0.6875rem;
  line-height: 1.45;
}

.map-import-workflows__icon {
  width: 38px;
  height: 38px;
  display: grid;
  place-items: center;
  border-radius: 8px;
  background: var(--surface-inset);
  color: var(--accent);
}

.map-resource-pane__header {
  min-height: 58px;
  display: grid;
  grid-template-columns: 30px minmax(0, 1fr);
  gap: 10px;
}

.map-resource-pane__header h3 {
  font-size: 0.875rem;
}

.map-resource-pane__header p {
  margin-top: 4px;
  color: var(--text-muted);
  font-size: 0.6875rem;
  line-height: 1.5;
}

.map-resource-step {
  width: 28px;
  height: 28px;
  display: grid;
  place-items: center;
  border: 1px solid var(--border-subtle);
  border-radius: 50%;
  color: var(--text-secondary);
  font-size: 0.625rem;
  font-weight: 800;
}

.map-resource-modes {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 4px;
  margin-top: 10px;
  padding: 4px;
  border: 1px solid var(--border-subtle);
  border-radius: 8px;
  background: var(--surface-inset);
}

.map-resource-modes button {
  min-width: 0;
  min-height: 44px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 7px;
  padding: 7px 10px;
  border: 1px solid transparent;
  border-radius: 6px;
  background: transparent;
  color: var(--text-secondary);
  font: inherit;
  font-size: 0.6875rem;
  font-weight: 700;
  cursor: pointer;
  transition:
    border-color var(--motion-fast) ease,
    background var(--motion-fast) ease,
    color var(--motion-fast) ease;
}

.map-resource-modes button:hover:not(:disabled),
.map-resource-modes button:focus-visible,
.map-resource-modes button.is-active {
  border-color: color-mix(in srgb, var(--accent) 34%, var(--border-subtle));
  background: var(--accent-soft);
  color: var(--accent);
}

.map-extract-outcome {
  margin: 14px 0 0;
  padding: 12px 0 0;
  border: 0;
  border-top: 1px solid var(--border-subtle);
}

.map-extract-outcome legend {
  padding: 0;
  color: var(--text-secondary);
  font-size: 0.6875rem;
  font-weight: 800;
}

.map-resource-field {
  display: grid;
  gap: 7px;
  margin-top: 14px;
  color: var(--text-secondary);
  font-size: 0.6875rem;
  font-weight: 700;
}

.map-resource-path {
  min-width: 0;
  min-height: 44px;
  display: grid;
  grid-template-columns: 18px minmax(0, 1fr) 44px;
  align-items: center;
  gap: 9px;
  padding-left: 12px;
  border: 1px solid var(--border-subtle);
  border-radius: 8px;
  background: var(--surface-inset);
  color: var(--text-muted);
  transition:
    border-color var(--motion-fast) ease,
    box-shadow var(--motion-fast) ease;
}

.map-resource-path:focus-within {
  border-color: var(--accent);
  box-shadow: 0 0 0 3px var(--accent-soft);
}

.map-resource-path input {
  min-width: 0;
  height: 42px;
  padding: 0;
  border: 0;
  outline: 0;
  background: transparent;
  color: var(--text-primary);
  font: inherit;
  font-size: 0.75rem;
}

.map-resource-path button {
  width: 44px;
  height: 42px;
  display: grid;
  place-items: center;
  border: 0;
  border-left: 1px solid var(--border-subtle);
  background: transparent;
  color: var(--text-muted);
  cursor: pointer;
}

.map-resource-path button:hover:not(:disabled),
.map-resource-path button:focus-visible {
  color: var(--accent);
}

.map-resource-action {
  width: 100%;
  min-height: 44px;
  margin-top: 14px;
}

.map-resource-result {
  min-width: 0;
  display: grid;
  grid-template-columns: 20px minmax(0, 1fr);
  gap: 9px;
  margin-top: 14px;
  padding-top: 12px;
  border-top: 1px solid var(--border-subtle);
  color: var(--success);
}

.map-resource-result div {
  min-width: 0;
  display: grid;
  gap: 3px;
}

.map-resource-result strong {
  color: var(--text-primary);
  font-size: 0.75rem;
  overflow-wrap: anywhere;
}

.map-resource-result small {
  color: var(--text-muted);
  font-size: 0.625rem;
  line-height: 1.45;
  overflow-wrap: anywhere;
}

.map-resource-map-list {
  max-height: 280px;
  display: grid;
  gap: 7px;
  margin: 11px 0 0;
  padding: 0 4px 0 0;
  overflow: auto;
  list-style: none;
}

.map-resource-map-list li {
  min-width: 0;
  display: grid;
  grid-template-columns: 18px minmax(0, 1fr) auto;
  align-items: center;
  gap: 10px;
  padding-top: 9px;
  border-top: 1px solid var(--border-subtle);
}

.map-resource-map-list div {
  min-width: 0;
  display: grid;
  gap: 2px;
}

.map-resource-map-list strong,
.map-resource-map-list small {
  overflow-wrap: anywhere;
}

.map-resource-map-list strong {
  color: var(--text-primary);
  font-size: 0.75rem;
}

.map-resource-map-list small {
  color: var(--text-muted);
  font-size: 0.75rem;
}

.map-resource-map-list small.map-resource-map-list__notice {
  color: var(--warning);
}

.map-resource-map-list > li > span,
.map-replacement-plan__status span {
  flex: 0 0 auto;
  padding: 3px 6px;
  border-radius: 4px;
  font-size: 0.5625rem;
  font-weight: 800;
}

.is-ready {
  background: color-mix(in srgb, var(--success) 14%, transparent);
  color: var(--success);
}

.is-blocked {
  background: color-mix(in srgb, var(--danger) 14%, transparent);
  color: var(--danger);
}

.is-save-only {
  background: color-mix(in srgb, var(--warning) 14%, transparent);
  color: var(--warning);
}

.map-resource-notices,
.map-replacement-reasons {
  display: grid;
  gap: 5px;
  margin: 11px 0 0;
  padding-left: 18px;
  font-size: 0.625rem;
  line-height: 1.45;
}

.map-resource-notices {
  color: var(--warning);
}

.map-replacement-reasons {
  color: var(--danger);
}

.map-replacement-options {
  display: grid;
  min-width: 0;
  gap: 10px;
  margin: 12px 0 0;
  padding: 12px 0 0;
  border: 0;
  border-top: 1px solid var(--border-subtle);
}

.map-replacement-options legend {
  padding: 0;
  color: var(--text-secondary);
  font-size: 0.6875rem;
  font-weight: 800;
}

.map-replacement-options label {
  display: grid;
  grid-template-columns: 18px minmax(0, 1fr);
  align-items: start;
  gap: 9px;
  color: var(--text-primary);
}

.map-replacement-options .map-cleanup-mode {
  grid-template-columns: minmax(7em, auto) minmax(0, 1fr);
  align-items: center;
  font-size: 0.8125rem;
}
.map-cleanup-mode > span { white-space: nowrap; }
.map-cleanup-mode select { min-width: 0; width: 100%; min-height: 38px; }
.map-resource-selection-heading {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  margin-top: 20px;
}
.map-resource-selection-heading h3 { font-size: 0.875rem; }
.map-resource-selection-heading span { color: var(--text-muted); font-size: 0.75rem; }
.map-resource-output-actions {
  display: flex;
  flex-wrap: wrap;
  justify-content: flex-end;
  gap: 10px;
  margin-top: 18px;
  padding-top: 14px;
  border-top: 1px solid var(--border-subtle);
}
.map-resource-output-actions .button { min-height: 40px; }

.map-replacement-options label.is-disabled,
.map-replacement-confirm.is-disabled {
  opacity: 0.58;
}

.map-replacement-options span {
  min-width: 0;
  display: grid;
  gap: 2px;
}

.map-replacement-options strong {
  font-size: 0.8125rem;
  line-height: 1.4;
}

.map-replacement-options small {
  color: var(--text-muted);
  font-size: 0.75rem;
  line-height: 1.45;
}

.map-replacement-plan {
  margin-top: 14px;
  padding: 12px 0;
  border-top: 1px solid var(--border-subtle);
  border-bottom: 1px solid var(--border-subtle);
}

.map-replacement-plan__status {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 10px;
}

.map-replacement-plan__status strong {
  color: var(--text-primary);
  font-size: 0.75rem;
  line-height: 1.45;
}

.map-replacement-facts {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 8px;
  margin-top: 11px;
}

.map-replacement-facts div {
  min-width: 0;
}

.map-replacement-facts dt {
  color: var(--text-muted);
  font-size: 0.625rem;
}

.map-replacement-facts dd {
  margin-top: 2px;
  color: var(--text-primary);
  font-size: 0.875rem;
  font-weight: 800;
}

.map-replacement-samples {
  margin-top: 10px;
  color: var(--text-secondary);
  font-size: 0.6875rem;
}

.map-replacement-samples summary {
  cursor: pointer;
}

.map-replacement-samples code {
  display: block;
  margin-top: 5px;
  color: var(--text-muted);
  font-size: 0.625rem;
  overflow-wrap: anywhere;
}

.map-replacement-samples--conflict {
  color: var(--danger);
}

.map-replacement-confirm {
  display: grid;
  grid-template-columns: 18px minmax(0, 1fr);
  align-items: start;
  gap: 9px;
  margin-top: 12px;
  color: var(--text-secondary);
  font-size: 0.6875rem;
  line-height: 1.45;
}

.map-resource-dialog__footer {
  min-height: 60px;
  display: flex;
  align-items: center;
  justify-content: flex-end;
  padding: 8px 20px;
  border-top: 1px solid var(--border-subtle);
}

.map-resource-dialog__back {
  margin-right: auto;
}

@media (max-width: 840px) {
  .map-resource-dialog {
    width: min(680px, calc(100vw - 24px));
    max-height: calc(100vh - 24px);
  }

  .map-resource-dialog__body {
    grid-template-columns: minmax(0, 1fr);
  }

  .map-resource-pane + .map-resource-pane {
    border-top: 1px solid var(--border-subtle);
    border-left: 0;
  }
}

@media (max-width: 560px) {
  .map-resource-dialog-backdrop {
    padding: 8px;
  }

  .map-resource-dialog,
  .map-resource-dialog.is-export,
  .map-resource-dialog.is-choosing,
  .map-resource-dialog.is-inspecting {
    width: calc(100vw - 16px);
    max-height: calc(100vh - 16px);
  }

  .map-resource-dialog__header {
    grid-template-columns: 38px minmax(0, 1fr) 40px;
    gap: 10px;
    padding: 14px;
  }

  .map-resource-dialog__mark {
    width: 36px;
    height: 36px;
  }

  .map-resource-pane {
    padding: 18px 14px;
  }

  .map-resource-map-list li {
    grid-template-columns: 18px minmax(0, 1fr);
  }

  .map-replacement-options .map-cleanup-mode {
    grid-template-columns: minmax(0, 1fr);
  }

  .map-resource-map-list > li > span {
    grid-column: 2;
    justify-self: start;
  }

  .map-resource-output-actions .button {
    flex: 1 1 12rem;
    white-space: normal;
  }

  .map-resource-modes,
  .map-replacement-facts {
    grid-template-columns: minmax(0, 1fr);
  }
}
</style>
