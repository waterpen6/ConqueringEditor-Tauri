import { isTauriRuntime, executeEditorCommand, queryScenarioTaxTable as invokeQueryScenarioTaxTable } from "../../services/tauri-client";
import type { ViewportArea } from "../../services/viewport-patch";
import { commandErrorMessage } from "../../i18n/command-error";
import { validateMapPresentationDraft } from "../../features/map-presentation/model";
import type { AreaPropertyPatch, CanonicalDiplomacyRules, CanonicalScenarioMaintenanceRules, CanonicalScenarioTaxRules, CanonicalMapAnnotation, CanonicalMapPresentation, CanonicalBattleDialogue, CanonicalScenarioCountry, EditorCommand, MapPresentationAssetTarget, RasterCellRun, MapEconomyBatchOperation, ScenarioTaxBatchOperation, ScenarioTaxBatchSelector, ScenarioTaxTablePage, ScenarioTaxTableQuery, ScenarioAreaBatchOperation, ScenarioAreaObjectState, StringTableValuePatch } from "../../types/contracts";
import { MAX_NATIVE_AREA_COUNT, MAX_NATIVE_AREA_ID } from "../../types/contracts";
import { resolveMapCapability, cloneScenarioTaxRules, scenarioTaxRulesEqual } from "./shared";
import type { WorkspaceCore } from "./core";
import type { TopologyEditorCommand } from "./shared";
import { appLogger } from "../../services/app-logger";
import { scenarioCreationReady, scenarioLifecycleTargetReady } from '../../features/scenario-lifecycle';

