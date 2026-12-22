import type { LocalizableMessage, TranslationParams } from "../../i18n/contracts";
import type { CanonicalScenarioTaxRules, CapabilityEntry, ChangeSet, EditorCommand, ImportPreview, ImportedMapSummary, ProjectArtifactFormat, ScenarioResourceDescriptor, ProjectSummary } from "../../types/contracts";

export interface ValidationSnapshot {
  revision: number;
  importId: string | null;
}

export interface ScenarioCatalogProgress {
  completed: number;
  total: number;
  activeResourceId: string | null;
}

export interface ScenarioCatalogFailure {
  resourceId: string;
  fileName: string;
  message: string;
  messageKey?: string;
  messageParams?: TranslationParams;
}

export const SEMANTIC_HISTORY_ISSUE_CODES = new Set([
  "SEMANTIC_HISTORY_WRITE_FAILED",
  "SEMANTIC_HISTORY_INTERRUPTED"
]);
export const COUNTRY_DEFINITIONS_IMPORT_ID = "project-country-definitions";
export const COUNTRY_PROFILES_IMPORT_ID = "project-country-profiles";
export const CARD_UI_IMPORT_ID = "project-card-ui";
export const MAIN_HUD_IMPORT_ID = "project-main-hud";
export const MAIN_MENU_BACKGROUNDS_IMPORT_ID = "project-main-menu-backgrounds";
export const MAIN_MENU_TITLE_ATLASES_IMPORT_ID = "project-main-menu-title-atlases";
export const GENERAL_PORTRAITS_IMPORT_ID = "project-general-portraits";
export const COUNTRY_VISUALS_IMPORT_ID = "project-country-visuals";
export const COMMANDER_DEFINITIONS_IMPORT_ID = "project-commander-definitions";
export const COMMANDER_REFERENCE_INDEX_RESOURCE_ID = "project-commander-reference-index";
export const CAMPAIGN_CARD_ATLASES_IMPORT_ID = "project-campaign-card-atlases";
export const BATTLE_ENTRY_ATLASES_IMPORT_ID = "project-battle-entry-atlases";
export const BATTLE_MUSIC_IMPORT_ID = "project-battle-music";
export const MAP_DISPLAY_IMPORT_ID = "project-map-display";
export const MAP_OBJECT_SCALE_IMPORT_ID = "project-map-object-scale";
export const ASSET_LIBRARY_IMPORT_ID = "project-asset-library";
export const APP_ICONS_IMPORT_ID = "project-app-icons";
export const APP_NAMES_IMPORT_ID = "project-app-names";
export const APP_BUILD_IDENTITY_IMPORT_ID = "project-app-build-identity";
export const MEDAL_RULES_IMPORT_ID = "project-medal-rules";
export const STRING_TABLES_IMPORT_ID = "project-string-tables";

export type InterfaceEditorCommand = Extract<
  EditorCommand,
  {
    type:
      | "replaceMainMenuBackgrounds"
      | "restoreMainMenuBackgrounds"
      | "replaceMainMenuTitleAtlases"
      | "restoreMainMenuTitleAtlases"
      | "setMainMenuLayout"
      | "putMainMenuElementVisual"
      | "restoreMainMenuElementVisual"
      | "replaceCampaignCardCompleteImage"
      | "putConquestButtonVisual"
      | "putConquestBackground"
      | "setCampaignCardComposition"
      | "putBattleMusic"
      | "putSoundEffect"
      | "removeBattleMusic"
      | "restoreBattleMusic"
      | "putScopedBattleMusic"
      | "removeScopedBattleMusic"
      | "replaceMapDisplay"
      | "replaceMapObjectScale"
      | "updateMapObjectPlacements"
      | "replaceAppIcons"
      | "replaceAppNames"
      | "replaceAppBuildIdentity";
  }
>;

export type MedalRulesEditorCommand = Extract<
  EditorCommand,
  { type: "replaceMedalRules" | "resetMedalRules" }
>;

export type AssetLibraryEditorCommand = Extract<
  EditorCommand,
  { type: "mutateAssetLibrary" }
>;

export type StringTablesEditorCommand = Extract<
  EditorCommand,
  { type: "patchStringTableValues" }
>;

