import { applyDeploy as invokeApplyDeploy, applyProjectMapReplacement as invokeApplyProjectMapReplacement, buildRemakeApk as invokeBuildRemakeApk, cancelOperation as invokeCancelOperation, exportImportedMapResources as invokeExportImportedMapResources, exportProjectMapResources as invokeExportProjectMapResources, isTauriRuntime, listMumuDevices as invokeListMumuDevices, removeModOrphanResources as invokeRemoveModOrphanResources, planDeploy as invokePlanDeploy, prepareProjectMapReplacement as invokePrepareProjectMapReplacement, scanModOrphanResources as invokeScanModOrphanResources } from "../../services/tauri-client";
import { commandErrorMessage, commandErrorText } from "../../i18n/command-error";
import { buildErrorDetails } from '../../features/build/failure-diagnosis';
import type { CommandResult, EventDeployTargetBinding, DeployPlan, ExportResult, ImportPreview, ProjectImportFormatHint, ProjectMapReplacementPlan, ProjectMapReplacementResult, ScenarioDeployTargetBinding, ProjectSummary } from "../../types/contracts";
import { projectArtifactFormat, projectAssetsPath, defaultBuildOutputDirectory } from "./shared";
import type { WorkspaceCore } from "./core";
import type { WorkspaceProjectActions } from "./project-actions";
import { manageProjectMap as invokeManageProjectMap, checkMapImportPrerequisites as invokeCheckMapImportPrerequisites } from "../../services/tauri-client";
import type { ManageProjectMapPayload } from "../../types/contracts";
import { workspaceLeaveGuardRegistry } from "../../workspace-leave-guards";
import { useDeploymentRecoveryStore } from "../deployment-recovery";
import { projectMapCatalogCache } from "../../services/project-map-catalog-cache";
import type { DeploymentRecoveryItem } from "../../types/contracts";
import { ref, watch } from "vue";
import { appLogger } from "../../services/app-logger";
import { useMumuSettingsStore } from "../mumu-settings";

