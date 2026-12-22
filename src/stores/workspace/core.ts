import { computed, ref, shallowRef, watch } from "vue";
import { resetMapVisualSourceCache } from "../../rendering/map-visual-source-cache";
import { reconcileScenarioResourcePaths } from "./shared";
import { invalidateChangedPreviews } from "../../services/preview-revisions";
import { isTauriRuntime } from "../../services/tauri-client";
import type { ViewportArea, ViewportPoint } from "../../services/viewport-patch";
import type { LocalizableMessage, TranslationParams } from "../../i18n/contracts";
import { appLogger } from "../../services/app-logger";
import { commandErrorMessage } from "../../i18n/command-error";
import { BATTLE_PRESENTATION_IMPORT_ID } from "../../features/battle-presentation/model";
import type { CanonicalArmyDefinitionCatalog, CanonicalAssetLibraryProject, CanonicalCardDefinitionCatalog, CanonicalCardUiProject, CanonicalAppIconProject, CanonicalAppNameProject, CanonicalAppBuildIdentityProject, CanonicalMedalRulesProject, CanonicalStringTableProject, CanonicalMainHudProject, CanonicalMainMenuBackgroundProject, CanonicalMainMenuTitleAtlasProject, CanonicalGeneralPortraitProject, CanonicalCountryVisualProject, CanonicalCountryProfileProject, CanonicalCommanderDefinitionProject, CanonicalCommanderReferenceIndex, CanonicalMapDisplayProject, CanonicalMapObjectScaleProject, CanonicalCampaignCardAtlasProject, CanonicalBattleEntryAtlasProject, CanonicalBattleMusicProject, CanonicalBattlePresentationProject, CanonicalConquestListProject, CapabilityEntry, ChangeSet, DeployPlan, DeployResult, ExportResult, ImportPreview, ImportedMapSummary, ManagedProjectResourceDescriptor, OperationAccepted, OperationProgress, ModOrphanRemovalReceipt, ModOrphanResourceScan, MumuDeviceDescriptor, ProjectSessionOverview, ProjectSessionRestoreResult, ScenarioCountryStructurePlan, ScenarioResourceDescriptor, ScenarioRuntimeIdentityReport, ProjectSummary, RemakeBuildTargetAbi, RemakeBuildVariant, ValidationIssue, WorkingCopyRecoveryOverview } from "../../types/contracts";
import { useShellStore } from "../shell";
import { useBuildEnvironmentStore } from "../build-environment";
import { SEMANTIC_HISTORY_ISSUE_CODES, COUNTRY_DEFINITIONS_IMPORT_ID, COUNTRY_PROFILES_IMPORT_ID, CARD_UI_IMPORT_ID, MAIN_HUD_IMPORT_ID, MAIN_MENU_BACKGROUNDS_IMPORT_ID, MAIN_MENU_TITLE_ATLASES_IMPORT_ID, GENERAL_PORTRAITS_IMPORT_ID, COUNTRY_VISUALS_IMPORT_ID, COMMANDER_DEFINITIONS_IMPORT_ID, COMMANDER_REFERENCE_INDEX_RESOURCE_ID, CAMPAIGN_CARD_ATLASES_IMPORT_ID, BATTLE_ENTRY_ATLASES_IMPORT_ID, BATTLE_MUSIC_IMPORT_ID, MAP_DISPLAY_IMPORT_ID, MAP_OBJECT_SCALE_IMPORT_ID, ASSET_LIBRARY_IMPORT_ID, APP_ICONS_IMPORT_ID, APP_NAMES_IMPORT_ID, APP_BUILD_IDENTITY_IMPORT_ID, MEDAL_RULES_IMPORT_ID, STRING_TABLES_IMPORT_ID, resolveMapCapability, importFingerprint, artifactPathKey, projectAssetsPath, patchScenarioArtifact, patchProjectArtifact, localizableError, sameStringArray } from "./shared";
import type { ValidationSnapshot, ScenarioCatalogProgress, ScenarioCatalogFailure, WorkspaceCheckpointReceipt } from "./shared";