export type GeneralPortraitEditorCommand = Extract<
  EditorCommand,
  { type: "replaceGeneralPortrait" | "addGeneralPortrait" }
>;

export type CountryVisualEditorCommand = Extract<
  EditorCommand,
  { type: "putCountryVisualSprite" | "removeCountryVisualSprite" }
>;

export type CommanderDefinitionEditorCommand = Extract<
  EditorCommand,
  {
    type:
      | "replaceCommanderDefinition"
      | "addCommanderDefinition"
      | "renameCommanderIdentity"
  }
>;

export type BattlePresentationEditorCommand = Extract<
  EditorCommand,
  { type: "replaceBattlePresentation" | "replaceBattleGlobalRules" | "replaceBattlePanelCover" }
>;

export type ConquestListEditorCommand = Extract<
  EditorCommand,
  { type: "replaceConquestGlobalRules" | "replaceConquestDisplayOrder" | "replaceConquestCountrySelectStyle" }
>;

export type BattleEntryAtlasEditorCommand = Extract<
  EditorCommand,
  {
    type:
      | "replaceBattleEntryButton"
      | "replaceBattleEntryTitle"
      | "generateBattleEntryTitle"
      | "removeOrphanBattleEntrySprites";
  }
>;

export type TopologyEditorCommand = Extract<
  EditorCommand,
  { type: "setAreaEdgeBlocked" | "setAreaPhysicalEdge" | "setAreaPassage" | "setAreaLink" }
>;

export const previewSummary: ProjectSummary = {
  revision: 1,
  name: "演示工作区",
  rootPath: "浏览器预览",
  mode: "conquest",
  activeScenario: "征服 1 · 钢铁同盟",
  activeMapId: 1,
  mapCount: 1,
  areaCount: 1947,
  countryCount: 51,
  armyCount: 3996,
  dirty: false,
  dirtyImportIds: [],
  pendingDeploymentImportIds: [],
  canUndo: false,
  canRedo: false
};

export const previewProjectCapabilities: readonly CapabilityEntry[] = [
  {
    capability: "scenario-create-conquest",
    status: "supported",
    message: "场景运行身份已经建立完整证据链，可创建征服场景"
  },
  {
    capability: "scenario-create-battle",
    status: "supported",
    message: "可复用原游戏入口素材创建战役；浏览器预览仍不会执行本地写入"
  }
];

export function projectArtifactFormat(artifact: ImportPreview): ProjectArtifactFormat {
  if (artifact.artifactKind === "battle-entry-candidates-v1") {
    throw new Error("战役入口候选图片不能作为工程文件导出。");
  }
  if (artifact.artifactKind === "remake-scenario-events-xml") return "scenario-events-xml";
  if (artifact.artifactKind === "remake-scenario-xml") return "scenario-xml";
  return artifact.artifactKind.startsWith("native-package-")
    ? (artifact.artifactKind.replace("native-package-", "native-") as ProjectArtifactFormat)
    : (artifact.artifactKind.replace("wc2-project-", "wc2map-") as ProjectArtifactFormat);
}

export function resolveMapCapability(
  artifact: ImportPreview | null | undefined,
  map: ImportedMapSummary | null | undefined,
  capability: string
): CapabilityEntry | null {
  if (!map) return null;
  const scoped = map.capabilities?.find((entry) => entry.capability === capability);
  if (scoped) return scoped;
  return artifact?.capabilities.find(
    (entry) => entry.capability === capability
  ) ?? null;
}

export function importFingerprint(...artifacts: Array<ImportPreview | null>): string | null {
  const value = artifacts.map((artifact) => artifact?.importId).filter(Boolean).join("|");
  return value || null;
}

export function artifactPathKey(value: string): string {
  const normalized = value.replaceAll("\\", "/").toLocaleLowerCase("en-US");
  if (normalized.startsWith("//?/unc/")) return `//${normalized.slice("//?/unc/".length)}`;
  if (normalized.startsWith("//?/")) return normalized.slice("//?/".length);
  return normalized;
}