export function createWorkspaceMapScenarioActions(context: WorkspaceCore) {
  const { activeImportedMapId, applyChangeSet, battleEntryCandidateArtifactsById, busyAction, deployPlan, errorMessage, importedArtifact, importedProjectArtifacts, importedScenarioArtifact, importedScenarioArtifacts, projectArtifactsById, publishOperationWarnings, scenarioArtifactsById, scenarioCapabilitySupported, scenarioCreateCapability, scenarioEditSupported, scenarioRuntimeIdentity, selectedImportedMap, selectedMapArea, setAreaEditError, setCountryEditError, setDialogueEditError, setDiplomacyEditError, setGlobalError, setMapPresentationEditError, setMapWrapXEditError, setRasterEditError, setScenarioEditError, setScenarioRuleError, setScenarioRuleErrorFor, setStringTablesEditError, setTopologyEditError, stringTablesEditSupported, summary, viewportPointer } = context;

  function selectImportedMap(mapId: number): void {
    if (!importedArtifact.value?.maps.some((map) => map.mapId === mapId)) return;
    activeImportedMapId.value = mapId;
    selectedMapArea.value = null;
    setAreaEditError("");
    setTopologyEditError("");
    setRasterEditError("");
    setMapWrapXEditError("");
    setMapPresentationEditError("");
    viewportPointer.value = null;
  }

  function selectMapArea(area: ViewportArea | null): void {
    selectedMapArea.value = area;
    setAreaEditError("");
    setRasterEditError("");
  }

  async function updateSelectedArea(patch: AreaPropertyPatch, target?: { importId: string; mapId: number; areaId: number }): Promise<boolean> {
    const project = summary.value;
    const imported = target ? projectArtifactsById.value[target.importId] : importedArtifact.value;
    const map = target ? imported?.maps.find(item => item.mapId === target.mapId) : selectedImportedMap.value;
    const area = target ? { id: target.areaId } : selectedMapArea.value;
    if (!project || !imported || !map || !area || busyAction.value) return false;
    const capability = resolveMapCapability(imported, map, "area-property-edit");
    if (!capability || capability.status !== "supported") {
      setAreaEditError(
        capability?.message ?? "当前地图不支持地块属性写回。",
        "map.error.area.unsupported"
      );
      return false;
    }
    if (!isTauriRuntime()) {
      setAreaEditError(
        "浏览器预览不能保存地图，请在桌面端编辑。",
        "map.error.area.preview"
      );
      return false;
    }

    busyAction.value = "update-area";
    errorMessage.value = "";
    setAreaEditError("");
    try {
      const result = await executeEditorCommand(project.revision, {
        type: "updateArea",
        importId: imported.importId,
        mapId: map.mapId,
        areaId: area.id,
        patch
      });
      applyChangeSet(result.value);
      deployPlan.value = null;
      publishOperationWarnings(result.warnings);
      return true;
    } catch (error) {
      const message = commandErrorMessage(error);
      setAreaEditError(message);
      setGlobalError(message);
      return false;
    } finally {
      busyAction.value = null;
    }
  }

  async function executeTopologyEdit(
    leftAreaId: number,
    rightAreaId: number,
    capabilityId: "topology-block-edit" | "topology-physical-edit",
    unsupportedMessage: string,
    unsupportedMessageKey: string,
    busyActionId: string,
    createCommand: (importId: string, mapId: number) => TopologyEditorCommand,
    target?: { importId: string; mapId: number }
  ): Promise<boolean> {
    const project = summary.value;
    const imported = target ? projectArtifactsById.value[target.importId] : importedArtifact.value;
    const map = target ? imported?.maps.find(map => map.mapId === target.mapId) : selectedImportedMap.value;
    if (!project || !imported || !map || busyAction.value) return false;
    if (leftAreaId === rightAreaId) {
      setTopologyEditError("请选择两个不同地块。", "map.error.topology.same-area");
      return false;
    }
    const capability = resolveMapCapability(imported, map, capabilityId);
    if (!capability || capability.status !== "supported") {
      setTopologyEditError(
        capability?.message ?? unsupportedMessage,
        unsupportedMessageKey
      );
      return false;
    }
    if (!isTauriRuntime()) {
      setTopologyEditError(
        "浏览器预览不能保存地图，请在桌面端编辑。",
        "map.error.topology.preview"
      );
      return false;
    }

    busyAction.value = busyActionId;
    errorMessage.value = "";
    setTopologyEditError("");
    try {
      const result = await executeEditorCommand(
        project.revision,
        createCommand(imported.importId, map.mapId)
      );
      applyChangeSet(result.value);
      deployPlan.value = null;
      publishOperationWarnings(result.warnings);
      return true;
    } catch (error) {
      const message = commandErrorMessage(error);
      setTopologyEditError(message);
      setGlobalError(message);
      return false;
    } finally {
      busyAction.value = null;
    }
  }

  function setAreaLink(importId: string, mapId: number, fromAreaId: number, toAreaId: number,
    mode: import("../../types/contracts").AreaPassageMode | null): Promise<boolean> {
    return executeTopologyEdit(fromAreaId, toAreaId, "topology-physical-edit",
      "当前地图不支持地块链接编辑。", "map.error.topology.physical-unsupported", "set-area-link",
      () => ({ type: "setAreaLink", importId, mapId, fromAreaId, toAreaId, mode }),
      { importId, mapId });
  }

  function setAreaPassage(importId: string, mapId: number, fromAreaId: number, toAreaId: number,
    mode: import("../../types/contracts").AreaPassageMode): Promise<boolean> {
    return executeTopologyEdit(fromAreaId, toAreaId, "topology-block-edit",
      "当前地图不支持通行编辑。", "map.error.topology.unsupported", "set-area-passage",
      () => ({ type: "setAreaPassage", importId, mapId, fromAreaId, toAreaId, mode }),
      { importId, mapId });
  }

  function setAreaEdgeBlocked(
    leftAreaId: number,
    rightAreaId: number,
    blocked: boolean,
    target?: { importId: string; mapId: number }
  ): Promise<boolean> {
    return executeTopologyEdit(
      leftAreaId,
      rightAreaId,
      "topology-block-edit",
      "当前导入工程不支持邻接通行编辑。",
      "map.error.topology.unsupported",
      "set-area-edge-blocked",
      (importId, mapId) => ({
        type: "setAreaEdgeBlocked",
        importId,
        mapId,
        leftAreaId,
        rightAreaId,
        blocked
      }),
      target
    );
  }

  function setAreaPhysicalEdge(
    leftAreaId: number,
    rightAreaId: number,
    connected: boolean,
    target?: { importId: string; mapId: number }
  ): Promise<boolean> {
    return executeTopologyEdit(
      leftAreaId,
      rightAreaId,
      "topology-physical-edit",
      "当前导入工程不支持物理邻接编辑。",
      "map.error.topology.physical-unsupported",
      "set-area-physical-edge",
      (importId, mapId) => ({
        type: "setAreaPhysicalEdge",
        importId,
        mapId,
        leftAreaId,
        rightAreaId,
        connected
      }),
      target
    );
  }

  async function reassignAreaCells(
    targetAreaId: number,
    runs: RasterCellRun[],
    target?: { importId: string; mapId: number }
  ): Promise<boolean> {
    const project = summary.value;
    const imported = target ? projectArtifactsById.value[target.importId] : importedArtifact.value;
    const map = target ? imported?.maps.find(item => item.mapId === target.mapId) : selectedImportedMap.value;
    if (!project || !imported || !map || busyAction.value) return false;
    if (!Number.isInteger(targetAreaId) || targetAreaId < 0 || targetAreaId >= map.areaCount) {
      setRasterEditError(
        "目标地块不存在或已经失效。",
        "map.error.raster.target-invalid"
      );
      return false;
    }
    if (runs.length === 0) {
      setRasterEditError(
        "笔划没有覆盖可编辑的地图单元。",
        "map.error.raster.empty-stroke"
      );
      return false;
    }
    const capability = resolveMapCapability(imported, map, "raster-cell-edit");
    if (!capability || capability.status !== "supported") {
      setRasterEditError(
        capability?.message ?? "当前导入工程不支持栅格归属编辑。",
        "map.error.raster.unsupported"
      );
      return false;
    }
    if (!isTauriRuntime()) {
      setRasterEditError(
        "浏览器预览不能保存地图，请在桌面端编辑。",
        "map.error.raster.preview"
      );
      return false;
    }

    busyAction.value = "reassign-area-cells";
    errorMessage.value = "";
    setRasterEditError("");
    try {
      const result = await executeEditorCommand(project.revision, {
        type: "reassignAreaCells",
        importId: imported.importId,
        mapId: map.mapId,
        targetAreaId,
        runs
      });
      applyChangeSet(result.value);
      deployPlan.value = null;
      publishOperationWarnings(result.warnings);
      return true;
    } catch (error) {
      const message = commandErrorMessage(error);
      setRasterEditError(message);
      setGlobalError(message);
      return false;
    } finally {
      busyAction.value = null;
    }
  }

  async function setMapWrapX(wrapX: boolean, target?: { importId: string; mapId: number }): Promise<boolean> {
    const project = summary.value;
    const artifact = target ? projectArtifactsById.value[target.importId] : importedArtifact.value;
    const map = target ? artifact?.maps.find(item => item.mapId === target.mapId) : selectedImportedMap.value;
    if (!project || !artifact || !map || busyAction.value) return false;
    if (typeof map.wrapX !== "boolean") {
      setMapWrapXEditError(
        "当前来源协议没有声明地图横向循环，禁止把未知值解释为关闭或开启。",
        "map.tool.rules.error.unknown"
      );
      return false;
    }
    if (map.wrapX === wrapX) return true;

    const capability = resolveMapCapability(artifact, map, "map-wrap-x");
    if (!capability || capability.status !== "supported") {
      setMapWrapXEditError(
        capability?.message ?? "当前地图工程不支持横向循环写回。",
        "map.tool.rules.error.unsupported"
      );
      return false;
    }
    if (!isTauriRuntime()) {
      setMapWrapXEditError(
        "浏览器预览不能写入地图规则，请在 Tauri 应用中编辑。",
        "map.tool.rules.error.preview"
      );
      return false;
    }

    busyAction.value = "set-map-wrap-x";
    errorMessage.value = "";
    setMapWrapXEditError("");
    try {
      const result = await executeEditorCommand(project.revision, {
        type: "setMapWrapX",
        importId: artifact.importId,
        mapId: map.mapId,
        wrapX
      });
      applyChangeSet(result.value);
      deployPlan.value = null;
      publishOperationWarnings(result.warnings);
      return true;
    } catch (error) {
      const message = commandErrorMessage(error);
      setMapWrapXEditError(message);
      setGlobalError(message);
      return false;
    } finally {
      busyAction.value = null;
    }
  }

  async function resizeMap(importId: string, mapId: number, width: number, height: number): Promise<boolean> {
    const project = summary.value;
    const artifact = projectArtifactsById.value[importId];
    const map = artifact?.maps.find((candidate) => candidate.mapId === mapId);
    if (!project || !artifact || !map || busyAction.value) return false;
    const capability = resolveMapCapability(artifact, map, "map-resize-edit");
    if (capability?.status !== "supported") {
      setGlobalError(capability?.message ?? "当前地图不支持实际尺寸重生成。");
      return false;
    }
    if (!isTauriRuntime()) {
      setGlobalError("浏览器预览不能重新生成地图尺寸，请在桌面端编辑。");
      return false;
    }
    if (![width, height].every((value) => Number.isSafeInteger(value) && value > 0)
      || width % map.gridSize || height % map.gridSize
      || width > 0x7fffffff || height > 0x7fffffff
      || BigInt(width / map.gridSize) * BigInt(height / map.gridSize) * 2n + 8n > 0x7fffffffn) {
      setGlobalError("目标宽高必须对齐地图网格，且尺寸与网格文件大小均处于运行端整数范围内。");
      return false;
    }
    busyAction.value = "resize-map";
    setGlobalError("");
    try {
      const result = await executeEditorCommand(project.revision, { type: "resizeMap", importId, mapId, width, height });
      applyChangeSet(result.value);
      selectedMapArea.value = null;
      viewportPointer.value = null;
      deployPlan.value = null;
      publishOperationWarnings(result.warnings);
      return true;
    } catch (error) {
      setGlobalError(commandErrorMessage(error));
      return false;
    } finally {
      busyAction.value = null;
    }
  }

  async function replaceMapPresentation(
    importId: string,
    mapId: number,
    presentation: CanonicalMapPresentation
  ): Promise<boolean> {
    const project = summary.value;
    const artifact = projectArtifactsById.value[importId]
      ?? (importedArtifact.value?.importId === importId ? importedArtifact.value : null);
    const map = artifact?.maps.find((candidate) => candidate.mapId === mapId);
    if (!project || !artifact || !map?.presentation || busyAction.value) return false;

    const capability = resolveMapCapability(artifact, map, "map-presentation-edit");
    if (!capability || capability.status !== "supported") {
      setMapPresentationEditError(
        capability?.message ?? "当前地图工程不支持表现层写回。",
        "map-visuals.error.unsupported"
      );
      return false;
    }
    const issues = validateMapPresentationDraft(presentation);
    const firstIssue = issues[0];
    if (firstIssue) {
      setMapPresentationEditError(
        `地图表现层草稿包含 ${issues.length} 个无效字段。`,
        firstIssue.messageKey,
        firstIssue.messageParams
      );
      return false;
    }
    if (!isTauriRuntime()) {
      setMapPresentationEditError(
        "浏览器预览不能写入地图表现层，请在 Tauri 应用中编辑。",
        "map-visuals.error.preview"
      );
      return false;
    }

    busyAction.value = "replace-map-presentation";
    errorMessage.value = "";
    setMapPresentationEditError("");
    try {
      const result = await executeEditorCommand(project.revision, {
        type: "replaceMapPresentation",
        importId,
        mapId,
        presentation
      });
      applyChangeSet(result.value);
      deployPlan.value = null;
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

  async function replaceMapAnnotations(
    importId: string,
    mapId: number,
    annotations: CanonicalMapAnnotation[]
  ): Promise<boolean> {
    const project = summary.value;
    const artifact = projectArtifactsById.value[importId]
      ?? (importedArtifact.value?.importId === importId ? importedArtifact.value : null);
    const map = artifact?.maps.find((candidate) => candidate.mapId === mapId);
    if (!project || !artifact || !map || busyAction.value) return false;

    const capability = resolveMapCapability(artifact, map, "map-annotation-edit");
    if (!capability || capability.status !== "supported") {
      setGlobalError(capability?.message ?? "当前地图工程不支持基础标注写回。");
      return false;
    }
    if (!isTauriRuntime()) {
      setGlobalError("浏览器预览不能写入地图标注，请在 Tauri 应用中编辑。");
      return false;
    }

    busyAction.value = "replace-map-annotations";
    errorMessage.value = "";
    try {
      const result = await executeEditorCommand(project.revision, {
        type: "replaceMapAnnotations",
        importId,
        mapId,
        annotations: annotations.map((annotation) => ({
          ...annotation,
          position: { ...annotation.position }
        }))
      });
      applyChangeSet(result.value);
      deployPlan.value = null;
      publishOperationWarnings(result.warnings);
      return true;
    } catch (error) {
      setGlobalError(commandErrorMessage(error));
      return false;
    } finally {
      busyAction.value = null;
    }
  }

  async function putMapAnnotationAsset(
    importId: string,
    mapId: number,
    sourcePath: string
  ): Promise<boolean> {
    const project = summary.value;
    const artifact = projectArtifactsById.value[importId]
      ?? (importedArtifact.value?.importId === importId ? importedArtifact.value : null);
    const map = artifact?.maps.find((candidate) => candidate.mapId === mapId);
    const normalizedSourcePath = sourcePath.trim();
    if (!project || !artifact || !map || !normalizedSourcePath || busyAction.value) return false;
    const capability = resolveMapCapability(artifact, map, "map-annotation-edit");
    if (!capability || capability.status !== "supported") {
      setGlobalError(capability?.message ?? "当前地图工程不支持图标素材写回。");
      return false;
    }
    if (!isTauriRuntime()) {
      setGlobalError("浏览器预览不能导入地图图标，请在 Tauri 应用中编辑。");
      return false;
    }

    busyAction.value = "put-map-annotation-asset";
    errorMessage.value = "";
    try {
      const result = await executeEditorCommand(project.revision, {
        type: "putMapAnnotationAsset",
        importId,
        mapId,
        sourcePath: normalizedSourcePath
      });
      applyChangeSet(result.value);
      deployPlan.value = null;
      publishOperationWarnings(result.warnings);
      return true;
    } catch (error) {
      setGlobalError(commandErrorMessage(error));
      return false;
    } finally {
      busyAction.value = null;
    }
  }

  async function replaceMapPresentationAsset(
    importId: string,
    mapId: number,
    target: MapPresentationAssetTarget,
    sourcePath: string
  ): Promise<boolean> {
    const project = summary.value;
    const artifact = projectArtifactsById.value[importId]
      ?? (importedArtifact.value?.importId === importId ? importedArtifact.value : null);
    const map = artifact?.maps.find((candidate) => candidate.mapId === mapId);
    if (!project || !artifact || !map?.presentation || !sourcePath || busyAction.value) return false;

    const capability = resolveMapCapability(artifact, map, "map-presentation-edit");
    if (!capability || capability.status !== "supported") {
      setMapPresentationEditError(
        capability?.message ?? "当前地图工程不支持表现层资产替换。",
        "map-visuals.error.unsupported"
      );
      return false;
    }
    if (!isTauriRuntime()) {
      setMapPresentationEditError(
        "浏览器预览不能写入地图表现层资产，请在 Tauri 应用中编辑。",
        "map-visuals.error.preview"
      );
      return false;
    }

    busyAction.value = "replace-map-presentation-asset";
    errorMessage.value = "";
    setMapPresentationEditError("");
    try {
      const result = await executeEditorCommand(project.revision, {
        type: "replaceMapPresentationAsset",
        importId,
        mapId,
        target,
        sourcePath
      });
      applyChangeSet(result.value);
      deployPlan.value = null;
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

  async function replaceScenarioAreaObjects(
    areaId: number,
    state: ScenarioAreaObjectState,
    targetImportId?: string
  ): Promise<boolean> {
    const project = summary.value;
    const imported = targetImportId
      ? scenarioArtifactsById.value[targetImportId]
        ?? importedScenarioArtifacts.value.find((artifact) => artifact.importId === targetImportId)
      : importedScenarioArtifact.value;
    const scenario = imported?.scenario;
    if (!project || !imported || !scenario || busyAction.value) return false;
    if (!scenarioCapabilitySupported(imported, "scenario-object-edit")) {
      setScenarioEditError(
        "当前剧本不支持对象编辑。",
        `${scenario.mode === "conquest" ? "conquest" : "campaign"}.scenario.error.unsupported`
      );
      return false;
    }
    if (!Object.prototype.hasOwnProperty.call(scenario.areas, String(areaId))) {
      setScenarioEditError(
        "目标场景地块不存在或已经失效。",
        `${scenario.mode === "conquest" ? "conquest" : "campaign"}.scenario.error.area-missing`
      );
      return false;
    }
    if (!isTauriRuntime()) {
      setScenarioEditError(
        "浏览器预览不能保存剧本，请在桌面端编辑。",
        `${scenario.mode === "conquest" ? "conquest" : "campaign"}.scenario.error.preview`
      );
      return false;
    }

    busyAction.value = "replace-scenario-area-objects";
    errorMessage.value = "";
    setScenarioEditError("");
    try {
      const result = await executeEditorCommand(project.revision, {
        type: "replaceScenarioAreaObjects",
        importId: imported.importId,
        scenarioId: scenario.id,
        areaId,
        state
      });
      applyChangeSet(result.value);
      deployPlan.value = null;
      publishOperationWarnings(result.warnings);
      return true;
    } catch (error) {
      const message = commandErrorMessage(error);
      setScenarioEditError(message);
      setGlobalError(message);
      return false;
    } finally {
      busyAction.value = null;
    }
  }

  async function applyScenarioAreaBatch(
    operation: ScenarioAreaBatchOperation,
    targetImportId?: string
  ): Promise<boolean> {
    const project = summary.value;
    const imported = targetImportId
      ? scenarioArtifactsById.value[targetImportId]
        ?? importedScenarioArtifacts.value.find((artifact) => artifact.importId === targetImportId)
      : importedScenarioArtifact.value;
    const scenario = imported?.scenario;
    if (!project || !imported || !scenario) {
      setScenarioEditError("目标剧本尚未载入或已被移除，修改已保留，未写入其他剧本。");
      return false;
    }
    if (busyAction.value) {
      setScenarioEditError("工作区仍有正在完成的操作，修改已保留等待后台保存。");
      return false;
    }
    const requiredCapability = operation.type === "setEnabled"
      ? "scenario-area-enable-edit"
      : operation.type === "clearOwnership"
        ? "scenario-area-country-edit"
        : "scenario-object-edit";
    if (!scenarioCapabilitySupported(imported, requiredCapability)) {
      setScenarioEditError("当前剧本不支持这项全图地块操作。");
      return false;
    }
    if (operation.type === "setEnabled" && operation.areaIds !== undefined) {
      const state = imported.scenarioAreaEnableState;
      if (!state || operation.areaIds.length === 0 || operation.areaIds.length > MAX_NATIVE_AREA_COUNT
        || operation.areaIds.some(id => !Number.isSafeInteger(id) || id < 0
          || id >= state.areaCount || id >= state.enabledAreas.length)) {
        setScenarioEditError("批量开放或关闭的目标地块不在受控地块启用表的有效范围内。");
        return false;
      }
    }
    if (
      operation.type === "clearOwnership"
      && Object.values(scenario.areas).some((area) => area.armies.length > 0)
    ) {
      setScenarioEditError("仍有驻军的场景不能清空地块归属；请先执行全图移除部队。");
      return false;
    }
    if (operation.type === "moveArmy" || operation.type === "moveArmies") {
      const source = scenario.areas[String(operation.sourceAreaId)];
      const target = scenario.areas[String(operation.targetAreaId)];
      if (
        !source
        || !target
        || operation.sourceAreaId === operation.targetAreaId
        || (operation.type === "moveArmy"
          ? !Number.isSafeInteger(operation.sourceArmyIndex) || operation.sourceArmyIndex < 0 || operation.sourceArmyIndex >= source.armies.length
          : !operation.sourceArmyInstanceIds.length
            || new Set(operation.sourceArmyInstanceIds).size !== operation.sourceArmyInstanceIds.length
            || operation.sourceArmyInstanceIds.some(id => !source.armies.some(army => army.instanceId === id)))
        || !source.countryId
        || !target.countryId
      ) {
        setScenarioEditError("兵模移动的源地块、目标地块或国家归属已经失效。");
        return false;
      }
    }
    if (!isTauriRuntime()) {
      setScenarioEditError("浏览器预览不能执行全图地块操作，请在桌面端编辑。");
      return false;
    }

    busyAction.value = operation.type === "placeArmies" ? "place-scenario-armies" : "apply-scenario-area-batch";
    errorMessage.value = "";
    setScenarioEditError("");
    try {
      const result = await executeEditorCommand(project.revision, {
        type: "applyScenarioAreaBatch",
        importId: imported.importId,
        scenarioId: scenario.id,
        operation
      });
      appLogger.info("scenario-area-batch", "批量地块操作完成", {
        operationId: result.operationId, importId: imported.importId, type: operation.type,
        warnings: result.warnings
      });
      applyChangeSet(result.value);
      deployPlan.value = null;
      publishOperationWarnings(result.warnings);
      return true;
    } catch (error) {
      const message = commandErrorMessage(error);
      setScenarioEditError(message);
      setGlobalError(message);
      appLogger.error("scenario-area-batch", "批量地块操作失败", error, {
        importId: imported.importId, type: operation.type
      });
      return false;
    } finally {
      busyAction.value = null;
    }
  }

  async function setScenarioAreaCountry(
    areaId: number,
    countryId: string,
    targetImportId?: string
  ): Promise<boolean> {
    const project = summary.value;
    const imported = targetImportId
      ? scenarioArtifactsById.value[targetImportId]
        ?? importedScenarioArtifacts.value.find((artifact) => artifact.importId === targetImportId)
      : importedScenarioArtifact.value;
    const scenario = imported?.scenario;
    if (!project || !imported || !scenario || busyAction.value) return false;
    const namespace = `${scenario.mode === "conquest" ? "conquest" : "campaign"}.scenario`;
    if (!scenarioCapabilitySupported(imported, "scenario-area-country-edit")) {
      setScenarioEditError(
        "当前剧本不支持修改地块所属国家。",
        `${namespace}.error.country-unsupported`
      );
      return false;
    }
    if (!Object.prototype.hasOwnProperty.call(scenario.areas, String(areaId))) {
      setScenarioEditError(
        "目标场景地块不存在或已经失效。",
        `${namespace}.error.area-missing`
      );
      return false;
    }
    if (countryId && !scenario.countries.some((country) => country.id === countryId)) {
      setScenarioEditError(
        "目标国家不存在或已经失效。",
        `${namespace}.error.country-missing`
      );
      return false;
    }
    if (!isTauriRuntime()) {
      setScenarioEditError(
        "浏览器预览不能保存剧本，请在桌面端编辑。",
        `${namespace}.error.preview`
      );
      return false;
    }

    busyAction.value = "set-scenario-area-country";
    errorMessage.value = "";
    setScenarioEditError("");
    try {
      const result = await executeEditorCommand(project.revision, {
        type: "setScenarioAreaCountry",
        importId: imported.importId,
        scenarioId: scenario.id,
        areaId,
        countryId
      });
      applyChangeSet(result.value);
      deployPlan.value = null;
      publishOperationWarnings(result.warnings);
      return true;
    } catch (error) {
      const message = commandErrorMessage(error);
      setScenarioEditError(message);
      setGlobalError(message);
      return false;
    } finally {
      busyAction.value = null;
    }
  }

  async function setScenarioAreaEnabled(
    areaId: number,
    enabled: boolean,
    targetImportId?: string
  ): Promise<boolean> {
    const project = summary.value;
    const imported = targetImportId
      ? scenarioArtifactsById.value[targetImportId]
        ?? importedScenarioArtifacts.value.find((artifact) => artifact.importId === targetImportId)
      : importedScenarioArtifact.value;
    const scenario = imported?.scenario;
    const state = imported?.scenarioAreaEnableState;
    if (!project || !imported || !scenario || busyAction.value) return false;
    if (!scenarioCapabilitySupported(imported, "scenario-area-enable-edit")) {
      setScenarioEditError("当前剧本不支持修改地块开放状态。");
      return false;
    }
    if (
      !state
      || !Number.isInteger(areaId)
      || areaId < 0
      || areaId >= state.areaCount
      || areaId >= state.enabledAreas.length
    ) {
      setScenarioEditError("目标地块不在受控地块启用表的有效范围内。");
      return false;
    }
    if (!isTauriRuntime()) {
      setScenarioEditError("浏览器预览不能写入地块启用表，请在 Tauri 应用中编辑。");
      return false;
    }

    busyAction.value = "set-scenario-area-enabled";
    errorMessage.value = "";
    setScenarioEditError("");
    try {
      const result = await executeEditorCommand(project.revision, {
        type: "setScenarioAreaEnabled",
        importId: imported.importId,
        scenarioId: scenario.id,
        areaId,
        enabled
      });
      applyChangeSet(result.value);
      deployPlan.value = null;
      publishOperationWarnings(result.warnings);
      return true;
    } catch (error) {
      const message = commandErrorMessage(error);
      setScenarioEditError(message);
      setGlobalError(message);
      return false;
    } finally {
      busyAction.value = null;
    }
  }

  async function paintScenarioAreas(
    areaIds: readonly number[],
    countryId: string,
    targetImportId?: string
  ): Promise<boolean> {
    const project = summary.value;
    const imported = targetImportId
      ? scenarioArtifactsById.value[targetImportId]
        ?? importedScenarioArtifacts.value.find((artifact) => artifact.importId === targetImportId)
      : importedScenarioArtifact.value;
    const scenario = imported?.scenario;
    const state = imported?.scenarioAreaEnableState;
    if (!project || !imported || !scenario || busyAction.value) return false;
    if (!scenarioCapabilitySupported(imported, "scenario-area-brush-edit")) {
      setScenarioEditError("当前剧本不支持连续快速填色。");
      return false;
    }
    const specialTarget = countryId === "__neutral__" || countryId === "__closed__";
    if (!specialTarget && !scenario.countries.some((country) => country.id === countryId)) {
      setScenarioEditError("快速填色的目标国家不存在或已经失效。");
      return false;
    }
    const normalized = [...new Set(areaIds)]
      .filter((areaId) => Number.isSafeInteger(areaId) && areaId >= 0)
      .sort((left, right) => left - right);
    if (
      normalized.length === 0
      || normalized.length > MAX_NATIVE_AREA_COUNT
      || !state
      || normalized.some((areaId) => areaId >= state.areaCount || areaId >= state.enabledAreas.length)
    ) {
      setScenarioEditError(
        `快速填色笔划没有包含有效地块，或超过 ${MAX_NATIVE_AREA_COUNT} 个地块上限。`
      );
      return false;
    }
    if (!isTauriRuntime()) {
      setScenarioEditError("浏览器预览不能写入场景快速填色，请在 Tauri 应用中编辑。");
      return false;
    }

    busyAction.value = "paint-scenario-areas";
    errorMessage.value = "";
    setScenarioEditError("");
    try {
      const result = await executeEditorCommand(project.revision, {
        type: "paintScenarioAreas",
        importId: imported.importId,
        scenarioId: scenario.id,
        areaIds: normalized,
        countryId
      });
      applyChangeSet(result.value);
      deployPlan.value = null;
      publishOperationWarnings(result.warnings);
      return true;
    } catch (error) {
      const message = commandErrorMessage(error);
      setScenarioEditError(message);
      setGlobalError(message);
      return false;
    } finally {
      busyAction.value = null;
    }
  }

  async function replaceScenarioDialogues(
    dialogues: readonly CanonicalBattleDialogue[],
    targetImportId?: string
  ): Promise<boolean> {
    const project = summary.value;
    const imported = targetImportId
      ? scenarioArtifactsById.value[targetImportId]
        ?? importedScenarioArtifacts.value.find((artifact) => artifact.importId === targetImportId)
      : importedScenarioArtifact.value;
    const scenario = imported?.scenario;
    if (!project || !imported || !scenario || busyAction.value) return false;
    if (!scenarioCapabilitySupported(imported, "scenario-dialogue-edit")) {
      setDialogueEditError(
        "当前剧本不支持对话编辑。",
        "campaign.dialogues.error.unsupported"
      );
      return false;
    }
    if (!isTauriRuntime()) {
      setDialogueEditError(
        "浏览器预览不能保存剧本对话，请在桌面端编辑。",
        "campaign.dialogues.error.preview"
      );
      return false;
    }

    busyAction.value = "replace-scenario-dialogues";
    errorMessage.value = "";
    setDialogueEditError("");
    try {
      const result = await executeEditorCommand(project.revision, {
        type: "replaceScenarioDialogues",
        importId: imported.importId,
        scenarioId: scenario.id,
        dialogues: dialogues.map((dialogue) => ({ ...dialogue }))
      });
      applyChangeSet(result.value);
      deployPlan.value = null;
      publishOperationWarnings(result.warnings);
      return true;
    } catch (error) {
      const message = commandErrorMessage(error);
      setDialogueEditError(message);
      setGlobalError(message);
      return false;
    } finally {
      busyAction.value = null;
    }
  }

  async function replaceScenarioDialoguesAndLocalizations(
    dialogues: readonly CanonicalBattleDialogue[],
    localizationUpdates: readonly StringTableValuePatch[],
    targetImportId?: string
  ): Promise<boolean> {
    const project = summary.value;
    const imported = targetImportId
      ? scenarioArtifactsById.value[targetImportId]
        ?? importedScenarioArtifacts.value.find((artifact) => artifact.importId === targetImportId)
      : importedScenarioArtifact.value;
    const scenario = imported?.scenario;
    if (!project || !imported || !scenario || busyAction.value) return false;
    if (!scenarioCapabilitySupported(imported, "scenario-dialogue-edit")) {
      setDialogueEditError(
        "当前剧本不支持对话编辑。",
        "campaign.dialogues.error.unsupported"
      );
      return false;
    }
    if (!stringTablesEditSupported.value) {
      setStringTablesEditError(
        "当前工程没有可编辑的字符串表。",
        "string-tables.error.unsupported"
      );
      return false;
    }
    if (localizationUpdates.length < 1 || localizationUpdates.length > 256) {
      setStringTablesEditError(
        "单次字符串表更新必须包含 1 到 256 项。",
        "string-tables.error.invalid-batch"
      );
      return false;
    }
    if (!isTauriRuntime()) {
      setDialogueEditError(
        "浏览器预览不能保存剧本对话和字符串表，请在桌面端编辑。",
        "campaign.dialogues.error.preview"
      );
      return false;
    }

    busyAction.value = "replace-scenario-dialogues-and-localizations";
    errorMessage.value = "";
    setDialogueEditError("");
    setStringTablesEditError("");
    try {
      const result = await executeEditorCommand(project.revision, {
        type: "replaceScenarioDialoguesAndLocalizations",
        importId: imported.importId,
        scenarioId: scenario.id,
        dialogues: dialogues.map((dialogue) => ({ ...dialogue })),
        localizationUpdates: localizationUpdates.map((update) => ({ ...update }))
      });
      applyChangeSet(result.value);
      deployPlan.value = null;
      publishOperationWarnings(result.warnings);
      return true;
    } catch (error) {
      const message = commandErrorMessage(error);
      setDialogueEditError(message);
      setStringTablesEditError(message);
      setGlobalError(message);
      return false;
    } finally {
      busyAction.value = null;
    }
  }

  async function replaceScenarioDiplomacy(
    diplomacy: CanonicalDiplomacyRules | null,
    targetImportId?: string
  ): Promise<boolean> {
    const project = summary.value;
    const imported = targetImportId
      ? scenarioArtifactsById.value[targetImportId]
        ?? importedScenarioArtifacts.value.find((artifact) => artifact.importId === targetImportId)
      : importedScenarioArtifact.value;
    const scenario = imported?.scenario;
    if (!project || !imported || !scenario || busyAction.value) return false;
    if (!scenarioCapabilitySupported(imported, "scenario-diplomacy-edit")) {
      setDiplomacyEditError(
        "当前剧本不支持外交规则编辑。",
        "diplomacy.error.unsupported"
      );
      return false;
    }
    if (!isTauriRuntime()) {
      setDiplomacyEditError(
        "浏览器预览不能写入外交规则，请在 Tauri 应用中编辑。",
        "diplomacy.error.preview"
      );
      return false;
    }

    busyAction.value = "replace-scenario-diplomacy";
    errorMessage.value = "";
    setDiplomacyEditError("");
    try {
      const result = await executeEditorCommand(project.revision, {
        type: "replaceScenarioDiplomacy",
        importId: imported.importId,
        scenarioId: scenario.id,
        diplomacy: diplomacy
          ? {
              ...diplomacy,
              relations: diplomacy.relations.map((relation) => ({ ...relation }))
            }
          : null
      });
      applyChangeSet(result.value);
      deployPlan.value = null;
      publishOperationWarnings(result.warnings);
      return true;
    } catch (error) {
      const message = commandErrorMessage(error);
      setDiplomacyEditError(message);
      setGlobalError(message);
      return false;
    } finally {
      busyAction.value = null;
    }
  }

  function prepareScenarioMaintenance(
    imported: import("../../types/contracts").ImportPreview | null | undefined,
    maintenance: CanonicalScenarioMaintenanceRules,
    inheritance?: { readonly money: boolean; readonly industry: boolean }
  ): CanonicalScenarioMaintenanceRules | null {
    const scenario = imported?.scenario;
    if (!scenario) {
      setScenarioRuleErrorFor("maintenance", "未找到要修改的剧本，请重新打开该剧本。");
      return null;
    }
    const namespace = `scenario.rule.${scenario.mode}.maintenance`;
    if (!scenarioCapabilitySupported(imported, "scenario-maintenance-edit")) {
      setScenarioRuleErrorFor(
        "maintenance",
        "当前剧本不支持维护费规则编辑。",
        `${namespace}.error.unsupported`
      );
      return null;
    }
    const normalizedMaintenance: CanonicalScenarioMaintenanceRules = {
      moneyEnabled: inheritance?.money ? false : maintenance.moneyEnabled,
      moneyRate: inheritance?.money ? 10 : maintenance.moneyRate,
      industryEnabled: inheritance?.industry ? false : maintenance.industryEnabled,
      industryRate: inheritance?.industry ? 10 : maintenance.industryRate
    };
    if (
      !Number.isInteger(normalizedMaintenance.moneyRate)
      || normalizedMaintenance.moneyRate < 0
      || normalizedMaintenance.moneyRate > 100
      || !Number.isInteger(normalizedMaintenance.industryRate)
      || normalizedMaintenance.industryRate < 0
      || normalizedMaintenance.industryRate > 100
    ) {
      setScenarioRuleErrorFor(
        "maintenance",
        "资金与工业维护费率必须是 0 到 100 的整数。",
        `${namespace}.error.rate`
      );
      return null;
    }
    if (!isTauriRuntime()) {
      setScenarioRuleErrorFor(
        "maintenance",
        "浏览器预览不能写入维护费规则，请在 Tauri 应用中编辑。",
        `${namespace}.error.preview`
      );
      return null;
    }
    return normalizedMaintenance;
  }

  async function setScenarioMaintenance(
    maintenance: CanonicalScenarioMaintenanceRules,
    targetImportId?: string,
    inheritance?: { readonly money: boolean; readonly industry: boolean }
  ): Promise<boolean> {
    const project = summary.value;
    const imported = targetImportId
      ? scenarioArtifactsById.value[targetImportId]
        ?? importedScenarioArtifacts.value.find((artifact) => artifact.importId === targetImportId)
      : importedScenarioArtifact.value;
    if (!project || busyAction.value || !imported?.scenario) return false;
    const scenario = imported.scenario;
    const normalizedMaintenance = prepareScenarioMaintenance(imported, maintenance, inheritance);
    if (!normalizedMaintenance) return false;
    busyAction.value = "set-scenario-maintenance";
    errorMessage.value = "";
    setScenarioRuleErrorFor("maintenance", "");
    try {
      const result = await executeEditorCommand(project.revision, {
        type: "setScenarioMaintenance",
        importId: imported.importId,
        scenarioId: scenario.id,
        maintenance: normalizedMaintenance,
        inheritMoney: inheritance?.money ?? false,
        inheritIndustry: inheritance?.industry ?? false
      });
      applyChangeSet(result.value);
      deployPlan.value = null;
      publishOperationWarnings(result.warnings);
      return true;
    } catch (error) {
      const message = commandErrorMessage(error);
      setScenarioRuleErrorFor("maintenance", message);
      setGlobalError(message);
      return false;
    } finally {
      busyAction.value = null;
    }
  }

  async function setScenarioTaxRules(
    taxRules: CanonicalScenarioTaxRules,
    targetImportId?: string
  ): Promise<boolean> {
    const project = summary.value;
    const imported = targetImportId
      ? scenarioArtifactsById.value[targetImportId]
        ?? importedScenarioArtifacts.value.find((artifact) => artifact.importId === targetImportId)
      : importedScenarioArtifact.value;
    const scenario = imported?.scenario;
    if (!project || !imported || !scenario || busyAction.value) return false;
    const namespace = `scenario.rule.${scenario.mode}.tax`;
    if (!scenarioCapabilitySupported(imported, "scenario-tax-edit")) {
      setScenarioRuleErrorFor(
        "tax",
        "当前剧本不支持税收编辑。",
        `${namespace}.error.unsupported`
      );
      return false;
    }
    const entries = Object.entries(taxRules.overrides);
    if (
      taxRules.mode === "independent"
      && !scenarioCapabilitySupported(imported, "scenario-tax-override-edit")
      && !scenarioTaxRulesEqual(taxRules, scenario.taxRules)
    ) {
      setScenarioRuleErrorFor(
        "tax",
        "缺少地图地块范围证据；仍可恢复共享模式，但不能新增或修改场景覆盖。",
        `${namespace}.error.range-unverified`
      );
      return false;
    }
    const invalid = !["shared", "independent"].includes(taxRules.mode)
      || (taxRules.mode === "shared" && entries.length > 0)
      || entries.length > MAX_NATIVE_AREA_COUNT
      || entries.some(([areaId, value]) => {
        const id = Number(areaId);
        return !Number.isInteger(id)
          || id < 0
          || id > MAX_NATIVE_AREA_ID
          || [value.tax, value.industry].some(
            (number) => number !== null
              && (!Number.isInteger(number) || number < -9999 || number > 9999)
          );
      });
    if (invalid) {
      setScenarioRuleErrorFor(
        "tax",
        "场景税收覆盖必须使用有效地块 ID，税收和工业必须是 -9999 到 9999 的整数。",
        `${namespace}.error.invalid`
      );
      return false;
    }
    if (!isTauriRuntime()) {
      setScenarioRuleErrorFor(
        "tax",
        "浏览器预览不能写入场景税收规则，请在 Tauri 应用中编辑。",
        `${namespace}.error.preview`
      );
      return false;
    }

    busyAction.value = "set-scenario-tax-rules";
    errorMessage.value = "";
    setScenarioRuleErrorFor("tax", "");
    try {
      const result = await executeEditorCommand(project.revision, {
        type: "setScenarioTaxRules",
        importId: imported.importId,
        scenarioId: scenario.id,
        taxRules: cloneScenarioTaxRules(taxRules)
      });
      applyChangeSet(result.value);
      deployPlan.value = null;
      publishOperationWarnings(result.warnings);
      return true;
    } catch (error) {
      const message = commandErrorMessage(error);
      setScenarioRuleErrorFor("tax", message);
      setGlobalError(message);
      return false;
    } finally {
      busyAction.value = null;
    }
  }

  async function queryScenarioTaxTable(
    query: ScenarioTaxTableQuery
  ): Promise<ScenarioTaxTablePage> {
    const project = summary.value;
    if (!project) throw new Error("尚未打开工程。");
    if (!isTauriRuntime()) {
      throw new Error("浏览器预览不能查询受控地图与场景收入关联。");
    }
    const result = await invokeQueryScenarioTaxTable(project.revision, { ...query });
    if (summary.value?.revision !== result.revision) {
      throw new Error("场景收入分页结果已过期，请重新查询。");
    }
    return result.value;
  }

  async function applyScenarioTaxBatch(
    scenarioImportId: string,
    scenarioId: string,
    mapImportId: string,
    mapId: number,
    selector: ScenarioTaxBatchSelector,
    operation: ScenarioTaxBatchOperation
  ): Promise<boolean> {
    const project = summary.value;
    const imported = scenarioArtifactsById.value[scenarioImportId]
      ?? importedScenarioArtifacts.value.find((artifact) => artifact.importId === scenarioImportId);
    if (!project || !imported?.scenario || busyAction.value) return false;
    const namespace = `scenario.rule.${imported.scenario.mode}.tax`;
    if (imported.scenario.id !== scenarioId) {
      setScenarioRuleErrorFor("tax", "场景收入批处理目标已变化，请重新打开工作台。", `${namespace}.table.error.stale`);
      return false;
    }
    if (!scenarioCapabilitySupported(imported, "scenario-tax-override-edit")) {
      setScenarioRuleErrorFor(
        "tax",
        "缺少地图地块范围证据，不能执行场景收入批处理。",
        `${namespace}.error.range-unverified`
      );
      return false;
    }
    if (!isTauriRuntime()) {
      setScenarioRuleErrorFor(
        "tax",
        "浏览器预览不能写入场景收入批处理。",
        `${namespace}.error.preview`
      );
      return false;
    }

    busyAction.value = "apply-scenario-tax-batch";
    errorMessage.value = "";
    setScenarioRuleErrorFor("tax", "");
    try {
      const result = await executeEditorCommand(project.revision, {
        type: "applyScenarioTaxBatch",
        importId: scenarioImportId,
        scenarioId,
        mapImportId,
        mapId,
        selector,
        operation
      });
      applyChangeSet(result.value);
      deployPlan.value = null;
      publishOperationWarnings(result.warnings);
      return true;
    } catch (error) {
      const message = commandErrorMessage(error);
      setScenarioRuleErrorFor("tax", message);
      setGlobalError(message);
      return false;
    } finally {
      busyAction.value = null;
    }
  }

  async function applyMapEconomyBatch(
    scenarioImportId: string,
    scenarioId: string,
    mapImportId: string,
    mapId: number,
    selector: ScenarioTaxBatchSelector,
    operation: MapEconomyBatchOperation
  ): Promise<boolean> {
    const project = summary.value;
    const scenarioArtifact = scenarioArtifactsById.value[scenarioImportId]
      ?? importedScenarioArtifacts.value.find((artifact) => artifact.importId === scenarioImportId);
    const mapArtifact = projectArtifactsById.value[mapImportId]
      ?? importedProjectArtifacts.value.find((artifact) => artifact.importId === mapImportId);
    const namespace = scenarioArtifact?.scenario
      ? `scenario.rule.${scenarioArtifact.scenario.mode}.tax`
      : "scenario.rule.conquest.tax";
    if (!project || !scenarioArtifact?.scenario || !mapArtifact || busyAction.value) return false;
    const targetMap = mapArtifact.maps.find((map) => map.mapId === mapId);
    if (
      scenarioArtifact.scenario.id !== scenarioId
      || scenarioArtifact.scenario.mapId !== mapId
      || !targetMap
    ) {
      setScenarioRuleErrorFor(
        "tax",
        "共享地图经济批处理目标已变化，请重新打开工作台。",
        `${namespace}.table.error.stale`
      );
      return false;
    }
    const mapEditable = mapArtifact.artifactKind.startsWith("native-package-")
      && resolveMapCapability(
        mapArtifact,
        targetMap,
        "area-property-edit"
      )?.status === "supported";
    if (!mapEditable) {
      setScenarioRuleErrorFor(
        "tax",
        "目标地图没有受验证的原生地块编辑能力，不能写入共享经济数据。",
        `${namespace}.table.error.map-unsupported`
      );
      return false;
    }
    if (!isTauriRuntime()) {
      setScenarioRuleErrorFor(
        "tax",
        "浏览器预览不能写入共享地图经济数据。",
        `${namespace}.table.error.preview`
      );
      return false;
    }

    busyAction.value = "apply-map-economy-batch";
    errorMessage.value = "";
    setScenarioRuleErrorFor("tax", "");
    try {
      const result = await executeEditorCommand(project.revision, {
        type: "applyMapEconomyBatch",
        importId: mapImportId,
        mapId,
        scenarioImportId,
        scenarioId,
        selector,
        operation
      });
      applyChangeSet(result.value);
      deployPlan.value = null;
      publishOperationWarnings(result.warnings);
      return true;
    } catch (error) {
      const message = commandErrorMessage(error);
      setScenarioRuleErrorFor("tax", message);
      setGlobalError(message);
      return false;
    } finally {
      busyAction.value = null;
    }
  }

  function canSetScenarioWorldWrap(
    imported: import("../../types/contracts").ImportPreview | null | undefined,
    enabled: boolean
  ): boolean {
    const scenario = imported?.scenario;
    const eligibility = imported?.scenarioWorldWrapEligibility;
    if (!imported || !scenario) {
      setScenarioRuleError("未找到要修改的剧本，请重新打开该剧本。");
      return false;
    }
    const namespace = `scenario.rule.${scenario.mode}.world-wrap`;
    if (!scenarioCapabilitySupported(imported, "scenario-world-wrap-edit")) {
      setScenarioRuleError(
        "当前地图不支持循环边界编辑。",
        `${namespace}.error.unsupported`
      );
      return false;
    }
    if (enabled && !eligibility?.eligible) {
      setScenarioRuleError(
        imported.capabilities.find(entry => entry.capability === "scenario-world-wrap-enable")?.message
          || "当前剧本缺少启用地图循环所需的运行依据。",
        `${namespace}.reason.${eligibility?.reason ?? "missing-areas-enable-reference"}`
      );
      return false;
    }
    if (!isTauriRuntime()) {
      setScenarioRuleError(
        "浏览器预览不能写入地图循环规则，请在 Tauri 应用中编辑。",
        `${namespace}.error.preview`
      );
      return false;
    }

    return true;
  }

  async function setScenarioWorldWrap(
    enabled: boolean,
    targetImportId?: string,
    inherit = false
  ): Promise<boolean> {
    const project = summary.value;
    const imported = targetImportId
      ? scenarioArtifactsById.value[targetImportId]
        ?? importedScenarioArtifacts.value.find((artifact) => artifact.importId === targetImportId)
      : importedScenarioArtifact.value;
    const normalizedEnabled = enabled && !inherit;
    if (!project || busyAction.value || !canSetScenarioWorldWrap(imported, normalizedEnabled)
      || !imported?.scenario) return false;
    const scenario = imported.scenario;
    busyAction.value = "set-scenario-world-wrap";
    errorMessage.value = "";
    setScenarioRuleError("");
    try {
      const result = await executeEditorCommand(project.revision, {
        type: "setScenarioWorldWrap",
        importId: imported.importId,
        scenarioId: scenario.id,
        enabled: normalizedEnabled,
        inherit
      });
      applyChangeSet(result.value);
      deployPlan.value = null;
      publishOperationWarnings(result.warnings);
      return true;
    } catch (error) {
      const message = commandErrorMessage(error);
      setScenarioRuleError(message);
      setGlobalError(message);
      return false;
    } finally {
      busyAction.value = null;
    }
  }

  async function createScenario(
    mode: "conquest" | "battle",
    mapId: number,
    title: string,
    series?: string | null,
    entryAssetImportId?: string | null,
    thumbnailSourcePath?: string | null
  ): Promise<boolean> {
    const project = summary.value;
    const lifecycleMessagePrefix =
      `${mode === "conquest" ? "conquest" : "campaign"}.scenario.workspace.lifecycle`;
    if (!project || busyAction.value) return false;
    if (!scenarioCreationReady(scenarioRuntimeIdentity.value)) {
      setScenarioEditError(
        "场景运行时身份尚未通过生命周期门禁。",
        `${lifecycleMessagePrefix}.error.runtime`
      );
      return false;
    }
    const creationCapability = scenarioCreateCapability(mode);
    if (creationCapability?.status !== "supported" && creationCapability) {
      setScenarioEditError(
        creationCapability?.message
          ?? "场景创建能力当前不可用。",
        mode === "battle"
          ? `${lifecycleMessagePrefix}.error.battle-entry-atlases`
          : `${lifecycleMessagePrefix}.error.runtime`
      );
      return false;
    }
    if (!isTauriRuntime()) {
      setScenarioEditError(
        "浏览器预览不能创建场景，请在 Tauri 应用中操作。",
        `${lifecycleMessagePrefix}.error.preview-create`
      );
      return false;
    }
    const normalizedTitle = title.trim();
    const normalizedSeries = series?.trim().toLocaleLowerCase("en-US") || null;
    const normalizedEntryAssetImportId = entryAssetImportId?.trim() || null;
    const normalizedThumbnailSourcePath = thumbnailSourcePath?.trim() || null;
    if (!Number.isInteger(mapId) || mapId < 1 || mapId > 39_999 || !normalizedTitle) {
      setScenarioEditError(
        "场景标题和地图 ID 无效。",
        `${lifecycleMessagePrefix}.error.fields`
      );
      return false;
    }
    if (new TextEncoder().encode(normalizedTitle).byteLength > 512) {
      setScenarioEditError(
        "场景标题不能超过 512 个 UTF-8 字节。",
        `${lifecycleMessagePrefix}.error.title-bytes`
      );
      return false;
    }
    let command: EditorCommand;
    if (mode === "battle") {
      if (!normalizedSeries || !/^[a-z]{1,24}$/.test(normalizedSeries)) {
        setScenarioEditError(
          "战役系列必须由 1 到 24 个英文字母组成。",
          `${lifecycleMessagePrefix}.error.series`
        );
        return false;
      }
      if (
        normalizedEntryAssetImportId
        && !battleEntryCandidateArtifactsById.value[normalizedEntryAssetImportId]
      ) {
        setScenarioEditError(
          "所选战役入口候选资源不存在或已经失效。",
          `${lifecycleMessagePrefix}.error.entry-candidates`
        );
        return false;
      }
      command = {
        type: "createBattleScenario",
        mapId,
        title: normalizedTitle,
        series: normalizedSeries,
        entryAssetImportId: normalizedEntryAssetImportId
      };
    } else {
      if (!normalizedThumbnailSourcePath) {
        setScenarioEditError(
          "新建征服剧本必须选择剧本缩略图。",
          `${lifecycleMessagePrefix}.error.thumbnail-required`
        );
        return false;
      }
      command = {
        type: "createScenario",
        mode,
        mapId,
        title: normalizedTitle,
        series: null,
        thumbnailSourcePath: normalizedThumbnailSourcePath
      };
    }
    busyAction.value = "create-scenario";
    errorMessage.value = "";
    setScenarioEditError("");
    try {
      const result = await executeEditorCommand(project.revision, command);
      applyChangeSet(result.value);
      deployPlan.value = null;
      publishOperationWarnings(result.warnings);
      return true;
    } catch (error) {
      const message = commandErrorMessage(error);
      setScenarioEditError(message);
      setGlobalError(message);
      return false;
    } finally {
      busyAction.value = null;
    }
  }

  async function deleteScenario(importId: string): Promise<boolean> {
    const project = summary.value;
    const imported = scenarioArtifactsById.value[importId]
      ?? importedScenarioArtifacts.value.find((artifact) => artifact.importId === importId);
    if (!project || !imported?.scenario || busyAction.value) return false;
    const lifecycleMessagePrefix =
      `${imported.scenario.mode === "conquest" ? "conquest" : "campaign"}.scenario.workspace.lifecycle`;
    if (!scenarioLifecycleTargetReady(scenarioRuntimeIdentity.value, imported.scenario)) {
      setScenarioEditError(
        "场景运行时身份尚未通过生命周期门禁。",
        `${lifecycleMessagePrefix}.error.runtime`
      );
      return false;
    }
    if (!isTauriRuntime()) {
      setScenarioEditError(
        "浏览器预览不能删除场景，请在 Tauri 应用中操作。",
        `${lifecycleMessagePrefix}.error.preview-delete`
      );
      return false;
    }

    busyAction.value = "delete-scenario";
    errorMessage.value = "";
    setScenarioEditError("");
    try {
      const result = await executeEditorCommand(project.revision, {
        type: "deleteScenario",
        importId: imported.importId,
        scenarioId: imported.scenario.id,
        confirm: true
      });
      applyChangeSet(result.value);
      deployPlan.value = null;
      publishOperationWarnings(result.warnings);
      return true;
    } catch (error) {
      const message = commandErrorMessage(error);
      setScenarioEditError(message);
      setGlobalError(message);
      return false;
    } finally {
      busyAction.value = null;
    }
  }

  async function resetScenarioToImportedSnapshot(importId: string): Promise<boolean> {
    const project = summary.value;
    const imported = scenarioArtifactsById.value[importId]
      ?? importedScenarioArtifacts.value.find((artifact) => artifact.importId === importId);
    if (!project || !imported?.scenario || busyAction.value) return false;
    const lifecycleMessagePrefix =
      `${imported.scenario.mode === "conquest" ? "conquest" : "campaign"}.scenario.workspace.lifecycle`;
    if (!scenarioLifecycleTargetReady(scenarioRuntimeIdentity.value, imported.scenario)) {
      setScenarioEditError(
        "场景运行时身份尚未通过生命周期门禁。",
        `${lifecycleMessagePrefix}.error.runtime`
      );
      return false;
    }
    if (!isTauriRuntime()) {
      setScenarioEditError(
        "浏览器预览不能恢复场景导入快照，请在 Tauri 应用中操作。",
        `${lifecycleMessagePrefix}.error.preview-reset`
      );
      return false;
    }

    busyAction.value = "reset-scenario";
    errorMessage.value = "";
    setScenarioEditError("");
    try {
      const result = await executeEditorCommand(project.revision, {
        type: "resetScenarioToImportedSnapshot",
        importId: imported.importId,
        scenarioId: imported.scenario.id,
        confirm: true
      });
      applyChangeSet(result.value);
      deployPlan.value = null;
      publishOperationWarnings(result.warnings);
      return true;
    } catch (error) {
      const message = commandErrorMessage(error);
      setScenarioEditError(message);
      setGlobalError(message);
      return false;
    } finally {
      busyAction.value = null;
    }
  }

  async function switchScenarioMap(importId: string, mapId: number): Promise<boolean> {
    const project = summary.value;
    const imported = scenarioArtifactsById.value[importId];
    if (!project || !imported?.scenario || busyAction.value) return false;
    if (!isTauriRuntime()) {
      setScenarioEditError("请在桌面应用中替换剧本地图。");
      return false;
    }
    busyAction.value = "switch-scenario-map";
    errorMessage.value = "";
    setScenarioEditError("");
    try {
      const result = await executeEditorCommand(project.revision, {
        type: "switchScenarioMap", importId, scenarioId: imported.scenario.id, mapId, confirm: true,
      });
      applyChangeSet(result.value);
      deployPlan.value = null;
      publishOperationWarnings(result.warnings);
      return true;
    } catch (error) {
      const message = commandErrorMessage(error);
      setScenarioEditError(message);
      setGlobalError(message);
      return false;
    } finally {
      busyAction.value = null;
    }
  }

  async function putScenarioCountry(
    originalId: string,
    country: CanonicalScenarioCountry,
    targetImportId?: string
  ): Promise<boolean> {
    const project = summary.value;
    const imported = targetImportId
      ? scenarioArtifactsById.value[targetImportId]
        ?? importedScenarioArtifacts.value.find((artifact) => artifact.importId === targetImportId)
      : importedScenarioArtifact.value;
    const scenario = imported?.scenario;
    if (!project || !imported || !scenario || busyAction.value) return false;
    if (!scenarioCapabilitySupported(imported, "scenario-country-edit")) {
      setCountryEditError(
        "当前剧本不支持国家属性编辑。",
        "countries.workspace.error.unsupported"
      );
      return false;
    }
    if (!scenario.countries.some((item) => item.id === originalId)) {
      setCountryEditError(
        "目标国家不存在或已经失效。",
        "countries.workspace.error.missing"
      );
      return false;
    }
    if (!isTauriRuntime()) {
      setCountryEditError(
        "浏览器预览不能保存国家，请在桌面端编辑。",
        "countries.workspace.error.preview"
      );
      return false;
    }

    busyAction.value = "put-scenario-country";
    errorMessage.value = "";
    setCountryEditError("");
    try {
      const result = await executeEditorCommand(project.revision, {
        type: "putScenarioCountry",
        importId: imported.importId,
        scenarioId: scenario.id,
        originalId,
        country
      });
      applyChangeSet(result.value);
      deployPlan.value = null;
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

  async function setScenarioCountriesAlliance(
    countryIds: readonly string[],
    alliance: string,
    targetImportId?: string
  ): Promise<boolean> {
    const project = summary.value;
    const imported = targetImportId
      ? scenarioArtifactsById.value[targetImportId]
        ?? importedScenarioArtifacts.value.find((artifact) => artifact.importId === targetImportId)
      : importedScenarioArtifact.value;
    const scenario = imported?.scenario;
    if (!project || !imported || !scenario || busyAction.value) return false;
    if (!scenarioCapabilitySupported(imported, "scenario-country-alliance-edit")) {
      setCountryEditError(
        "当前剧本不支持批量调整阵营成员。",
        "countries.factions.error.unsupported"
      );
      return false;
    }
    if (!isTauriRuntime()) {
      setCountryEditError(
        "浏览器预览不能保存阵营，请在桌面端编辑。",
        "countries.factions.error.preview"
      );
      return false;
    }

    busyAction.value = "set-scenario-countries-alliance";
    errorMessage.value = "";
    setCountryEditError("");
    try {
      const result = await executeEditorCommand(project.revision, {
        type: "setScenarioCountriesAlliance",
        importId: imported.importId,
        scenarioId: scenario.id,
        countryIds: [...countryIds],
        alliance
      });
      applyChangeSet(result.value);
      deployPlan.value = null;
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


  return {
    selectImportedMap,
    selectMapArea,
    updateSelectedArea,
    executeTopologyEdit,
    setAreaEdgeBlocked,
    setAreaPassage,
    setAreaLink,
    setAreaPhysicalEdge,
    reassignAreaCells,
    resizeMap,
    setMapWrapX,
    replaceMapPresentation,
    replaceMapAnnotations,
    putMapAnnotationAsset,
    replaceMapPresentationAsset,
    replaceScenarioAreaObjects,
    applyScenarioAreaBatch,
    setScenarioAreaCountry,
    setScenarioAreaEnabled,
    paintScenarioAreas,
    replaceScenarioDialogues,
    replaceScenarioDialoguesAndLocalizations,
    replaceScenarioDiplomacy,
    prepareScenarioMaintenance,
    setScenarioMaintenance,
    setScenarioTaxRules,
    queryScenarioTaxTable,
    applyScenarioTaxBatch,
    applyMapEconomyBatch,
    canSetScenarioWorldWrap,
    setScenarioWorldWrap,
    createScenario,
    deleteScenario,
    resetScenarioToImportedSnapshot,
    switchScenarioMap,
    putScenarioCountry,
    setScenarioCountriesAlliance,
  };
}

export type WorkspaceMapScenarioActions = ReturnType<typeof createWorkspaceMapScenarioActions>;