export function createWorkspaceDeploymentActions(
  context: WorkspaceCore & WorkspaceProjectActions,
  writes: import("./write-queue").WorkspaceWriteQueue
) {
  const { activeBackgroundOperationId, applyBackgroundProgress, backgroundCancelPending, backgroundOperation, backgroundOperationActive, buildAccepted, buildDialogOpen, buildEnvironment, busyAction, clearProjectSession, deployPlan, deployResult, errorMessage, eventArtifactsById, exportResult, importedArtifact, importedEventArtifact, importedProjectArtifacts, importedScenarioArtifact, managedResources, mapResourceDialogMode, modOrphanRemoval, modOrphanScan, mumuAcceptanceEnabled, mumuDeviceError, mumuDevices, mumuDiscoveryAttempted, mumuDiscoveryPending, publishOperationWarnings, publishProjectOpenResult, refreshSummary, remakeBuildTargetAbi, remakeBuildVariant, runArtifactExport, runArtifactImport, runMapEditorHandoffImport, scenarioArtifactsById, selectedMapArea, selectedMumuTargetId, setAreaEditError, setCountryEditError, setEventEditError, setGlobalError, setMumuDeviceError, setRasterEditError, setScenarioEditError, setTopologyEditError, shell, summary, upsertBattleEntryCandidateArtifact, upsertEventArtifact, upsertProjectArtifact, upsertScenarioArtifact, viewportPointer } = context;
  const mumuSettings = useMumuSettingsStore();
  let mumuDiscoveryGeneration = 0;
  watch(() => mumuSettings.installDirectory, () => {
    mumuDiscoveryGeneration += 1;
    mumuDiscoveryPending.value = false;
    mumuDiscoveryAttempted.value = false;
    mumuDevices.value = [];
    selectedMumuTargetId.value = null;
    mumuDeviceError.value = "";
  }, { flush: "sync" });
  const resourceSyncError = ref("");
  let resourceSyncFailure: unknown = null;
  let failedSyncKey = "";
  let syncRetryAt = 0;
  let syncFailures = 0;

  function resourceContention(error: unknown): boolean {
    return Boolean(error && typeof error === "object" && "code" in error
      && ["REVISION_CONFLICT", "MAP_RESOURCES_CHANGED", "WORKING_COPY_IN_USE"].includes(String(error.code)));
  }

  const waitForResourceWrite = () => new Promise<void>(resolve => setTimeout(resolve, 300));

  async function syncPendingResources(retry = false): Promise<boolean> {
    const project = summary.value;
    if (!project || !isTauriRuntime() || busyAction.value || backgroundOperationActive.value) return false;
    if (!project.pendingDeploymentImportIds.length) {
      resourceSyncError.value = ""; resourceSyncFailure = null; failedSyncKey = ""; syncFailures = 0; syncRetryAt = 0;
      return true;
    }
    if (project.dirty || workspaceLeaveGuardRegistry.listAllBlocking().length) return false;
    const key = `${context.projectSessionGeneration.value}:${project.rootPath}:${project.revision}:${project.pendingDeploymentImportIds.join(",")}`;
    if (failedSyncKey !== key) { syncFailures = 0; syncRetryAt = 0; }
    if (!retry && failedSyncKey === key && resourceSyncError.value) return false;
    if (!retry && Date.now() < syncRetryAt) return false;
    const session = context.projectSessionGeneration.value;
    const isCurrent = () => context.projectSessionGeneration.value === session && summary.value?.rootPath === project.rootPath;
    const normalize = (path: string) => path.replaceAll("\\", "/").replace(/\/+$/u, "").toLocaleLowerCase();
    const root = normalize(project.rootPath);
    const maps = importedProjectArtifacts.value.filter(item => project.pendingDeploymentImportIds.includes(item.importId));
    busyAction.value = "sync-resources";
    resourceSyncError.value = "";
    resourceSyncFailure = null;
    try {
      const requests: Parameters<typeof invokePlanDeploy>[1][] = [];
      for (const artifact of maps) {
        if (![root, `${root}/app/src/main/assets`].includes(normalize(artifact.artifactPath))) {
          throw new Error("外部地图尚未关联到当前工程，请先在地图管理中选择导入目标。");
        }
        for (const map of artifact.maps) requests.push({ importId: artifact.importId, sourceMapId: map.mapId, targetSlot: map.mapId });
      }
      
      if (!requests.length) requests.push({ kind: "scenario-resources", targetBindingVersion: 1, scenarioTargets: [], eventTargets: [] });
      for (const request of requests) {
        const current = summary.value;
        if (!current || !isCurrent()) return false;
        const planned = await invokePlanDeploy(current.revision, request);
        if (planned.value.blocked) throw new Error(planned.value.reasons.join("；"));
        const result = await invokeApplyDeploy(current.revision, planned.value.planId, () => {}).result;
        if (!isCurrent()) return false;
        context.acknowledgedProjectMapState.value = result.value.mapResourceState ?? null;
        publishOperationWarnings(result.warnings, { background: !retry });
        await refreshSummary(result.revision);
      }
      deployPlan.value = null;
      if (summary.value?.pendingDeploymentImportIds.length) throw new Error("仍有资源未完成同步，已保留最新编辑，可重试同步。");
      failedSyncKey = "";
      syncFailures = 0;
      syncRetryAt = 0;
      return true;
    } catch (error) {
      if (!isCurrent()) return false;
      failedSyncKey = key;
      syncFailures += 1;
      syncRetryAt = Date.now() + Math.min(30_000, 500 * 2 ** Math.min(syncFailures - 1, 6));
      const stalePlan = error && typeof error === "object" && "code" in error && error.code === "STALE_DEPLOY_PLAN";
      if ((resourceContention(error) || stalePlan) && syncFailures <= 3) {
        resourceSyncError.value = "";
        resourceSyncFailure = null;
        return false;
      }
      resourceSyncError.value = commandErrorText(error);
      resourceSyncFailure = error;
      if (syncFailures === 1 || syncFailures === 4) appLogger.error("workspace.resource-sync", "后台资源同步保留原件并等待重试", error, { revision: project.revision });
      return false;
    } finally {
      if (isCurrent()) busyAction.value = null;
    }
  }

  async function prepareMapImport(importId?: string, sourceMapIds: number[] = []) {
    if (!await prepareResourceOperation() || !summary.value) return null;
    busyAction.value = "check-map-import";
    errorMessage.value = "";
    try {
      return await invokeCheckMapImportPrerequisites(summary.value.revision, importId, sourceMapIds);
    } catch (error) {
      setGlobalError(commandErrorMessage(error));
      return null;
    } finally {
      busyAction.value = null;
    }
  }

  async function recoverMapImportTransaction(item: DeploymentRecoveryItem): Promise<boolean> {
    if (!await prepareResourceOperation() || !summary.value) return false;
    const root = summary.value.rootPath;
    const session = context.projectSessionGeneration.value;
    busyAction.value = "recover-deployment";
    errorMessage.value = "";
    try {
      const recovery = useDeploymentRecoveryStore();
      const result = await recovery.recover(root, summary.value.revision, item);
      if (summary.value?.rootPath !== root || context.projectSessionGeneration.value !== session) return false;
      if (!result) {
        setGlobalError(recovery.errorMessage || "部署事务恢复未完成，请重新扫描。");
        return false;
      }
      if (result.reloadedProject) {
        publishProjectOpenResult(result.reloadedProject, { preserveDeploymentRecoveryReceipt: true });
      }
      if (result.reloadError) {
        clearProjectSession();
        setGlobalError(`事务已恢复，但工程重载失败，请重新打开工程：${result.reloadError.message}`);
        return false;
      }
      return true;
    } finally {
      busyAction.value = null;
    }
  }

  async function prepareResourceOperation(): Promise<boolean> {
    const root = summary.value?.rootPath;
    const session = context.projectSessionGeneration.value;
    if (!root || writes.interactionBusyAction.value || backgroundOperationActive.value) return false;
    try { await context.waitForMapCompatibility(); }
    catch (error) { setGlobalError(error instanceof Error ? error.message : String(error)); return false; }
    await writes.flush();
    if (summary.value?.rootPath !== root || context.projectSessionGeneration.value !== session
      || busyAction.value || backgroundOperationActive.value) return false;
    if (summary.value?.dirty || writes.stagedCount.value || workspaceLeaveGuardRegistry.listAllBlocking().length) {
      if (!await context.saveCheckpoint({ background: true, requireComplete: true, allowIncompleteHistory: true })) return false;
    }
    if (summary.value?.rootPath !== root || context.projectSessionGeneration.value !== session) return false;
    
    
    return true;
  }

  function openMapResourceDialog(mode: "manage" | "import" | "export"): void {
    if (backgroundOperationActive.value) return;
    shell.closeTransientPanels();
    mapResourceDialogMode.value = mode;
  }

  function closeMapResourceDialog(): void {
    if (backgroundOperationActive.value) return;
    mapResourceDialogMode.value = null;
  }

  function publishImportedMap(result: CommandResult<ImportPreview>, requestedMapId?: number, activate = true): void {
    upsertProjectArtifact(result.value, activate, requestedMapId);
    
    if (summary.value) summary.value = { ...summary.value };
    if (activate) {
      selectedMapArea.value = null;
      setAreaEditError("");
      setTopologyEditError("");
      setRasterEditError("");
      viewportPointer.value = null;
      shell.activateModule("map");
    }
    publishOperationWarnings(result.warnings);
  }

  async function importProjectArtifact(
    artifactPath: string,
    formatHint: ProjectImportFormatHint = "auto",
    options: { activateMap?: boolean } = {}
  ): Promise<ImportPreview | null> {
    if (
      !summary.value
      || !artifactPath.trim()
      || busyAction.value
      || backgroundOperationActive.value
    ) return null;
    if (!isTauriRuntime()) {
      setGlobalError(
        "浏览器预览不能读取本地工程归档，请在 Tauri 应用中执行导入。",
        "deployment.error.preview-project-import"
      );
      return null;
    }
    if (!await prepareResourceOperation()) return null;
    busyAction.value = "import";
    errorMessage.value = "";
    deployPlan.value = null;
    deployResult.value = null;
    exportResult.value = null;
    try {
      const result = await runArtifactImport(
        artifactPath.trim(),
        formatHint,
        summary.value.revision
      );
      if (result.value.artifactKind === "battle-entry-candidates-v1") {
        upsertBattleEntryCandidateArtifact(result.value);
        setScenarioEditError("");
        shell.activateModule("campaign");
      } else if (result.value.scenarioEvents) {
        upsertEventArtifact(result.value, true);
        setEventEditError("");
        shell.activateModule("events");
      } else if (result.value.scenario) {
        upsertScenarioArtifact(result.value, true);
        setScenarioEditError("");
        setCountryEditError("");
        shell.activateModule(result.value.scenario.mode === "conquest" ? "conquest" : "campaign");
      } else {
        publishImportedMap(result, undefined, options.activateMap ?? true);
      }
      if (result.value.scenario || result.value.scenarioEvents || result.value.artifactKind === "battle-entry-candidates-v1") {
        publishOperationWarnings(result.warnings);
      }
      return result.value;
    } catch (error) {
      if (backgroundOperation.value?.state !== "canceled") {
        setGlobalError(commandErrorMessage(error));
      }
      return null;
    } finally {
      busyAction.value = null;
    }
  }

  async function acceptMapEditorHandoff(requestId: string): Promise<boolean> {
    if (
      !summary.value
      || !requestId.trim()
      || busyAction.value
      || backgroundOperationActive.value
    ) return false;
    if (!isTauriRuntime()) {
      setGlobalError(
        "浏览器预览不能接收本地地图交付请求。",
        "handoff.error.preview"
      );
      return false;
    }
    if (!await prepareResourceOperation()) return false;
    busyAction.value = "import";
    errorMessage.value = "";
    deployPlan.value = null;
    deployResult.value = null;
    exportResult.value = null;
    try {
      const result = await runMapEditorHandoffImport(
        requestId.trim(),
        summary.value.revision
      );
      if (![
        "native-package-v3",
        "native-package-v4"
      ].includes(result.value.artifactKind)) {
        throw new Error("地图交付结果不是 native-package-v3/v4。");
      }
      publishImportedMap(result);
      return true;
    } catch (error) {
      if (backgroundOperation.value?.state !== "canceled") {
        setGlobalError(commandErrorMessage(error));
      }
      return false;
    } finally {
      busyAction.value = null;
    }
  }

  async function exportProjectArtifact(
    targetPath: string,
    source: "map" | "scenario" | "events" = "map"
  ): Promise<void> {
    const artifact = source === "scenario"
      ? importedScenarioArtifact.value
      : source === "events"
        ? importedEventArtifact.value
        : importedArtifact.value;
    if (
      !summary.value
      || !artifact
      || !targetPath.trim()
      || busyAction.value
      || backgroundOperationActive.value
    ) return;
    if (!isTauriRuntime()) {
      setGlobalError(
        "浏览器预览不能写入本地工程归档，请在 Tauri 应用中执行导出。",
        "deployment.error.preview-project-export"
      );
      return;
    }
    if (!await prepareResourceOperation()) return;
    busyAction.value = "export";
    errorMessage.value = "";
    exportResult.value = null;
    try {
      const result = await runArtifactExport(summary.value.revision, {
        importId: artifact.importId,
        format: projectArtifactFormat(artifact),
        targetPath: targetPath.trim()
      });
      exportResult.value = result.value;
      publishOperationWarnings(result.warnings);
    } catch (error) {
      if (backgroundOperation.value?.state !== "canceled") {
        setGlobalError(commandErrorMessage(error));
      }
    } finally {
      busyAction.value = null;
    }
  }

  async function exportManagedResource(resourceId: string, targetPath: string): Promise<boolean> {
    const resource = managedResources.value.find((item) => item.resourceId === resourceId);
    if (
      !summary.value
      || !resource
      || !targetPath.trim()
      || busyAction.value
      || backgroundOperationActive.value
    ) return false;
    if (!isTauriRuntime()) {
      setGlobalError(
        "浏览器预览不能导出受管工程资源，请在 Tauri 应用中执行导出。",
        "deployment.error.preview-managed-export"
      );
      return false;
    }
    if (!await prepareResourceOperation()) return false;
    busyAction.value = "export";
    errorMessage.value = "";
    exportResult.value = null;
    try {
      const result = await runArtifactExport(summary.value.revision, {
        importId: resource.importId,
        format: resource.format,
        targetPath: targetPath.trim()
      });
      exportResult.value = result.value;
      publishOperationWarnings(result.warnings);
      return true;
    } catch (error) {
      if (backgroundOperation.value?.state !== "canceled") {
        setGlobalError(commandErrorMessage(error));
      }
      return false;
    } finally {
      busyAction.value = null;
    }
  }

  async function prepareProjectMapReplacement(options: Readonly<{
    mapIds: readonly number[];
    removeScenarios: boolean;
    removeEvents: boolean;
    preserveCountryResources?: boolean;
  }>): Promise<ProjectMapReplacementPlan | null> {
    let project = summary.value;
    const artifact = importedArtifact.value;
    if (
      !project
      || !artifact
      || busyAction.value
      || backgroundOperationActive.value
    ) return null;
    if (!isTauriRuntime()) {
      setGlobalError(
        "浏览器预览不能检查本地游戏工程地图资源，请在 Tauri 应用中执行。",
        "deployment.error.preview-map-replacement"
      );
      return null;
    }
    if (!await prepareResourceOperation()) return null;
    project = summary.value;
    if (!project) return null;
    busyAction.value = "plan-map-replacement";
    errorMessage.value = "";
    try {
      const result = await invokePrepareProjectMapReplacement(project.revision, {
        importId: artifact.importId,
        mapIds: [...options.mapIds],
        removeScenarios: options.removeScenarios,
        removeEvents: options.removeEvents,
        preserveCountryResources: options.preserveCountryResources ?? true
      });
      publishOperationWarnings(result.warnings);
      return result.value;
    } catch (error) {
      setGlobalError(commandErrorMessage(error));
      return null;
    } finally {
      busyAction.value = null;
    }
  }

  async function applyProjectMapReplacement(
    plan: ProjectMapReplacementPlan,
    confirmCleanup: boolean
  ): Promise<ProjectMapReplacementResult | null> {
    const project = summary.value;
    const artifact = importedArtifact.value;
    if (
      !project
      || !artifact
      || artifact.importId !== plan.importId
      || plan.revision !== project.revision
      || plan.blocked
      || !confirmCleanup
      || busyAction.value
      || backgroundOperationActive.value
    ) return null;
    if (!isTauriRuntime()) {
      setGlobalError(
        "浏览器预览不能替换本地游戏工程地图资源，请在 Tauri 应用中执行。",
        "deployment.error.preview-map-replacement"
      );
      return null;
    }
    if (project.dirty || workspaceLeaveGuardRegistry.listAllBlocking().length > 0) {
      setGlobalError("地图检查后又有未保存编辑，请先保存并重新检查；当前数据未被修改。");
      return null;
    }
    busyAction.value = "apply-map-replacement";
    mapResourceDialogMode.value = null;
    errorMessage.value = "";
    backgroundCancelPending.value = false;
    const started = invokeApplyProjectMapReplacement(
      project.revision,
      {
        importId: plan.importId,
        mapIds: [...plan.mapIds],
        planToken: plan.planToken,
        confirmCleanup,
        removeScenarios: plan.removeScenarios,
        removeEvents: plan.removeEvents,
        preserveCountryResources: plan.preserveCountryResources ?? true
      },
      applyBackgroundProgress
    );
    activeBackgroundOperationId.value = started.operationId;
    backgroundOperation.value = {
      operationId: started.operationId,
      state: "queued",
      phase: "submitting",
      completed: 0,
      total: 7,
      message: "正在提交地图资源替换",
      messageKey: "deployment.map-replacement.progress.submitting",
      cancelable: true,
      outputPath: null,
      errorCode: null
    };
    try {
      const result = await started.result;
      const replacement = result.value;
      if (activeBackgroundOperationId.value === started.operationId) {
        backgroundOperation.value = {
          operationId: started.operationId,
          state: "succeeded",
          phase: "completed",
          completed: 7,
          total: 7,
          message: "地图资源替换已完成",
          messageKey: "deployment.map-replacement.progress.completed",
          messageParams: {
            mapCount: replacement.mapIds.length,
            removedCount: replacement.removedMapFileCount
              + replacement.removedScenarioFileCount
              + replacement.removedEventFileCount
              + replacement.removedRelatedFileCount
          },
          cancelable: false,
          outputPath: replacement.backupPath,
          errorCode: null
        };
        activeBackgroundOperationId.value = null;
        backgroundCancelPending.value = false;
      }
      const reloadedProject = replacement.reloadedProject;
      if (!reloadedProject) {
        clearProjectSession();
        const reloadMessage = replacement.reloadError?.message
          ?? "自动重载没有返回可用工程状态。";
        setGlobalError(
          `地图资源已完成替换并保留备份，但工程自动重载失败：${reloadMessage} 请重新打开 ${replacement.rootPath}`
        );
        publishOperationWarnings(result.warnings);
        return replacement;
      }

      const selectedMapId = context.activeImportedMapId.value ?? undefined;
      publishProjectOpenResult(reloadedProject);
      const restoredMap = context.currentProjectMapArtifact.value;
      if (restoredMap?.maps.length && (selectedMapId === undefined || restoredMap.maps.some((map) => map.mapId === selectedMapId))) {
        context.activateImportedProjectArtifact(restoredMap.importId, selectedMapId);
        publishOperationWarnings(result.warnings);
        return replacement;
      }
      try {
        const imported = await runArtifactImport(
          replacement.rootPath,
          "native-source",
          reloadedProject.summary.revision
        );
        if (!imported.value.artifactKind.startsWith("native-package-")) {
          throw new Error("替换后的游戏工程没有生成可编辑的原生地图工作副本。");
        }
        publishImportedMap(imported, selectedMapId);
        publishOperationWarnings([...result.warnings, ...imported.warnings]);
      } catch (error) {
        publishOperationWarnings(result.warnings);
        const message = commandErrorMessage(error);
        setGlobalError(
          `地图资源已完成替换并保留备份，但新地图重新导入失败：${message.message}`
        );
      }
      return replacement;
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
          total: 7,
          ...message,
          cancelable: false,
          outputPath: null,
          errorCode: "MAP_REPLACEMENT_START_FAILED"
        };
        activeBackgroundOperationId.value = null;
        backgroundCancelPending.value = false;
        setGlobalError(message);
      }
      return null;
    } finally {
      busyAction.value = null;
    }
  }

  async function manageProjectMap(payload: ManageProjectMapPayload): Promise<ProjectMapReplacementResult | null> {
    if (!summary.value) return null;
    if (busyAction.value || backgroundOperationActive.value) {
      setGlobalError("后台操作（构建、部署或资源同步）仍在进行，地图操作未执行，请等待完成后重试。");
      return null;
    }
    if (payload.action !== "rename" && !await prepareResourceOperation()) return null;
    if (payload.rootPath !== summary.value?.rootPath) {
      setGlobalError("工程已经切换，请刷新地图管理后重新确认。");
      return null;
    }
    if (!isTauriRuntime()) {
      setGlobalError("浏览器预览不能修改本地工程地图。");
      return null;
    }
    busyAction.value = "manage-project-map";
    errorMessage.value = "";
    try {
      const previousMaps = projectMapCatalogCache.peek(summary.value)?.maps
        ?? context.currentProjectMapArtifact.value?.maps;
      const retainedIds = previousMaps && new Set(previousMaps
        .filter(map => !payload.removeMapIds?.includes(map.mapId)).map(map => map.mapId));
      const result = await invokeManageProjectMap(summary.value.revision, payload);
      const replacement = result.value;
      const selectedMapId = payload.action === "add" ? payload.mapId
        : payload.action === "import" && retainedIds
          ? replacement.mapIds.find(id => !retainedIds.has(id))
          : context.activeImportedMapId.value ?? undefined;
      if (replacement.metadataUpdate) {
        const update = replacement.metadataUpdate;
        if (update.changeSet) context.applyChangeSet(update.changeSet);
        const catalog = projectMapCatalogCache.peek(summary.value);
        if (catalog) {
          projectMapCatalogCache.publish(update.summary, {
            ...catalog, fingerprint: update.fingerprint,
            maps: update.artifact ? update.artifact.maps.map(map => ({ mapId: map.mapId, name: map.name,
              width: map.width, height: map.height, areaCount: map.areaCount,
              scenarioFiles: catalog.maps.find(previous => previous.mapId === map.mapId)?.scenarioFiles ?? [] }))
              : catalog.maps.map((map) => map.mapId === update.mapId && update.name !== undefined ? { ...map, name: update.name } : map)
          });
        }
        if (typeof update.name === "string") context.publishProjectMapName(update.mapId, update.name);
        context.acknowledgedProjectMapState.value = update.resourceState;
        summary.value = update.summary;
        if (update.artifact) {
          context.upsertProjectArtifact(update.artifact, true, selectedMapId, payload.action === "delete" ? [] : undefined);
        }
        if (update.retiredImportIds?.length) {
          const artifacts = { ...context.projectArtifactsById.value };
          for (const importId of update.retiredImportIds) delete artifacts[importId];
          context.projectArtifactsById.value = artifacts;
        }
        deployPlan.value = null;
        publishOperationWarnings(result.warnings);
        return replacement;
      }
      if (!replacement.reloadedProject) {
        clearProjectSession();
        setGlobalError(`地图操作已写入并保留备份，但工程重载失败：${replacement.reloadError?.message ?? replacement.rootPath}`);
        return replacement;
      }
      publishProjectOpenResult(replacement.reloadedProject);
      const currentMap = context.currentProjectMapArtifact.value;
      if (!currentMap?.maps.length || (selectedMapId !== undefined && !currentMap.maps.some((map) => map.mapId === selectedMapId))) {
      try {
        const imported = await runArtifactImport(replacement.rootPath, "native-source", replacement.reloadedProject.summary.revision);
        publishImportedMap(imported, selectedMapId);
      } catch (error) {
        setGlobalError(`地图操作已完成，但编辑副本重新载入失败：${commandErrorMessage(error).message}`);
      }
      } else {
        context.activateImportedProjectArtifact(currentMap.importId, selectedMapId);
      }
      publishOperationWarnings(result.warnings);
      return replacement;
    } catch (error) {
      setGlobalError(commandErrorMessage(error));
      return null;
    } finally {
      busyAction.value = null;
    }
  }

  async function exportCurrentGameProject(targetPath: string): Promise<ExportResult | null> {
    if (!targetPath.trim() || !isTauriRuntime() || context.projectExportActive.value
      || context.buildPreparationActive.value || backgroundOperationActive.value || writes.interactionBusyAction.value) return null;
    const project = summary.value;
    if (!project) return null;
    const session = context.projectSessionGeneration.value;
    const isCurrent = () => session === context.projectSessionGeneration.value && summary.value?.rootPath === project.rootPath;
    const preparationId = `export-game-project-prepare-${crypto.randomUUID()}`;
    context.projectExportOperation.value = {
      operationId: preparationId, state: "running", phase: "preparing", completed: 0, total: 5,
      message: "正在保存最新修改并准备导出工程", cancelable: false, outputPath: null, errorCode: null
    };
    context.projectExportDialogOpen.value = true;
    buildDialogOpen.value = false;
    errorMessage.value = "";
    exportResult.value = null;
    try {
      const prepared = await prepareResourceOperation();
      if (!isCurrent()) return null;
      if (!prepared) throw new Error(context.checkpointError.value || errorMessage.value || "工程尚未准备好，未开始导出。请等待当前操作完成后重试。");
      const result = await runArtifactExport(summary.value!.revision, {
        importId: "game-project", format: "game-project-zip", targetPath: targetPath.trim()
      });
      if (!isCurrent()) return null;
      exportResult.value = result.value;
      publishOperationWarnings(result.warnings);
      return result.value;
    } catch (error) {
      if (!isCurrent()) return null;
      if (context.projectExportOperation.value?.operationId === preparationId) {
        context.projectExportOperation.value = {
          operationId: preparationId, state: "failed", phase: "preparing", completed: 0, total: 5,
          ...commandErrorMessage(error), cancelable: false, outputPath: null, errorCode: "PROJECT_EXPORT_PREPARATION_FAILED"
        };
        context.projectExportDialogOpen.value = true;
      }
      if (context.projectExportOperation.value?.state !== "canceled") setGlobalError(commandErrorMessage(error));
      return null;
    }
  }

  async function exportCurrentProjectMapResources(
    targetPath: string
  ): Promise<ExportResult | null> {
    let project = summary.value;
    if (
      !project
      || !targetPath.trim()
      || busyAction.value
      || backgroundOperationActive.value
    ) return null;
    if (!isTauriRuntime()) {
      setGlobalError(
        "浏览器预览不能导出本地游戏工程地图资源，请在 Tauri 应用中执行。",
        "deployment.error.preview-map-export"
      );
      return null;
    }
    if (!await prepareResourceOperation()) return null;
    project = summary.value;
    if (!project) return null;
    const pendingMaps = importedProjectArtifacts.value.filter(item => project!.pendingDeploymentImportIds.includes(item.importId));
    if (pendingMaps.length) {
      const normalize = (path: string) => path.replace(/\\/g, "/").replace(/\/+$/, "").toLocaleLowerCase("en-US");
      const root = normalize(project.rootPath);
      const attached = pendingMaps.filter(item => [root, root + "/app/src/main/assets"].includes(normalize(item.artifactPath)));
      if (attached.length !== 1) {
        setGlobalError("地图编辑已保存，但存在无法自动确定导出来源的地图副本。请在地图管理中选择要导出的地图。");
        return null;
      }
      busyAction.value = "export-project-map";
      try {
        const operation = invokeExportImportedMapResources(project.revision, {
          importId: attached[0]!.importId, mapIds: attached[0]!.maps.map(map => map.mapId), targetPath: targetPath.trim()
        }, applyBackgroundProgress);
        const result = await operation.result;
        exportResult.value = result.value;
        publishOperationWarnings(result.warnings);
        return result.value;
      } catch (error) { setGlobalError(commandErrorMessage(error)); return null; }
      finally { busyAction.value = null; }
    }
    busyAction.value = "export-project-map";
    errorMessage.value = "";
    exportResult.value = null;
    backgroundCancelPending.value = false;
    const started = invokeExportProjectMapResources(
      project.revision,
      { targetPath: targetPath.trim() },
      applyBackgroundProgress
    );
    activeBackgroundOperationId.value = started.operationId;
    backgroundOperation.value = {
      operationId: started.operationId,
      state: "queued",
      phase: "submitting",
      completed: 0,
      total: 5,
      message: "正在提交当前工程地图资源导出",
      messageKey: "deployment.map-export.progress.submitting",
      cancelable: true,
      outputPath: null,
      errorCode: null
    };
    try {
      const result = await started.result;
      exportResult.value = result.value;
      publishOperationWarnings(result.warnings);
      return result.value;
    } catch (error) {
      if (backgroundOperation.value?.state !== "canceled") {
        setGlobalError(commandErrorMessage(error));
      }
      return null;
    } finally {
      busyAction.value = null;
    }
  }

  async function exportImportedMapResources(options: Readonly<{
    mapIds: readonly number[];
    targetPath: string;
  }>): Promise<ExportResult | null> {
    let project = summary.value;
    const artifact = importedArtifact.value;
    if (
      !project
      || !artifact
      || options.mapIds.length === 0
      || !options.targetPath.trim()
      || busyAction.value
      || backgroundOperationActive.value
    ) return null;
    if (!isTauriRuntime()) {
      setGlobalError(
        "浏览器预览不能另存本地提取的地图资源，请在 Tauri 应用中执行。",
        "deployment.error.preview-map-resource-save"
      );
      return null;
    }
    if (!await prepareResourceOperation()) return null;
    project = summary.value;
    if (!project) return null;
    busyAction.value = "export-imported-map";
    errorMessage.value = "";
    exportResult.value = null;
    backgroundCancelPending.value = false;
    const started = invokeExportImportedMapResources(
      project.revision,
      {
        importId: artifact.importId,
        mapIds: [...options.mapIds],
        targetPath: options.targetPath.trim()
      },
      applyBackgroundProgress
    );
    activeBackgroundOperationId.value = started.operationId;
    backgroundOperation.value = {
      operationId: started.operationId,
      state: "queued",
      phase: "submitting",
      completed: 0,
      total: 5,
      message: "正在提交提取地图资源另存任务",
      messageKey: "deployment.map-resource-save.progress.submitting",
      cancelable: true,
      outputPath: null,
      errorCode: null
    };
    try {
      const result = await started.result;
      exportResult.value = result.value;
      publishOperationWarnings(result.warnings);
      return result.value;
    } catch (error) {
      if (backgroundOperation.value?.state !== "canceled") {
        setGlobalError(commandErrorMessage(error));
      }
      return null;
    } finally {
      busyAction.value = null;
    }
  }

  async function planDeployment(sourceMapId: number, targetSlot: number): Promise<void> {
    if (!summary.value || !importedArtifact.value || busyAction.value) return;
    busyAction.value = "plan-deploy";
    errorMessage.value = "";
    deployResult.value = null;
    try {
      const result = await invokePlanDeploy(summary.value.revision, {
        importId: importedArtifact.value.importId,
        sourceMapId,
        targetSlot
      });
      deployPlan.value = result.value;
      publishOperationWarnings(result.warnings);
    } catch (error) {
      setGlobalError(commandErrorMessage(error));
    } finally {
      busyAction.value = null;
    }
  }

  async function planProjectResourcesDeployment(): Promise<DeployPlan | null> {
    if (!summary.value || busyAction.value) return null;
    busyAction.value = "plan-deploy";
    errorMessage.value = "";
    deployResult.value = null;
    try {
      const result = await invokePlanDeploy(summary.value.revision, {
        kind: "project-resources"
      });
      deployPlan.value = result.value;
      publishOperationWarnings(result.warnings);
      return result.value;
    } catch (error) {
      setGlobalError(commandErrorMessage(error));
      return null;
    } finally {
      busyAction.value = null;
    }
  }

  async function planScenarioResourcesDeployment(
    scenarioTargets: readonly ScenarioDeployTargetBinding[] = [],
    eventTargets: readonly EventDeployTargetBinding[] = []
  ): Promise<DeployPlan | null> {
    if (!summary.value || busyAction.value) return null;
    busyAction.value = "plan-deploy";
    errorMessage.value = "";
    deployResult.value = null;
    try {
      const result = await invokePlanDeploy(summary.value.revision, {
        kind: "scenario-resources",
        targetBindingVersion: 1,
        scenarioTargets: scenarioTargets.map((target) => ({ ...target })),
        eventTargets: eventTargets.map((target) => ({ ...target }))
      });
      deployPlan.value = result.value;
      publishOperationWarnings(result.warnings);
      return result.value;
    } catch (error) {
      setGlobalError(commandErrorMessage(error));
      return null;
    } finally {
      busyAction.value = null;
    }
  }

  




  async function applyProjectMapEdits(importId: string, mapIds: readonly number[]): Promise<boolean> {
    if (!summary.value || busyAction.value || backgroundOperationActive.value || !mapIds.length) return false;
    if (!await prepareResourceOperation()) return false;
    for (const mapId of mapIds) {
      if (!summary.value) return false;
      busyAction.value = "plan-deploy";
      errorMessage.value = "";
      deployResult.value = null;
      try {
        const result = await invokePlanDeploy(summary.value.revision, { importId, sourceMapId: mapId, targetSlot: mapId });
        if (result.value.blocked) {
          setGlobalError(`地图 #${mapId} 暂不能应用：${result.value.reasons.join("；")}`);
          return false;
        }
        deployPlan.value = result.value;
        publishOperationWarnings(result.warnings);
      } catch (error) {
        setGlobalError(commandErrorMessage(error));
        return false;
      } finally {
        busyAction.value = null;
      }
      if (!await applyDeployment()) return false;
    }
    return true;
  }

  function clearDeploymentPlan(): void {
    deployPlan.value = null;
    deployResult.value = null;
  }

  async function applyDeployment(): Promise<boolean> {
    if (
      !summary.value ||
      !deployPlan.value ||
      deployPlan.value.blocked ||
      busyAction.value ||
      backgroundOperationActive.value
    ) {
      return false;
    }
    busyAction.value = "apply-deploy";
    errorMessage.value = "";
    backgroundCancelPending.value = false;
    const started = invokeApplyDeploy(
      summary.value.revision,
      deployPlan.value.planId,
      applyBackgroundProgress
    );
    activeBackgroundOperationId.value = started.operationId;
    backgroundOperation.value = {
      operationId: started.operationId,
      state: "queued",
      phase: "submitting",
      completed: 0,
      total: 7,
      message: "正在提交部署",
      messageKey: "deployment.apply.progress.submitting",
      cancelable: true,
      outputPath: null,
      errorCode: null
    };
    try {
      const appliedPlan = deployPlan.value;
      const projectRoot = summary.value.rootPath;
      const result = await started.result;
      deployResult.value = result.value;
      publishOperationWarnings(result.warnings);
      if (appliedPlan.kind === "scenario-resources") {
        const scenarioTargets = new Map(
          (appliedPlan.scenarioTargets ?? []).map((target) => [target.importId, target])
        );
        const eventTargets = new Map(
          (appliedPlan.eventTargets ?? []).map((target) => [target.importId, target])
        );
        if (scenarioTargets.size > 0) {
          const next = { ...scenarioArtifactsById.value };
          for (const [importId, target] of scenarioTargets) {
            const artifact = next[importId];
            if (artifact) {
              next[importId] = {
                ...artifact,
                artifactPath: projectAssetsPath(projectRoot, target.scenarioPath)
              };
            }
          }
          scenarioArtifactsById.value = next;
          const active = importedScenarioArtifact.value;
          const activeTarget = active ? scenarioTargets.get(active.importId) : undefined;
          if (active && activeTarget) {
            importedScenarioArtifact.value = {
              ...active,
              artifactPath: projectAssetsPath(projectRoot, activeTarget.scenarioPath)
            };
          }
        }
        if (eventTargets.size > 0) {
          const next = { ...eventArtifactsById.value };
          for (const [importId, target] of eventTargets) {
            const artifact = next[importId];
            if (artifact) {
              next[importId] = {
                ...artifact,
                artifactPath: projectAssetsPath(projectRoot, target.documentPath)
              };
            }
          }
          eventArtifactsById.value = next;
          const active = importedEventArtifact.value;
          const activeTarget = active ? eventTargets.get(active.importId) : undefined;
          if (active && activeTarget) {
            importedEventArtifact.value = {
              ...active,
              artifactPath: projectAssetsPath(projectRoot, activeTarget.documentPath)
            };
          }
        }
      }
      await refreshSummary(result.revision);
      deployPlan.value = null;
      context.acknowledgedProjectMapState.value = result.value.mapResourceState ?? null;
      return true;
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
          total: 7,
          ...message,
          cancelable: false,
          outputPath: null,
          errorCode: null
        };
        activeBackgroundOperationId.value = null;
        backgroundCancelPending.value = false;
        setGlobalError(message);
      }
      return false;
    } finally {
      busyAction.value = null;
    }
  }


  function setMumuAcceptanceEnabled(enabled: boolean): void {
    if (backgroundOperationActive.value) return;
    mumuAcceptanceEnabled.value = enabled;
    if (!enabled) selectedMumuTargetId.value = null;
  }

  function selectMumuTarget(targetId: string | null): void {
    if (backgroundOperationActive.value) return;
    const target = mumuDevices.value.find(
      (device) => device.targetId === targetId && device.state !== "unavailable"
    );
    selectedMumuTargetId.value = target?.targetId ?? null;
  }

  async function scanModOrphanResources(): Promise<void> {
    const project = summary.value;
    if (!project || busyAction.value || backgroundOperationActive.value) return;
    if (!isTauriRuntime()) {
      setGlobalError(
        "浏览器预览不能扫描本机 Mod 文件，请在 Tauri 应用中执行。",
        "deployment.error.preview-orphan-scan"
      );
      return;
    }

    busyAction.value = "scan-mod-orphans";
    modOrphanRemoval.value = null;
    try {
      const result = await invokeScanModOrphanResources(project.revision);
      if (summary.value?.revision !== result.revision) return;
      modOrphanScan.value = result.value;
      publishOperationWarnings(result.warnings);
    } catch (error) {
      modOrphanScan.value = null;
      setGlobalError(commandErrorMessage(error));
    } finally {
      busyAction.value = null;
    }
  }

  async function removeModOrphanResources(relativePaths: readonly string[]): Promise<void> {
    const project = summary.value;
    const scan = modOrphanScan.value;
    if (
      !project ||
      !scan ||
      relativePaths.length === 0 ||
      busyAction.value ||
      backgroundOperationActive.value
    ) return;
    if (!isTauriRuntime()) {
      setGlobalError(
        "浏览器预览不能清理本机 Mod 文件，请在 Tauri 应用中执行。",
        "deployment.error.preview-orphan-remove"
      );
      return;
    }

    busyAction.value = "remove-mod-orphans";
    try {
      const result = await invokeRemoveModOrphanResources(project.revision, {
        scanId: scan.scanId,
        relativePaths: [...relativePaths]
      });
      if (summary.value?.revision !== result.revision) return;
      modOrphanRemoval.value = result.value;
      modOrphanScan.value = null;
      deployPlan.value = null;
      deployResult.value = null;
      publishOperationWarnings(result.warnings);
    } catch (error) {
      setGlobalError(commandErrorMessage(error));
    } finally {
      busyAction.value = null;
    }
  }

  async function refreshMumuDevices(): Promise<void> {
    const project = summary.value;
    if (!project || mumuDiscoveryPending.value || backgroundOperationActive.value) return;
    const session = context.projectSessionGeneration.value;
    const generation = ++mumuDiscoveryGeneration;
    const installationDirectory = mumuSettings.installDirectory || undefined;
    const isCurrent = () => context.projectSessionGeneration.value === session
      && summary.value?.rootPath === project.rootPath && generation === mumuDiscoveryGeneration;
    mumuDiscoveryAttempted.value = true;
    mumuDeviceError.value = "";
    if (!isTauriRuntime()) {
      mumuDevices.value = [];
      selectedMumuTargetId.value = null;
      setMumuDeviceError(
        "浏览器预览不能发现本机 MuMu 实例，请在 Tauri 应用中刷新。",
        "deployment.error.preview-mumu-discovery"
      );
      return;
    }

    mumuDiscoveryPending.value = true;
    try {
      const result = await invokeListMumuDevices(installationDirectory);
      if (!isCurrent()) return;
      mumuDevices.value = result.value.devices;
      if (
        selectedMumuTargetId.value &&
        !result.value.devices.some(
          (device) =>
            device.targetId === selectedMumuTargetId.value && device.state !== "unavailable"
        )
      ) {
        selectedMumuTargetId.value = null;
      }
      publishOperationWarnings(result.warnings);
    } catch (error) {
      if (!isCurrent()) return;
      setMumuDeviceError(commandErrorMessage(error));
    } finally {
      if (isCurrent()) mumuDiscoveryPending.value = false;
    }
  }

  async function prepareBuildResources(project: ProjectSummary): Promise<ProjectSummary | null> {
    const session = context.projectSessionGeneration.value;
    const isCurrent = () => session === context.projectSessionGeneration.value
      && !context.buildPreparationCanceled.value && summary.value?.rootPath === project.rootPath;
    const synchronize = writes.defer(async () => {
      if (!isCurrent()) return null;
      const current = summary.value!;
      
      if (current.dirty || writes.stagedCount.value || workspaceLeaveGuardRegistry.listAllBlocking().length) return { needsSave: true, project: current };
      if (current.pendingDeploymentImportIds.length && !await syncPendingResources(true)) {
        if (!resourceSyncFailure && !resourceSyncError.value) return { needsSave: true, project: summary.value! };
        throw resourceSyncFailure ?? new Error(resourceSyncError.value || "资源自动同步未完成，构建已停止，编辑内容已保留。");
      }
      if (!isCurrent()) return null;
      return { needsSave: false, project: summary.value! };
    }, null, { priority: "idle" });

    while (isCurrent()) {
      const saved = await context.saveCheckpoint({ background: true, requireComplete: true, allowIncompleteHistory: true });
      if (!isCurrent()) return null;
      if (!saved) {
        if (context.checkpointError.value) throw new Error(context.checkpointError.value);
        await waitForResourceWrite();
        continue;
      }
      const result = await synchronize();
      if (!isCurrent() || !result) return null;
      if (result.needsSave || writes.stagedCount.value || summary.value!.revision !== result.project.revision) {
        await waitForResourceWrite();
        continue;
      }
      if (result.project.pendingDeploymentImportIds.length) {
        throw new Error(`资源应用后仍有 ${result.project.pendingDeploymentImportIds.length} 个版本待部署，构建已停止。`);
      }
      return result.project;
    }
    return null;
  }

  async function buildRemakeDebugApk(): Promise<void> {
    let project = summary.value;
    if (!project || writes.interactionBusyAction.value || backgroundOperationActive.value || context.buildPreparationActive.value
      || context.projectExportActive.value) return;
    context.projectExportDialogOpen.value = false;
    const preparationId = `build-remake-apk-prepare-${crypto.randomUUID()}`;
    const installToMumu = mumuAcceptanceEnabled.value;
    const variant = remakeBuildVariant.value;
    const targetAbi = remakeBuildTargetAbi.value;
    const total = installToMumu ? 10 : 4;
    const failPreparation = (error: unknown): void => {
      const message = commandErrorMessage(error);
      backgroundOperation.value = { operationId: preparationId, state: 'failed', phase: 'preparing',
        completed: 0, total, ...message, cancelable: false, outputPath: null,
        errorCode: error && typeof error === 'object' && 'code' in error && typeof error.code === 'string' ? error.code : 'BUILD_PREPARATION_FAILED',
        errorDetails: buildErrorDetails(error) };
      buildDialogOpen.value = true;
      setGlobalError(message);
    };
    if (!isTauriRuntime()) {
      failPreparation(
        "浏览器预览不能启动 Gradle，请在 Tauri 应用中构建 APK。",
      );
      return;
    }

    const outputDirectory = buildEnvironment.outputDirectory
      || defaultBuildOutputDirectory(project.rootPath);

    const mumuTargetId = selectedMumuTargetId.value;
    const mumuInstallDirectory = mumuSettings.installDirectory || undefined;
    if (installToMumu && !mumuTargetId) {
      failPreparation(
        { code: 'MUMU_TARGET_REQUIRED', message: "启用 MuMu 安装验收后必须明确选择目标实例。" },
      );
      return;
    }

    context.buildPreparationActive.value = true;
    context.buildPreparationCanceled.value = false;
    buildAccepted.value = null;
    backgroundOperation.value = null;
    buildDialogOpen.value = true;
    errorMessage.value = '';
    const session = context.projectSessionGeneration.value;
    const isCurrent = () => session === context.projectSessionGeneration.value
      && summary.value?.rootPath === project.rootPath && !context.buildPreparationCanceled.value;
    try {
      const environment = await buildEnvironment.ensureReady(project.rootPath);
      const environmentRoot = environment.rootPath;
      const submit = writes.defer(async (): Promise<"accepted" | "prepare-again" | "canceled"> => {
        if (!isCurrent()) return "canceled";
        const current = summary.value!;
        if (current.dirty || current.pendingDeploymentImportIds.length
          || workspaceLeaveGuardRegistry.listAllBlocking().length) return "prepare-again";
        busyAction.value = "submit-build";
        const started = invokeBuildRemakeApk(current.revision,
          installToMumu
            ? { variant, targetAbi, installToMumu: true, mumuTargetId: mumuTargetId!, mumuInstallDirectory, environmentRoot, outputDirectory }
            : { variant, targetAbi, installToMumu: false, environmentRoot, outputDirectory },
          (progress) => {
            if (session !== context.projectSessionGeneration.value) return;
            applyBackgroundProgress(progress);
          });
        activeBackgroundOperationId.value = started.operationId;
        backgroundCancelPending.value = false;
        backgroundOperation.value = {
          operationId: started.operationId, state: "queued", phase: "submitting", completed: 0, total,
          message: installToMumu ? `正在提交 ${variant} / ${targetAbi} APK 构建与 MuMu 验收` : `正在提交 ${variant} / ${targetAbi} APK 构建`,
          messageKey: installToMumu ? "deployment.build.message.mumu-submitting" : "deployment.build.message.submitting",
          messageParams: { variant, targetAbi }, cancelable: true, outputPath: null, errorCode: null
        };
        try {
          const result = await started.accepted;
          if (session !== context.projectSessionGeneration.value) return "canceled";
          if (result.operationId !== started.operationId) throw new Error("构建回执与当前任务不匹配，原编辑内容已保留。");
          buildAccepted.value = result.value;
          publishOperationWarnings(result.warnings);
          if (context.buildPreparationCanceled.value) await cancelBackgroundOperation();
          return "accepted";
        } catch (error) {
          if (session !== context.projectSessionGeneration.value) return "canceled";
          if (activeBackgroundOperationId.value === started.operationId) {
            activeBackgroundOperationId.value = null;
            backgroundOperation.value = null;
            backgroundCancelPending.value = false;
          }
          if (resourceContention(error) || (error && typeof error === "object" && "code" in error
            && ["PENDING_DEPLOYMENT_REQUIRED", "MOD_RELEASE_BUSY"].includes(String(error.code)))) {
            return "prepare-again";
          }
          throw error;
        } finally {
          if (session === context.projectSessionGeneration.value) busyAction.value = null;
        }
      }, "canceled", { priority: "idle" });
      while (isCurrent()) {
        const preparedProject = await prepareBuildResources(project);
        if (!isCurrent() || !preparedProject) break;
        
        
        const result = await submit();
        if (result === "accepted") return;
        if (result === "canceled") break;
        await waitForResourceWrite();
      }
      if (session === context.projectSessionGeneration.value) buildDialogOpen.value = false;
    } catch (error) {
      if (session !== context.projectSessionGeneration.value) return;
      if (context.buildPreparationCanceled.value) buildDialogOpen.value = false;
      else failPreparation(error);
    } finally {
      if (session === context.projectSessionGeneration.value) context.buildPreparationActive.value = false;
    }
  }

  async function rebuildRemakeApkWithLatestResources(): Promise<void> {
    await buildRemakeDebugApk();
  }

  async function cancelBackgroundOperation(): Promise<void> {
    if (context.buildPreparationActive.value) {
      context.buildPreparationCanceled.value = true;
      
      if (!backgroundOperation.value?.cancelable) return;
    }
    const operationId = activeBackgroundOperationId.value;
    if (!operationId || backgroundCancelPending.value) return;
    if (!isTauriRuntime()) return;

    backgroundCancelPending.value = true;
    let accepted = false;
    try {
      const result = await invokeCancelOperation(summary.value?.revision ?? 0, operationId);
      accepted = result.value;
      if (!result.value && activeBackgroundOperationId.value === operationId) {
        
        
        return;
      }
    } catch (error) {
      setGlobalError(commandErrorMessage(error));
    } finally {
      if (!accepted && activeBackgroundOperationId.value === operationId) {
        backgroundCancelPending.value = false;
      }
    }
  }


  return {
    resourceSyncError,
    syncPendingResources,
    prepareMapImport,
    recoverMapImportTransaction,
    openMapResourceDialog,
    closeMapResourceDialog,
    importProjectArtifact,
    acceptMapEditorHandoff,
    exportProjectArtifact,
    exportManagedResource,
    prepareProjectMapReplacement,
    applyProjectMapReplacement,
    manageProjectMap,
    exportImportedMapResources,
    exportCurrentProjectMapResources,
    exportCurrentGameProject,
    planDeployment,
    planProjectResourcesDeployment,
    planScenarioResourcesDeployment,
    applyProjectMapEdits,
    clearDeploymentPlan,
    applyDeployment,
    setMumuAcceptanceEnabled,
    selectMumuTarget,
    scanModOrphanResources,
    removeModOrphanResources,
    refreshMumuDevices,
    buildRemakeDebugApk,
    rebuildRemakeApkWithLatestResources,
    cancelBackgroundOperation,
  };
}

export type WorkspaceDeploymentActions = ReturnType<typeof createWorkspaceDeploymentActions>;