export function reconcileScenarioResourcePaths(
  resources: readonly ScenarioResourceDescriptor[],
  artifacts: readonly ImportPreview[]
): ScenarioResourceDescriptor[] {
  const sourceByPath = new Map<string, string>();
  for (const artifact of artifacts) {
    if (!artifact.scenario) continue;
    sourceByPath.set(artifactPathKey(artifact.artifactPath), artifact.artifactPath);
    const workingFile = `${artifact.workingCopyPath.replace(/[\\/]+$/u, "")}/${artifact.scenario.fileName}`;
    sourceByPath.set(artifactPathKey(workingFile), artifact.artifactPath);
  }
  
  return resources.map((resource) => {
    const source = sourceByPath.get(artifactPathKey(resource.artifactPath));
    return source && source !== resource.artifactPath ? { ...resource, artifactPath: source } : resource;
  });
}

export function projectAssetsPath(rootPath: string, relativePath: string): string {
  const separator = rootPath.includes("\\") ? "\\" : "/";
  const root = rootPath.replace(/[\\/]+$/, "");
  const relative = relativePath.replaceAll("\\", "/").replace(/^\/+/, "");
  return [root, "app", "src", "main", "assets", ...relative.split("/")].join(separator);
}

export function defaultBuildOutputDirectory(rootPath: string): string {
  const separator = rootPath.includes("\\") ? "\\" : "/";
  return `${rootPath.replace(/[\\/]+$/u, "")}${separator}apk-output`;
}

export function patchScenarioArtifact(
  artifact: ImportPreview,
  change: ChangeSet
): ImportPreview {
  let scenario = artifact.scenario;
  if (!scenario) return artifact;
  const scenarioId = scenario.id;
  let changed = false;
  const countryUpdate = change.scenarioCountryUpdates?.find(
    (update) => update.importId === artifact.importId && update.scenarioId === scenarioId
  );
  if (countryUpdate) {
    scenario = { ...scenario, countries: countryUpdate.countries };
    changed = true;
  }
  const dialogueUpdate = change.scenarioDialogueUpdates?.find(
    (update) => update.importId === artifact.importId && update.scenarioId === scenarioId
  );
  if (dialogueUpdate) {
    scenario = { ...scenario, dialogues: dialogueUpdate.dialogues };
    changed = true;
  }
  const diplomacyUpdate = change.scenarioDiplomacyUpdates?.find(
    (update) => update.importId === artifact.importId && update.scenarioId === scenarioId
  );
  if (diplomacyUpdate) {
    if (diplomacyUpdate.diplomacy) {
      scenario = { ...scenario, diplomacy: diplomacyUpdate.diplomacy };
    } else {
      const { diplomacy: _removedDiplomacy, ...scenarioWithoutDiplomacy } = scenario;
      scenario = scenarioWithoutDiplomacy;
    }
    changed = true;
  }
  const maintenanceUpdate = change.scenarioMaintenanceUpdates?.find(
    (update) => update.importId === artifact.importId && update.scenarioId === scenarioId
  );
  if (maintenanceUpdate) {
    scenario = {
      ...scenario,
      maintenance: { ...maintenanceUpdate.maintenance },
      ruleInheritance: { ...maintenanceUpdate.ruleInheritance }
    };
    changed = true;
  }
  const taxUpdate = change.scenarioTaxUpdates?.find(
    (update) => update.importId === artifact.importId && update.scenarioId === scenarioId
  );
  if (taxUpdate) {
    scenario = {
      ...scenario,
      taxRules: cloneScenarioTaxRules(taxUpdate.taxRules)
    };
    changed = true;
  }
  const worldWrapUpdate = change.scenarioWorldWrapUpdates?.find(
    (update) => update.importId === artifact.importId && update.scenarioId === scenarioId
  );
  let worldWrapEligibility = artifact.scenarioWorldWrapEligibility;
  if (worldWrapUpdate) {
    scenario = {
      ...scenario,
      worldWrap: worldWrapUpdate.enabled,
      ruleInheritance: { ...worldWrapUpdate.ruleInheritance }
    };
    worldWrapEligibility = worldWrapUpdate.eligibility;
    changed = true;
  }
  let areaEnableState = artifact.scenarioAreaEnableState;
  let capabilities = artifact.capabilities;
  const areaEnableUpdates = change.scenarioAreaEnableUpdates?.filter(
    (update) => update.importId === artifact.importId && update.scenarioId === scenarioId
  ) ?? [];
  if (areaEnableState && areaEnableUpdates.length > 0) {
    const enabledAreas = [...areaEnableState.enabledAreas];
    let finalUpdate = null as (typeof areaEnableUpdates)[number] | null;
    for (const update of areaEnableUpdates) {
      if (
        !Number.isInteger(update.areaId)
        || update.areaId < 0
        || update.areaId >= enabledAreas.length
      ) continue;
      enabledAreas[update.areaId] = update.enabled;
      finalUpdate = update;
    }
    if (finalUpdate) {
      areaEnableState = {
        ...areaEnableState,
        enabledAreaCount: finalUpdate.enabledAreaCount,
        enabledAreas
      };
      worldWrapEligibility = finalUpdate.eligibility;
      capabilities = patchScenarioWorldWrapEnableCapability(
        capabilities,
        finalUpdate.eligibility
      );
      changed = true;
    }
  }
  const areaUpdates = (change.scenarioAreaUpdates ?? []).filter(
    (update) => update.importId === artifact.importId && update.scenarioId === scenarioId
  );
  const areaRemovals = (change.scenarioAreaRemovals ?? []).filter(
    (removal) => removal.importId === artifact.importId && removal.scenarioId === scenarioId
  );
  if (areaUpdates.length > 0 || areaRemovals.length > 0) {
    const areas = { ...scenario.areas };
    for (const removal of areaRemovals) delete areas[String(removal.areaId)];
    for (const update of areaUpdates) areas[String(update.area.id)] = update.area;
    scenario = { ...scenario, areas };
    changed = true;
  }
  return changed
    ? {
        ...artifact,
        scenario,
        capabilities,
        ...(areaEnableState ? { scenarioAreaEnableState: areaEnableState } : {}),
        ...(worldWrapEligibility
          ? { scenarioWorldWrapEligibility: worldWrapEligibility }
          : {})
      }
    : artifact;
}

