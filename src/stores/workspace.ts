import { defineStore } from "pinia";
import { prepareArmyWriteArguments } from "../features/scenario-army-identity";
import { computed, watch } from "vue";
import { useGlobalAssetLibraryStore } from "./global-asset-library";
import { useAutoSaveStore } from "./autosave";
import { createWorkspaceWriteQueue } from "./workspace/write-queue";
import { createWorkspaceDisplayJournal } from "./workspace/display-journal";
import { createWorkspaceCore } from "./workspace/core";
import { createGameplayActions } from "./workspace/gameplay-actions";
import type { GameplayRules, GameplayIconUpload } from '../types/gameplay-rules';
import { createWorkspaceProjectActions } from "./workspace/project-actions";
import { createWorkspaceDeploymentActions } from "./workspace/deployment-actions";
import { createWorkspaceMapScenarioActions } from "./workspace/map-scenario-actions";
import { createWorkspaceDefinitionActions } from "./workspace/definition-actions";
import { createWorkspaceResourceActions } from "./workspace/resource-actions";
import { createWorkspaceEventActions } from "./workspace/event-actions";

export type {
  ScenarioCatalogFailure,
  ScenarioCatalogProgress,
  ValidationSnapshot,
  WorkspaceCheckpointReceipt
} from "./workspace/shared";