export function createWorkspaceCore() {
  const acknowledgedProjectMapState = shallowRef<import("../../types/contracts").ProjectMapResourceState | null>(null);
  const projectMapNameOverrides = new Map<number, string>();
  const shell = useShellStore();
  const buildEnvironment = useBuildEnvironmentStore();
  const summary = shallowRef<ProjectSummary | null>(null);
  const projectSessionGeneration = ref(0);
  const lastCheckpointReceipt = shallowRef<WorkspaceCheckpointReceipt | null>(null);
  const checkpointError = ref("");
  const mapResourceDialogMode = ref<"manage" | "import" | "export" | null>(null);
  const mapPreviewRequest = shallowRef<{ importId: string; mapId: number; sequence: number } | null>(null);
  let mapPreviewSequence = 0;
  const busyAction = ref<string | null>(null);
  const globalErrorMessage = shallowRef<LocalizableMessage | null>(null);
  const errorMessage = computed({
    get: () => globalErrorMessage.value?.message ?? "",
    set: (value: string) => {
      globalErrorMessage.value = localizableError(value);
    }
  });
  const areaEditMessage = shallowRef<LocalizableMessage | null>(null);
  const topologyEditMessage = shallowRef<LocalizableMessage | null>(null);
  const rasterEditMessage = shallowRef<LocalizableMessage | null>(null);
  const areaEditError = computed(() => areaEditMessage.value?.message ?? "");
  const topologyEditError = computed(() => topologyEditMessage.value?.message ?? "");
  const rasterEditError = computed(() => rasterEditMessage.value?.message ?? "");
  const scenarioEditMessage = shallowRef<LocalizableMessage | null>(null);
  const scenarioEditError = computed(() => scenarioEditMessage.value?.message ?? "");
  const scenarioRuleMessage = shallowRef<LocalizableMessage | null>(null);
  const scenarioRuleError = computed(() => scenarioRuleMessage.value?.message ?? "");
  const scenarioRuleMessages = shallowRef<
    Readonly<Record<string, LocalizableMessage | null>>
  >({});
  const dialogueEditMessage = shallowRef<LocalizableMessage | null>(null);
  const dialogueEditError = computed(() => dialogueEditMessage.value?.message ?? "");
  const diplomacyEditMessage = shallowRef<LocalizableMessage | null>(null);
  const diplomacyEditError = computed(() => diplomacyEditMessage.value?.message ?? "");
  const countryEditMessage = shallowRef<LocalizableMessage | null>(null);
  const countryEditError = computed(() => countryEditMessage.value?.message ?? "");
  const armyDefinitionEditMessage = shallowRef<LocalizableMessage | null>(null);
  const armyDefinitionEditError = computed(
    () => armyDefinitionEditMessage.value?.message ?? ""
  );
  const cardDefinitionEditMessage = shallowRef<LocalizableMessage | null>(null);
  const cardDefinitionEditError = computed(
    () => cardDefinitionEditMessage.value?.message ?? ""
  );
  const eventEditMessage = shallowRef<LocalizableMessage | null>(null);
  const eventEditError = computed(() => eventEditMessage.value?.message ?? "");
  const validationIssues = shallowRef<ValidationIssue[]>([]);
  const operationWarnings = shallowRef<ValidationIssue[]>([]);
  const semanticHistoryIssue = shallowRef<ValidationIssue | null>(null);
  const lastAppliedChangeSet = shallowRef<ChangeSet | null>(null);
  const validationSnapshot = shallowRef<ValidationSnapshot | null>(null);
  const importedArtifact = shallowRef<ImportPreview | null>(null);
  const projectArtifactsById = shallowRef<Readonly<Record<string, ImportPreview>>>({});
  const battleEntryCandidateArtifactsById = shallowRef<
    Readonly<Record<string, ImportPreview>>
  >({});
  const mapWrapXEditMessage = shallowRef<LocalizableMessage | null>(null);
  const mapWrapXEditError = computed(() => mapWrapXEditMessage.value?.message ?? "");
  const mapPresentationEditMessage = shallowRef<LocalizableMessage | null>(null);
  const mapPresentationEditError = computed(
    () => mapPresentationEditMessage.value?.message ?? ""
  );
  const importedScenarioArtifact = shallowRef<ImportPreview | null>(null);
  const scenarioResources = shallowRef<readonly ScenarioResourceDescriptor[]>([]);
  const managedResources = shallowRef<readonly ManagedProjectResourceDescriptor[]>([]);
  const projectCapabilities = shallowRef<readonly CapabilityEntry[]>([]);
  const armyDefinitions = shallowRef<CanonicalArmyDefinitionCatalog | null>(null);
  const cardDefinitions = shallowRef<CanonicalCardDefinitionCatalog | null>(null);
  const cardUi = shallowRef<CanonicalCardUiProject | null>(null);
  const cardUiEditMessage = shallowRef<LocalizableMessage | null>(null);
  const cardUiEditError = computed(() => cardUiEditMessage.value?.message ?? "");
  const mainHud = shallowRef<CanonicalMainHudProject | null>(null);
  const mainHudEditMessage = shallowRef<LocalizableMessage | null>(null);
  const mainHudEditError = computed(() => mainHudEditMessage.value?.message ?? "");
  const mainMenuBackgrounds = shallowRef<CanonicalMainMenuBackgroundProject | null>(null);
  const mainMenuTitleAtlases = shallowRef<CanonicalMainMenuTitleAtlasProject | null>(null);
  const generalPortraits = shallowRef<CanonicalGeneralPortraitProject | null>(null);
  const countryVisuals = shallowRef<CanonicalCountryVisualProject | null>(null);
  const countryProfiles = shallowRef<CanonicalCountryProfileProject | null>(null);
  const gameplayRules = shallowRef<import("../../types/gameplay-rules").GameplayRules | null>(null);
  const commanderDefinitions = shallowRef<CanonicalCommanderDefinitionProject | null>(null);
  const commanderReferenceIndex = shallowRef<CanonicalCommanderReferenceIndex | null>(null);
  const campaignCardAtlases = shallowRef<CanonicalCampaignCardAtlasProject | null>(null);
  const battleEntryAtlases = shallowRef<CanonicalBattleEntryAtlasProject | null>(null);
  const battleEntryAtlasEditMessage = shallowRef<LocalizableMessage | null>(null);
  const battleEntryAtlasEditError = computed(
    () => battleEntryAtlasEditMessage.value?.message ?? ""
  );
  const battlePresentation = shallowRef<CanonicalBattlePresentationProject | null>(null);
  const conquestList = shallowRef<CanonicalConquestListProject | null>(null);
  const scenarioRuntimeIdentity = shallowRef<ScenarioRuntimeIdentityReport | null>(null);
  const battlePresentationEditMessage = shallowRef<LocalizableMessage | null>(null);
  const battlePresentationEditError = computed(
    () => battlePresentationEditMessage.value?.message ?? ""
  );
  const battleMusic = shallowRef<CanonicalBattleMusicProject | null>(null);
  const mapDisplay = shallowRef<CanonicalMapDisplayProject | null>(null);
  const mapObjectScale = shallowRef<CanonicalMapObjectScaleProject | null>(null);
  const assetLibrary = shallowRef<CanonicalAssetLibraryProject | null>(null);
  const appIcons = shallowRef<CanonicalAppIconProject | null>(null);
  const appNames = shallowRef<CanonicalAppNameProject | null>(null);
  const appBuildIdentity = shallowRef<CanonicalAppBuildIdentityProject | null>(null);
  const medalRules = shallowRef<CanonicalMedalRulesProject | null>(null);
  const stringTables = shallowRef<CanonicalStringTableProject | null>(null);
  const interfaceEditMessage = shallowRef<LocalizableMessage | null>(null);
  const interfaceEditError = computed(() => interfaceEditMessage.value?.message ?? "");
  const assetLibraryEditMessage = shallowRef<LocalizableMessage | null>(null);
  const assetLibraryEditError = computed(
    () => assetLibraryEditMessage.value?.message ?? ""
  );
  const medalRulesEditMessage = shallowRef<LocalizableMessage | null>(null);
  const medalRulesEditError = computed(() => medalRulesEditMessage.value?.message ?? "");
  const stringTablesEditMessage = shallowRef<LocalizableMessage | null>(null);
  const stringTablesEditError = computed(() => stringTablesEditMessage.value?.message ?? "");
  const generalPortraitEditMessage = shallowRef<LocalizableMessage | null>(null);
  const generalPortraitEditError = computed(
    () => generalPortraitEditMessage.value?.message ?? ""
  );
  const countryVisualEditMessage = shallowRef<LocalizableMessage | null>(null);
  const countryVisualEditError = computed(
    () => countryVisualEditMessage.value?.message ?? ""
  );
  const commanderDefinitionEditMessage = shallowRef<LocalizableMessage | null>(null);
  const commanderDefinitionEditError = computed(
    () => commanderDefinitionEditMessage.value?.message ?? ""
  );
  const workingCopyRecovery = shallowRef<WorkingCopyRecoveryOverview>({
    revision: 0,
    items: [],
    checkpointIssues: []
  });
  const recoveryBusyEntryId = ref<string | null>(null);
  const recoveryRefreshing = ref(false);
  const recoveryError = ref("");
  const scenarioArtifactsById = shallowRef<Readonly<Record<string, ImportPreview>>>({});
  const scenarioCatalogProgress = shallowRef<ScenarioCatalogProgress | null>(null);
  const scenarioCatalogFailures = shallowRef<readonly ScenarioCatalogFailure[]>([]);
  const countryStructurePlans = shallowRef<readonly ScenarioCountryStructurePlan[]>([]);
  const importedEventArtifact = shallowRef<ImportPreview | null>(null);
  const eventArtifactsById = shallowRef<Readonly<Record<string, ImportPreview>>>({});
  const projectSessions = shallowRef<ProjectSessionOverview>({ revision: 0, sessions: [] });
  const sessionRefreshing = ref(false);
  const sessionRestoreBusyId = ref<string | null>(null);
  const sessionError = ref("");
  const lastSessionRestore = shallowRef<ProjectSessionRestoreResult | null>(null);

  const activeImportedMapId = ref<number | null>(null);
  const selectedMapArea = shallowRef<ViewportArea | null>(null);
  const viewportPointer = shallowRef<ViewportPoint | null>(null);
  const viewportZoom = ref(1);
  const viewportChunkCount = ref(0);
  const mapDataRevisions = shallowRef<Readonly<Record<number, number>>>({});
  const mapGeometryRevisions = shallowRef<Readonly<Record<number, number>>>({});
  const mapVisualRevisions = shallowRef<Readonly<Record<number, number>>>({});
  const deployPlan = shallowRef<DeployPlan | null>(null);
  const deployResult = shallowRef<DeployResult | null>(null);
  const exportResult = shallowRef<ExportResult | null>(null);
  const backgroundOperation = shallowRef<OperationProgress | null>(null);
  const activeBackgroundOperationId = ref<string | null>(null);
  const backgroundCancelPending = ref(false);
  const buildAccepted = shallowRef<OperationAccepted | null>(null);
  const buildDialogOpen = ref(false);
  const projectExportDialogOpen = ref(false);
  const projectExportOperation = shallowRef<OperationProgress | null>(null);
  const projectExportActive = computed(() => projectExportOperation.value?.state === "queued"
    || projectExportOperation.value?.state === "running");
  const buildPreparationActive = ref(false);
  const buildPreparationCanceled = ref(false);
  const modOrphanScan = shallowRef<ModOrphanResourceScan | null>(null);
  const modOrphanRemoval = shallowRef<ModOrphanRemovalReceipt | null>(null);
  const mumuDevices = shallowRef<readonly MumuDeviceDescriptor[]>([]);
  const mumuDiscoveryPending = ref(false);
  const mumuDiscoveryAttempted = ref(false);
  const mumuDeviceErrorMessage = shallowRef<LocalizableMessage | null>(null);
  const mumuDeviceError = computed({
    get: () => mumuDeviceErrorMessage.value?.message ?? "",
    set: (value: string) => {
      mumuDeviceErrorMessage.value = localizableError(value);
    }
  });
  const mumuAcceptanceEnabled = ref(false);
  const selectedMumuTargetId = ref<string | null>(null);
  const remakeBuildVariant = computed<RemakeBuildVariant>(() => "coexist");
  const remakeBuildTargetAbi = computed<RemakeBuildTargetAbi>(() => "universal");
  const connectionMode = ref<"tauri" | "preview">(isTauriRuntime() ? "tauri" : "preview");


  function resetMumuState(): void {
    mumuDevices.value = [];
    mumuDiscoveryPending.value = false;
    mumuDiscoveryAttempted.value = false;
    mumuDeviceError.value = "";
    mumuAcceptanceEnabled.value = false;
    selectedMumuTargetId.value = null;
  }

  function resetModSlimmingState(): void {
    modOrphanScan.value = null;
    modOrphanRemoval.value = null;
    buildDialogOpen.value = false;
    projectExportDialogOpen.value = false;
    projectExportOperation.value = null;
  }

  function setGlobalError(
    source: string | LocalizableMessage,
    messageKey?: string,
    messageParams?: TranslationParams
  ): void {
    const nextMessage = localizableError(source, messageKey, messageParams);
    globalErrorMessage.value = nextMessage;
    if (nextMessage?.message) {
      appLogger.error("workspace.ui", "工作区操作进入错误状态", nextMessage.message, {
        message: nextMessage.message,
        messageKey: nextMessage.messageKey ?? null,
        messageParams: nextMessage.messageParams ?? null
      });
    }
  }

  function setMumuDeviceError(
    source: string | LocalizableMessage,
    messageKey?: string,
    messageParams?: TranslationParams
  ): void {
    mumuDeviceErrorMessage.value = localizableError(source, messageKey, messageParams);
  }

  function setAreaEditError(
    source: string | LocalizableMessage,
    messageKey?: string,
    messageParams?: TranslationParams
  ): void {
    areaEditMessage.value = localizableError(source, messageKey, messageParams);
  }

  function setTopologyEditError(
    source: string | LocalizableMessage,
    messageKey?: string,
    messageParams?: TranslationParams
  ): void {
    topologyEditMessage.value = localizableError(source, messageKey, messageParams);
  }

  function setRasterEditError(
    source: string | LocalizableMessage,
    messageKey?: string,
    messageParams?: TranslationParams
  ): void {
    rasterEditMessage.value = localizableError(source, messageKey, messageParams);
  }

  function setMapPresentationEditError(
    source: string | LocalizableMessage,
    messageKey?: string,
    messageParams?: TranslationParams
  ): void {
    mapPresentationEditMessage.value = localizableError(source, messageKey, messageParams);
  }

  function setMapWrapXEditError(
    source: string | LocalizableMessage,
    messageKey?: string,
    messageParams?: TranslationParams
  ): void {
    mapWrapXEditMessage.value = localizableError(source, messageKey, messageParams);
  }

  function setScenarioEditError(
    source: string | LocalizableMessage,
    messageKey?: string,
    messageParams?: TranslationParams
  ): void {
    scenarioEditMessage.value = localizableError(source, messageKey, messageParams);
  }

  function setScenarioRuleError(
    source: string | LocalizableMessage,
    messageKey?: string,
    messageParams?: TranslationParams
  ): void {
    setScenarioRuleErrorFor("world-wrap", source, messageKey, messageParams);
  }

  function setScenarioRuleErrorFor(
    ruleId: string,
    source: string | LocalizableMessage,
    messageKey?: string,
    messageParams?: TranslationParams
  ): void {
    const message = localizableError(source, messageKey, messageParams);
    scenarioRuleMessages.value = {
      ...scenarioRuleMessages.value,
      [ruleId]: message
    };
    if (ruleId === "world-wrap") scenarioRuleMessage.value = message;
  }

  function scenarioRuleMessageFor(ruleId: string): LocalizableMessage | null {
    return scenarioRuleMessages.value[ruleId] ?? null;
  }

  function clearScenarioRuleErrors(): void {
    scenarioRuleMessages.value = {};
    scenarioRuleMessage.value = null;
  }

  function setDialogueEditError(
    source: string | LocalizableMessage,
    messageKey?: string,
    messageParams?: TranslationParams
  ): void {
    dialogueEditMessage.value = localizableError(source, messageKey, messageParams);
  }

  function setDiplomacyEditError(
    source: string | LocalizableMessage,
    messageKey?: string,
    messageParams?: TranslationParams
  ): void {
    diplomacyEditMessage.value = localizableError(source, messageKey, messageParams);
  }

  function setCountryEditError(
    source: string | LocalizableMessage,
    messageKey?: string,
    messageParams?: TranslationParams
  ): void {
    countryEditMessage.value = localizableError(source, messageKey, messageParams);
  }

  function setArmyDefinitionEditError(
    source: string | LocalizableMessage,
    messageKey?: string,
    messageParams?: TranslationParams
  ): void {
    armyDefinitionEditMessage.value = localizableError(source, messageKey, messageParams);
  }

  function setCardDefinitionEditError(
    source: string | LocalizableMessage,
    messageKey?: string,
    messageParams?: TranslationParams
  ): void {
    cardDefinitionEditMessage.value = localizableError(source, messageKey, messageParams);
  }

  function setEventEditError(
    source: string | LocalizableMessage,
    messageKey?: string,
    messageParams?: TranslationParams
  ): void {
    eventEditMessage.value = localizableError(source, messageKey, messageParams);
  }

  function setCardUiEditError(
    source: string | LocalizableMessage,
    messageKey?: string,
    messageParams?: TranslationParams
  ): void {
    cardUiEditMessage.value = localizableError(source, messageKey, messageParams);
  }

  function setMainHudEditError(
    source: string | LocalizableMessage,
    messageKey?: string,
    messageParams?: TranslationParams
  ): void {
    mainHudEditMessage.value = localizableError(source, messageKey, messageParams);
  }

  function setInterfaceEditError(
    source: string | LocalizableMessage,
    messageKey?: string,
    messageParams?: TranslationParams
  ): void {
    interfaceEditMessage.value = localizableError(source, messageKey, messageParams);
  }

  function setAssetLibraryEditError(
    source: string | LocalizableMessage,
    messageKey?: string,
    messageParams?: TranslationParams
  ): void {
    assetLibraryEditMessage.value = localizableError(source, messageKey, messageParams);
  }

  function setMedalRulesEditError(
    source: string | LocalizableMessage,
    messageKey?: string,
    messageParams?: TranslationParams
  ): void {
    medalRulesEditMessage.value = localizableError(source, messageKey, messageParams);
  }

  function setStringTablesEditError(
    source: string | LocalizableMessage,
    messageKey?: string,
    messageParams?: TranslationParams
  ): void {
    stringTablesEditMessage.value = localizableError(source, messageKey, messageParams);
  }

  function setGeneralPortraitEditError(
    source: string | LocalizableMessage,
    messageKey?: string,
    messageParams?: TranslationParams
  ): void {
    generalPortraitEditMessage.value = localizableError(source, messageKey, messageParams);
  }

  function setCountryVisualEditError(
    source: string | LocalizableMessage,
    messageKey?: string,
    messageParams?: TranslationParams
  ): void {
    countryVisualEditMessage.value = localizableError(source, messageKey, messageParams);
  }

  function setCommanderDefinitionEditError(
    source: string | LocalizableMessage,
    messageKey?: string,
    messageParams?: TranslationParams
  ): void {
    commanderDefinitionEditMessage.value = localizableError(source, messageKey, messageParams);
  }

  function clearCommanderDefinitionEditError(): void {
    setCommanderDefinitionEditError("");
  }

  function setBattlePresentationEditError(
    source: string | LocalizableMessage,
    messageKey?: string,
    messageParams?: TranslationParams
  ): void {
    battlePresentationEditMessage.value = localizableError(source, messageKey, messageParams);
  }

  function setBattleEntryAtlasEditError(
    source: string | LocalizableMessage,
    messageKey?: string,
    messageParams?: TranslationParams
  ): void {
    battleEntryAtlasEditMessage.value = localizableError(source, messageKey, messageParams);
  }

  function setManagedResourceEditError(
    importId: string,
    source: string | LocalizableMessage,
    messageKey?: string
  ): void {
    if (importId === BATTLE_ENTRY_ATLASES_IMPORT_ID) {
      setBattleEntryAtlasEditError(source, messageKey);
      return;
    }
    if (importId === BATTLE_PRESENTATION_IMPORT_ID) {
      setBattlePresentationEditError(source, messageKey);
      return;
    }
    if (importId === MEDAL_RULES_IMPORT_ID) {
      setMedalRulesEditError(source, messageKey);
      return;
    }
    if (importId === STRING_TABLES_IMPORT_ID) {
      setStringTablesEditError(source, messageKey);
      return;
    }
    if (importId === GENERAL_PORTRAITS_IMPORT_ID) {
      setGeneralPortraitEditError(source, messageKey);
      return;
    }
    if (importId === ASSET_LIBRARY_IMPORT_ID) {
      setAssetLibraryEditError(source, messageKey);
      return;
    }
    if (importId === COMMANDER_DEFINITIONS_IMPORT_ID) {
      setCommanderDefinitionEditError(source, messageKey);
      return;
    }
    setInterfaceEditError(source, messageKey);
  }

  function publishOperationWarnings(warnings: readonly ValidationIssue[], options: { background?: boolean } = {}): void {
    if (!options.background) operationWarnings.value = warnings.filter((issue) => !(issue.level === "info" && (
      /BACKUP_(?:CREATED|RETAINED)$/u.test(issue.code)
      || ["NATIVE_SOURCE_MIGRATED", "LEGACY_PACKAGE_PRESERVED", "WC2_ARCHIVE_PRESERVED",
        "SCENARIO_XML_CONTROLLED_COPY", "SCENARIO_EVENTS_CONTROLLED_COPY",
        "BATTLE_ENTRY_CANDIDATES_CONTROLLED_COPY", "HANDOFF_IMPORT_REUSED", "HANDOFF_IMPORT_RECOVERED"].includes(issue.code)
    )));
    const issue = warnings.find((candidate) =>
      SEMANTIC_HISTORY_ISSUE_CODES.has(candidate.code)
    );
    if (issue) {
      semanticHistoryIssue.value = {
        ...issue,
        messageParams: issue.messageParams ? { ...issue.messageParams } : undefined
      };
    }
  }

  function clearSemanticHistoryIssue(): void {
    semanticHistoryIssue.value = null;
  }

  const ready = computed(() => summary.value !== null);
  const importedScenarioArtifacts = computed<readonly ImportPreview[]>(() => {
    const artifacts = Object.values(scenarioArtifactsById.value);
    const active = importedScenarioArtifact.value;
    if (active && !artifacts.some((artifact) => artifact.importId === active.importId)) {
      artifacts.push(active);
    }
    return artifacts.sort((left, right) =>
      (left.scenario?.fileName ?? left.artifactPath).localeCompare(
        right.scenario?.fileName ?? right.artifactPath,
        "en-US",
        { numeric: true, sensitivity: "base" }
      )
    );
  });
  const importedProjectArtifacts = computed<readonly ImportPreview[]>(() => {
    const artifacts = Object.values(projectArtifactsById.value);
    const active = importedArtifact.value;
    if (active && !artifacts.some((artifact) => artifact.importId === active.importId)) {
      artifacts.push(active);
    }
    return artifacts.sort((left, right) => left.importId.localeCompare(right.importId, "en-US"));
  });
  const importedBattleEntryCandidateArtifacts = computed<readonly ImportPreview[]>(() =>
    Object.values(battleEntryCandidateArtifactsById.value).sort((left, right) =>
      left.importId.localeCompare(right.importId, "en-US")
    )
  );
  const currentProjectMapArtifact = computed<ImportPreview | null>(() => {
    const root = artifactPathKey(summary.value?.rootPath ?? "").replace(/\/+$/u, "");
    if (!root) return null;
    
    return Object.values(projectArtifactsById.value).reverse().find((artifact) => {
      const path = artifactPathKey(artifact.artifactPath).replace(/\/+$/u, "");
      return path === root || path === `${root}/app/src/main/assets`;
    }) ?? null;
  });
  const mapNavigationArtifacts = computed<readonly ImportPreview[]>(() => {
    const current = currentProjectMapArtifact.value;
    if (!current) return importedProjectArtifacts.value;
    const root = artifactPathKey(summary.value!.rootPath).replace(/\/+$/u, "");
    return importedProjectArtifacts.value.filter((artifact) => {
      const path = artifactPathKey(artifact.artifactPath).replace(/\/+$/u, "");
      return artifact.importId === current.importId
        || (path !== root && path !== `${root}/app/src/main/assets`);
    });
  });
  const importedEventArtifacts = computed<readonly ImportPreview[]>(() => {
    const artifacts = Object.values(eventArtifactsById.value);
    const active = importedEventArtifact.value;
    if (active && !artifacts.some((artifact) => artifact.importId === active.importId)) {
      artifacts.push(active);
    }
    return artifacts.sort((left, right) => left.importId.localeCompare(right.importId, "en-US"));
  });
  const scenarioCatalogLoading = computed(
    () => busyAction.value === "import-scenario-catalog"
      || busyAction.value === "import-scenario-resource"
  );
  const backgroundOperationActive = computed(
    () =>
      backgroundOperation.value?.state === "queued" ||
      backgroundOperation.value?.state === "running"
  );
  const buildOperation = computed(() => {
    const operation = backgroundOperation.value;
    return operation?.operationId.startsWith("build-remake-apk-") ? operation : null;
  });
  const buildOperationActive = computed(
    () => buildPreparationActive.value || buildOperation.value?.state === "queued" || buildOperation.value?.state === "running"
  );

  function showBuildDialog(): void {
    buildDialogOpen.value = true;
  }

  function hideBuildDialog(): void {
    buildDialogOpen.value = false;
  }
  const validationIsStale = computed(() => {
    const project = summary.value;
    const snapshot = validationSnapshot.value;
    if (!project || !snapshot) return false;
    return (
      snapshot.revision !== project.revision ||
      snapshot.importId !== importFingerprint(
        ...importedProjectArtifacts.value,
        ...importedScenarioArtifacts.value,
        ...importedEventArtifacts.value
      )
    );
  });
  const hasErrors = computed(
    () =>
      !validationIsStale.value &&
      validationIssues.value.some((issue) => issue.level === "error")
  );
  const selectedImportedMap = computed<ImportedMapSummary | null>(() => {
    const imported = importedArtifact.value;
    if (!imported) return null;
    return (
      imported.maps.find((map) => map.mapId === activeImportedMapId.value) ?? imported.maps[0] ?? null
    );
  });

  function selectedMapCapability(capability: string): CapabilityEntry | null {
    return resolveMapCapability(importedArtifact.value, selectedImportedMap.value, capability);
  }

  function mapCapability(
    importId: string,
    mapId: number,
    capability: string
  ): CapabilityEntry | null {
    const artifact = projectArtifactsById.value[importId]
      ?? importedProjectArtifacts.value.find((candidate) => candidate.importId === importId);
    const map = artifact?.maps.find((candidate) => candidate.mapId === mapId);
    return resolveMapCapability(artifact, map, capability);
  }

  const mapAreaEditCapability = computed(() => selectedMapCapability("area-property-edit"));
  const mapAreaEditSupported = computed(
    () => mapAreaEditCapability.value?.status === "supported"
  );
  const mapWrapXEditCapability = computed(() => selectedMapCapability("map-wrap-x"));
  const mapWrapXEditSupported = computed(
    () =>
      typeof selectedImportedMap.value?.wrapX === "boolean"
      && mapWrapXEditCapability.value?.status === "supported"
  );
  const mapPresentationEditCapability = computed(() =>
    selectedMapCapability("map-presentation-edit")
  );
  const mapPresentationEditSupported = computed(
    () =>
      Boolean(selectedImportedMap.value?.presentation)
      && mapPresentationEditCapability.value?.status === "supported"
  );
  const topologyEditSupported = computed(
    () => selectedMapCapability("topology-block-edit")?.status === "supported"
  );
  const physicalTopologyEditSupported = computed(
    () => selectedMapCapability("topology-physical-edit")?.status === "supported"
  );
  const rasterEditSupported = computed(
    () => selectedMapCapability("raster-cell-edit")?.status === "supported"
  );
  const scenarioEditSupported = computed(
    () =>
      importedScenarioArtifact.value?.capabilities.some(
        (capability) =>
          capability.capability === "scenario-object-edit" && capability.status === "supported"
      ) ?? false
  );
  const scenarioAreaCountryEditSupported = computed(
    () => scenarioCapabilitySupported(
      importedScenarioArtifact.value,
      "scenario-area-country-edit"
    )
  );
  function scenarioCapabilitySupported(
    artifact: ImportPreview | null | undefined,
    capability: string
  ): boolean {
    return artifact?.capabilities.some(
      (entry) => entry.capability === capability && entry.status === "supported"
    ) ?? false;
  }
  const countryEditSupported = computed(
    () => scenarioCapabilitySupported(importedScenarioArtifact.value, "scenario-country-edit")
  );
  const countryAllianceEditSupported = computed(
    () => scenarioCapabilitySupported(
      importedScenarioArtifact.value,
      "scenario-country-alliance-edit"
    )
  );
  const dialogueEditSupported = computed(
    () =>
      importedScenarioArtifact.value?.scenario?.mode === "battle" &&
      scenarioCapabilitySupported(importedScenarioArtifact.value, "scenario-dialogue-edit")
  );
  const diplomacyEditSupported = computed(
    () => scenarioCapabilitySupported(importedScenarioArtifact.value, "scenario-diplomacy-edit")
  );
  const armyDefinitionEditSupported = computed(
    () =>
      armyDefinitions.value !== null &&
      managedResources.value.some(
        (resource) => resource.importId === COUNTRY_DEFINITIONS_IMPORT_ID
      )
  );
  const cardDefinitionEditSupported = computed(
    () =>
      cardDefinitions.value !== null &&
      managedResources.value.some(
        (resource) => resource.importId === COUNTRY_DEFINITIONS_IMPORT_ID
      )
  );
  const cardUiEditSupported = computed(
    () =>
      cardUi.value !== null &&
      managedResources.value.some((resource) => resource.importId === CARD_UI_IMPORT_ID)
  );
  const mainHudEditSupported = computed(
    () =>
      mainHud.value !== null &&
      managedResources.value.some((resource) => resource.importId === MAIN_HUD_IMPORT_ID)
  );
  const mainMenuBackgroundEditSupported = computed(
    () =>
      mainMenuBackgrounds.value !== null &&
      managedResources.value.some(
        (resource) => resource.importId === MAIN_MENU_BACKGROUNDS_IMPORT_ID
      )
  );
  const mainMenuTitleAtlasEditSupported = computed(
    () =>
      mainMenuTitleAtlases.value !== null &&
      managedResources.value.some(
        (resource) => resource.importId === MAIN_MENU_TITLE_ATLASES_IMPORT_ID
      )
  );
  const generalPortraitEditSupported = computed(
    () =>
      generalPortraits.value?.complete === true &&
      managedResources.value.some(
        (resource) => resource.importId === GENERAL_PORTRAITS_IMPORT_ID
      )
  );
  const countryVisualEditSupported = computed(
    () =>
      countryVisuals.value !== null &&
      managedResources.value.some(
        (resource) =>
          resource.importId === COUNTRY_VISUALS_IMPORT_ID &&
          resource.format === "country-visuals-v1"
      )
  );
  const cardVisualEditSupported = computed(
    () =>
      cardDefinitionEditSupported.value &&
      countryVisualEditSupported.value &&
      countryVisuals.value?.atlases.some(
        (atlas) => atlas.descriptorFile === "cardtex_hd.xml"
      ) === true
  );
  const commanderDefinitionEditSupported = computed(
    () =>
      commanderDefinitions.value?.initialized === true &&
      managedResources.value.some(
        (resource) => resource.importId === COMMANDER_DEFINITIONS_IMPORT_ID
      )
  );
  const commanderDefinitionAddSupported = computed(
    () => commanderDefinitionEditSupported.value && generalPortraitEditSupported.value
  );
  const campaignCardAtlasEditSupported = computed(
    () =>
      campaignCardAtlases.value?.completeImageEditable === true &&
      managedResources.value.some(
        (resource) => resource.importId === CAMPAIGN_CARD_ATLASES_IMPORT_ID
      )
  );
  function canEditConquestButtonVisual(index: number): boolean {
    if (!Number.isInteger(index) || index < 1 || index > 128 || !campaignCardAtlases.value?.complete) {
      return false;
    }
    const resource = managedResources.value.find(
      (candidate) => candidate.importId === CAMPAIGN_CARD_ATLASES_IMPORT_ID
    );
    if (!resource) return false;
    const required = index <= 6
      ? ["mui_hd.xml", "mui_hd.webp"]
      : ["mui2_hd.xml", "mui2_hd.png"];
    return required.every((fileName) => resource.fileNames.includes(fileName));
  }
  function canEditConquestBackground(index: number): boolean {
    return Number.isInteger(index)
      && index >= 1
      && index <= 128
      && managedResources.value.some(
        (resource) => resource.importId === CAMPAIGN_CARD_ATLASES_IMPORT_ID
      );
  }
  const campaignCardManagedTextEditSupported = computed(
    () =>
      campaignCardAtlases.value?.managedTextEditingSupported === true &&
      managedResources.value.some(
        (resource) => resource.importId === CAMPAIGN_CARD_ATLASES_IMPORT_ID
      ) &&
      managedResources.value.some(
        (resource) => resource.importId === STRING_TABLES_IMPORT_ID
      )
  );
  const battleEntryAtlasEditSupported = computed(
    () =>
      battleEntryAtlases.value?.complete === true &&
      managedResources.value.some(
        (resource) => resource.importId === BATTLE_ENTRY_ATLASES_IMPORT_ID
      )
  );
  const battlePresentationEditSupported = computed(
    () =>
      battlePresentation.value?.initialized === true &&
      managedResources.value.some(
        (resource) => resource.importId === BATTLE_PRESENTATION_IMPORT_ID
      )
  );
  const battleEntryOrphanCleanupSupported = computed(
    () =>
      battleEntryAtlasEditSupported.value
      && battlePresentationEditSupported.value
      && battlePresentation.value?.opaqueBattleCount === 0
      && battlePresentation.value?.sourceExtensionsPresent === false
      && scenarioRuntimeIdentity.value?.lifecycleReady === true
      && scenarioRuntimeIdentity.value.entries.every((entry) => entry.status === "verified")
      && battleEntryAtlases.value?.sourceExtensionsPresent === false
      && battleEntryAtlases.value?.atlases.every(
        (atlas) => !atlas.sourceExtensionsPresent
      ) === true
  );
  const battleMusicEditSupported = computed(
    () =>
      battleMusic.value !== null &&
      managedResources.value.some((resource) => resource.importId === BATTLE_MUSIC_IMPORT_ID)
  );
  const mapDisplayEditSupported = computed(
    () =>
      mapDisplay.value !== null &&
      managedResources.value.some((resource) => resource.importId === MAP_DISPLAY_IMPORT_ID)
  );
  const countryProfilesEditSupported = computed(
    () =>
      countryProfiles.value !== null
      && managedResources.value.some(
        (resource) => resource.importId === COUNTRY_PROFILES_IMPORT_ID
      )
  );
  const mapObjectScaleEditSupported = computed(
    () =>
      mapObjectScale.value !== null &&
      managedResources.value.some(
        (resource) => resource.importId === MAP_OBJECT_SCALE_IMPORT_ID
      )
  );
  const assetLibraryEditSupported = computed(
    () =>
      assetLibrary.value !== null &&
      managedResources.value.some(
        (resource) => resource.importId === ASSET_LIBRARY_IMPORT_ID
      )
  );
  const appIconEditSupported = computed(
    () =>
      appIcons.value !== null &&
      managedResources.value.some((resource) => resource.importId === APP_ICONS_IMPORT_ID)
  );
  const appNameEditSupported = computed(
    () =>
      appNames.value?.complete === true &&
      managedResources.value.some((resource) => resource.importId === APP_NAMES_IMPORT_ID)
  );
  const appBuildIdentityEditSupported = computed(
    () =>
      appBuildIdentity.value?.complete === true &&
      managedResources.value.some(
        (resource) => resource.importId === APP_BUILD_IDENTITY_IMPORT_ID
      )
  );
  const medalRulesEditSupported = computed(
    () =>
      medalRules.value !== null &&
      managedResources.value.some((resource) => resource.importId === MEDAL_RULES_IMPORT_ID)
  );
  const stringTablesEditSupported = computed(
    () =>
      (stringTables.value?.documents.length ?? 0) > 0 &&
      managedResources.value.some((resource) => resource.importId === STRING_TABLES_IMPORT_ID)
  );
  const eventEditSupported = computed(
    () =>
      importedEventArtifact.value?.capabilities.some(
        (capability) =>
          capability.capability === "scenario-event-structure-edit"
          && capability.status === "supported"
      ) ?? false
  );
  const eventTriggerSupported = computed(
    () =>
      importedEventArtifact.value?.capabilities.some(
        (capability) =>
          capability.capability === "scenario-event-trigger-edit"
          && capability.status === "supported"
      ) ?? false
  );
  const eventMediaSupported = computed(
    () =>
      importedEventArtifact.value?.capabilities.some(
        (capability) =>
          capability.capability === "scenario-event-media-copy"
          && capability.status === "supported"
      ) ?? false
  );
  const eventPopupLayoutSupported = computed(
    () =>
      importedEventArtifact.value?.capabilities.some(
        (capability) =>
          capability.capability === "scenario-event-popup-layout-edit"
          && capability.status === "supported"
      ) ?? false
  );

  function applyChangeSet(change: ChangeSet): void {
    const previousSummary = summary.value;
    if (!previousSummary) return;
    lastAppliedChangeSet.value = change;
    invalidateChangedPreviews(change);
    updateMapRenderRevisions(change);
    if (
      lastCheckpointReceipt.value
      && (
        previousSummary.revision !== change.revision
        || !sameStringArray(previousSummary.dirtyImportIds, change.dirtyImportIds)
      )
    ) {
      lastCheckpointReceipt.value = null;
    }
    countryStructurePlans.value = [...(change.countryStructurePlans ?? [])];
    summary.value = {
      ...previousSummary,
      revision: change.revision,
      dirty: change.dirty,
      dirtyImportIds: change.dirtyImportIds,
      pendingDeploymentImportIds: change.pendingDeploymentImportIds,
      canUndo: change.canUndo,
      canRedo: change.canRedo
    };
    
    if (change.managedResources?.length) managedResources.value = [...change.managedResources];
    const runtimeIdentityUpdate = change.scenarioRuntimeIdentityUpdates?.at(-1);
    if (runtimeIdentityUpdate) {
      scenarioRuntimeIdentity.value = runtimeIdentityUpdate.report;
    }

    for (const update of change.scenarioLifecycleUpdates ?? []) {
      if (update.present) {
        const artifact: ImportPreview = {
          importId: update.importId,
          artifactPath: update.sourcePath,
          artifactKind: "remake-scenario-xml",
          workingCopyPath: update.workingCopyPath,
          mapIds: [update.mapId],
          gridSizes: [],
          mapCount: 0,
          maps: [],
          scenario: update.scenario,
          scenarioWorldWrapEligibility: update.worldWrapEligibility,
          ...(update.areaEnableState
            ? { scenarioAreaEnableState: update.areaEnableState }
            : {}),
          capabilities: [...update.capabilities]
        };
        scenarioResources.value = [
          ...scenarioResources.value.filter(
            (resource) =>
              resource.resourceId !== update.resource.resourceId
              && resource.fileName.toLocaleLowerCase("en-US")
                !== update.fileName.toLocaleLowerCase("en-US")
          ),
          update.resource
        ].sort((left, right) => left.fileName.localeCompare(
          right.fileName,
          "en-US",
          { numeric: true, sensitivity: "base" }
        ));
        upsertScenarioArtifact(artifact, true);
        summary.value = {
          ...summary.value,
          activeScenario: update.scenario.id,
          activeMapId: update.scenario.mapId,
          countryCount: update.scenario.countries.length,
          armyCount: Object.values(update.scenario.areas).reduce(
            (count, area) => count + area.armies.length,
            0
          )
        };
        continue;
      }

      const nextArtifacts = { ...scenarioArtifactsById.value };
      delete nextArtifacts[update.importId];
      scenarioArtifactsById.value = nextArtifacts;
      scenarioResources.value = scenarioResources.value.filter(
        (resource) =>
          resource.fileName.toLocaleLowerCase("en-US")
            !== update.fileName.toLocaleLowerCase("en-US")
      );
      if (importedScenarioArtifact.value?.importId === update.importId) {
        const candidates = Object.values(nextArtifacts)
          .filter((artifact) => artifact.scenario)
          .sort((left, right) => left.importId.localeCompare(
            right.importId,
            "en-US",
            { numeric: true, sensitivity: "base" }
          ));
        const fallback = candidates.find(
          (artifact) => artifact.scenario?.mode === update.mode
        ) ?? candidates[0] ?? null;
        importedScenarioArtifact.value = fallback;
        summary.value = fallback?.scenario
          ? {
              ...summary.value,
              activeScenario: fallback.scenario.id,
              activeMapId: fallback.scenario.mapId,
              countryCount: fallback.scenario.countries.length,
              armyCount: Object.values(fallback.scenario.areas).reduce(
                (count, area) => count + area.armies.length,
                0
              )
            }
          : {
              ...summary.value,
              activeScenario: "WC2 工程已连接",
              countryCount: 0,
              armyCount: 0
            };
      }
    }
    if (change.scenarioResourceCatalog) {
      scenarioResources.value = [...change.scenarioResourceCatalog];
    }

    let nextProjectArtifacts = projectArtifactsById.value;
    for (const artifact of Object.values(projectArtifactsById.value)) {
      const patched = patchProjectArtifact(artifact, change);
      if (patched === artifact) continue;
      if (nextProjectArtifacts === projectArtifactsById.value) {
        nextProjectArtifacts = { ...nextProjectArtifacts };
      }
      (nextProjectArtifacts as Record<string, ImportPreview>)[artifact.importId] = patched;
    }
    if (nextProjectArtifacts !== projectArtifactsById.value) {
      projectArtifactsById.value = nextProjectArtifacts;
    }
    const activeProject = importedArtifact.value;
    if (activeProject) {
      importedArtifact.value = nextProjectArtifacts[activeProject.importId]
        ?? patchProjectArtifact(activeProject, change);
    }

    let nextArtifacts = scenarioArtifactsById.value;
    for (const artifact of Object.values(scenarioArtifactsById.value)) {
      const patched = patchScenarioArtifact(artifact, change);
      if (patched === artifact) continue;
      if (nextArtifacts === scenarioArtifactsById.value) nextArtifacts = { ...nextArtifacts };
      (nextArtifacts as Record<string, ImportPreview>)[artifact.importId] = patched;
    }
    if (change.scenarioDiplomacyUpdates?.length) {
      let synchronizedArtifacts: Record<string, ImportPreview> | null = null;
      for (const update of change.scenarioDiplomacyUpdates) {
        const source = nextArtifacts[update.importId];
        if (!source?.scenario || source.scenario.id !== update.scenarioId) continue;
        const sourcePath = artifactPathKey(source.artifactPath);
        if (!sourcePath) continue;
        for (const candidate of Object.values(synchronizedArtifacts ?? nextArtifacts)) {
          if (
            candidate.importId === source.importId
            || !candidate.scenario
            || candidate.scenario.id !== update.scenarioId
            || artifactPathKey(candidate.artifactPath) !== sourcePath
          ) continue;
          let scenario = candidate.scenario;
          if (update.diplomacy) {
            scenario = {
              ...scenario,
              diplomacy: {
                ...update.diplomacy,
                relations: update.diplomacy.relations.map((relation) => ({ ...relation }))
              }
            };
          } else {
            const { diplomacy: _removedDiplomacy, ...scenarioWithoutDiplomacy } = scenario;
            scenario = scenarioWithoutDiplomacy;
          }
          synchronizedArtifacts ??= { ...nextArtifacts };
          synchronizedArtifacts[candidate.importId] = { ...candidate, scenario };
        }
      }
      if (synchronizedArtifacts) nextArtifacts = synchronizedArtifacts;
    }
    if (nextArtifacts !== scenarioArtifactsById.value) {
      scenarioArtifactsById.value = nextArtifacts;
    }
    const activeScenario = importedScenarioArtifact.value;
    if (activeScenario) {
      importedScenarioArtifact.value =
        nextArtifacts[activeScenario.importId]
        ?? patchScenarioArtifact(activeScenario, change);
      const scenario = importedScenarioArtifact.value.scenario;
      if (scenario) {
        summary.value = {
          ...summary.value,
          activeScenario: scenario.id,
          activeMapId: scenario.mapId,
          countryCount: scenario.countries.length,
          armyCount: Object.values(scenario.areas).reduce(
            (count, area) => count + area.armies.length,
            0
          )
        };
      }
    }

    for (const artifact of change.eventArtifactUpdates ?? []) {
      upsertEventArtifact(artifact, true);
    }
    const importedEvents = importedEventArtifact.value;
    const eventUpdate = change.eventDocumentUpdates?.find(
      (update) => update.importId === importedEvents?.importId
    );
    const assetUpdate = change.eventAssetUpdates?.find(
      (update) => update.importId === importedEvents?.importId
    );
    const popupLayoutUpdate = change.eventPopupLayoutUpdates?.find(
      (update) => update.importId === importedEvents?.importId
    );
    if (importedEvents && (eventUpdate || assetUpdate || popupLayoutUpdate)) {
      const updatedArtifact = {
        ...importedEvents,
        ...(eventUpdate ? { scenarioEvents: eventUpdate.document } : {}),
        ...(assetUpdate ? { eventAssets: assetUpdate.assets } : {}),
        ...(popupLayoutUpdate ? { eventPopupLayout: popupLayoutUpdate.layout } : {})
      };
      importedEventArtifact.value = updatedArtifact;
      eventArtifactsById.value = {
        ...eventArtifactsById.value,
        [updatedArtifact.importId]: updatedArtifact
      };
    }

    const armyUpdate = change.armyDefinitionUpdates?.find(
      (update) => update.importId === COUNTRY_DEFINITIONS_IMPORT_ID
    );
    if (armyUpdate) armyDefinitions.value = armyUpdate.catalog;
    const cardUpdate = change.cardDefinitionUpdates?.find(
      (update) => update.importId === COUNTRY_DEFINITIONS_IMPORT_ID
    );
    if (cardUpdate) cardDefinitions.value = cardUpdate.catalog;
    const cardUiUpdate = change.cardUiUpdates?.find(
      (update) => update.importId === CARD_UI_IMPORT_ID
    );
    if (cardUiUpdate) cardUi.value = cardUiUpdate.project;
    const mainHudUpdate = change.mainHudUpdates?.find(
      (update) => update.importId === MAIN_HUD_IMPORT_ID
    );
    if (mainHudUpdate) mainHud.value = mainHudUpdate.project;
    const mainMenuBackgroundUpdate = change.mainMenuBackgroundUpdates?.find(
      (update) => update.importId === MAIN_MENU_BACKGROUNDS_IMPORT_ID
    );
    if (mainMenuBackgroundUpdate) mainMenuBackgrounds.value = mainMenuBackgroundUpdate.project;
    const mainMenuTitleAtlasUpdate = change.mainMenuTitleAtlasUpdates?.find(
      (update) => update.importId === MAIN_MENU_TITLE_ATLASES_IMPORT_ID
    );
    if (mainMenuTitleAtlasUpdate) mainMenuTitleAtlases.value = mainMenuTitleAtlasUpdate.project;
    const generalPortraitUpdate = change.generalPortraitUpdates?.find(
      (update) => update.importId === GENERAL_PORTRAITS_IMPORT_ID
    );
    if (generalPortraitUpdate) generalPortraits.value = generalPortraitUpdate.project;
    const countryVisualUpdate = change.countryVisualUpdates?.find(
      (update) => update.importId === COUNTRY_VISUALS_IMPORT_ID
    );
    if (countryVisualUpdate) countryVisuals.value = countryVisualUpdate.project;
    const commanderDefinitionUpdate = change.commanderDefinitionUpdates?.find(
      (update) => update.importId === COMMANDER_DEFINITIONS_IMPORT_ID
    );
    if (commanderDefinitionUpdate) {
      commanderDefinitions.value = commanderDefinitionUpdate.project;
    }
    const commanderReferenceIndexUpdate = change.commanderReferenceIndexUpdates?.find(
      (update) => update.resourceId === COMMANDER_REFERENCE_INDEX_RESOURCE_ID
    );
    if (commanderReferenceIndexUpdate) {
      commanderReferenceIndex.value = commanderReferenceIndexUpdate.index;
    }
    const campaignCardAtlasUpdate = change.campaignCardAtlasUpdates?.find(
      (update) => update.importId === CAMPAIGN_CARD_ATLASES_IMPORT_ID
    );
    if (campaignCardAtlasUpdate) campaignCardAtlases.value = campaignCardAtlasUpdate.project;
    const battleEntryAtlasUpdate = change.battleEntryAtlasUpdates?.find(
      (update) => update.importId === BATTLE_ENTRY_ATLASES_IMPORT_ID
    );
    if (battleEntryAtlasUpdate) battleEntryAtlases.value = battleEntryAtlasUpdate.project;
    const battlePresentationUpdate = change.battlePresentationUpdates?.find(
      (update) => update.importId === BATTLE_PRESENTATION_IMPORT_ID
    );
    if (battlePresentationUpdate) battlePresentation.value = battlePresentationUpdate.project;
    const conquestListUpdate = change.conquestListUpdates?.find(
      (update) => update.importId === "project-conquest-list"
    );
    if (conquestListUpdate) conquestList.value = conquestListUpdate.project;
    const battleMusicUpdate = change.battleMusicUpdates?.find(
      (update) => update.importId === BATTLE_MUSIC_IMPORT_ID
    );
    if (battleMusicUpdate) battleMusic.value = battleMusicUpdate.project;
    const mapDisplayUpdate = change.mapDisplayUpdates?.find(
      (update) => update.importId === MAP_DISPLAY_IMPORT_ID
    );
    if (mapDisplayUpdate) mapDisplay.value = mapDisplayUpdate.project;
    const countryProfileUpdate = change.countryProfileUpdates?.find(
      (update) => update.importId === COUNTRY_PROFILES_IMPORT_ID
    );
    if (countryProfileUpdate) countryProfiles.value = countryProfileUpdate.project;
    if (change.gameplayRulesUpdates?.length) gameplayRules.value = change.gameplayRulesUpdates.at(-1)!;
    const mapObjectScaleUpdate = change.mapObjectScaleUpdates?.find(
      (update) => update.importId === MAP_OBJECT_SCALE_IMPORT_ID
    );
    if (mapObjectScaleUpdate) mapObjectScale.value = mapObjectScaleUpdate.project;
    const assetLibraryUpdate = change.assetLibraryUpdates?.find(
      (update) => update.importId === ASSET_LIBRARY_IMPORT_ID
    );
    if (assetLibraryUpdate) assetLibrary.value = assetLibraryUpdate.project;
    const appIconUpdate = change.appIconUpdates?.find(
      (update) => update.importId === APP_ICONS_IMPORT_ID
    );
    if (appIconUpdate) appIcons.value = appIconUpdate.project;
    const appNameUpdate = change.appNameUpdates?.find(
      (update) => update.importId === APP_NAMES_IMPORT_ID
    );
    if (appNameUpdate) appNames.value = appNameUpdate.project;
    const appBuildIdentityUpdate = change.appBuildIdentityUpdates?.find(
      (update) => update.importId === APP_BUILD_IDENTITY_IMPORT_ID
    );
    if (appBuildIdentityUpdate) appBuildIdentity.value = appBuildIdentityUpdate.project;
    const medalRuleUpdate = change.medalRuleUpdates?.find(
      (update) => update.importId === MEDAL_RULES_IMPORT_ID
    );
    if (medalRuleUpdate) medalRules.value = medalRuleUpdate.project;
    const stringTableUpdate = change.stringTableUpdates?.find(
      (update) => update.importId === STRING_TABLES_IMPORT_ID
    );
    if (stringTableUpdate) stringTables.value = stringTableUpdate.project;
    scenarioResources.value = reconcileScenarioResourcePaths(
      scenarioResources.value, importedScenarioArtifacts.value
    );
  }

  function resetScenarioArtifacts(
    resources: readonly ScenarioResourceDescriptor[] = []
  ): void {
    scenarioResources.value = [...resources];
    scenarioArtifactsById.value = {};
    importedScenarioArtifact.value = null;
    scenarioCatalogProgress.value = null;
    scenarioCatalogFailures.value = [];
    countryStructurePlans.value = [];
  }

  function resetProjectArtifacts(): void {
    resetMapVisualSourceCache();
    acknowledgedProjectMapState.value = null;
    projectMapNameOverrides.clear();
    mapPreviewRequest.value = null;
    projectSessionGeneration.value += 1;
    buildPreparationActive.value = false;
    buildPreparationCanceled.value = false;
    projectArtifactsById.value = {};
    battleEntryCandidateArtifactsById.value = {};
    importedArtifact.value = null;
    activeImportedMapId.value = null;
    setMapWrapXEditError("");
    setMapPresentationEditError("");
    mapDataRevisions.value = {};
    mapGeometryRevisions.value = {};
    mapVisualRevisions.value = {};
  }

  function mapDataRevision(mapId: number): number {
    return mapDataRevisions.value[mapId] ?? 0;
  }

  function mapGeometryRevision(mapId: number): number {
    return mapGeometryRevisions.value[mapId] ?? 0;
  }

  function mapVisualRevision(mapId: number): number {
    return mapVisualRevisions.value[mapId] ?? 0;
  }

  function updateMapRenderRevisions(change: ChangeSet): void {
    const topologyOnly = change.affectedEntities.length > 0
      && change.affectedEntities.every((entity) => /^map:\d+:(?:edge|physical-edge):/.test(entity));
    const dataMapIds = new Set<number>(
      topologyOnly ? [] : change.dirtyChunks.map((chunk) => chunk.mapId)
    );
    const visualMapIds = new Set<number>();
    for (const entity of change.affectedEntities) {
      const match = /^map:(\d+):([^:]+)/.exec(entity);
      if (!match) continue;
      const mapId = Number(match[1]);
      if (!Number.isSafeInteger(mapId)) continue;
      if (
        match[2] === "presentation"
        || match[2] === "presentation-asset"
      ) {
        visualMapIds.add(mapId);
      } else if (
        match[2] === "annotations"
        || match[2] === "edge"
        || match[2] === "physical-edge"
      ) {
        
        
        continue;
      } else {
        dataMapIds.add(mapId);
      }
    }
    for (const update of change.mapPresentationUpdates ?? []) visualMapIds.add(update.mapId);
    for (const update of change.mapResizeUpdates ?? []) {
      dataMapIds.add(update.map.mapId);
      visualMapIds.add(update.map.mapId);
    }
    for (const update of change.mapWrapXUpdates ?? []) dataMapIds.add(update.mapId);
    const geometryMapIds = new Set(dataMapIds);
    for (const mapId of dataMapIds) {
      const entities = change.affectedEntities.filter(entity => entity.startsWith(`map:${mapId}:`));
      
      if (entities.length && entities.every(entity => /^map:\d+:(?:area|edge|physical-edge|annotations|presentation|presentation-asset)(?::|$)/.test(entity))
        && !(change.mapResizeUpdates ?? []).some(update => update.map.mapId === mapId)
        && !(change.mapWrapXUpdates ?? []).some(update => update.mapId === mapId)) {
        geometryMapIds.delete(mapId);
      }
    }
    if (geometryMapIds.size) {
      const next = { ...mapGeometryRevisions.value };
      for (const mapId of geometryMapIds) next[mapId] = (next[mapId] ?? 0) + 1;
      mapGeometryRevisions.value = next;
    }
    if (dataMapIds.size > 0) {
      const next = { ...mapDataRevisions.value };
      for (const mapId of dataMapIds) next[mapId] = change.revision;
      mapDataRevisions.value = next;
    }
    if (visualMapIds.size > 0) {
      const next = { ...mapVisualRevisions.value };
      for (const mapId of visualMapIds) next[mapId] = change.revision;
      mapVisualRevisions.value = next;
    }
  }

  function resetEventArtifacts(): void {
    eventArtifactsById.value = {};
    importedEventArtifact.value = null;
  }

  function preferredMapId(
    artifact: ImportPreview,
    requestedMapId?: number
  ): number | null {
    const candidates = [
      requestedMapId,
      importedScenarioArtifact.value?.scenario?.mapId,
      activeImportedMapId.value,
      summary.value?.activeMapId
    ];
    for (const mapId of candidates) {
      if (mapId !== undefined && mapId !== null && artifact.maps.some((map) => map.mapId === mapId)) {
        return mapId;
      }
    }
    return artifact.maps[0]?.mapId ?? null;
  }

  function upsertProjectArtifact(
    artifact: ImportPreview,
    activate: boolean,
    requestedMapId?: number,
    geometryMapIds?: readonly number[]
  ): void {
    artifact = withProjectMapNames(artifact);
    if (
      artifact.artifactKind === "battle-entry-candidates-v1"
      || artifact.scenario
      || artifact.scenarioEvents
    ) {
      throw new Error("地图工程资源不能包含战役入口候选、场景或事件文档。");
    }
    const nextProjectArtifacts = { ...projectArtifactsById.value };
    delete nextProjectArtifacts[artifact.importId];
    nextProjectArtifacts[artifact.importId] = artifact;
    projectArtifactsById.value = nextProjectArtifacts;
    
    const geometry = { ...mapGeometryRevisions.value };
    for (const map of artifact.maps) {
      if (geometryMapIds === undefined || geometryMapIds.includes(map.mapId)) geometry[map.mapId] = (geometry[map.mapId] ?? 0) + 1;
    }
    mapGeometryRevisions.value = geometry;
    if (activate || !importedArtifact.value) {
      importedArtifact.value = artifact;
      activeImportedMapId.value = preferredMapId(artifact, requestedMapId);
    } else if (importedArtifact.value.importId === artifact.importId) {
      importedArtifact.value = artifact;
      activeImportedMapId.value = preferredMapId(artifact, activeImportedMapId.value ?? undefined);
    }
  }

  function withProjectMapNames(artifact: ImportPreview): ImportPreview {
    if (!summary.value || projectMapNameOverrides.size === 0) return artifact;
    const normalize = (path: string) => path.replaceAll("\\", "/").replace(/\/+$/u, "").toLocaleLowerCase("en-US");
    const root = normalize(summary.value.rootPath);
    if (![root, `${root}/app/src/main/assets`].includes(normalize(artifact.artifactPath))) return artifact;
    return { ...artifact, maps: artifact.maps.map((map) => {
      const name = projectMapNameOverrides.get(map.mapId);
      return name !== undefined && name !== map.name ? { ...map, name } : map;
    }) };
  }

  function publishProjectMapName(mapId: number, name?: string): void {
    if (name === undefined) return;
    projectMapNameOverrides.set(mapId, name);
    projectArtifactsById.value = Object.fromEntries(Object.entries(projectArtifactsById.value).map(([id, artifact]) => [id, withProjectMapNames(artifact)]));
    if (importedArtifact.value) importedArtifact.value = withProjectMapNames(importedArtifact.value);
  }

  function upsertBattleEntryCandidateArtifact(artifact: ImportPreview): void {
    if (
      artifact.artifactKind !== "battle-entry-candidates-v1"
      || artifact.scenario
      || artifact.scenarioEvents
      || artifact.maps.length > 0
      || artifact.mapCount !== 0
      || artifact.mapIds.length > 0
      || artifact.gridSizes.length > 0
    ) {
      throw new Error("战役入口候选导入结果包含不允许的工程、场景或事件数据。");
    }
    battleEntryCandidateArtifactsById.value = {
      ...battleEntryCandidateArtifactsById.value,
      [artifact.importId]: artifact
    };
  }

  function upsertEventArtifact(artifact: ImportPreview, activate: boolean): void {
    if (!artifact.scenarioEvents) {
      throw new Error("事件资源恢复结果缺少规范事件文档。");
    }
    eventArtifactsById.value = {
      ...eventArtifactsById.value,
      [artifact.importId]: artifact
    };
    if (activate || !importedEventArtifact.value || importedEventArtifact.value.importId === artifact.importId) {
      importedEventArtifact.value = artifact;
    }
  }

  function activateImportedProjectArtifact(importId: string, requestedMapId?: number): boolean {
    const artifact = projectArtifactsById.value[importId]
      ?? importedProjectArtifacts.value.find((candidate) => candidate.importId === importId);
    if (!artifact) return false;
    importedArtifact.value = artifact;
    activeImportedMapId.value = preferredMapId(artifact, requestedMapId);
    selectedMapArea.value = null;
    viewportPointer.value = null;
    setMapWrapXEditError("");
    setMapPresentationEditError("");
    return true;
  }

  function previewImportedMap(importId: string, mapId: number): boolean {
    const artifact = projectArtifactsById.value[importId];
    if (!artifact?.maps.some((map) => map.mapId === mapId)) return false;
    if (!activateImportedProjectArtifact(importId, mapId)) return false;
    mapPreviewRequest.value = { importId, mapId, sequence: ++mapPreviewSequence };
    return true;
  }

  function activateImportedEventArtifact(importId: string): boolean {
    const artifact = eventArtifactsById.value[importId]
      ?? importedEventArtifacts.value.find((candidate) => candidate.importId === importId);
    if (!artifact?.scenarioEvents) return false;
    importedEventArtifact.value = artifact;
    setEventEditError("");
    return true;
  }

  function upsertScenarioArtifact(artifact: ImportPreview, activate: boolean): void {
    if (!artifact.scenario) {
      throw new Error("场景资源导入结果缺少规范场景数据。");
    }
    scenarioArtifactsById.value = {
      ...scenarioArtifactsById.value,
      [artifact.importId]: artifact
    };
    scenarioResources.value = reconcileScenarioResourcePaths(
      scenarioResources.value, importedScenarioArtifacts.value
    );
    if (activate || !importedScenarioArtifact.value) {
      if (activate) mapPreviewRequest.value = null;
      importedScenarioArtifact.value = artifact;
      activateProjectMapForScenario(artifact);
    } else if (importedScenarioArtifact.value.importId === artifact.importId) {
      importedScenarioArtifact.value = artifact;
    }
  }

  function findScenarioArtifactByPath(path: string): ImportPreview | undefined {
    const key = artifactPathKey(path);
    return importedScenarioArtifacts.value.find(
      (artifact) => artifactPathKey(artifact.artifactPath) === key
    );
  }

  function activateImportedScenario(importId: string): boolean {
    const artifact = scenarioArtifactsById.value[importId]
      ?? importedScenarioArtifacts.value.find((candidate) => candidate.importId === importId);
    if (!artifact?.scenario) return false;
    mapPreviewRequest.value = null;
    importedScenarioArtifact.value = artifact;
    activateProjectMapForScenario(artifact);
    setScenarioEditError("");
    clearScenarioRuleErrors();
    setDialogueEditError("");
    setDiplomacyEditError("");
    setCountryEditError("");
    return true;
  }

  function activateProjectMapForScenario(scenarioArtifact: ImportPreview): boolean {
    const mapId = scenarioArtifact.scenario?.mapId;
    if (mapId === undefined) return false;
    const target = projectArtifactForScenario(scenarioArtifact);
    if (!target) return false;
    importedArtifact.value = target;
    activeImportedMapId.value = mapId;
    selectedMapArea.value = null;
    viewportPointer.value = null;
    return true;
  }

  function projectArtifactForScenario(scenarioArtifact: ImportPreview): ImportPreview | null {
    const mapId = scenarioArtifact.scenario?.mapId;
    if (mapId === undefined) return null;
    const candidates = importedProjectArtifacts.value.filter((artifact) =>
      artifact.maps.some((map) => map.mapId === mapId)
    );
    if (candidates.length === 0) return null;

    const scenarioParent = parentArtifactPathKey(scenarioArtifact.artifactPath);
    const current = candidates.find((artifact) => artifact.importId === importedArtifact.value?.importId);
    const sourceAssets = (artifact: ImportPreview) => {
      const path = artifactPathKey(artifact.artifactPath).replace(/[\\/]+$/u, "");
      return artifact.artifactKind.startsWith("native-package-")
        && (path === projectRoot || scenarioParent === `${path}/app/src/main/assets`)
        ? `${path}/app/src/main/assets` : path;
    };
    const projectRoot = summary.value
      ? artifactPathKey(summary.value.rootPath).replace(/[\\/]+$/u, "") : "";
    const colocatedCandidates = scenarioParent
      ? candidates.filter((artifact) => sourceAssets(artifact) === scenarioParent) : [];
    const colocated = colocatedCandidates.find((artifact) => artifact.importId === current?.importId)
      ?? (colocatedCandidates.length === 1 ? colocatedCandidates[0] : undefined);
    const projectAssets = summary.value
      ? artifactPathKey(projectAssetsPath(summary.value.rootPath, "").replace(/[\\/]+$/u, ""))
      : "";
    const projectCandidates = projectAssets
      ? candidates.filter((artifact) => sourceAssets(artifact) === projectAssets) : [];
    const projectArtifact = projectCandidates.length === 1 ? projectCandidates[0] : undefined;
    if (colocatedCandidates.length > 1 && !colocated) return null;
    const target = colocated
      ?? current
      ?? projectArtifact
      ?? (candidates.length === 1 ? candidates[0] : undefined);
    return target ?? null;
  }

  function parentArtifactPathKey(value: string): string {
    const normalized = artifactPathKey(value).replace(/[\\/]+$/u, "");
    const separator = normalized.lastIndexOf("/");
    return separator > 0 ? normalized.slice(0, separator) : "";
  }

  function applyBackgroundProgress(progress: OperationProgress): void {
    if (progress.operationId !== activeBackgroundOperationId.value) return;
    backgroundOperation.value = progress;
    if (projectExportOperation.value?.operationId === progress.operationId) {
      projectExportOperation.value = progress;
      if (["succeeded", "failed"].includes(progress.state)) projectExportDialogOpen.value = true;
    }
    if (["succeeded", "failed", "canceled"].includes(progress.state)) {
      if (progress.operationId.startsWith("build-remake-apk-")
        && progress.state !== "canceled") buildDialogOpen.value = true;
      activeBackgroundOperationId.value = null;
      backgroundCancelPending.value = false;
      if (progress.state === "failed") {
        setGlobalError({
          message: progress.errorCode
            ? `${progress.errorCode}: ${progress.message}`
            : progress.message,
          ...(progress.messageKey ? { messageKey: progress.messageKey } : {}),
          ...(progress.messageParams ? { messageParams: progress.messageParams } : {})
        });
      }
    }
  }


  const missingManagedResources = computed(() => {
    const available = new Set(managedResources.value.map(resource => resource.importId));
    const projections = [
      [COUNTRY_DEFINITIONS_IMPORT_ID, armyDefinitions.value ?? cardDefinitions.value],
      [CARD_UI_IMPORT_ID, cardUi.value], [MAIN_HUD_IMPORT_ID, mainHud.value],
      [MAIN_MENU_BACKGROUNDS_IMPORT_ID, mainMenuBackgrounds.value],
      [MAIN_MENU_TITLE_ATLASES_IMPORT_ID, mainMenuTitleAtlases.value],
      [GENERAL_PORTRAITS_IMPORT_ID, generalPortraits.value], [COUNTRY_VISUALS_IMPORT_ID, countryVisuals.value],
      [COUNTRY_PROFILES_IMPORT_ID, countryProfiles.value], [COMMANDER_DEFINITIONS_IMPORT_ID, commanderDefinitions.value],
      [CAMPAIGN_CARD_ATLASES_IMPORT_ID, campaignCardAtlases.value], [BATTLE_ENTRY_ATLASES_IMPORT_ID, battleEntryAtlases.value],
      [BATTLE_PRESENTATION_IMPORT_ID, battlePresentation.value], [BATTLE_MUSIC_IMPORT_ID, battleMusic.value],
      [MAP_DISPLAY_IMPORT_ID, mapDisplay.value], [MAP_OBJECT_SCALE_IMPORT_ID, mapObjectScale.value],
      [ASSET_LIBRARY_IMPORT_ID, assetLibrary.value], [APP_ICONS_IMPORT_ID, appIcons.value],
      [APP_NAMES_IMPORT_ID, appNames.value], [APP_BUILD_IDENTITY_IMPORT_ID, appBuildIdentity.value],
      [MEDAL_RULES_IMPORT_ID, medalRules.value], [STRING_TABLES_IMPORT_ID, stringTables.value],
      ["project-conquest-list", conquestList.value], ["project-gameplay-rules", gameplayRules.value]
    ] as const;
    return projections.filter(([id, data]) => data !== null && !available.has(id)).map(([id]) => id);
  });
  const resourceCatalogRefreshing = ref(false);
  const resourceCatalogError = ref("");
  let catalogRequest = 0;
  watch(() => [projectSessionGeneration.value, summary.value?.rootPath, missingManagedResources.value.join(",")],
    async () => {
      const request = ++catalogRequest;
      const project = summary.value;
      const session = projectSessionGeneration.value;
      const catalog = managedResources.value;
      const missing = missingManagedResources.value;
      const isCurrent = () => request === catalogRequest
        && session === projectSessionGeneration.value && summary.value?.rootPath === project?.rootPath
        && managedResources.value === catalog;
      resourceCatalogError.value = "";
      resourceCatalogRefreshing.value = false;
      if (!project || !missing.length || !isTauriRuntime()) return;
      resourceCatalogRefreshing.value = true;
      try {
        const { recoverManagedResourceCatalog } = await import("../../services/managed-resource-catalog");
        if (!isCurrent()) return;
        const recovered = await recoverManagedResourceCatalog(project.rootPath, missing);
        if (isCurrent()) managedResources.value = recovered;
      } catch (error) {
        if (!isCurrent()) return;
        const message = commandErrorMessage(error);
        resourceCatalogError.value = message.message;
        setGlobalError(message);
      } finally {
        if (request === catalogRequest) resourceCatalogRefreshing.value = false;
      }
    }, { flush: "post" });

  function projectCapability(capability: string): CapabilityEntry | null {
    return projectCapabilities.value.find((entry) => entry.capability === capability) ?? null;
  }

  function scenarioCreateCapability(mode: "conquest" | "battle"): CapabilityEntry | null {
    return projectCapability(`scenario-create-${mode}`);
  }

  return {
    resourceCatalogRefreshing,
    resourceCatalogError,
    shell,
    buildEnvironment,
    summary,
    projectSessionGeneration,
    lastCheckpointReceipt,
    checkpointError,
    mapResourceDialogMode,
    mapPreviewRequest,
    busyAction,
    globalErrorMessage,
    errorMessage,
    areaEditMessage,
    topologyEditMessage,
    rasterEditMessage,
    areaEditError,
    topologyEditError,
    rasterEditError,
    scenarioEditMessage,
    scenarioEditError,
    scenarioRuleMessage,
    scenarioRuleError,
    scenarioRuleMessages,
    dialogueEditMessage,
    dialogueEditError,
    diplomacyEditMessage,
    diplomacyEditError,
    countryEditMessage,
    countryEditError,
    armyDefinitionEditMessage,
    armyDefinitionEditError,
    cardDefinitionEditMessage,
    cardDefinitionEditError,
    eventEditMessage,
    eventEditError,
    validationIssues,
    operationWarnings,
    semanticHistoryIssue,
    validationSnapshot,
    importedArtifact,
    projectArtifactsById,
    battleEntryCandidateArtifactsById,
    mapWrapXEditMessage,
    mapWrapXEditError,
    mapPresentationEditMessage,
    mapPresentationEditError,
    importedScenarioArtifact,
    scenarioResources,
    managedResources,
    projectCapabilities,
    armyDefinitions,
    cardDefinitions,
    cardUi,
    cardUiEditMessage,
    cardUiEditError,
    mainHud,
    mainHudEditMessage,
    mainHudEditError,
    mainMenuBackgrounds,
    mainMenuTitleAtlases,
    generalPortraits,
    countryVisuals,
    countryProfiles,
    gameplayRules,
    commanderDefinitions,
    commanderReferenceIndex,
    campaignCardAtlases,
    battleEntryAtlases,
    battleEntryAtlasEditMessage,
    battleEntryAtlasEditError,
    battlePresentation,
    conquestList,
    scenarioRuntimeIdentity,
    battlePresentationEditMessage,
    battlePresentationEditError,
    battleMusic,
    mapDisplay,
    mapObjectScale,
    assetLibrary,
    appIcons,
    appNames,
    appBuildIdentity,
    medalRules,
    stringTables,
    interfaceEditMessage,
    interfaceEditError,
    assetLibraryEditMessage,
    assetLibraryEditError,
    medalRulesEditMessage,
    medalRulesEditError,
    stringTablesEditMessage,
    stringTablesEditError,
    generalPortraitEditMessage,
    generalPortraitEditError,
    countryVisualEditMessage,
    countryVisualEditError,
    commanderDefinitionEditMessage,
    commanderDefinitionEditError,
    workingCopyRecovery,
    recoveryBusyEntryId,
    recoveryRefreshing,
    recoveryError,
    scenarioArtifactsById,
    scenarioCatalogProgress,
    scenarioCatalogFailures,
    countryStructurePlans,
    importedEventArtifact,
    eventArtifactsById,
    projectSessions,
    sessionRefreshing,
    sessionRestoreBusyId,
    sessionError,
    lastSessionRestore,
    activeImportedMapId,
    selectedMapArea,
    viewportPointer,
    viewportZoom,
    viewportChunkCount,
    mapDataRevisions,
    mapGeometryRevisions,
    mapVisualRevisions,
    deployPlan,
    deployResult,
    exportResult,
    backgroundOperation,
    activeBackgroundOperationId,
    backgroundCancelPending,
    buildAccepted,
    buildDialogOpen,
    projectExportDialogOpen,
    projectExportOperation,
    projectExportActive,
    buildPreparationActive,
    buildPreparationCanceled,
    modOrphanScan,
    modOrphanRemoval,
    mumuDevices,
    mumuDiscoveryPending,
    mumuDiscoveryAttempted,
    mumuDeviceErrorMessage,
    mumuDeviceError,
    mumuAcceptanceEnabled,
    selectedMumuTargetId,
    remakeBuildVariant,
    remakeBuildTargetAbi,
    connectionMode,
    resetMumuState,
    resetModSlimmingState,
    setGlobalError,
    setMumuDeviceError,
    setAreaEditError,
    setTopologyEditError,
    setRasterEditError,
    setMapPresentationEditError,
    setMapWrapXEditError,
    setScenarioEditError,
    setScenarioRuleError,
    setScenarioRuleErrorFor,
    scenarioRuleMessageFor,
    clearScenarioRuleErrors,
    setDialogueEditError,
    setDiplomacyEditError,
    setCountryEditError,
    setArmyDefinitionEditError,
    setCardDefinitionEditError,
    setEventEditError,
    setCardUiEditError,
    setMainHudEditError,
    setInterfaceEditError,
    setAssetLibraryEditError,
    setMedalRulesEditError,
    setStringTablesEditError,
    setGeneralPortraitEditError,
    setCountryVisualEditError,
    setCommanderDefinitionEditError,
    clearCommanderDefinitionEditError,
    setBattlePresentationEditError,
    setBattleEntryAtlasEditError,
    setManagedResourceEditError,
    publishOperationWarnings,
    publishProjectMapName,
    acknowledgedProjectMapState,
    clearSemanticHistoryIssue,
    ready,
    importedScenarioArtifacts,
    importedProjectArtifacts,
    currentProjectMapArtifact,
    mapNavigationArtifacts,
    importedBattleEntryCandidateArtifacts,
    importedEventArtifacts,
    scenarioCatalogLoading,
    backgroundOperationActive,
    buildOperation,
    buildOperationActive,
    showBuildDialog,
    hideBuildDialog,
    validationIsStale,
    hasErrors,
    selectedImportedMap,
    selectedMapCapability,
    mapCapability,
    mapAreaEditCapability,
    mapAreaEditSupported,
    mapWrapXEditCapability,
    mapWrapXEditSupported,
    mapPresentationEditCapability,
    mapPresentationEditSupported,
    topologyEditSupported,
    physicalTopologyEditSupported,
    rasterEditSupported,
    scenarioEditSupported,
    scenarioAreaCountryEditSupported,
    scenarioCapabilitySupported,
    countryEditSupported,
    countryAllianceEditSupported,
    dialogueEditSupported,
    diplomacyEditSupported,
    armyDefinitionEditSupported,
    cardDefinitionEditSupported,
    cardUiEditSupported,
    mainHudEditSupported,
    mainMenuBackgroundEditSupported,
    mainMenuTitleAtlasEditSupported,
    generalPortraitEditSupported,
    countryVisualEditSupported,
    cardVisualEditSupported,
    commanderDefinitionEditSupported,
    commanderDefinitionAddSupported,
    campaignCardAtlasEditSupported,
    canEditConquestButtonVisual,
    canEditConquestBackground,
    campaignCardManagedTextEditSupported,
    battleEntryAtlasEditSupported,
    battlePresentationEditSupported,
    battleEntryOrphanCleanupSupported,
    battleMusicEditSupported,
    mapDisplayEditSupported,
    countryProfilesEditSupported,
    mapObjectScaleEditSupported,
    assetLibraryEditSupported,
    appIconEditSupported,
    appNameEditSupported,
    appBuildIdentityEditSupported,
    medalRulesEditSupported,
    stringTablesEditSupported,
    eventEditSupported,
    eventTriggerSupported,
    eventMediaSupported,
    eventPopupLayoutSupported,
    applyChangeSet,
    lastAppliedChangeSet,
    resetScenarioArtifacts,
    resetProjectArtifacts,
    mapDataRevision,
    mapGeometryRevision,
    mapVisualRevision,
    resetEventArtifacts,
    upsertProjectArtifact,
    upsertBattleEntryCandidateArtifact,
    upsertEventArtifact,
    activateImportedProjectArtifact,
    previewImportedMap,
    activateImportedEventArtifact,
    upsertScenarioArtifact,
    findScenarioArtifactByPath,
    activateImportedScenario,
    projectArtifactForScenario,
    applyBackgroundProgress,
    projectCapability,
    scenarioCreateCapability,
  };
}

export type WorkspaceCore = ReturnType<typeof createWorkspaceCore>;