export function cloneScenarioTaxRules(value: CanonicalScenarioTaxRules): CanonicalScenarioTaxRules {
  return {
    mode: value.mode,
    overrides: Object.fromEntries(
      Object.entries(value.overrides).map(([areaId, override]) => [
        areaId,
        {
          ...override,
          sourceAttributes: { ...override.sourceAttributes }
        }
      ])
    )
  };
}

export function scenarioTaxRulesEqual(
  left: CanonicalScenarioTaxRules,
  right: CanonicalScenarioTaxRules
): boolean {
  if (left.mode !== right.mode) return false;
  const leftIds = Object.keys(left.overrides).sort((a, b) => Number(a) - Number(b));
  const rightIds = Object.keys(right.overrides).sort((a, b) => Number(a) - Number(b));
  if (leftIds.length !== rightIds.length) return false;
  return leftIds.every((areaId, index) => {
    if (areaId !== rightIds[index]) return false;
    const leftValue = left.overrides[areaId];
    const rightValue = right.overrides[areaId];
    if (!leftValue || !rightValue
      || leftValue.areaType !== rightValue.areaType
      || leftValue.tax !== rightValue.tax
      || leftValue.industry !== rightValue.industry) {
      return false;
    }
    const leftAttributes = Object.entries(leftValue.sourceAttributes)
      .sort(([a], [b]) => a.localeCompare(b));
    const rightAttributes = Object.entries(rightValue.sourceAttributes)
      .sort(([a], [b]) => a.localeCompare(b));
    return leftAttributes.length === rightAttributes.length
      && leftAttributes.every(([name, value], attributeIndex) => {
        const target = rightAttributes[attributeIndex];
        return target?.[0] === name && target[1] === value;
      });
  });
}

export function patchScenarioWorldWrapEnableCapability(
  capabilities: ImportPreview["capabilities"],
  eligibility: NonNullable<ImportPreview["scenarioWorldWrapEligibility"]>
): ImportPreview["capabilities"] {
  return capabilities.map((entry) => entry.capability === "scenario-world-wrap-enable"
    ? {
        ...entry,
        status: eligibility.eligible ? "supported" : "blocked",
        message: eligibility.eligible
          ? "Map #1、地块启用表和地图地块表已通过严格数量与 SHA-256 门禁"
          : "当前场景运行证据尚未满足地图循环资格"
      }
    : entry);
}

