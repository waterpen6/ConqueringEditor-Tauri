import { nextTick, shallowRef } from "vue";
import { useAutoSaveStore } from "../autosave";
import { exportGameProject as invokeExportGameProject } from "../../services/tauri-client";
import { reconcileScenarioResourcePaths } from "./shared";
import { observePreviewRevision, resetPreviewSession } from "../../services/preview-revisions";
import { acceptMapEditorHandoff as invokeAcceptMapEditorHandoff, exportArtifact as invokeExportArtifact, getProjectSessions as invokeGetProjectSessions, getProjectSummary, getWorkingCopyRecovery as invokeGetWorkingCopyRecovery, importArtifact as invokeImportArtifact, isTauriRuntime, openProject as invokeOpenProject, executeEditorCommand, resolveWorkingCopyRecovery as invokeResolveWorkingCopyRecovery, restoreProjectSession as invokeRestoreProjectSession, runWorkspaceCommand, validateProject as invokeValidateProject } from "../../services/tauri-client";
import type { ProgressOperationStart } from "../../services/tauri-client";
import type { LocalizableMessage } from "../../i18n/contracts";
import { commandErrorMessage, commandErrorText } from "../../i18n/command-error";
import { appLogger } from "../../services/app-logger";
import { preloadModuleSurface } from "../../composables/use-module-surface";
import type { ModuleId } from "../../modules";
import { BATTLE_PRESENTATION_IMPORT_ID } from "../../features/battle-presentation/model";
import type { ChangeSet, CommandResult, ExportRequest, ExportResult, ImportPreview, ProjectImportFormatHint, ProjectSessionRestoreResult, ProjectOpenResult, ScenarioResourceDescriptor, ScenarioMode, ValidationIssue, WorkingCopyRecoveryAction } from "../../types/contracts";
import { useDeploymentRecoveryStore } from "../deployment-recovery";
import { GENERAL_PORTRAITS_IMPORT_ID, COMMANDER_DEFINITIONS_IMPORT_ID, BATTLE_ENTRY_ATLASES_IMPORT_ID, ASSET_LIBRARY_IMPORT_ID, MEDAL_RULES_IMPORT_ID, STRING_TABLES_IMPORT_ID, previewSummary, previewProjectCapabilities, importFingerprint, artifactPathKey, projectAssetsPath } from "./shared";
import type { WorkspaceCore } from "./core";
import type { WorkspaceWriteQueue } from "./write-queue";
import { workspaceLeaveGuardRegistry } from "../../workspace-leave-guards";
import type { ScenarioCatalogFailure } from "./shared";
import { createAutomaticMapCompatibility } from './map-visual-compatibility';

interface WorkspacePreloadProgress {
  completed: number;
  total: number;
}

import { refreshProjectMaps as refreshProjectMapsCommand } from "../../services/tauri-client";

