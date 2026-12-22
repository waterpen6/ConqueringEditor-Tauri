import { isTauriRuntime, executeEditorCommand } from "../../services/tauri-client";
import type { ViewportPoint } from "../../services/viewport-patch";
import type { LocalizableMessage } from "../../i18n/contracts";
import { commandErrorMessage } from "../../i18n/command-error";
import type { CanonicalEventPopupLayout, CanonicalEventTriggerRules, CanonicalScenarioCountry, EventScenarioState, ImportPreview, ScenarioCountryStructureChange, ScenarioCountryStructurePlan } from "../../types/contracts";
import type { WorkspaceCore } from "./core";

function optimisticEventScenarioArtifact(
  imported: ImportPreview,
  scenarioIndex: number | null,
  state: EventScenarioState | null
): ImportPreview | null {
  const document = imported.scenarioEvents;
  if (!document || (scenarioIndex !== null && state !== null)) return null;
  const scenarios = [...document.scenarios];
  if (scenarioIndex === null) {
    if (!state) return null;
    const sourceIndex = scenarios.reduce(
      (maximum, scenario) => Math.max(maximum, scenario.sourceIndex),
      -1
    ) + 1;
    scenarios.push({
      sourceIndex,
      attributes: { ...state.attributes },
      events: [...state.events],
      extensionsPresent: false
    });
  } else {
    scenarios.splice(scenarioIndex, 1);
  }
  return {
    ...imported,
    scenarioEvents: { ...document, scenarios }
  };
}

function optimisticEventScenarioBatchArtifact(
  imported: ImportPreview,
  states: readonly EventScenarioState[]
): ImportPreview | null {
  const document = imported.scenarioEvents;
  if (!document || states.length === 0) return null;
  const scenarios = [...document.scenarios];
  let sourceIndex = scenarios.reduce(
    (maximum, scenario) => Math.max(maximum, scenario.sourceIndex),
    -1
  ) + 1;
  for (const state of states) {
    scenarios.push({
      sourceIndex,
      attributes: { ...state.attributes },
      events: [...state.events],
      extensionsPresent: false
    });
    sourceIndex += 1;
  }
  return {
    ...imported,
    scenarioEvents: { ...document, scenarios }
  };
}