export function patchProjectArtifact(
  artifact: ImportPreview,
  change: ChangeSet
): ImportPreview {
  const resizeUpdates = change.mapResizeUpdates?.filter(
    (update) => update.importId === artifact.importId
  );
  const presentationUpdates = change.mapPresentationUpdates?.filter(
    (update) => update.importId === artifact.importId
  );
  const wrapXUpdates = change.mapWrapXUpdates?.filter(
    (update) => update.importId === artifact.importId
  );
  const topologyUpdates = change.mapTopologyUpdates?.filter(
    (update) => update.importId === artifact.importId
  );
  const annotationUpdates = change.mapAnnotationUpdates?.filter(
    (update) => update.importId === artifact.importId
  );
  if (
    !resizeUpdates?.length
    && !presentationUpdates?.length
    && !wrapXUpdates?.length
    && !topologyUpdates?.length
    && !annotationUpdates?.length
  ) {
    return artifact;
  }
  const resizeByMapId = new Map(
    resizeUpdates?.map((update) => [update.map.mapId, update.map]) ?? []
  );
  const presentationByMapId = new Map(
    presentationUpdates?.map((update) => [update.mapId, update.presentation]) ?? []
  );
  const wrapXByMapId = new Map(
    wrapXUpdates?.map((update) => [update.mapId, update.wrapX]) ?? []
  );
  const oneWayEdgesByMapId = new Map(
    topologyUpdates?.map((update) => [update.mapId, update.oneWayEdges ?? []]) ?? []
  );
  const blockedEdgesByMapId = new Map(
    topologyUpdates?.map((update) => [update.mapId, update.blockedEdges]) ?? []
  );
  const adjacencyByMapId = new Map(
    topologyUpdates?.map((update) => [update.mapId, update.adjacency]) ?? []
  );
  const annotationsByMapId = new Map(
    annotationUpdates?.map((update) => [update.mapId, update.annotations]) ?? []
  );
  const annotationAssetsByMapId = new Map(
    annotationUpdates?.map((update) => [update.mapId, update.annotationAssets]) ?? []
  );
  let changed = false;
  const maps = artifact.maps.map((map) => {
    const resized = resizeByMapId.get(map.mapId);
    if (resized) {
      changed = true;
      return resized;
    }
    const hasPresentation = presentationByMapId.has(map.mapId);
    const hasWrapX = wrapXByMapId.has(map.mapId);
    const hasTopology = blockedEdgesByMapId.has(map.mapId);
    const hasAnnotations = annotationsByMapId.has(map.mapId);
    if (!hasPresentation && !hasWrapX && !hasTopology && !hasAnnotations) return map;
    changed = true;
    return {
      ...map,
      ...(hasPresentation
        ? { presentation: presentationByMapId.get(map.mapId)! }
        : {}),
      ...(hasWrapX ? { wrapX: wrapXByMapId.get(map.mapId)! } : {}),
      ...(hasTopology ? {
        adjacency: adjacencyByMapId.get(map.mapId)!,
        blockedEdges: blockedEdgesByMapId.get(map.mapId)!,
        oneWayEdges: oneWayEdgesByMapId.get(map.mapId)!,
        movementRules: topologyUpdates?.find(update => update.mapId === map.mapId)?.movementRules ?? map.movementRules
      } : {}),
      ...(hasAnnotations ? {
        annotations: annotationsByMapId.get(map.mapId)!,
        annotationAssets: annotationAssetsByMapId.get(map.mapId)!
      } : {})
    };
  });
  return changed ? { ...artifact, maps } : artifact;
}

export function localizableError(
  source: string | LocalizableMessage,
  messageKey?: string,
  messageParams?: TranslationParams
): LocalizableMessage | null {
  if (typeof source !== "string") return { ...source };
  if (!source) return null;
  return {
    message: source,
    ...(messageKey ? { messageKey } : {}),
    ...(messageParams ? { messageParams } : {})
  };
}

export function sameStringArray(left: readonly string[], right: readonly string[]): boolean {
  if (left.length !== right.length) return false;
  return left.every((value, index) => value === right[index]);
}

export interface WorkspaceCheckpointReceipt {
  rootPath: string;
  revision: number;
  savedAtUnixMs: number;
}