export function createWorkspaceProjectActions(context: WorkspaceCore, writes: WorkspaceWriteQueue) {
  const mapCompatibility = createAutomaticMapCompatibility(context, writes);
  let checkpointInFlight: Promise<boolean> | null = null;
  const checkpointSaving = shallowRef(false);
  let checkpointIncludesDrafts = true;
  let checkpointIsBackground = false;
  let checkpointRequiresComplete = false;
  let checkpointAllowsIncompleteHistory = false;
  const { activateImportedScenario, activeBackgroundOperationId, activeImportedMapId, appBuildIdentity, appIcons, applyBackgroundProgress, applyChangeSet, appNames, armyDefinitions, assetLibrary, backgroundCancelPending, backgroundOperation, backgroundOperationActive, battleEntryAtlases, battleEntryCandidateArtifactsById, battleMusic, battlePresentation, buildAccepted, busyAction, campaignCardAtlases, cardDefinitions, cardUi, checkpointError, clearSemanticHistoryIssue, commanderDefinitions, commanderReferenceIndex, connectionMode, conquestList, countryProfiles, countryStructurePlans, countryVisuals, deployPlan, deployResult, errorMessage, eventArtifactsById, exportResult, findScenarioArtifactByPath, generalPortraits, importedArtifact, importedEventArtifact, importedEventArtifacts, importedProjectArtifacts, importedScenarioArtifact, importedScenarioArtifacts, lastCheckpointReceipt, lastSessionRestore, mainHud, mainMenuBackgrounds, mainMenuTitleAtlases, managedResources, mapDisplay, mapObjectScale, mapResourceDialogMode, medalRules, operationWarnings, projectArtifactsById, projectCapabilities, projectSessions, publishOperationWarnings, recoveryBusyEntryId, recoveryError, recoveryRefreshing, resetEventArtifacts, resetModSlimmingState, resetMumuState, resetProjectArtifacts, resetScenarioArtifacts, scenarioArtifactsById, scenarioCatalogFailures, scenarioCatalogProgress, scenarioResources, scenarioRuntimeIdentity, selectedMapArea, sessionError, sessionRefreshing, sessionRestoreBusyId, setAreaEditError, setArmyDefinitionEditError, setAssetLibraryEditError, setBattleEntryAtlasEditError, setBattlePresentationEditError, setCardDefinitionEditError, setCardUiEditError, setCommanderDefinitionEditError, setCountryEditError, setCountryVisualEditError, setEventEditError, setGeneralPortraitEditError, setGlobalError, setInterfaceEditError, setMainHudEditError, setManagedResourceEditError, setMapPresentationEditError, setMapWrapXEditError, setMedalRulesEditError, setRasterEditError, setScenarioEditError, setStringTablesEditError, setTopologyEditError, shell, stringTables, summary, upsertEventArtifact, upsertProjectArtifact, upsertScenarioArtifact, validationIssues, validationSnapshot, viewportChunkCount, viewportPointer, viewportZoom, workingCopyRecovery } = context;

  let recoveryRefreshGeneration = 0;
  let summaryRefreshGeneration = 0;
  let sessionRefreshGeneration = 0;
  let scenarioEventsArtifactPath: string | null = null;
  const moduleResourceLoadStates = new Map<ModuleId, "loading" | "ready" | "failed">();
  const mapResourceLoadState = shallowRef<"idle" | "loading" | "ready" | "failed" | "paused">("idle");
  const workspacePreloadProgress = shallowRef<WorkspacePreloadProgress | null>(null);
  function invalidateRecoveryQueries(): void {
    recoveryRefreshGeneration += 1;
    sessionRefreshGeneration += 1;
    recoveryRefreshing.value = false;
    sessionRefreshing.value = false;
  }

  function resetModuleResourceLoading(): void {
    moduleResourceLoadStates.clear();
    mapResourceLoadState.value = "idle";
    workspacePreloadProgress.value = null;
  }


  async function runArtifactImport(
    artifactPath: string,
    formatHint: ProjectImportFormatHint,
    revision: number
  ): Promise<CommandResult<ImportPreview>> {
    if (backgroundOperationActive.value) {
      throw new Error("已有后台任务正在运行，暂时不能开始导入。");
    }
    backgroundCancelPending.value = false;
    const started = invokeImportArtifact(
      artifactPath,
      formatHint,
      revision,
      applyBackgroundProgress
    );
    return trackArtifactImport(started);
  }

  async function runMapEditorHandoffImport(
    requestId: string,
    revision: number
  ): Promise<CommandResult<ImportPreview>> {
    if (backgroundOperationActive.value) {
      throw new Error("已有后台任务正在运行，暂时不能开始导入。");
    }
    backgroundCancelPending.value = false;
    return trackArtifactImport(
      invokeAcceptMapEditorHandoff(requestId, revision, applyBackgroundProgress)
    );
  }

  async function trackArtifactImport(
    started: ProgressOperationStart<ImportPreview>
  ): Promise<CommandResult<ImportPreview>> {
    activeBackgroundOperationId.value = started.operationId;
    backgroundOperation.value = {
      operationId: started.operationId,
      state: "queued",
      phase: "submitting",
      completed: 0,
      total: 5,
      message: "正在提交受控导入操作",
      messageKey: "deployment.import.progress.submitting",
      cancelable: true,
      outputPath: null,
      errorCode: null
    };
    try {
      const result = await started.result;
      if (activeBackgroundOperationId.value === started.operationId) {
        backgroundOperation.value = {
          operationId: started.operationId,
          state: "succeeded",
          phase: "completed",
          completed: 5,
          total: 5,
          message: "导入操作已完成",
          messageKey: "deployment.import.progress.completed",
          messageParams: {
            artifactKind: result.value.artifactKind,
            mapCount: String(result.value.mapCount)
          },
          cancelable: false,
          outputPath: result.value.workingCopyPath,
          errorCode: null
        };
        activeBackgroundOperationId.value = null;
        backgroundCancelPending.value = false;
      }
      return result;
    } catch (error) {
      const terminalState = backgroundOperation.value?.operationId === started.operationId
        ? backgroundOperation.value.state
        : null;
      if (terminalState !== "canceled" && terminalState !== "failed") {
        const message = commandErrorMessage(error);
        backgroundOperation.value = {
          operationId: started.operationId,
          state: "failed",
          phase: "failed",
          completed: 0,
          total: 5,
          ...message,
          cancelable: false,
          outputPath: null,
          errorCode: "IMPORT_START_FAILED"
        };
        activeBackgroundOperationId.value = null;
        backgroundCancelPending.value = false;
      }
      throw error;
    }
  }

  async function runArtifactExport(
    revision: number,
    payload: ExportRequest | { importId: "game-project"; format: "game-project-zip"; targetPath: string }
  ): Promise<CommandResult<ExportResult>> {
    if (backgroundOperationActive.value) {
      throw new Error("已有后台任务正在运行，暂时不能开始导出。");
    }
    backgroundCancelPending.value = false;
    const wholeProject = payload.format === "game-project-zip";
    const session = context.projectSessionGeneration.value;
    const onProgress = (progress: Parameters<typeof applyBackgroundProgress>[0]) => {
      if (session === context.projectSessionGeneration.value) applyBackgroundProgress(progress);
    };
    const started = wholeProject
      ? invokeExportGameProject(revision, { targetPath: payload.targetPath }, onProgress)
      : invokeExportArtifact(revision, payload, onProgress);
    activeBackgroundOperationId.value = started.operationId;
    backgroundOperation.value = {
      operationId: started.operationId,
      state: "queued",
      phase: "submitting",
      completed: 0,
      total: 5,
      message: wholeProject ? "正在导出当前游戏工程" : "正在提交受控导出操作",
      messageKey: wholeProject ? undefined : "deployment.export.progress.submitting",
      cancelable: true,
      outputPath: null,
      errorCode: null
    };
    if (wholeProject) context.projectExportOperation.value = backgroundOperation.value;
    try {
      const result = await started.result;
      if (session === context.projectSessionGeneration.value && activeBackgroundOperationId.value === started.operationId) {
        applyBackgroundProgress({
          operationId: started.operationId,
          state: "succeeded",
          phase: "completed",
          completed: 5,
          total: 5,
          message: wholeProject ? "游戏工程已导出；在另一台电脑解压后，选择工程文件夹即可继续编辑。" : "导出操作已完成",
          messageKey: wholeProject ? undefined : "deployment.export.progress.completed",
          messageParams: {
            entryCount: String(result.value.entryCount),
            archiveBytes: String(result.value.archiveBytes)
          },
          cancelable: false,
          outputPath: result.value.artifactPath,
          errorCode: null
        });
        activeBackgroundOperationId.value = null;
        backgroundCancelPending.value = false;
      }
      return result;
    } catch (error) {
      if (session !== context.projectSessionGeneration.value) throw error;
      const terminalState = backgroundOperation.value?.operationId === started.operationId
        ? backgroundOperation.value.state
        : null;
      if (activeBackgroundOperationId.value === started.operationId && terminalState !== "canceled" && terminalState !== "failed") {
        const message = commandErrorMessage(error);
        applyBackgroundProgress({
          operationId: started.operationId,
          state: "failed",
          phase: "failed",
          completed: 0,
          total: 5,
          ...message,
          cancelable: false,
          outputPath: null,
          errorCode: "EXPORT_START_FAILED"
        });
        activeBackgroundOperationId.value = null;
        backgroundCancelPending.value = false;
      }
      throw error;
    }
  }

  async function importScenarioDescriptor(
    resource: ScenarioResourceDescriptor,
    activate: boolean
  ): Promise<{ artifact: ImportPreview; warnings: ValidationIssue[] }> {
    const existing = findScenarioArtifactByPath(resource.artifactPath);
    if (existing) {
      if (activate) activateImportedScenario(existing.importId);
      return { artifact: existing, warnings: [] };
    }
    const project = summary.value;
    if (!project) throw new Error("尚未打开工程。");
    const result = await runArtifactImport(
      resource.artifactPath,
      "scenario-xml",
      project.revision
    );
    if (!result.value.scenario) {
      throw new Error("场景资源导入结果缺少规范场景数据。");
    }
    upsertScenarioArtifact(result.value, activate);
    return { artifact: result.value, warnings: result.warnings };
  }

  async function importScenarioCatalogResources(
    resources: readonly ScenarioResourceDescriptor[],
    onResourceSettled?: (completed: number) => void
  ): Promise<{
    canceled: boolean;
    failures: ScenarioCatalogFailure[];
    warnings: ValidationIssue[];
  }> {
    const failures: ScenarioCatalogFailure[] = [];
    const warnings: ValidationIssue[] = [];
    let canceled = false;
    scenarioCatalogFailures.value = [];
    scenarioCatalogProgress.value = {
      completed: 0,
      total: resources.length,
      activeResourceId: resources[0]?.resourceId ?? null
    };
    for (const [index, resource] of resources.entries()) {
      scenarioCatalogProgress.value = {
        completed: index,
        total: resources.length,
        activeResourceId: resource.resourceId
      };
      try {
        const result = await importScenarioDescriptor(resource, false);
        warnings.push(...result.warnings);
      } catch (error) {
        if (backgroundOperation.value?.state === "canceled") {
          canceled = true;
          break;
        }
        const message = commandErrorMessage(error);
        failures.push({
          resourceId: resource.resourceId,
          fileName: resource.fileName,
          ...message
        });
      } finally {
        onResourceSettled?.(index + 1);
      }
    }
    scenarioCatalogProgress.value = {
      completed: canceled ? scenarioCatalogProgress.value.completed : resources.length,
      total: resources.length,
      activeResourceId: null
    };
    scenarioCatalogFailures.value = failures;
    return { canceled, failures, warnings };
  }

  async function loadScenarioResource(
    resourceId: string,
    activate = true
  ): Promise<boolean> {
    if (!summary.value || busyAction.value || backgroundOperationActive.value) return false;
    const resource = scenarioResources.value.find((item) => item.resourceId === resourceId);
    if (!resource) return false;
    if (!isTauriRuntime()) {
      setGlobalError(
        "浏览器预览不能读取本地场景资源，请在 Tauri 应用中执行导入。",
        "deployment.error.preview-scenario-import"
      );
      return false;
    }
    busyAction.value = "import-scenario-resource";
    errorMessage.value = "";
    scenarioCatalogFailures.value = [];
    scenarioCatalogProgress.value = {
      completed: 0,
      total: 1,
      activeResourceId: resource.resourceId
    };
    try {
      const result = await importScenarioDescriptor(resource, activate);
      publishOperationWarnings(result.warnings);
      scenarioCatalogProgress.value = {
        completed: 1,
        total: 1,
        activeResourceId: null
      };
      return true;
    } catch (error) {
      if (backgroundOperation.value?.state === "canceled") return false;
      const message = commandErrorMessage(error);
      scenarioCatalogFailures.value = [{
        resourceId: resource.resourceId,
        fileName: resource.fileName,
        ...message
      }];
      return false;
    } finally {
      busyAction.value = null;
    }
  }

  async function loadScenarioCatalog(
    resources: readonly ScenarioResourceDescriptor[],
    action: string
  ): Promise<boolean> {
    if (!summary.value || busyAction.value || backgroundOperationActive.value) return false;
    if (!isTauriRuntime()) {
      setGlobalError(
        "浏览器预览不能读取本地场景资源，请在 Tauri 应用中执行导入。",
        "deployment.error.preview-scenario-import"
      );
      return false;
    }
    const pending = resources.filter(
      (resource) => !findScenarioArtifactByPath(resource.artifactPath)
    );
    if (pending.length === 0) return true;
    busyAction.value = action;
    errorMessage.value = "";
    try {
      const result = await importScenarioCatalogResources(pending);
      publishOperationWarnings(result.warnings);
      return !result.canceled && result.failures.length === 0;
    } finally {
      busyAction.value = null;
    }
  }

  async function loadAllScenarioResources(): Promise<boolean> {
    return loadScenarioCatalog(scenarioResources.value, "import-scenario-catalog");
  }

  async function loadScenarioModeResources(mode: ScenarioMode): Promise<boolean> {
    return loadScenarioCatalog(
      scenarioResources.value.filter((resource) => resource.mode === mode && !resource.catalogPreview),
      `import-${mode}-scenario-catalog`
    );
  }

  async function refreshProjectMaps(rootPath: string, fingerprint: string, protectedImportIds: string[]): Promise<boolean> {
    const project = summary.value;
    if (!project || project.rootPath !== rootPath || writes.stagedCount.value) return false;
    const session = context.projectSessionGeneration.value;
    const protectedIds = new Set(protectedImportIds);
    const modules = new Set<string>(workspaceLeaveGuardRegistry.listAllBlocking().map(entry => entry.contribution.moduleId));
    if (["map", "map-visuals"].some(id => modules.has(id))) {
      for (const artifact of importedProjectArtifacts.value) protectedIds.add(artifact.importId);
    }
    if (["map", "scenario", "conquest", "campaign", "countries"].some(id => modules.has(id))) {
      for (const artifact of importedScenarioArtifacts.value) protectedIds.add(artifact.importId);
    }
    if (modules.has("events")) for (const artifact of importedEventArtifacts.value) protectedIds.add(artifact.importId);
    if (["gameplay", "resources", "buildings"].some(id => modules.has(id))) protectedIds.add("project-gameplay-rules");
    const result = await refreshProjectMapsCommand(project.revision, rootPath, fingerprint, [...protectedIds]);
    if (session !== context.projectSessionGeneration.value || summary.value?.rootPath !== rootPath) return false;
    for (const artifact of result.value.artifacts) {
      if (artifact.scenario) upsertScenarioArtifact(artifact, false);
      else if (artifact.scenarioEvents) upsertEventArtifact(artifact, false);
      else {
        for (const map of artifact.maps) context.publishProjectMapName(map.mapId, map.name);
        upsertProjectArtifact(artifact, false, undefined, result.value.geometryMapIds);
      }
    }
    const visuals = { ...context.mapVisualRevisions.value };
    const data = { ...context.mapDataRevisions.value };
    for (const artifact of result.value.artifacts) for (const map of artifact.maps) data[map.mapId] = result.revision;
    context.mapDataRevisions.value = data;
    for (const id of result.value.visualMapIds) visuals[id] = result.revision;
    context.mapVisualRevisions.value = visuals;
    applyChangeSet(result.value.changeSet);
    publishOperationWarnings(result.warnings, { background: true });
    context.acknowledgedProjectMapState.value = result.value.resourceState;
    deployPlan.value = null;
    return true;
  }

  async function ensureModuleResources(
    moduleId: ModuleId,
    retryFailed = false
  ): Promise<boolean> {
    const project = summary.value;
    if (!project || connectionMode.value !== "tauri") return false;
    const currentState = moduleResourceLoadStates.get(moduleId);
    if (currentState === "ready") {
      activateModuleScenario(moduleId);
      return true;
    }
    if (currentState === "loading") return false;
    if (currentState === "failed" && !retryFailed) {
      activateModuleScenario(moduleId);
      return false;
    }
    if (busyAction.value || backgroundOperationActive.value) return false;

    const plan = moduleResourcePlan(moduleId);
    if (!plan.maps && !plan.events) {
      moduleResourceLoadStates.set(moduleId, "ready");
      return true;
    }

    const preloadTracked = moduleId === "simulation";
    const preloadMapUnits = plan.maps && project.mapCount > 0 ? 1 : 0;
    const preloadEventUnits = plan.events && scenarioEventsArtifactPath ? 1 : 0;
    const preloadTotal = Math.max(
      1,
      preloadMapUnits + preloadEventUnits
    );
    let preloadCompleted = 0;
    const publishPreloadProgress = (): void => {
      if (!preloadTracked) return;
      workspacePreloadProgress.value = {
        completed: Math.min(preloadCompleted, preloadTotal),
        total: preloadTotal
      };
    };
    publishPreloadProgress();

    moduleResourceLoadStates.set(moduleId, "loading");
    busyAction.value = `autoload-module-${moduleId}`;
    errorMessage.value = "";
    const warnings: ValidationIssue[] = [];
    const failures: LocalizableMessage[] = [];
    let canceled = false;
    try {
      if (plan.maps && project.mapCount > 0) {
        mapResourceLoadState.value = "loading";
        const assetsRoot = projectAssetsPath(project.rootPath, "").replace(/[\\/]+$/u, "");
        const existing = context.currentProjectMapArtifact.value;
        if (existing) {
          upsertProjectArtifact(existing, true, undefined, []);
          mapResourceLoadState.value = "ready";
        } else {
          try {
            const result = await runArtifactImport(assetsRoot, "native-source", project.revision);
            upsertProjectArtifact(result.value, true);
            mapResourceLoadState.value = "ready";
            warnings.push(...result.warnings);
          } catch (error) {
            if (backgroundOperation.value?.state === "canceled") {
              canceled = true;
              mapResourceLoadState.value = "paused";
            } else {
              mapResourceLoadState.value = "failed";
              const message = commandErrorMessage(error);
              failures.push({ ...message, message: `地图资源：${message.message}` });
            }
          }
        }
        preloadCompleted += preloadMapUnits;
        publishPreloadProgress();
      }

      const eventArtifactPath = scenarioEventsArtifactPath;
      if (!canceled && plan.events && eventArtifactPath) {
        const existing = importedEventArtifacts.value.find((artifact) =>
          sameArtifactPath(artifact.artifactPath, eventArtifactPath)
        );
        if (existing) {
          upsertEventArtifact(existing, true);
        } else {
          try {
            const result = await runArtifactImport(
              eventArtifactPath,
              "scenario-events-xml",
              project.revision
            );
            if (!result.value.scenarioEvents) {
              throw new Error("事件资源导入结果缺少规范事件文档。");
            }
            upsertEventArtifact(result.value, true);
            warnings.push(...result.warnings);
          } catch (error) {
            if (backgroundOperation.value?.state === "canceled") {
              canceled = true;
            } else {
              const message = commandErrorMessage(error);
              failures.push({ ...message, message: `事件资源：${message.message}` });
            }
          }
        }
        preloadCompleted += preloadEventUnits;
        publishPreloadProgress();
      }

      if (!canceled && preloadTracked) {
        preloadCompleted = preloadTotal;
        publishPreloadProgress();
      }
      publishOperationWarnings(warnings);
      if (canceled || failures.length > 0) {
        moduleResourceLoadStates.set(moduleId, "failed");
        if (!canceled) {
          const detail = failures.slice(0, 3).map((failure) => failure.message).join("；");
          setGlobalError(
            `自动载入工作区数据时有 ${failures.length} 个资源失败：${detail}`,
            "workspace.autoload.failed",
            { count: failures.length, detail }
          );
        }
        return false;
      }
      moduleResourceLoadStates.set(moduleId, "ready");
      activateModuleScenario(moduleId);
      return true;
    } finally {
      if (busyAction.value === `autoload-module-${moduleId}`) busyAction.value = null;
    }
  }

  async function preloadWorkspaceResources(): Promise<boolean> {
    return ensureModuleResources(shell.activeModuleId);
  }

  function moduleResourcePlan(moduleId: ModuleId): {
    maps: boolean;
    events: boolean;
  } {
    if (moduleId === "map") {
      return { maps: true, events: false };
    }
    if (moduleId === "conquest") {
      return { maps: true, events: false };
    }
    if (moduleId === "campaign") {
      return { maps: true, events: false };
    }
    if (moduleId === "countries" || moduleId === "diplomacy") {
      return { maps: false, events: false };
    }
    if (moduleId === "events") {
      return { maps: false, events: true };
    }
    if (moduleId === "simulation") {
      
      
      
      
      return { maps: true, events: false };
    }
    return { maps: false, events: false };
  }

  function activateModuleScenario(moduleId: ModuleId): void {
    const mode = moduleId === "conquest"
      ? "conquest"
      : moduleId === "campaign"
        ? "battle"
        : null;
    if (!mode || importedScenarioArtifact.value?.scenario?.mode === mode) return;
    const target = importedScenarioArtifacts.value.find(
      (artifact) => artifact.scenario?.mode === mode
    );
    if (target) activateImportedScenario(target.importId);
  }

  function activateCachedModuleResources(moduleId: ModuleId): void {
    activateModuleScenario(moduleId);
  }

  function sameArtifactPath(left: string, right: string): boolean {
    const normalize = (value: string) => artifactPathKey(value).replace(/\/+$/u, "");
    return normalize(left) === normalize(right);
  }

  function usePreviewWorkspace(): void {
    invalidateRecoveryQueries();
    resetModuleResourceLoading();
    scenarioEventsArtifactPath = null;
    useDeploymentRecoveryStore().clear();
    connectionMode.value = "preview";
    lastCheckpointReceipt.value = null;
    checkpointError.value = "";
    summary.value = { ...previewSummary };
    resetProjectArtifacts();
    resetScenarioArtifacts();
    resetEventArtifacts();
    managedResources.value = [];
    projectCapabilities.value = [...previewProjectCapabilities];
    armyDefinitions.value = null;
    cardDefinitions.value = null;
    cardUi.value = null;
    mainHud.value = null;
    mainMenuBackgrounds.value = null;
    mainMenuTitleAtlases.value = null;
    generalPortraits.value = null;
    countryVisuals.value = null;
    countryProfiles.value = null;
    context.gameplayRules.value = null;
    commanderDefinitions.value = null;
    commanderReferenceIndex.value = null;
    campaignCardAtlases.value = null;
    battleEntryAtlases.value = null;
    battlePresentation.value = null;
    conquestList.value = null;
    scenarioRuntimeIdentity.value = null;
    battleMusic.value = null;
    mapDisplay.value = null;
    mapObjectScale.value = null;
    assetLibrary.value = null;
    appIcons.value = null;
    appNames.value = null;
    appBuildIdentity.value = null;
    medalRules.value = null;
    stringTables.value = null;
    workingCopyRecovery.value = { revision: 0, items: [], checkpointIssues: [] };
    recoveryBusyEntryId.value = null;
    recoveryRefreshing.value = false;
    recoveryError.value = "";
    projectSessions.value = { revision: 0, sessions: [] };
    sessionRefreshing.value = false;
    sessionRestoreBusyId.value = null;
    sessionError.value = "";
    lastSessionRestore.value = null;
    selectedMapArea.value = null;
    errorMessage.value = "";
    setAreaEditError("");
    setTopologyEditError("");
    setRasterEditError("");
    setScenarioEditError("");
    setCountryEditError("");
    setArmyDefinitionEditError("");
    setCardDefinitionEditError("");
    setCardUiEditError("");
    setMainHudEditError("");
    setInterfaceEditError("");
    setAssetLibraryEditError("");
    setBattleEntryAtlasEditError("");
    setBattlePresentationEditError("");
    setMedalRulesEditError("");
    setStringTablesEditError("");
    setGeneralPortraitEditError("");
    setCountryVisualEditError("");
    setCommanderDefinitionEditError("");
    setEventEditError("");
    validationIssues.value = [];
    operationWarnings.value = [];
    clearSemanticHistoryIssue();
    validationSnapshot.value = null;
    backgroundOperation.value = null;
    activeBackgroundOperationId.value = null;
    backgroundCancelPending.value = false;
    buildAccepted.value = null;
    resetMumuState();
    resetModSlimmingState();
  }

  function publishProjectOpenResult(
    result: ProjectOpenResult,
    options: Readonly<{ preserveDeploymentRecoveryReceipt?: boolean }> = {}
  ): void {
    resetPreviewSession(result.managedResources, result.summary.revision);
    invalidateRecoveryQueries();
    resetModuleResourceLoading();
    scenarioEventsArtifactPath = result.scenarioEventsResource?.artifactPath ?? null;
    useDeploymentRecoveryStore().publishOverview(result.deploymentRecovery, {
      preserveReceipt: options.preserveDeploymentRecoveryReceipt
    });
    summary.value = result.summary;
    lastCheckpointReceipt.value = null;
    checkpointError.value = "";
    resetProjectArtifacts();
    resetScenarioArtifacts(result.scenarioResources);
    context.acknowledgedProjectMapState.value = result.projectMapResourceState ?? null;
    resetEventArtifacts();
    for (const artifact of result.cachedArtifacts ?? []) {
      if (artifact.scenarioEvents) upsertEventArtifact(artifact, false);
      else if (artifact.scenario) upsertScenarioArtifact(artifact, false);
      else upsertProjectArtifact(artifact, false);
    }
    if (importedArtifact.value) {
      const activeMapId = result.summary.activeMapId;
      const activeMapArtifact = importedProjectArtifacts.value.find((artifact) =>
        artifact.maps.some((map) => map.mapId === activeMapId)
      );
      if (activeMapArtifact) upsertProjectArtifact(activeMapArtifact, true, undefined, []);
    }
    const activeScenario = importedScenarioArtifacts.value.find(
      (artifact) => artifact.scenario?.id === result.summary.activeScenario
    );
    if (activeScenario) upsertScenarioArtifact(activeScenario, true);
    managedResources.value = [...result.managedResources];
    projectCapabilities.value = [...result.capabilities];
    armyDefinitions.value = result.armyDefinitions ?? null;
    cardDefinitions.value = result.cardDefinitions ?? null;
    cardUi.value = result.cardUi ?? null;
    mainHud.value = result.mainHud ?? null;
    mainMenuBackgrounds.value = result.mainMenuBackgrounds ?? null;
    mainMenuTitleAtlases.value = result.mainMenuTitleAtlases ?? null;
    generalPortraits.value = result.generalPortraits ?? null;
    countryVisuals.value = result.countryVisuals ?? null;
    countryProfiles.value = result.countryProfiles ?? null;
    context.gameplayRules.value = result.gameplayRules ?? null;
    commanderDefinitions.value = result.commanderDefinitions ?? null;
    commanderReferenceIndex.value = result.commanderReferenceIndex ?? null;
    campaignCardAtlases.value = result.campaignCardAtlases ?? null;
    battleEntryAtlases.value = result.battleEntryAtlases ?? null;
    battlePresentation.value = result.battlePresentation ?? null;
    conquestList.value = result.conquestList ?? null;
    scenarioRuntimeIdentity.value = result.scenarioRuntimeIdentity ?? null;
    battleMusic.value = result.battleMusic ?? null;
    mapDisplay.value = result.mapDisplay ?? null;
    mapObjectScale.value = result.mapObjectScale ?? null;
    assetLibrary.value = result.assetLibrary ?? null;
    appIcons.value = result.appIcons ?? null;
    appNames.value = result.appNames ?? null;
    appBuildIdentity.value = result.appBuildIdentity ?? null;
    medalRules.value = result.medalRules ?? null;
    stringTables.value = result.stringTables ?? null;
    workingCopyRecovery.value = result.recovery;
    recoveryBusyEntryId.value = null;
    recoveryRefreshing.value = false;
    recoveryError.value = "";
    projectSessions.value = { revision: result.summary.revision, sessions: [] };
    sessionRefreshing.value = false;
    sessionRestoreBusyId.value = null;
    sessionError.value = "";
    lastSessionRestore.value = null;
    selectedMapArea.value = null;
    setAreaEditError("");
    setTopologyEditError("");
    setRasterEditError("");
    setScenarioEditError("");
    setCountryEditError("");
    setArmyDefinitionEditError("");
    setCardDefinitionEditError("");
    setCardUiEditError("");
    setMainHudEditError("");
    setInterfaceEditError("");
    setAssetLibraryEditError("");
    setBattleEntryAtlasEditError("");
    setBattlePresentationEditError("");
    setMedalRulesEditError("");
    setStringTablesEditError("");
    setGeneralPortraitEditError("");
    setCountryVisualEditError("");
    setCommanderDefinitionEditError("");
    setEventEditError("");
    validationIssues.value = [];
    clearSemanticHistoryIssue();
    publishOperationWarnings(result.warnings);
    validationSnapshot.value = null;
    deployPlan.value = null;
    deployResult.value = null;
    exportResult.value = null;
    backgroundOperation.value = null;
    activeBackgroundOperationId.value = null;
    backgroundCancelPending.value = false;
    buildAccepted.value = null;
    resetMumuState();
    resetModSlimmingState();
    connectionMode.value = "tauri";
    appLogger.audit("project.open", "工程已载入工作区", {
      rootPath: result.summary.rootPath,
      revision: result.summary.revision,
      mapCount: result.summary.mapCount,
      scenarioCount: result.scenarioResources.length,
      warningCount: result.warnings.length
    });
  }

  function clearProjectSession(): void {
    resetPreviewSession();
    shell.resetModuleNavigationHistory();
    invalidateRecoveryQueries();
    resetModuleResourceLoading();
    scenarioEventsArtifactPath = null;
    summary.value = null;
    mapResourceDialogMode.value = null;
    lastCheckpointReceipt.value = null;
    checkpointError.value = "";
    resetProjectArtifacts();
    resetScenarioArtifacts();
    resetEventArtifacts();
    managedResources.value = [];
    projectCapabilities.value = [];
    armyDefinitions.value = null;
    cardDefinitions.value = null;
    cardUi.value = null;
    mainHud.value = null;
    mainMenuBackgrounds.value = null;
    mainMenuTitleAtlases.value = null;
    generalPortraits.value = null;
    countryVisuals.value = null;
    countryProfiles.value = null;
    context.gameplayRules.value = null;
    commanderDefinitions.value = null;
    commanderReferenceIndex.value = null;
    campaignCardAtlases.value = null;
    battleEntryAtlases.value = null;
    battlePresentation.value = null;
    conquestList.value = null;
    scenarioRuntimeIdentity.value = null;
    battleMusic.value = null;
    mapDisplay.value = null;
    mapObjectScale.value = null;
    assetLibrary.value = null;
    appIcons.value = null;
    appNames.value = null;
    appBuildIdentity.value = null;
    medalRules.value = null;
    stringTables.value = null;
    workingCopyRecovery.value = { revision: 0, items: [], checkpointIssues: [] };
    recoveryBusyEntryId.value = null;
    recoveryRefreshing.value = false;
    recoveryError.value = "";
    projectSessions.value = { revision: 0, sessions: [] };
    sessionRefreshing.value = false;
    sessionRestoreBusyId.value = null;
    sessionError.value = "";
    lastSessionRestore.value = null;
    selectedMapArea.value = null;
    validationIssues.value = [];
    operationWarnings.value = [];
    clearSemanticHistoryIssue();
    validationSnapshot.value = null;
    deployPlan.value = null;
    deployResult.value = null;
    exportResult.value = null;
    backgroundOperation.value = null;
    activeBackgroundOperationId.value = null;
    backgroundCancelPending.value = false;
    buildAccepted.value = null;
    resetMumuState();
    resetModSlimmingState();
  }

  async function openProject(rootPath: string, fresh = false): Promise<boolean> {
    if (!rootPath.trim() || busyAction.value || backgroundOperationActive.value) return false;
    busyAction.value = "open";
    errorMessage.value = "";
    try {
      if (!isTauriRuntime()) {
        usePreviewWorkspace();
        return true;
      }
      backgroundCancelPending.value = false;
      const started = invokeOpenProject(rootPath.trim(), applyBackgroundProgress, fresh);
      void preloadModuleSurface("map", "workspace").catch(error => {
        appLogger.warn("project.preload", "地图页面预载入失败，将在进入时重试", error);
      });
      activeBackgroundOperationId.value = started.operationId;
      backgroundOperation.value = {
        operationId: started.operationId,
        state: "queued",
        phase: "submitting",
        completed: 0,
        total: 6,
        message: "正在提交工程打开操作",
        messageKey: "deployment.open.progress.submitting",
        cancelable: true,
        outputPath: null,
        errorCode: null
      };
      const result = await started.result;
      publishProjectOpenResult(result);
      return true;
    } catch (error) {
      if (backgroundOperation.value?.state !== "canceled") {
        const message = commandErrorMessage(error);
        if (activeBackgroundOperationId.value) {
          backgroundOperation.value = {
            operationId: activeBackgroundOperationId.value,
            state: "failed",
            phase: "failed",
            completed: 0,
            total: 6,
            ...message,
            cancelable: false,
            outputPath: null,
            errorCode: "OPEN_PROJECT_START_FAILED"
          };
          activeBackgroundOperationId.value = null;
          backgroundCancelPending.value = false;
        }
        setGlobalError(message);
      }
      return false;
    } finally {
      busyAction.value = null;
    }
  }

  async function refreshSummary(expectedRevision?: number): Promise<void> {
    if (!isTauriRuntime() || !summary.value) return;
    const root = summary.value.rootPath;
    const session = context.projectSessionGeneration.value;
    const generation = ++summaryRefreshGeneration;
    const result = await getProjectSummary(expectedRevision ?? summary.value.revision);
    if (generation !== summaryRefreshGeneration || context.projectSessionGeneration.value !== session
      || summary.value?.rootPath !== root || result.rootPath !== root
      || result.revision < summary.value.revision) return;
    summary.value = result;
    observePreviewRevision(result.revision);
  }

  async function refreshWorkingCopyRecovery(): Promise<void> {
    if (
      !isTauriRuntime() ||
      !summary.value ||
      recoveryBusyEntryId.value ||
      recoveryRefreshing.value
    ) {
      return;
    }
    recoveryRefreshing.value = true;
    recoveryError.value = "";
    const expectedRevision = summary.value.revision;
    const expectedRootPath = summary.value.rootPath;
    const generation = ++recoveryRefreshGeneration;
    try {
      const result = await invokeGetWorkingCopyRecovery(expectedRevision);
      const current = summary.value;
      if (
        generation !== recoveryRefreshGeneration ||
        !current ||
        current.rootPath !== expectedRootPath ||
        current.revision !== expectedRevision ||
        result.revision !== expectedRevision
      ) {
        return;
      }
      workingCopyRecovery.value = result.value;
      publishOperationWarnings(result.warnings);
    } catch (error) {
      const current = summary.value;
      if (
        generation === recoveryRefreshGeneration &&
        current !== null &&
        current.rootPath === expectedRootPath &&
        current.revision === expectedRevision
      ) {
        recoveryError.value = commandErrorText(error);
      }
    } finally {
      if (generation === recoveryRefreshGeneration) {
        recoveryRefreshing.value = false;
      }
    }
  }

  async function refreshProjectSessions(): Promise<void> {
    if (!isTauriRuntime() || !summary.value || sessionRefreshing.value || sessionRestoreBusyId.value) {
      return;
    }
    sessionRefreshing.value = true;
    sessionError.value = "";
    const expectedRevision = summary.value.revision;
    const expectedRootPath = summary.value.rootPath;
    const generation = ++sessionRefreshGeneration;
    try {
      const result = await invokeGetProjectSessions(expectedRevision);
      const current = summary.value;
      if (
        generation !== sessionRefreshGeneration ||
        !current ||
        current.rootPath !== expectedRootPath ||
        current.revision !== expectedRevision ||
        result.revision !== expectedRevision
      ) {
        return;
      }
      projectSessions.value = result.value;
      publishOperationWarnings(result.warnings);
    } catch (error) {
      const current = summary.value;
      if (
        generation === sessionRefreshGeneration &&
        current !== null &&
        current.rootPath === expectedRootPath &&
        current.revision === expectedRevision
      ) {
        sessionError.value = commandErrorText(error);
      }
    } finally {
      if (generation === sessionRefreshGeneration) {
        sessionRefreshing.value = false;
      }
    }
  }

  function publishRestoredSession(result: ProjectSessionRestoreResult): void {
    resetPreviewSession(result.managedResources, result.summary.revision);
    invalidateRecoveryQueries();
    resetModuleResourceLoading();
    const projects: Record<string, ImportPreview> = {};
    const scenarios: Record<string, ImportPreview> = {};
    const events: Record<string, ImportPreview> = {};
    for (const artifact of result.importedArtifacts) {
      if (projects[artifact.importId] || scenarios[artifact.importId] || events[artifact.importId]) {
        throw new Error(`恢复结果包含重复资源 ID：${artifact.importId}`);
      }
      if (artifact.scenario && artifact.scenarioEvents) {
        throw new Error(`恢复资源 ${artifact.importId} 同时声明场景与事件文档。`);
      }
      if (artifact.artifactKind === "battle-entry-candidates-v1") {
        throw new Error(`恢复结果包含不应持久化的战役入口候选资源：${artifact.importId}`);
      }
      if (artifact.scenarioEvents) events[artifact.importId] = artifact;
      else if (artifact.scenario) scenarios[artifact.importId] = artifact;
      else projects[artifact.importId] = artifact;
    }
    const projectValues = Object.values(projects);
    const scenarioValues = Object.values(scenarios);
    const eventValues = Object.values(events);
    const activeProject = projectValues.find((artifact) =>
      artifact.maps.some((map) => map.mapId === result.summary.activeMapId)
    ) ?? projectValues[0] ?? null;
    const activeScenario = scenarioValues.find(
      (artifact) => artifact.scenario?.id === result.summary.activeScenario
    ) ?? scenarioValues[0] ?? null;
    const activeEvent = eventValues[0] ?? null;

    summary.value = result.summary;
    battleEntryCandidateArtifactsById.value = {};
    projectArtifactsById.value = projects;
    importedArtifact.value = activeProject;
    scenarioArtifactsById.value = scenarios;
    importedScenarioArtifact.value = activeScenario;
    eventArtifactsById.value = events;
    importedEventArtifact.value = activeEvent;
    scenarioResources.value = reconcileScenarioResourcePaths(
      result.scenarioResources, importedScenarioArtifacts.value
    );
    managedResources.value = [...result.managedResources];
    armyDefinitions.value = result.armyDefinitions ?? null;
    cardDefinitions.value = result.cardDefinitions ?? null;
    cardUi.value = result.cardUi ?? null;
    mainHud.value = result.mainHud ?? null;
    mainMenuBackgrounds.value = result.mainMenuBackgrounds ?? null;
    mainMenuTitleAtlases.value = result.mainMenuTitleAtlases ?? null;
    generalPortraits.value = result.generalPortraits ?? null;
    countryVisuals.value = result.countryVisuals ?? null;
    countryProfiles.value = result.countryProfiles ?? null;
    context.gameplayRules.value = result.gameplayRules ?? null;
    commanderDefinitions.value = result.commanderDefinitions ?? null;
    commanderReferenceIndex.value = result.commanderReferenceIndex ?? null;
    campaignCardAtlases.value = result.campaignCardAtlases ?? null;
    battleEntryAtlases.value = result.battleEntryAtlases ?? null;
    battlePresentation.value = result.battlePresentation ?? null;
    conquestList.value = result.conquestList ?? null;
    scenarioRuntimeIdentity.value = result.scenarioRuntimeIdentity ?? null;
    battleMusic.value = result.battleMusic ?? null;
    mapDisplay.value = result.mapDisplay ?? null;
    mapObjectScale.value = result.mapObjectScale ?? null;
    assetLibrary.value = result.assetLibrary ?? null;
    appIcons.value = result.appIcons ?? null;
    appNames.value = result.appNames ?? null;
    appBuildIdentity.value = result.appBuildIdentity ?? null;
    medalRules.value = result.medalRules ?? null;
    stringTables.value = result.stringTables ?? null;
    activeImportedMapId.value = activeProject?.maps.some(
      (map) => map.mapId === result.summary.activeMapId
    )
      ? result.summary.activeMapId
      : activeProject?.maps[0]?.mapId ?? null;
    selectedMapArea.value = null;
    viewportPointer.value = null;
    viewportZoom.value = 1;
    viewportChunkCount.value = 0;
    deployPlan.value = null;
    deployResult.value = null;
    exportResult.value = null;
    countryStructurePlans.value = [];
    validationIssues.value = [];
    validationSnapshot.value = null;
    workingCopyRecovery.value = {
      revision: result.summary.revision,
      items: [],
      checkpointIssues: []
    };
    recoveryError.value = "";
    lastSessionRestore.value = result;
    setMapWrapXEditError("");
    setMapPresentationEditError("");
    setAreaEditError("");
    setTopologyEditError("");
    setRasterEditError("");
    setScenarioEditError("");
    setCountryEditError("");
    setArmyDefinitionEditError("");
    setBattleEntryAtlasEditError("");
    setBattlePresentationEditError("");
    setAssetLibraryEditError("");
    setMedalRulesEditError("");
    setStringTablesEditError("");
    setGeneralPortraitEditError("");
    setCountryVisualEditError("");
    setCommanderDefinitionEditError("");
    setCardDefinitionEditError("");
    setCardUiEditError("");
    setMainHudEditError("");
    setInterfaceEditError("");
    setBattlePresentationEditError("");
    setEventEditError("");
  }

  async function restoreProjectSession(
    sessionId: string,
    confirmReplaceCurrent: boolean
  ): Promise<boolean> {
    if (confirmReplaceCurrent && writes.stagedCount.value
      && !await saveCheckpoint({ requireComplete: true, allowIncompleteHistory: true })) return false;
    const project = summary.value;
    const descriptor = projectSessions.value.sessions.find(
      (session) => session.sessionId === sessionId
    );
    if (
      !isTauriRuntime()
      || !project
      || !descriptor?.canRestore
      || !confirmReplaceCurrent
      || busyAction.value
      || backgroundOperationActive.value
      || sessionRefreshing.value
      || sessionRestoreBusyId.value
    ) {
      return false;
    }
    busyAction.value = "restore-project-session";
    sessionRestoreBusyId.value = sessionId;
    sessionError.value = "";
    errorMessage.value = "";
    backgroundCancelPending.value = false;
    const started = invokeRestoreProjectSession(
      project.revision,
      { sessionId, confirmReplaceCurrent },
      applyBackgroundProgress
    );
    activeBackgroundOperationId.value = started.operationId;
    backgroundOperation.value = {
      operationId: started.operationId,
      state: "queued",
      phase: "submitting",
      completed: 0,
      total: 6,
      message: "正在提交历史会话恢复",
      messageKey: "deployment.session-restore.progress.submitting",
      cancelable: true,
      outputPath: null,
      errorCode: null
    };
    try {
      const response = await started.result;
      publishRestoredSession(response.value);
      clearSemanticHistoryIssue();
      publishOperationWarnings(response.warnings);
      projectSessions.value = {
        revision: response.revision,
        sessions: projectSessions.value.sessions.map((session) => ({
          ...session,
          current: session.sessionId === sessionId,
          canRestore: session.sessionId !== sessionId && session.issues.length === 0
        }))
      };
      return true;
    } catch (error) {
      const terminalState = backgroundOperation.value?.operationId === started.operationId
        ? backgroundOperation.value.state
        : null;
      if (terminalState !== "canceled") {
        const message = commandErrorMessage(error);
        sessionError.value = commandErrorText(error);
        if (terminalState !== "failed") {
          backgroundOperation.value = {
            operationId: started.operationId,
            state: "failed",
            phase: "failed",
            completed: 0,
            total: 6,
            ...message,
            cancelable: false,
            outputPath: null,
            errorCode: "SESSION_RESTORE_START_FAILED"
          };
          activeBackgroundOperationId.value = null;
          backgroundCancelPending.value = false;
        }
      }
      return false;
    } finally {
      busyAction.value = null;
      sessionRestoreBusyId.value = null;
    }
  }

  async function resolveWorkingCopyRecovery(
    entryId: string,
    action: WorkingCopyRecoveryAction
  ): Promise<void> {
    if (
      !isTauriRuntime() ||
      !summary.value ||
      recoveryBusyEntryId.value ||
      recoveryRefreshing.value ||
      !entryId
    ) {
      return;
    }
    const item = workingCopyRecovery.value.items.find((candidate) => candidate.entryId === entryId);
    if (!item?.allowedActions.includes(action)) return;
    recoveryBusyEntryId.value = entryId;
    recoveryError.value = "";
    try {
      const result = await invokeResolveWorkingCopyRecovery(summary.value.revision, {
        entryId,
        action
      });
      workingCopyRecovery.value = result.value;
      publishOperationWarnings(result.warnings);
    } catch (error) {
      recoveryError.value = commandErrorText(error);
    } finally {
      recoveryBusyEntryId.value = null;
    }
  }

  async function undo(): Promise<void> {
    if (!summary.value?.canUndo || busyAction.value) return;
    busyAction.value = "undo";
    errorMessage.value = "";
    setMapWrapXEditError("");
    setMapPresentationEditError("");
    setAreaEditError("");
    setTopologyEditError("");
    setRasterEditError("");
    setScenarioEditError("");
    setCountryEditError("");
    setArmyDefinitionEditError("");
    setBattleEntryAtlasEditError("");
    setBattlePresentationEditError("");
    setMedalRulesEditError("");
    setStringTablesEditError("");
    setGeneralPortraitEditError("");
    setCommanderDefinitionEditError("");
    setEventEditError("");
    try {
      const result = await runWorkspaceCommand<Record<string, never>, ChangeSet>(
        "undo",
        summary.value.revision,
        {}
      );
      applyChangeSet(result.value);
      publishOperationWarnings(result.warnings);
      deployPlan.value = null;
    } catch (error) {
      setGlobalError(commandErrorMessage(error));
    } finally {
      busyAction.value = null;
    }
  }

  async function redo(): Promise<void> {
    if (!summary.value?.canRedo || busyAction.value) return;
    busyAction.value = "redo";
    errorMessage.value = "";
    setMapWrapXEditError("");
    setMapPresentationEditError("");
    setAreaEditError("");
    setTopologyEditError("");
    setRasterEditError("");
    setScenarioEditError("");
    setCountryEditError("");
    setArmyDefinitionEditError("");
    setBattleEntryAtlasEditError("");
    setBattlePresentationEditError("");
    setMedalRulesEditError("");
    setStringTablesEditError("");
    setGeneralPortraitEditError("");
    setCommanderDefinitionEditError("");
    setEventEditError("");
    try {
      const result = await runWorkspaceCommand<Record<string, never>, ChangeSet>(
        "redo",
        summary.value.revision,
        {}
      );
      applyChangeSet(result.value);
      publishOperationWarnings(result.warnings);
      deployPlan.value = null;
    } catch (error) {
      setGlobalError(commandErrorMessage(error));
    } finally {
      busyAction.value = null;
    }
  }

  async function save(): Promise<void> {
    await saveCheckpoint();
  }

  async function captureDrafts(): Promise<boolean> {
    const root = summary.value?.rootPath;
    const session = context.projectSessionGeneration.value;
    if (!root) return false;
    const isCurrent = () => summary.value?.rootPath === root && context.projectSessionGeneration.value === session;
    try {
      await nextTick();
      return await workspaceLeaveGuardRegistry.saveBlocking({ isCurrent });
    } catch (error) {
      if (isCurrent()) setGlobalError(error instanceof Error ? error.message : String(error));
      return false;
    }
  }

  function saveCheckpoint(options: Readonly<{ includeDrafts?: boolean; background?: boolean; editing?: boolean; requireComplete?: boolean; allowIncompleteHistory?: boolean }> = {}): Promise<boolean> {
    if (options.background && !options.requireComplete && !useAutoSaveStore().enabled) return Promise.resolve(false);
    const includeDrafts = options.includeDrafts !== false;
    if (checkpointInFlight) {
      if ((options.requireComplete && !checkpointRequiresComplete)
        || checkpointAllowsIncompleteHistory !== (options.allowIncompleteHistory === true)
        || (includeDrafts && (!checkpointIncludesDrafts || (checkpointIsBackground && !options.background)))) {
        const rootPath = summary.value?.rootPath;
        const session = context.projectSessionGeneration.value;
        return checkpointInFlight.then(() => summary.value?.rootPath === rootPath
          && context.projectSessionGeneration.value === session ? saveCheckpoint(options) : false);
      }
      return checkpointInFlight;
    }
    checkpointIncludesDrafts = includeDrafts;
    checkpointIsBackground = options.background === true;
    checkpointRequiresComplete = options.requireComplete === true;
    checkpointAllowsIncompleteHistory = options.allowIncompleteHistory === true;
    checkpointSaving.value = true;
    checkpointInFlight = performSaveCheckpoint(includeDrafts, options.background === true, options.editing === true, checkpointRequiresComplete, checkpointAllowsIncompleteHistory)
      .finally(() => { checkpointInFlight = null; checkpointSaving.value = false; });
    return checkpointInFlight;
  }

  async function performSaveCheckpoint(includeDrafts: boolean, background: boolean, editing: boolean, requireComplete: boolean, allowIncompleteHistory: boolean): Promise<boolean> {
    const rootPath = summary.value?.rootPath;
    const session = context.projectSessionGeneration.value;
    if (!rootPath) return false;
    const isCurrent = () => summary.value?.rootPath === rootPath && context.projectSessionGeneration.value === session;
    try {
      await writes.commitStaged();
      if (!background || requireComplete) await mapCompatibility.wait();
      do {
        if (requireComplete || !background) {
          
          
          await writes.flush();
          if (!isCurrent()) return false;
          await workspaceLeaveGuardRegistry.waitForPendingSaves(isCurrent);
          await writes.flush();
        }
        await nextTick();
        if (!isCurrent()) return false;
        const revision = summary.value!.revision;
        const blockers = includeDrafts ? workspaceLeaveGuardRegistry.listAllBlocking() : [];
        const unavailable = background && !requireComplete ? [] : blockers.filter(({ contribution }) => contribution.canSave?.() === false);
        if (unavailable.length) {
          throw new Error(`以下内容暂时无法保存：${unavailable.map(({ contribution }) => contribution.label).join("、")}。请检查对应编辑项的输入或错误提示，修改已保留。`);
        }
        if (blockers.length) {
          const complete = await workspaceLeaveGuardRegistry.saveBlocking({ background: background && !requireComplete, editing, isCurrent }, blockers);
          if (!isCurrent()) return false;
          if (!complete && requireComplete) {
            
            const remaining = workspaceLeaveGuardRegistry.listAllBlocking();
            if (summary.value!.revision !== revision || remaining.length < blockers.length) continue;
            throw new Error(`以下内容未完成保存：${remaining.map(({ contribution }) => contribution.label).join("、")}。请检查对应编辑项，修改已保留。`);
          }
          if (!complete && !background) return false;
        }
        await writes.commitStaged();
        if (!isCurrent()) return false;
        
        
        const saved = await persistCheckpoint(rootPath, session, includeDrafts, background, allowIncompleteHistory);
        if (requireComplete && !saved && isCurrent() && !checkpointError.value
          && summary.value!.revision !== revision) continue;
        if (!requireComplete || !saved || !isCurrent()) return saved && isCurrent();
        await writes.flush();
        await nextTick();
        if (!isCurrent()) return false;
        if (!summary.value!.dirty && !writes.stagedCount.value && (!includeDrafts || !workspaceLeaveGuardRegistry.listAllBlocking().length)) return true;
        if (summary.value!.revision === revision) {
          throw new Error("保存后仍有未完成的修改，请检查编辑项的错误提示。已有工程和草稿均已保留。");
        }
      } while (isCurrent());
      return false;
    } catch (error) {
      if (!isCurrent()) return false;
      checkpointError.value = error instanceof Error ? error.message : "自动保存未完成，操作已停止。";
      lastCheckpointReceipt.value = null;
      if (!background && errorMessage.value !== checkpointError.value) setGlobalError(checkpointError.value);
      return false;
    }
  }

  const persistCheckpoint = writes.defer(async (
    rootPath: string, session: number, includeDrafts: boolean, background: boolean, allowIncompleteHistory: boolean
  ): Promise<boolean> => {
    let project = summary.value;
    if (!project || project.rootPath !== rootPath || busyAction.value || context.projectSessionGeneration.value !== session) return false;
    const previousCheckpointError = checkpointError.value;
    checkpointError.value = "";
    const receipt = lastCheckpointReceipt.value;
    if (!previousCheckpointError && (allowIncompleteHistory || !context.semanticHistoryIssue.value)
      && !project.dirty && receipt?.rootPath === rootPath
      && receipt.revision === project.revision) return true;
    if (previousCheckpointError && errorMessage.value === previousCheckpointError) {
      errorMessage.value = "";
    }
    busyAction.value = "save";
    try {
      const result = await executeEditorCommand(project.revision, { type: "saveCheckpoint" }).catch(async error => {
        if (!error || typeof error !== "object" || error.code !== "REVISION_CONFLICT") throw error;
        
        
        const rejectedRevision = project!.revision;
        for (const delay of [40, 120, 240]) {
          await new Promise<void>(resolve => setTimeout(resolve, delay));
          const latest = summary.value;
          if (!latest || latest.rootPath !== rootPath || context.projectSessionGeneration.value !== session) throw error;
          if (latest.revision > rejectedRevision) {
            project = latest;
            return executeEditorCommand(latest.revision, { type: "saveCheckpoint" });
          }
        }
        throw error;
      });
      const current = summary.value;
      if (!current || current.rootPath !== project.rootPath || context.projectSessionGeneration.value !== session) return false;
      publishOperationWarnings(result.warnings, { background });
      const persistenceIssue = result.warnings.find((issue) =>
        issue.code === "SESSION_CHECKPOINT_WRITE_FAILED"
      ) ?? result.warnings.find((issue) =>
        issue.code === "SEMANTIC_HISTORY_WRITE_FAILED" ||
        issue.code === "SEMANTIC_HISTORY_INTERRUPTED"
      );
      if (persistenceIssue?.code === "SESSION_CHECKPOINT_WRITE_FAILED") {
        checkpointError.value = persistenceIssue.message;
        lastCheckpointReceipt.value = null;
        if (!background) setGlobalError(persistenceIssue);
        return false;
      }
      
      
      if (current.revision !== project.revision) return false;
      summary.value = {
        ...current,
        dirty: result.value.dirty,
        dirtyImportIds: result.value.dirtyImportIds,
        pendingDeploymentImportIds: result.value.pendingDeploymentImportIds
      };
      if (!result.value.dirty) {
        lastCheckpointReceipt.value = {
          rootPath: current.rootPath,
          revision: current.revision,
          savedAtUnixMs: Date.now()
        };
      }
      if (persistenceIssue && (!allowIncompleteHistory || result.value.dirty)) {
        
        
        checkpointError.value = persistenceIssue.message;
        if (!background) setGlobalError(persistenceIssue);
        return false;
      }
      return background || !includeDrafts || workspaceLeaveGuardRegistry.listAllBlocking().length === 0;
    } catch (error) {
      if (summary.value?.rootPath !== project.rootPath || context.projectSessionGeneration.value !== session) return false;
      lastCheckpointReceipt.value = null;
      const message = commandErrorMessage(error);
      checkpointError.value = message.message;
      if (!background) setGlobalError(message);
      return false;
    } finally {
      busyAction.value = null;
    }
  }, false, { priority: "idle" });

  async function saveProjectImport(importId: string): Promise<boolean> {
    const project = summary.value;
    const artifact = projectArtifactsById.value[importId]
      ?? importedProjectArtifacts.value.find((candidate) => candidate.importId === importId);
    if (!project || !artifact || busyAction.value) return false;
    if (!isTauriRuntime()) {
      setMapPresentationEditError(
        "浏览器预览不能更新地图工程保存点，请在 Tauri 应用中保存。",
        "map-visuals.error.preview-checkpoint"
      );
      return false;
    }
    busyAction.value = "save-project-import";
    errorMessage.value = "";
    setMapWrapXEditError("");
    setMapPresentationEditError("");
    try {
      const result = await executeEditorCommand(project.revision, {
        type: "saveImportCheckpoint",
        importId
      });
      applyChangeSet(result.value);
      publishOperationWarnings(result.warnings);
      return true;
    } catch (error) {
      const message = commandErrorMessage(error);
      setMapPresentationEditError(message);
      setGlobalError(message);
      return false;
    } finally {
      busyAction.value = null;
    }
  }

  async function saveScenarioImport(importId: string): Promise<boolean> {
    const project = summary.value;
    const artifact = scenarioArtifactsById.value[importId]
      ?? importedScenarioArtifacts.value.find((candidate) => candidate.importId === importId);
    if (!project || !artifact?.scenario || busyAction.value) return false;
    if (!isTauriRuntime()) {
      setCountryEditError(
        "浏览器预览不能更新场景保存点，请在 Tauri 应用中保存。",
        "countries.all.error.preview-checkpoint"
      );
      return false;
    }
    busyAction.value = "save-scenario-import";
    errorMessage.value = "";
    setCountryEditError("");
    try {
      const result = await executeEditorCommand(project.revision, {
        type: "saveImportCheckpoint",
        importId
      });
      applyChangeSet(result.value);
      publishOperationWarnings(result.warnings);
      return true;
    } catch (error) {
      const message = commandErrorMessage(error);
      setCountryEditError(message);
      setGlobalError(message);
      return false;
    } finally {
      busyAction.value = null;
    }
  }

  async function saveManagedResource(importId: string): Promise<boolean> {
    const project = summary.value;
    const resource = managedResources.value.find((candidate) => candidate.importId === importId);
    if (!project || !resource || busyAction.value) return false;
    if (!isTauriRuntime()) {
      const battleEntryAtlasResource = importId === BATTLE_ENTRY_ATLASES_IMPORT_ID;
      const battlePresentationResource = importId === BATTLE_PRESENTATION_IMPORT_ID;
      const medalRulesResource = importId === MEDAL_RULES_IMPORT_ID;
      const stringTablesResource = importId === STRING_TABLES_IMPORT_ID;
      const generalPortraitResource = importId === GENERAL_PORTRAITS_IMPORT_ID;
      const commanderDefinitionResource = importId === COMMANDER_DEFINITIONS_IMPORT_ID;
      const assetLibraryResource = importId === ASSET_LIBRARY_IMPORT_ID;
      setManagedResourceEditError(
        importId,
        battleEntryAtlasResource
          ? "浏览器预览不能更新战役入口 Atlas 保存点，请在 Tauri 应用中保存。"
          : battlePresentationResource
            ? "浏览器预览不能更新战役呈现保存点，请在 Tauri 应用中保存。"
            : medalRulesResource
              ? "浏览器预览不能更新勋章规则保存点，请在 Tauri 应用中保存。"
              : stringTablesResource
                ? "浏览器预览不能更新字符串表保存点，请在 Tauri 应用中保存。"
                : generalPortraitResource
                  ? "浏览器预览不能更新将领立绘保存点，请在 Tauri 应用中保存。"
                  : assetLibraryResource
                    ? "浏览器预览不能更新素材库保存点，请在 Tauri 应用中保存。"
                  : commanderDefinitionResource
                    ? "浏览器预览不能更新将领配置保存点，请在 Tauri 应用中保存。"
                    : "浏览器预览不能更新界面资源保存点，请在 Tauri 应用中保存。",
        battleEntryAtlasResource
          ? "campaign.entry-atlases.error.preview-checkpoint"
          : battlePresentationResource
            ? "campaign.presentation.error.preview-checkpoint"
            : medalRulesResource
              ? "medals.error.preview-checkpoint"
              : stringTablesResource
                ? "string-tables.error.preview-checkpoint"
                : generalPortraitResource
                  ? "general-portraits.error.preview-checkpoint"
                  : assetLibraryResource
                    ? "asset-library.error.preview-checkpoint"
                  : commanderDefinitionResource
                    ? "general-portraits.commander-definitions.error.preview-checkpoint"
                    : "interface.workspace.error.preview-checkpoint"
      );
      return false;
    }
    busyAction.value = `save-${resource.kind}`;
    errorMessage.value = "";
    setManagedResourceEditError(importId, "");
    try {
      const result = await executeEditorCommand(project.revision, {
        type: "saveImportCheckpoint",
        importId
      });
      applyChangeSet(result.value);
      publishOperationWarnings(result.warnings);
      return true;
    } catch (error) {
      const message = commandErrorMessage(error);
      setManagedResourceEditError(importId, message);
      setGlobalError(message);
      return false;
    } finally {
      busyAction.value = null;
    }
  }

  async function validate(): Promise<void> {
    if (!summary.value || busyAction.value || backgroundOperationActive.value) return;
    const revision = summary.value.revision;
    const importId = importFingerprint(
      ...importedProjectArtifacts.value,
      ...importedScenarioArtifacts.value,
      ...importedEventArtifacts.value
    );
    busyAction.value = "validate";
    errorMessage.value = "";
    let started: ReturnType<typeof invokeValidateProject> | null = null;
    if (isTauriRuntime()) {
      backgroundCancelPending.value = false;
      started = invokeValidateProject(revision, applyBackgroundProgress);
      activeBackgroundOperationId.value = started.operationId;
      backgroundOperation.value = {
        operationId: started.operationId,
        state: "queued",
        phase: "submitting",
        completed: 0,
        total: 1,
        message: "正在提交工程校验",
        messageKey: "validation.progress.submitting",
        cancelable: true,
        outputPath: null,
        errorCode: null
      };
    }
    try {
      validationIssues.value = started
        ? (await started.result).value
        : [{
            code: "PREVIEW",
            level: "info",
            message: "浏览器预览未连接 Rust 校验器。",
            messageKey: "validation.issue.preview"
          }];
      validationSnapshot.value = { revision, importId };
    } catch (error) {
      const terminalState = started
        && backgroundOperation.value?.operationId === started.operationId
        ? backgroundOperation.value.state
        : null;
      if (terminalState !== "canceled" && terminalState !== "failed") {
        const message = commandErrorMessage(error);
        if (started) {
          backgroundOperation.value = {
            operationId: started.operationId,
            state: "failed",
            phase: "failed",
            completed: 0,
            total: backgroundOperation.value?.total ?? 1,
            ...message,
            cancelable: false,
            outputPath: null,
            errorCode: "VALIDATION_START_FAILED"
          };
          activeBackgroundOperationId.value = null;
          backgroundCancelPending.value = false;
        }
        setGlobalError(message);
      }
    } finally {
      busyAction.value = null;
    }
  }


  return {
    runArtifactImport,
    runMapEditorHandoffImport,
    runArtifactExport,
    importScenarioDescriptor,
    loadScenarioResource,
    loadAllScenarioResources,
    loadScenarioModeResources,
    ensureModuleResources,
    refreshProjectMaps,
    preloadWorkspaceResources,
    activateCachedModuleResources,
    workspacePreloadProgress,
    mapResourceLoadState,
    usePreviewWorkspace,
    publishProjectOpenResult,
    clearProjectSession,
    openProject,
    refreshSummary,
    refreshWorkingCopyRecovery,
    refreshProjectSessions,
    publishRestoredSession,
    restoreProjectSession,
    resolveWorkingCopyRecovery,
    undo,
    redo,
    save,
    captureDrafts,
    saveCheckpoint,
    waitForMapCompatibility: mapCompatibility.wait,
    checkpointSaving,
    saveProjectImport,
    saveScenarioImport,
    saveManagedResource,
    validate,
  };
}

export type WorkspaceProjectActions = ReturnType<typeof createWorkspaceProjectActions>;