export const useWorkspaceStore = defineStore("workspace", () => {
  const core = createWorkspaceCore();
  const globalLibrary = useGlobalAssetLibraryStore();
  const autosave = useAutoSaveStore();
  autosave.initialize();
  watch(() => [core.summary.value?.rootPath, core.projectSessionGeneration.value, core.assetLibrary.value], () => {
    const root = core.summary.value?.rootPath;
    if (root && core.assetLibrary.value) void globalLibrary.adoptLegacy(root);
  }, { flush: "post" });
  const writes = createWorkspaceWriteQueue(core.busyAction, core.projectSessionGeneration,
    kind => Boolean(kind) && Boolean(core.summary.value), () => core.globalErrorMessage.value);
  const journal = createWorkspaceDisplayJournal(core, writes);
  const projectActions = createWorkspaceProjectActions(core, writes);
  const deploymentActions = createWorkspaceDeploymentActions({ ...core, ...projectActions }, writes);
  const mapScenarioActions = createWorkspaceMapScenarioActions(core);
  const definitionActions = createWorkspaceDefinitionActions({ ...core, ...projectActions });
  const resourceActions = createWorkspaceResourceActions(core);
  const eventActions = createWorkspaceEventActions(core);
  const composed = {
    ...createGameplayActions(core),
    ...core,
    ...projectActions,
    ...deploymentActions,
    ...mapScenarioActions,
    ...definitionActions,
    ...resourceActions,
    ...eventActions
  };

  function deferForTarget<Args extends unknown[]>(
    action: (...args: Args) => Promise<boolean>, targetIndex: number, target: () => unknown, kind?: string
  ) {
    const queued = writes.defer(action, false, { kind, failureMessage: () => {
      if (kind === "setScenarioWorldWrap") return core.scenarioRuleMessage.value;
      if (kind === "setScenarioMaintenance") return core.scenarioRuleMessageFor("maintenance");
      if (kind === "setScenarioTaxRules") return core.scenarioRuleMessageFor("tax");
      if (kind?.includes("Event")) return core.eventEditMessage.value;
      if (kind?.includes("Dialogues")) return core.dialogueEditMessage.value;
      if (kind === "replaceScenarioDiplomacy") return core.diplomacyEditMessage.value;
      if (kind === "setMapWrapX") return core.mapWrapXEditMessage.value;
      if (kind === "updateSelectedArea") return core.areaEditMessage.value;
      if (kind === "setAreaEdgeBlocked") return core.topologyEditMessage.value;
      if (kind === "putScenarioCountry" || kind === "setScenarioCountriesAlliance"
        || kind === "addScenarioCountry" || kind === "removeScenarioCountry") return core.countryEditMessage.value;
      if (kind?.includes("Scenario")) return core.scenarioEditMessage.value;
      return null;
    } });
    return (...args: Args) => {
      
      args[targetIndex] ??= target();
      if (args[targetIndex] == null) return Promise.resolve(false);
      prepareArmyWriteArguments(kind, args, typeof args[targetIndex] === "string"
        ? journal.display.value.scenarios[args[targetIndex] as string]?.scenario ?? undefined : undefined);
      return queued(...args);
    };
  }
  const scenarioTarget = () => core.importedScenarioArtifact.value?.importId;
  const queueWorldWrap = deferForTarget(composed.setScenarioWorldWrap, 1, scenarioTarget, "setScenarioWorldWrap");
  const queueMaintenance = deferForTarget(composed.setScenarioMaintenance, 1, scenarioTarget, "setScenarioMaintenance");
  const setScenarioMaintenance: typeof composed.setScenarioMaintenance = (rules, importId = scenarioTarget(), inheritance) => {
    const artifact = importId ? journal.display.value.scenarios[importId] : undefined;
    const normalized = composed.prepareScenarioMaintenance(artifact, rules, inheritance);
    if (!normalized) return Promise.resolve(false);
    return queueMaintenance(normalized, importId, inheritance);
  };
  function setScenarioWorldWrap(enabled: boolean, importId = scenarioTarget(), inherit = false) {
    const artifact = importId ? journal.display.value.scenarios[importId] : undefined;
    if (!composed.canSetScenarioWorldWrap(artifact, enabled && !inherit)) return Promise.resolve(false);
    return queueWorldWrap(enabled, importId, inherit);
  }
  const eventTarget = () => core.importedEventArtifact.value?.importId;
  const mapTarget = () => core.importedArtifact.value && core.selectedImportedMap.value
    ? { importId: core.importedArtifact.value.importId, mapId: core.selectedImportedMap.value.mapId } : null;
  const areaTarget = () => {
    const map = mapTarget();
    return map && core.selectedMapArea.value ? { ...map, areaId: core.selectedMapArea.value.id } : null;
  };

  const gameplayFailure = composed.gameplayFailure;
  const queueGameplayRules = writes.defer(composed.replaceGameplayRules, false, {
    kind: "replaceGameplayRules", failureMessage: gameplayFailure, validationRejected: composed.gameplayValidationRejected
  });
  const queueMapRename = writes.defer(composed.manageProjectMap, null, { history: "none" });
  const queueMapCheckpoint = writes.defer(composed.saveProjectImport, false);
  return {
    projectExportDialogOpen: composed.projectExportDialogOpen,
    projectExportOperation: composed.projectExportOperation,
    projectExportActive: composed.projectExportActive,
    acknowledgedProjectMapState: composed.acknowledgedProjectMapState,
    prepareMapImport: composed.prepareMapImport,
    recoverMapImportTransaction: composed.recoverMapImportTransaction,
    activeImportedMapId: composed.activeImportedMapId,
    activateImportedEventArtifact: composed.activateImportedEventArtifact,
    activateImportedProjectArtifact: composed.activateImportedProjectArtifact,
    previewImportedMap: composed.previewImportedMap,
    activateImportedScenario: composed.activateImportedScenario,
    applyDeployment: composed.applyDeployment,
    resourceSyncError: composed.resourceSyncError,
    syncPendingResources: writes.defer(composed.syncPendingResources, false, { priority: "idle" }),
    applyProjectMapReplacement: composed.applyProjectMapReplacement,
    areaEditError: composed.areaEditError,
    armyDefinitionEditError: composed.armyDefinitionEditError,
    armyDefinitionEditMessage: composed.armyDefinitionEditMessage,
    armyDefinitionEditSupported: composed.armyDefinitionEditSupported,
    armyDefinitions: computed(() => journal.display.value.armies),
    cardDefinitionEditError: composed.cardDefinitionEditError,
    cardDefinitionEditMessage: composed.cardDefinitionEditMessage,
    cardDefinitionEditSupported: composed.cardDefinitionEditSupported,
    cardVisualEditSupported: composed.cardVisualEditSupported,
    cardDefinitions: computed(() => journal.display.value.cards),
    cardUi: computed(() => journal.display.value.cardUi),
    cardUiEditError: composed.cardUiEditError,
    cardUiEditMessage: composed.cardUiEditMessage,
    cardUiEditSupported: composed.cardUiEditSupported,
    mainHud: computed(() => journal.display.value.mainHud),
    mainHudEditError: composed.mainHudEditError,
    mainHudEditMessage: composed.mainHudEditMessage,
    mainHudEditSupported: composed.mainHudEditSupported,
    mainMenuBackgrounds: composed.mainMenuBackgrounds,
    mainMenuBackgroundEditSupported: composed.mainMenuBackgroundEditSupported,
    mapWrapXEditError: composed.mapWrapXEditError,
    mapWrapXEditMessage: composed.mapWrapXEditMessage,
    mapWrapXEditSupported: composed.mapWrapXEditSupported,
    mapAreaEditSupported: composed.mapAreaEditSupported,
    mapCapability: composed.mapCapability,
    selectedMapCapability: composed.selectedMapCapability,
    mapPresentationEditError: composed.mapPresentationEditError,
    mapPresentationEditMessage: composed.mapPresentationEditMessage,
    mapPresentationEditCapability: composed.mapPresentationEditCapability,
    mapPresentationEditSupported: composed.mapPresentationEditSupported,
    mainMenuTitleAtlases: computed(() => journal.display.value.mainMenuTitleAtlases),
    mainMenuTitleAtlasEditSupported: composed.mainMenuTitleAtlasEditSupported,
    generalPortraits: composed.generalPortraits,
    generalPortraitEditError: composed.generalPortraitEditError,
    generalPortraitEditMessage: composed.generalPortraitEditMessage,
    generalPortraitEditSupported: composed.generalPortraitEditSupported,
    countryVisuals: composed.countryVisuals,
    countryProfiles: computed(() => journal.display.value.profiles),
    gameplayRules: computed(() => journal.display.value.gameplayRules),
    countryProfilesEditSupported: composed.countryProfilesEditSupported,
    countryVisualEditError: composed.countryVisualEditError,
    countryVisualEditMessage: composed.countryVisualEditMessage,
    countryVisualEditSupported: composed.countryVisualEditSupported,
    commanderDefinitions: computed(() => journal.display.value.commanders),
    commanderReferenceIndex: composed.commanderReferenceIndex,
    commanderDefinitionEditError: composed.commanderDefinitionEditError,
    commanderDefinitionEditMessage: composed.commanderDefinitionEditMessage,
    commanderDefinitionAddSupported: composed.commanderDefinitionAddSupported,
    commanderDefinitionEditSupported: composed.commanderDefinitionEditSupported,
    campaignCardAtlases: computed(() => journal.display.value.campaignCardAtlases),
    campaignCardAtlasEditSupported: composed.campaignCardAtlasEditSupported,
    canEditConquestButtonVisual: composed.canEditConquestButtonVisual,
    canEditConquestBackground: composed.canEditConquestBackground,
    campaignCardManagedTextEditSupported: composed.campaignCardManagedTextEditSupported,
    battleEntryAtlases: composed.battleEntryAtlases,
    battleEntryAtlasEditError: composed.battleEntryAtlasEditError,
    battleEntryAtlasEditMessage: composed.battleEntryAtlasEditMessage,
    battleEntryAtlasEditSupported: composed.battleEntryAtlasEditSupported,
    battleEntryOrphanCleanupSupported: composed.battleEntryOrphanCleanupSupported,
    battleMusic: composed.battleMusic,
    battleMusicEditSupported: composed.battleMusicEditSupported,
    mapDisplay: computed(() => journal.display.value.mapDisplay),
    mapDisplayEditSupported: composed.mapDisplayEditSupported,
    mapObjectScale: computed(() => journal.display.value.objectScale),
    mapObjectScaleEditSupported: composed.mapObjectScaleEditSupported,
    mapDataRevision: composed.mapDataRevision,
    mapGeometryRevision: composed.mapGeometryRevision,
    mapVisualRevision: composed.mapVisualRevision,
    assetLibrary: composed.assetLibrary,
    assetLibraryEditError: composed.assetLibraryEditError,
    assetLibraryEditMessage: composed.assetLibraryEditMessage,
    assetLibraryEditSupported: composed.assetLibraryEditSupported,
    battlePresentation: computed(() => journal.display.value.battlePresentation),
    conquestList: computed(() => journal.display.value.conquestList),
    scenarioRuntimeIdentity: composed.scenarioRuntimeIdentity,
    battlePresentationEditError: composed.battlePresentationEditError,
    battlePresentationEditMessage: composed.battlePresentationEditMessage,
    battlePresentationEditSupported: composed.battlePresentationEditSupported,
    appIcons: composed.appIcons,
    appIconEditSupported: composed.appIconEditSupported,
    appNames: computed(() => journal.display.value.appNames),
    appNameEditSupported: composed.appNameEditSupported,
    appBuildIdentity: computed(() => journal.display.value.appBuildIdentity),
    appBuildIdentityEditSupported: composed.appBuildIdentityEditSupported,
    interfaceEditError: composed.interfaceEditError,
    interfaceEditMessage: composed.interfaceEditMessage,
    medalRules: computed(() => journal.display.value.medalRules),
    medalRulesEditError: composed.medalRulesEditError,
    medalRulesEditMessage: composed.medalRulesEditMessage,
    medalRulesEditSupported: composed.medalRulesEditSupported,
    stringTables: computed(() => journal.display.value.stringTables),
    stringTablesEditError: composed.stringTablesEditError,
    stringTablesEditMessage: composed.stringTablesEditMessage,
    stringTablesEditSupported: composed.stringTablesEditSupported,
    backgroundCancelPending: composed.backgroundCancelPending,
    backgroundOperation: composed.backgroundOperation,
    backgroundOperationActive: composed.backgroundOperationActive,
    buildAccepted: composed.buildAccepted,
    buildDialogOpen: composed.buildDialogOpen,
    buildPreparationActive: composed.buildPreparationActive,
    buildPreparationCanceled: composed.buildPreparationCanceled,
    buildOperation: composed.buildOperation,
    buildOperationActive: composed.buildOperationActive,
    buildRemakeDebugApk: composed.buildRemakeDebugApk,
    rebuildRemakeApkWithLatestResources: composed.rebuildRemakeApkWithLatestResources,
    showBuildDialog: composed.showBuildDialog,
    hideBuildDialog: composed.hideBuildDialog,
    modOrphanRemoval: composed.modOrphanRemoval,
    modOrphanScan: composed.modOrphanScan,
    removeModOrphanResources: composed.removeModOrphanResources,
    remakeBuildTargetAbi: composed.remakeBuildTargetAbi,
    remakeBuildVariant: composed.remakeBuildVariant,
    scanModOrphanResources: composed.scanModOrphanResources,
    mumuAcceptanceEnabled: composed.mumuAcceptanceEnabled,
    mumuDeviceError: composed.mumuDeviceError,
    mumuDeviceErrorMessage: composed.mumuDeviceErrorMessage,
    mumuDevices: composed.mumuDevices,
    mumuDiscoveryAttempted: composed.mumuDiscoveryAttempted,
    mumuDiscoveryPending: composed.mumuDiscoveryPending,
    refreshMumuDevices: composed.refreshMumuDevices,
    selectedMumuTargetId: composed.selectedMumuTargetId,
    selectMumuTarget: composed.selectMumuTarget,
    setMumuAcceptanceEnabled: composed.setMumuAcceptanceEnabled,
    busyAction: writes.interactionBusyAction,
    activeWriteAction: composed.busyAction,
    acknowledgedArmyDefinitions: core.armyDefinitions,
    writeInProgress: computed(() => Boolean(core.busyAction.value) || writes.pendingCount.value > 0),
    pendingWriteCount: writes.pendingCount,
    displayHistoryEpoch: journal.historyEpoch,
    displayHistoryPending: journal.historyPending,
    captureViewportAreas: journal.captureAreas,
    mapAreaDisplayProperties: journal.areaProperties,
    flushPendingWrites: writes.flush,
    stagedWriteCount: writes.stagedCount,
    stagedEditRevision: writes.editRevision,
    stagedWriteError: writes.stagedError,
    stagedValidationBlocked: writes.validationBlocked,
    cancelBackgroundOperation: composed.cancelBackgroundOperation,
    closeMapResourceDialog: composed.closeMapResourceDialog,
    cloneArmyDefinition: writes.defer(composed.cloneArmyDefinition, false),
    cloneCardDefinition: writes.defer(composed.cloneCardDefinition, false),
    createScenario: writes.defer(composed.createScenario, false),
    manageProjectMap: (payload: Parameters<typeof composed.manageProjectMap>[0]) => payload.action === "rename"
      ? queueMapRename(payload) : composed.manageProjectMap(payload),
    clearMapWrapXEditError: composed.clearMapWrapXEditError,
    clearTopologyEditError: composed.clearTopologyEditError,
    clearRasterEditError: composed.clearRasterEditError,
    clearScenarioEditError: composed.clearScenarioEditError,
    clearProjectSession: composed.clearProjectSession,
    connectionMode: composed.connectionMode,
    countryEditError: composed.countryEditError,
    countryEditMessage: composed.countryEditMessage,
    countryAllianceEditSupported: composed.countryAllianceEditSupported,
    countryEditSupported: composed.countryEditSupported,
    countryStructurePlans: composed.countryStructurePlans,
    dialogueEditError: composed.dialogueEditError,
    dialogueEditMessage: composed.dialogueEditMessage,
    dialogueEditSupported: composed.dialogueEditSupported,
    diplomacyEditError: composed.diplomacyEditError,
    diplomacyEditMessage: composed.diplomacyEditMessage,
    diplomacyEditSupported: composed.diplomacyEditSupported,
    deployPlan: composed.deployPlan,
    deployResult: composed.deployResult,
    mapResourceDialogMode: composed.mapResourceDialogMode,
    mapPreviewRequest: composed.mapPreviewRequest,
    errorMessage: composed.errorMessage,
    globalErrorMessage: composed.globalErrorMessage,
    setGlobalError: composed.setGlobalError,
    areaEditMessage: composed.areaEditMessage,
    eventEditMessage: composed.eventEditMessage,
    eventEditError: composed.eventEditError,
    eventEditSupported: composed.eventEditSupported,
    eventTriggerSupported: composed.eventTriggerSupported,
    eventMediaSupported: composed.eventMediaSupported,
    eventPopupLayoutSupported: composed.eventPopupLayoutSupported,
    exportProjectArtifact: composed.exportProjectArtifact,
    exportImportedMapResources: composed.exportImportedMapResources,
    exportCurrentProjectMapResources: composed.exportCurrentProjectMapResources,
    exportCurrentGameProject: composed.exportCurrentGameProject,
    findScenarioArtifactByPath: composed.findScenarioArtifactByPath,
    projectArtifactForScenario: (...args: Parameters<typeof composed.projectArtifactForScenario>) => {
      const artifact = composed.projectArtifactForScenario(...args);
      return artifact ? journal.display.value.maps[artifact.importId] ?? artifact : artifact;
    },
    exportManagedResource: composed.exportManagedResource,
    exportAssetLibraryItem: composed.exportAssetLibraryItem,
    exportResult: composed.exportResult,
    hasErrors: composed.hasErrors,
    importedArtifact: computed(() => core.importedArtifact.value
      ? journal.display.value.maps[core.importedArtifact.value.importId] ?? core.importedArtifact.value : null),
    importedEventArtifacts: computed(() => Object.values(journal.display.value.events)),
    importedEventArtifact: computed(() => core.importedEventArtifact.value
      ? journal.display.value.events[core.importedEventArtifact.value.importId] ?? core.importedEventArtifact.value : null),
    importedBattleEntryCandidateArtifacts: composed.importedBattleEntryCandidateArtifacts,
    importedProjectArtifacts: computed(() => core.importedProjectArtifacts.value.map(artifact => journal.display.value.maps[artifact.importId] ?? artifact)),
    currentProjectMapArtifact: computed(() => {
      const artifact = core.currentProjectMapArtifact.value;
      return artifact ? journal.display.value.maps[artifact.importId] ?? artifact : artifact;
    }),
    mapNavigationArtifacts: computed(() => core.mapNavigationArtifacts.value.map(artifact => journal.display.value.maps[artifact.importId] ?? artifact)),
    importedScenarioArtifact: computed(() => core.importedScenarioArtifact.value
      ? journal.display.value.scenarios[core.importedScenarioArtifact.value.importId] ?? core.importedScenarioArtifact.value : null),
    importedScenarioArtifacts: computed(() => Object.values(journal.scenarios.value)),
    managedResources: composed.managedResources,
    resourceCatalogRefreshing: composed.resourceCatalogRefreshing,
    resourceCatalogError: composed.resourceCatalogError,
    projectCapabilities: composed.projectCapabilities,
    projectCapability: composed.projectCapability,
    scenarioCreateCapability: composed.scenarioCreateCapability,
    lastSessionRestore: composed.lastSessionRestore,
    acceptMapEditorHandoff: composed.acceptMapEditorHandoff,
    importProjectArtifact: composed.importProjectArtifact,
    isScenarioImportDirty: (importId: string) => journal.summary.value?.dirtyImportIds.includes(importId) ?? false,
    ensureModuleResources: composed.ensureModuleResources,
    refreshProjectMaps: writes.defer(composed.refreshProjectMaps, false, { priority: "idle" }),
    preloadWorkspaceResources: composed.preloadWorkspaceResources,
    activateCachedModuleResources: composed.activateCachedModuleResources,
    workspacePreloadProgress: composed.workspacePreloadProgress,
    mapResourceLoadState: composed.mapResourceLoadState,
    loadAllScenarioResources: composed.loadAllScenarioResources,
    loadScenarioModeResources: composed.loadScenarioModeResources,
    loadScenarioResource: writes.defer(composed.loadScenarioResource, false, { history: "none" }),
    operationWarnings: composed.operationWarnings,
    openMapResourceDialog: composed.openMapResourceDialog,
    openProject: composed.openProject,
    publishProjectOpenResult: composed.publishProjectOpenResult,
    applyScenarioCountryStructure: writes.defer(composed.applyScenarioCountryStructure, false),
    addScenarioCountry: deferForTarget(composed.addScenarioCountry, 1, scenarioTarget, "addScenarioCountry"),
    removeScenarioCountry: deferForTarget(composed.removeScenarioCountry, 1, scenarioTarget, "removeScenarioCountry"),
    planScenarioCountryStructure: composed.planScenarioCountryStructure,
    planDeployment: composed.planDeployment,
    prepareProjectMapReplacement: composed.prepareProjectMapReplacement,
    planProjectResourcesDeployment: composed.planProjectResourcesDeployment,
    planScenarioResourcesDeployment: composed.planScenarioResourcesDeployment,
    applyProjectMapEdits: composed.applyProjectMapEdits,
    clearDeploymentPlan: composed.clearDeploymentPlan,
    ready: composed.ready,
    rasterEditError: composed.rasterEditError,
    rasterEditMessage: composed.rasterEditMessage,
    rasterEditSupported: composed.rasterEditSupported,
    reassignAreaCells: deferForTarget(composed.reassignAreaCells, 2, mapTarget),
    resizeMap: writes.defer(composed.resizeMap, false),
    setMapWrapX: deferForTarget(composed.setMapWrapX, 1, mapTarget, "setMapWrapX"),
    replaceMapPresentation: writes.defer(composed.replaceMapPresentation, false, { kind: "replaceMapPresentation" }),
    replaceMapAnnotations: writes.defer(composed.replaceMapAnnotations, false, { kind: "replaceMapAnnotations" }),
    putMapAnnotationAsset: writes.defer(composed.putMapAnnotationAsset, false),
    replaceMapPresentationAsset: writes.defer(composed.replaceMapPresentationAsset, false),
    replaceScenarioAreaObjects: deferForTarget(composed.replaceScenarioAreaObjects, 2, scenarioTarget, "replaceScenarioAreaObjects"),
    applyScenarioAreaBatch: deferForTarget(composed.applyScenarioAreaBatch, 1, scenarioTarget, "applyScenarioAreaBatch"),
    setScenarioAreaCountry: deferForTarget(composed.setScenarioAreaCountry, 2, scenarioTarget, "setScenarioAreaCountry"),
    setScenarioAreaEnabled: deferForTarget(composed.setScenarioAreaEnabled, 2, scenarioTarget, "setScenarioAreaEnabled"),
    paintScenarioAreas: deferForTarget(composed.paintScenarioAreas, 2, scenarioTarget, "paintScenarioAreas"),
    replaceScenarioDialogues: deferForTarget(composed.replaceScenarioDialogues, 1, scenarioTarget, "replaceScenarioDialogues"),
    replaceScenarioDialoguesAndLocalizations: deferForTarget(composed.replaceScenarioDialoguesAndLocalizations, 2, scenarioTarget, "replaceScenarioDialoguesAndLocalizations"),
    replaceScenarioDiplomacy: deferForTarget(composed.replaceScenarioDiplomacy, 1, scenarioTarget, "replaceScenarioDiplomacy"),
    setScenarioMaintenance,
    setScenarioTaxRules: deferForTarget(composed.setScenarioTaxRules, 1, scenarioTarget, "setScenarioTaxRules"),
    queryScenarioTaxTable: composed.queryScenarioTaxTable,
    applyScenarioTaxBatch: writes.defer(composed.applyScenarioTaxBatch, false, { kind: "applyScenarioTaxBatch" }),
    applyMapEconomyBatch: writes.defer(composed.applyMapEconomyBatch, false, { kind: "applyMapEconomyBatch" }),
    setScenarioWorldWrap,
    replaceEventScenario: deferForTarget(composed.replaceEventScenario, 2, eventTarget, "replaceEventScenario"),
    appendEventScenarios: deferForTarget(composed.appendEventScenarios, 1, eventTarget, "appendEventScenarios"),
    setEventTrigger: deferForTarget(composed.setEventTrigger, 3, eventTarget, "setEventTrigger"),
    replaceEventPopupLayout: deferForTarget(composed.replaceEventPopupLayout, 1, eventTarget, "replaceEventPopupLayout"),
    replaceCardUiLayout: writes.defer(composed.replaceCardUiLayout, false, { kind: "replaceCardUiLayout" }),
    replaceMainHudLayout: writes.defer(composed.replaceMainHudLayout, false, { kind: "replaceMainHudLayout" }),
    replaceMainMenuBackgrounds: writes.defer(composed.replaceMainMenuBackgrounds, false),
    restoreMainMenuBackgrounds: writes.defer(composed.restoreMainMenuBackgrounds, false),
    replaceMainMenuTitleAtlases: writes.defer(composed.replaceMainMenuTitleAtlases, false),
    restoreMainMenuTitleAtlases: writes.defer(composed.restoreMainMenuTitleAtlases, false),
    setMainMenuLayout: writes.defer(composed.setMainMenuLayout, false, { kind: "setMainMenuLayout" }),
    putMainMenuElementVisual: writes.defer(composed.putMainMenuElementVisual, false),
    restoreMainMenuElementVisual: writes.defer(composed.restoreMainMenuElementVisual, false),
    addGeneralPortrait: writes.defer(composed.addGeneralPortrait, false),
    replaceGeneralPortrait: writes.defer(composed.replaceGeneralPortrait, false),
    putCountryVisualSprite: writes.defer(composed.putCountryVisualSprite, false),
    removeCountryVisualSprite: writes.defer(composed.removeCountryVisualSprite, false),
    putCardVisual: writes.defer(composed.putCardVisual, false),
    putCountryFlagVisual: writes.defer(composed.putCountryFlagVisual, false),
    addCommanderDefinition: writes.defer(composed.addCommanderDefinition, false),
    importCommanderBundle: writes.defer(composed.importCommanderBundle, null),
    clearCommanderDefinitionEditError: composed.clearCommanderDefinitionEditError,
    replaceCommanderDefinition: writes.defer(composed.replaceCommanderDefinition, false, { kind: "replaceCommanderDefinition" }),
    renameCommanderIdentity: writes.defer(composed.renameCommanderIdentity, false),
    replaceCampaignCardCompleteImage: writes.defer(composed.replaceCampaignCardCompleteImage, false),
    putConquestButtonVisual: writes.defer(composed.putConquestButtonVisual, false),
    putConquestBackground: writes.defer(composed.putConquestBackground, false),
    setCampaignCardComposition: writes.defer(composed.setCampaignCardComposition, false, { kind: "setCampaignCardComposition" }),
    saveCampaignCardComposition: writes.defer(composed.saveCampaignCardComposition, false),
    replaceBattleEntryButton: writes.defer(composed.replaceBattleEntryButton, false),
    replaceBattleEntryTitle: writes.defer(composed.replaceBattleEntryTitle, false),
    generateBattleEntryTitle: writes.defer(composed.generateBattleEntryTitle, false),
    removeOrphanBattleEntrySprites: writes.defer(composed.removeOrphanBattleEntrySprites, false),
    replaceBattlePresentation: writes.defer(composed.replaceBattlePresentation, false, { kind: "replaceBattlePresentation" }),
    replaceBattleGlobalRules: writes.defer(composed.replaceBattleGlobalRules, false, { kind: "replaceBattleGlobalRules" }),
    replaceConquestGlobalRules: writes.defer(composed.replaceConquestGlobalRules, false, { kind: "replaceConquestGlobalRules" }),
    replaceConquestDisplayOrder: writes.defer(composed.replaceConquestDisplayOrder, false, { kind: "replaceConquestDisplayOrder" }),
    replaceConquestCountrySelectStyle: writes.defer(composed.replaceConquestCountrySelectStyle, false, { kind: "replaceConquestCountrySelectStyle" }),
    replaceBattlePanelCover: writes.defer(composed.replaceBattlePanelCover, false),
    replaceAppIcons: writes.defer(composed.replaceAppIcons, false),
    replaceAppNames: writes.defer(composed.replaceAppNames, false, { kind: "replaceAppNames" }),
    replaceAppBuildIdentity: writes.defer(composed.replaceAppBuildIdentity, false, { kind: "replaceAppBuildIdentity" }),
    replaceMedalRules: writes.defer(composed.replaceMedalRules, false, { kind: "replaceMedalRules" }),
    patchStringTableValues: writes.defer(composed.patchStringTableValues, false, { kind: "patchStringTableValues" }),
    mutateAssetLibrary: writes.defer(composed.mutateAssetLibrary, false),
    createEventDocument: writes.defer(composed.createEventDocument, false),
    putEventAsset: deferForTarget(composed.putEventAsset, 3, eventTarget),
    putArmyDefinition: writes.defer(composed.putArmyDefinition, false, { kind: "putArmyDefinition" }),
    setArmyDefinitionSprite: writes.defer(composed.setArmyDefinitionSprite, false, { kind: "setArmyDefinitionSprite" }),
    setArmyCombatRules: writes.defer(composed.setArmyCombatRules, false, { kind: "setArmyCombatRules" }),
    putCardDefinition: writes.defer(composed.putCardDefinition, false, { kind: "putCardDefinition" }),
    reorderCardDefinitions: writes.defer(composed.reorderCardDefinitions, false, { kind: "reorderCardDefinitions" }),
    putCardUiAsset: writes.defer(composed.putCardUiAsset, false),
    putCardUiTitleAssets: writes.defer(composed.putCardUiTitleAssets, false),
    generateCardUiTitleAssets: writes.defer(composed.generateCardUiTitleAssets, false),
    putMainHudAsset: writes.defer(composed.putMainHudAsset, false),
    putBattleMusic: writes.defer(composed.putBattleMusic, false),
    putSoundEffect: writes.defer(composed.putSoundEffect, false),
    removeBattleMusic: writes.defer(composed.removeBattleMusic, false),
    restoreBattleMusic: writes.defer(composed.restoreBattleMusic, false),
    putScopedBattleMusic: writes.defer(composed.putScopedBattleMusic, false),
    removeScopedBattleMusic: writes.defer(composed.removeScopedBattleMusic, false),
    replaceMapDisplay: writes.defer(composed.replaceMapDisplay, false, { kind: "replaceMapDisplay" }),
    createCountry: writes.defer(composed.createCountry, false),
    replaceCountryProfiles: writes.defer(composed.replaceCountryProfiles, false, { kind: "replaceCountryProfiles" }),
    replaceGameplayRules: (project: GameplayRules, icon?: GameplayIconUpload, baseline: GameplayRules | null = journal.display.value.gameplayRules) => queueGameplayRules(project, icon, baseline),
    setGameplayCardCosts: writes.defer(composed.setGameplayCardCosts, false, { kind: "setGameplayCardCosts", failureMessage: gameplayFailure }),
    replaceMapObjectScale: writes.defer(composed.replaceMapObjectScale, false, { kind: "replaceMapObjectScale" }),
    updateMapObjectPlacements: writes.defer(composed.updateMapObjectPlacements, false, { kind: "updateMapObjectPlacements" }),
    putScenarioCountry: deferForTarget(composed.putScenarioCountry, 2, scenarioTarget, "putScenarioCountry"),
    setScenarioCountriesAlliance: deferForTarget(composed.setScenarioCountriesAlliance, 2, scenarioTarget, "setScenarioCountriesAlliance"),
    removeArmyDefinition: writes.defer(composed.removeArmyDefinition, false),
    removeArmyCountry: writes.defer(composed.removeArmyCountry, false),
    removeCardDefinition: writes.defer(composed.removeCardDefinition, false),
    removeCardUiAsset: writes.defer(composed.removeCardUiAsset, false),
    removeCardUiTitleAssets: writes.defer(composed.removeCardUiTitleAssets, false),
    removeMainHudAsset: writes.defer(composed.removeMainHudAsset, false),
    removeEventAsset: deferForTarget(composed.removeEventAsset, 1, eventTarget),
    deleteScenario: writes.defer(composed.deleteScenario, false),
    resetScenarioToImportedSnapshot: writes.defer(composed.resetScenarioToImportedSnapshot, false),
    switchScenarioMap: writes.defer(composed.switchScenarioMap, false),
    resetMedalRules: writes.defer(composed.resetMedalRules, false),
    redo: async () => {
      if (core.shell.activeModuleId === "asset-library") await globalLibrary.redo();
      else if (writes.redoStaged()) return;
      else await writes.defer(composed.redo, undefined, { kind: "redo" })();
    },
    reportRasterEditError: composed.reportRasterEditError,
    reportTopologyEditError: composed.reportTopologyEditError,
    refreshSummary: composed.refreshSummary,
    refreshProjectSessions: composed.refreshProjectSessions,
    refreshWorkingCopyRecovery: composed.refreshWorkingCopyRecovery,
    recoveryBusyEntryId: composed.recoveryBusyEntryId,
    recoveryError: composed.recoveryError,
    recoveryRefreshing: composed.recoveryRefreshing,
    projectArtifactsById: computed(() => journal.display.value.maps),
    battleEntryCandidateArtifactsById: composed.battleEntryCandidateArtifactsById,
    projectSessions: composed.projectSessions,
    lastCheckpointReceipt: composed.lastCheckpointReceipt,
    checkpointError: composed.checkpointError,
    eventArtifactsById: computed(() => journal.display.value.events),
    sessionError: composed.sessionError,
    sessionRefreshing: composed.sessionRefreshing,
    sessionRestoreBusyId: composed.sessionRestoreBusyId,
    restoreProjectSession: composed.restoreProjectSession,
    resolveWorkingCopyRecovery: composed.resolveWorkingCopyRecovery,
    save: async () => {
      if (globalLibrary.writeError && !await globalLibrary.retry()) return;
      if (!await globalLibrary.flush()) return;
      const saved = await composed.saveCheckpoint();
      if (saved && !writes.stagedCount.value && composed.lastCheckpointReceipt.value) {
        autosave.markSaved(composed.lastCheckpointReceipt.value.savedAtUnixMs);
      }
    },
    saveCheckpoint: composed.saveCheckpoint,
    captureDrafts: composed.captureDrafts,
    checkpointSaving: composed.checkpointSaving,
    saveProjectImport: async (importId: string) => {
      try { await composed.waitForMapCompatibility(); }
      catch (error) { core.setGlobalError(error instanceof Error ? error.message : String(error)); return false; }
      return queueMapCheckpoint(importId);
    },
    saveManagedResource: writes.defer(composed.saveManagedResource, false),
    saveScenarioImport: writes.defer(composed.saveScenarioImport, false),
    scenarioArtifactsById: computed(() => journal.display.value.scenarios),
    scenarioCatalogFailures: composed.scenarioCatalogFailures,
    scenarioCatalogLoading: composed.scenarioCatalogLoading,
    scenarioCatalogProgress: composed.scenarioCatalogProgress,
    scenarioEditError: composed.scenarioEditError,
    scenarioEditMessage: composed.scenarioEditMessage,
    scenarioEditSupported: composed.scenarioEditSupported,
    scenarioAreaCountryEditSupported: composed.scenarioAreaCountryEditSupported,
    scenarioRuleError: composed.scenarioRuleError,
    scenarioRuleMessage: composed.scenarioRuleMessage,
    scenarioRuleMessages: composed.scenarioRuleMessages,
    scenarioRuleMessageFor: composed.scenarioRuleMessageFor,
    scenarioResources: composed.scenarioResources,
    semanticHistoryIssue: composed.semanticHistoryIssue,
    selectImportedMap: composed.selectImportedMap,
    selectedImportedMap: computed(() => {
      const selected = core.selectedImportedMap.value;
      const importId = core.importedArtifact.value?.importId;
      return selected && importId ? journal.display.value.maps[importId]?.maps.find(map => map.mapId === selected.mapId) ?? selected : selected;
    }),
    selectedMapArea: computed(() => {
      const area = core.selectedMapArea.value;
      const target = mapTarget();
      return area && target ? { ...area, ...journal.areaProperties(target.importId, target.mapId)[area.id] } : area;
    }),
    selectMapArea: composed.selectMapArea,
    setArmyDefinitionCountries: writes.defer(composed.setArmyDefinitionCountries, false),
    setCardDefinitionCountries: writes.defer(composed.setCardDefinitionCountries, false),
    setAreaEdgeBlocked: deferForTarget(composed.setAreaEdgeBlocked, 3, mapTarget, "setAreaEdgeBlocked"),
    setAreaPassage: writes.defer(composed.setAreaPassage, false, { kind: "setAreaPassage" }),
    setAreaLink: writes.defer(composed.setAreaLink, false, { kind: "setAreaLink" }),
    setAreaPhysicalEdge: deferForTarget(composed.setAreaPhysicalEdge, 3, mapTarget),
    summary: computed(() => {
      const summary = journal.summary.value;
      return summary && core.shell.activeModuleId === "asset-library"
        ? { ...summary, canUndo: globalLibrary.canUndo, canRedo: globalLibrary.canRedo } : summary;
    }),
    projectSessionGeneration: composed.projectSessionGeneration,
    topologyEditError: composed.topologyEditError,
    topologyEditMessage: composed.topologyEditMessage,
    topologyEditSupported: composed.topologyEditSupported,
    physicalTopologyEditSupported: composed.physicalTopologyEditSupported,
    undo: async () => {
      if (core.shell.activeModuleId === "asset-library") await globalLibrary.undo();
      else {
        const previous = writes.stagedError.value;
        if (!writes.undoStaged()) {
          await writes.defer(composed.undo, undefined, { kind: "undo" })();
          return;
        }
        if (previous && !writes.stagedCount.value && core.checkpointError.value === previous) {
          core.checkpointError.value = "";
          if (core.errorMessage.value === previous) core.errorMessage.value = "";
          if (autosave.status === "error" && autosave.lastError === previous) autosave.markIdle();
        }
      }
    },
    usePreviewWorkspace: composed.usePreviewWorkspace,
    validate: composed.validate,
    validationIsStale: composed.validationIsStale,
    validationIssues: composed.validationIssues,
    validationSnapshot: composed.validationSnapshot,
    workingCopyRecovery: composed.workingCopyRecovery,
    viewportChunkCount: composed.viewportChunkCount,
    viewportPointer: composed.viewportPointer,
    viewportZoom: composed.viewportZoom,
    updateViewportPointer: composed.updateViewportPointer,
    updateViewportView: composed.updateViewportView,
    updateSelectedArea: deferForTarget(composed.updateSelectedArea, 1, areaTarget, "updateSelectedArea"),
  };
});