export function createWorkspaceEventActions(context: WorkspaceCore) {
  const { applyChangeSet, busyAction, countryStructurePlans, deployPlan, errorMessage, eventArtifactsById, eventEditSupported, eventMediaSupported, eventPopupLayoutSupported, eventTriggerSupported, importedEventArtifact, importedScenarioArtifact, importedScenarioArtifacts, publishOperationWarnings, scenarioArtifactsById, setCountryEditError, setEventEditError, setGlobalError, setMapWrapXEditError, setRasterEditError, setScenarioEditError, setTopologyEditError, summary, viewportChunkCount, viewportPointer, viewportZoom } = context;

  async function planScenarioCountryStructure(
    change: ScenarioCountryStructureChange,
    targetImportId?: string
  ): Promise<ScenarioCountryStructurePlan | null> {
    const project = summary.value;
    const imported = targetImportId
      ? scenarioArtifactsById.value[targetImportId]
        ?? importedScenarioArtifacts.value.find((artifact) => artifact.importId === targetImportId)
      : importedScenarioArtifact.value;
    const scenario = imported?.scenario;
    if (!project || !imported || !scenario || busyAction.value) return null;
    if (!isTauriRuntime()) {
      setCountryEditError(
        "浏览器预览不能扫描 WC2 国家引用，请在 Tauri 应用中生成差异计划。",
        "countries.workspace.error.preview-structure-plan"
      );
      return null;
    }

    busyAction.value = "plan-scenario-country-structure";
    errorMessage.value = "";
    setCountryEditError("");
    countryStructurePlans.value = [];
    try {
      const result = await executeEditorCommand(project.revision, {
        type: "planScenarioCountryStructure",
        importId: imported.importId,
        scenarioId: scenario.id,
        change
      });
      applyChangeSet(result.value);
      publishOperationWarnings(result.warnings);
      return countryStructurePlans.value[0] ?? null;
    } catch (error) {
      const message = commandErrorMessage(error);
      setCountryEditError(message);
      setGlobalError(message);
      return null;
    } finally {
      busyAction.value = null;
    }
  }

  async function applyScenarioCountryStructure(
    plan: ScenarioCountryStructurePlan
  ): Promise<boolean> {
    const project = summary.value;
    const imported = scenarioArtifactsById.value[plan.importId]
      ?? (importedScenarioArtifact.value?.importId === plan.importId
        ? importedScenarioArtifact.value
        : null);
    const scenario = imported?.scenario;
    if (!project || !imported || !scenario || busyAction.value || plan.blocked) return false;
    if (project.revision !== plan.revision || scenario.id !== plan.scenarioId) {
      setCountryEditError(
        "国家结构计划已过期，请重新生成后再应用。",
        "countries.workspace.error.stale-structure-plan"
      );
      return false;
    }
    if (!isTauriRuntime()) {
      setCountryEditError(
        "浏览器预览不能应用国家结构计划，请在 Tauri 应用中执行。",
        "countries.workspace.error.preview-structure-apply"
      );
      return false;
    }

    busyAction.value = "apply-scenario-country-structure";
    errorMessage.value = "";
    setCountryEditError("");
    try {
      const result = await executeEditorCommand(project.revision, {
        type: "applyScenarioCountryStructure",
        importId: plan.importId,
        scenarioId: plan.scenarioId,
        change: plan.change
      });
      applyChangeSet(result.value);
      publishOperationWarnings(result.warnings);
      deployPlan.value = null;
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

  async function addScenarioCountry(country: CanonicalScenarioCountry, targetImportId: string): Promise<boolean> {
    const project = summary.value;
    const imported = scenarioArtifactsById.value[targetImportId];
    if (!project || !imported?.scenario || busyAction.value || !isTauriRuntime()) return false;
    busyAction.value = "apply-scenario-country-structure";
    setCountryEditError("");
    try {
      
      const result = await executeEditorCommand(project.revision, {
        type: "applyScenarioCountryStructure", importId: targetImportId,
        scenarioId: imported.scenario.id, change: { type: "add", country: { ...country } }
      });
      applyChangeSet(result.value);
      publishOperationWarnings(result.warnings);
      deployPlan.value = null;
      return true;
    } catch (error) {
      const message = commandErrorMessage(error);
      setCountryEditError(message);
      return false;
    } finally {
      busyAction.value = null;
    }
  }

  async function removeScenarioCountry(countryId: string, targetImportId: string): Promise<boolean> {
    const project = summary.value;
    const imported = scenarioArtifactsById.value[targetImportId];
    if (!project || !imported?.scenario || busyAction.value || !isTauriRuntime()) return false;
    busyAction.value = "apply-scenario-country-structure";
    setCountryEditError("");
    try {
      const result = await executeEditorCommand(project.revision, {
        type: "applyScenarioCountryStructure", importId: targetImportId,
        scenarioId: imported.scenario.id,
        change: { type: "remove", countryId, clearOwnedAreas: true }
      });
      applyChangeSet(result.value);
      publishOperationWarnings(result.warnings);
      deployPlan.value = null;
      return true;
    } catch (error) {
      setCountryEditError(commandErrorMessage(error));
      return false;
    } finally {
      busyAction.value = null;
    }
  }

  async function replaceEventScenario(
    scenarioIndex: number | null,
    state: EventScenarioState | null,
    targetImportId?: string
  ): Promise<boolean> {
    const project = summary.value;
    const imported = targetImportId ? context.eventArtifactsById.value[targetImportId] : importedEventArtifact.value;
    if (!project || !imported || busyAction.value) return false;
    if (!eventEditSupported.value) {
      setEventEditError(
        "当前事件文件不支持结构化编辑。",
        "events.workspace.error.structure-unsupported"
      );
      return false;
    }
    if (scenarioIndex !== null && !imported.scenarioEvents?.scenarios[scenarioIndex]) {
      setEventEditError(
        "目标事件场景绑定不存在或已经失效。",
        "events.workspace.error.scenario-missing"
      );
      return false;
    }
    if (scenarioIndex === null && state === null) {
      setEventEditError(
        "新增事件场景绑定必须提供初始状态。",
        "events.workspace.error.scenario-state-required"
      );
      return false;
    }
    if (!isTauriRuntime()) {
      setEventEditError(
        "浏览器预览不能保存事件，请在桌面端编辑。",
        "events.workspace.error.preview-write"
      );
      return false;
    }

    busyAction.value = "replace-event-scenario";
    errorMessage.value = "";
    setEventEditError("");
    const optimisticArtifact = optimisticEventScenarioArtifact(imported, scenarioIndex, state);
    if (optimisticArtifact) {
      importedEventArtifact.value = optimisticArtifact;
      eventArtifactsById.value = {
        ...eventArtifactsById.value,
        [optimisticArtifact.importId]: optimisticArtifact
      };
    }
    try {
      const result = await executeEditorCommand(project.revision, {
        type: "replaceEventScenario",
        importId: imported.importId,
        scenarioIndex,
        state
      });
      applyChangeSet(result.value);
      deployPlan.value = null;
      publishOperationWarnings(result.warnings);
      return true;
    } catch (error) {
      if (optimisticArtifact && importedEventArtifact.value === optimisticArtifact) {
        importedEventArtifact.value = imported;
        eventArtifactsById.value = {
          ...eventArtifactsById.value,
          [imported.importId]: imported
        };
      }
      const message = commandErrorMessage(error);
      setEventEditError(message);
      setGlobalError(message);
      return false;
    } finally {
      busyAction.value = null;
    }
  }

  async function createEventDocument(
    states: readonly EventScenarioState[]
  ): Promise<boolean> {
    const project = summary.value;
    if (!project || importedEventArtifact.value || busyAction.value || states.length === 0) {
      return false;
    }
    if (states.length > 128) {
      setEventEditError(
        "单次最多新增 128 个事件剧本绑定。",
        "events.workspace.error.scenario-batch-limit"
      );
      return false;
    }
    if (!isTauriRuntime()) {
      setEventEditError(
        "浏览器预览不能创建事件文档，请在桌面端编辑。",
        "events.workspace.error.preview-write"
      );
      return false;
    }

    busyAction.value = "create-event-document";
    errorMessage.value = "";
    setEventEditError("");
    try {
      const result = await executeEditorCommand(project.revision, {
        type: "createEventDocument",
        states: states.map((state) => structuredClone(state))
      });
      applyChangeSet(result.value);
      deployPlan.value = null;
      publishOperationWarnings(result.warnings);
      return true;
    } catch (error) {
      const message = commandErrorMessage(error);
      setEventEditError(message);
      setGlobalError(message);
      return false;
    } finally {
      busyAction.value = null;
    }
  }

  async function appendEventScenarios(
    states: readonly EventScenarioState[],
    targetImportId?: string
  ): Promise<boolean> {
    const project = summary.value;
    const imported = targetImportId ? context.eventArtifactsById.value[targetImportId] : importedEventArtifact.value;
    if (!project || !imported || busyAction.value || states.length === 0) return false;
    if (states.length > 128) {
      setEventEditError("单次最多新增 128 个事件剧本绑定。", "events.workspace.error.scenario-batch-limit");
      return false;
    }
    if (!eventEditSupported.value) {
      setEventEditError(
        "当前事件文件不支持结构化编辑。",
        "events.workspace.error.structure-unsupported"
      );
      return false;
    }
    if (!isTauriRuntime()) {
      setEventEditError(
        "浏览器预览不能保存事件，请在桌面端编辑。",
        "events.workspace.error.preview-write"
      );
      return false;
    }

    busyAction.value = "append-event-scenarios";
    errorMessage.value = "";
    setEventEditError("");
    const snapshots = states.map((state) => structuredClone(state));
    const optimisticArtifact = optimisticEventScenarioBatchArtifact(imported, snapshots);
    if (optimisticArtifact) {
      importedEventArtifact.value = optimisticArtifact;
      eventArtifactsById.value = {
        ...eventArtifactsById.value,
        [optimisticArtifact.importId]: optimisticArtifact
      };
    }
    try {
      const result = await executeEditorCommand(project.revision, {
        type: "appendEventScenarios",
        importId: imported.importId,
        states: snapshots
      });
      applyChangeSet(result.value);
      deployPlan.value = null;
      publishOperationWarnings(result.warnings);
      return true;
    } catch (error) {
      if (optimisticArtifact && importedEventArtifact.value === optimisticArtifact) {
        importedEventArtifact.value = imported;
        eventArtifactsById.value = {
          ...eventArtifactsById.value,
          [imported.importId]: imported
        };
      }
      const message = commandErrorMessage(error);
      setEventEditError(message);
      setGlobalError(message);
      return false;
    } finally {
      busyAction.value = null;
    }
  }

  async function setEventTrigger(
    scenarioIndex: number,
    eventIndex: number,
    rules: CanonicalEventTriggerRules,
    targetImportId?: string
  ): Promise<boolean> {
    const project = summary.value;
    const imported = targetImportId ? context.eventArtifactsById.value[targetImportId] : importedEventArtifact.value;
    if (!project || !imported || busyAction.value) return false;
    if (!eventTriggerSupported.value) {
      setEventEditError(
        "当前事件文件不支持触发规则编辑。",
        "events.workspace.error.trigger-unsupported"
      );
      return false;
    }
    const event = imported.scenarioEvents?.scenarios[scenarioIndex]?.events[eventIndex];
    if (!event) {
      setEventEditError(
        "目标事件不存在或已经失效。",
        "events.workspace.error.event-missing"
      );
      return false;
    }
    if (event.extensionLocked) {
      setEventEditError(
        "该事件含有未建模扩展，已锁定触发规则编辑。",
        "events.workspace.error.extension-locked"
      );
      return false;
    }
    if (!isTauriRuntime()) {
      setEventEditError(
        "浏览器预览不能保存事件，请在桌面端编辑。",
        "events.workspace.error.preview-write"
      );
      return false;
    }

    busyAction.value = "set-event-trigger";
    errorMessage.value = "";
    setEventEditError("");
    try {
      const result = await executeEditorCommand(project.revision, {
        type: "setEventTrigger",
        importId: imported.importId,
        scenarioIndex,
        eventIndex,
        rules
      });
      applyChangeSet(result.value);
      deployPlan.value = null;
      publishOperationWarnings(result.warnings);
      return true;
    } catch (error) {
      const message = commandErrorMessage(error);
      setEventEditError(message);
      setGlobalError(message);
      return false;
    } finally {
      busyAction.value = null;
    }
  }

  async function putEventAsset(
    sourcePath: string,
    targetPath: string,
    replace = false,
    targetImportId?: string
  ): Promise<boolean> {
    const project = summary.value;
    const imported = targetImportId ? eventArtifactsById.value[targetImportId] : importedEventArtifact.value;
    if (!project || !imported || busyAction.value) return false;
    if (!eventMediaSupported.value) {
      setEventEditError(
        "当前事件文件不支持素材编辑。",
        "events.workspace.error.media-unsupported"
      );
      return false;
    }
    if (!sourcePath.trim() || !targetPath.trim()) {
      setEventEditError(
        "事件资产源路径和目标路径不能为空。",
        "events.workspace.error.asset-paths-required"
      );
      return false;
    }
    if (!isTauriRuntime()) {
      setEventEditError(
        "浏览器预览不能读取本地媒体，请在 Tauri 应用中导入。",
        "events.workspace.error.preview-media-import"
      );
      return false;
    }

    busyAction.value = "put-event-asset";
    errorMessage.value = "";
    setEventEditError("");
    try {
      const result = await executeEditorCommand(project.revision, {
        type: "putEventAsset",
        importId: imported.importId,
        sourcePath: sourcePath.trim(),
        targetPath: targetPath.trim(),
        replace
      });
      applyChangeSet(result.value);
      deployPlan.value = null;
      publishOperationWarnings(result.warnings);
      return true;
    } catch (error) {
      const message = commandErrorMessage(error);
      setEventEditError(message);
      setGlobalError(message);
      return false;
    } finally {
      busyAction.value = null;
    }
  }

  async function removeEventAsset(targetPath: string, targetImportId?: string): Promise<boolean> {
    const project = summary.value;
    const imported = targetImportId ? eventArtifactsById.value[targetImportId] : importedEventArtifact.value;
    if (!project || !imported || busyAction.value) return false;
    if (!eventMediaSupported.value) {
      setEventEditError(
        "当前事件文件不支持素材编辑。",
        "events.workspace.error.media-unsupported"
      );
      return false;
    }
    if (!targetPath.trim()) {
      setEventEditError(
        "事件资产目标路径不能为空。",
        "events.workspace.error.asset-target-required"
      );
      return false;
    }
    if (!isTauriRuntime()) {
      setEventEditError(
        "浏览器预览不能修改本地媒体，请在 Tauri 应用中操作。",
        "events.workspace.error.preview-media-modify"
      );
      return false;
    }

    busyAction.value = "remove-event-asset";
    errorMessage.value = "";
    setEventEditError("");
    try {
      const result = await executeEditorCommand(project.revision, {
        type: "removeEventAsset",
        importId: imported.importId,
        targetPath: targetPath.trim()
      });
      applyChangeSet(result.value);
      deployPlan.value = null;
      publishOperationWarnings(result.warnings);
      return true;
    } catch (error) {
      const message = commandErrorMessage(error);
      setEventEditError(message);
      setGlobalError(message);
      return false;
    } finally {
      busyAction.value = null;
    }
  }

  async function replaceEventPopupLayout(
    layout: CanonicalEventPopupLayout,
    targetImportId?: string
  ): Promise<boolean> {
    const project = summary.value;
    const imported = targetImportId ? context.eventArtifactsById.value[targetImportId] : importedEventArtifact.value;
    if (!project || !imported || busyAction.value) return false;
    if (!eventPopupLayoutSupported.value) {
      setEventEditError(
        "当前事件文件不支持弹窗布局编辑。",
        "events.workspace.error.popup-unsupported"
      );
      return false;
    }
    if (!isTauriRuntime()) {
      setEventEditError(
        "浏览器预览不能写入弹窗布局，请在 Tauri 应用中编辑。",
        "events.workspace.error.preview-popup"
      );
      return false;
    }

    busyAction.value = "replace-event-popup-layout";
    errorMessage.value = "";
    setEventEditError("");
    try {
      const result = await executeEditorCommand(project.revision, {
        type: "replaceEventPopupLayout",
        importId: imported.importId,
        layout
      });
      applyChangeSet(result.value);
      deployPlan.value = null;
      publishOperationWarnings(result.warnings);
      return true;
    } catch (error) {
      const message = commandErrorMessage(error);
      setEventEditError(message);
      setGlobalError(message);
      return false;
    } finally {
      busyAction.value = null;
    }
  }

  function clearTopologyEditError(): void {
    setTopologyEditError("");
  }

  function clearMapWrapXEditError(): void {
    setMapWrapXEditError("");
  }

  function reportTopologyEditError(message: string | LocalizableMessage): void {
    setTopologyEditError(message);
  }

  function clearRasterEditError(): void {
    setRasterEditError("");
  }

  function clearScenarioEditError(): void {
    setScenarioEditError("");
  }

  function reportRasterEditError(message: string | LocalizableMessage): void {
    setRasterEditError(message);
  }

  function updateViewportPointer(point: ViewportPoint | null): void {
    viewportPointer.value = point;
  }

  function updateViewportView(value: { zoom: number; chunkCount: number }): void {
    viewportZoom.value = value.zoom;
    viewportChunkCount.value = value.chunkCount;
  }

  function isScenarioImportDirty(importId: string): boolean {
    return summary.value?.dirtyImportIds.includes(importId) ?? false;
  }

  return {
    planScenarioCountryStructure,
    applyScenarioCountryStructure,
    addScenarioCountry,
    removeScenarioCountry,
    replaceEventScenario,
    createEventDocument,
    appendEventScenarios,
    setEventTrigger,
    putEventAsset,
    removeEventAsset,
    replaceEventPopupLayout,
    clearTopologyEditError,
    clearMapWrapXEditError,
    reportTopologyEditError,
    clearRasterEditError,
    clearScenarioEditError,
    reportRasterEditError,
    updateViewportPointer,
    updateViewportView,
    isScenarioImportDirty,
  };
}

export type WorkspaceEventActions = ReturnType<typeof createWorkspaceEventActions>;
