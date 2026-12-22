import type { AreaAnchors, AreaPoint, AreaRect, AreaTerrain, AreaType, CapabilityEntry, CanonicalConquestCountrySelectStyle, ConquestListProjectUpdate, DeploymentRecoveryReloadError, DeployTargetScope, ImportPreview, ManagedProjectResourceDescriptor, ProjectArtifactFormat, ProjectOpenResult, ScenarioResourceDescriptor, ScenarioRuntimeIdentityUpdate } from "./core";
import type { CanonicalCardUiLayout, CanonicalCardUiTitle, CanonicalCommanderDefinition, CanonicalMainHudLayout, CanonicalMainMenuLayout, CardUiAssetSlot, CardUiProjectUpdate, CardUiTitleTextSource, CommanderDefinitionProjectUpdate, CommanderReferenceIndexUpdate, CountryVisualProjectUpdate, GeneralPortraitProjectUpdate, MainHudElementId, MainHudProjectUpdate, MainMenuBackgroundProjectUpdate, MainMenuElementId, MainMenuTitleAtlasProjectUpdate } from "./interface-resources";
import type { AppBuildIdentityProjectUpdate, AppIconProjectUpdate, AppNameProjectUpdate, AssetLibraryMutation, AssetLibraryProjectUpdate, BattleEntryAtlasProjectUpdate, BattleEntryTitleLocale, BattleEntryTitleTextSource, BattleMusicProjectUpdate, BattleMusicScopeKind, BattleMusicSlot, BattlePresentationIdentity, BattlePresentationProjectUpdate, CampaignCardAtlasProjectUpdate, CampaignCardSeries, CampaignCardTextMode, CanonicalBattleEntrySprite, CanonicalBattleGlobalRules, CanonicalBattlePresentation, CanonicalCountryProfileProject, CanonicalFogOfWarOverride, CanonicalMapDisplayOverride, CanonicalMedalRules, CountryProfileProjectUpdate, MapDisplayProjectUpdate, MapObjectScaleProjectUpdate, MedalRulesProjectUpdate, ScenarioCountryStructureChange, ScenarioCountryStructurePlan, StringTableProjectUpdate, StringTableValuePatch } from "./project-resources";
import type { ArmyDefinitionIdentity, ArmyDefinitionUpdate, CanonicalArmyDefinitionPlacement, CanonicalBattleDialogue, CanonicalCardDefinitionPlacement, CanonicalDiplomacyRules, CanonicalScenarioCountry, CanonicalScenarioGlobalRules, CanonicalScenarioMaintenanceRules, CanonicalScenarioTaxRules, CardDefinitionIdentity, CardDefinitionUpdate, MapEconomyBatchOperation, ScenarioAreaBatchOperation, ScenarioAreaEnableUpdate, ScenarioAreaObjectState, ScenarioAreaRemoval, ScenarioAreaUpdate, ScenarioCountryRosterUpdate, ScenarioDialogueUpdate, ScenarioDiplomacyUpdate, ScenarioLifecycleUpdate, ScenarioMaintenanceUpdate, ScenarioMode, ScenarioTaxBatchOperation, ScenarioTaxBatchSelector, ScenarioTaxUpdate, ScenarioWorldWrapUpdate } from "./scenario";

import type { ProjectSummary } from "./core";

export type EventAttributes = Record<string, string>;

export type EventAssetKind =
  | "event-image"
  | "media-image"
  | "media-audio"
  | "popup-layout"
  | "popup-image";

export interface EventAssetSummary {
  relativePath: string;
  kind: EventAssetKind;
  sizeBytes: number;
  sha256: string;
  width: number | null;
  height: number | null;
}

export interface EventAssetInventoryUpdate {
  importId: string;
  assets: EventAssetSummary[];
}

export interface EventPopupRegion {
  x: number;
  y: number;
  width: number;
  height: number;
  fontSize: number | null;
}

export interface EventPopupModeLayout {
  image: EventPopupRegion;
  title: EventPopupRegion;
  body: EventPopupRegion;
  effect: EventPopupRegion;
  choices: EventPopupRegion;
  confirm: EventPopupRegion;
}

export interface EventPopupLayouts {
  withImage: EventPopupModeLayout;
  withoutImage: EventPopupModeLayout;
}

export interface EventPopupElementAssets {
  image: string;
  title: string;
  body: string;
  effect: string;
  choices: string;
  confirm: string;
}

export type EventPopupChoiceFillMode = "color" | "image";

export interface EventPopupChoiceStyle {
  fillMode: EventPopupChoiceFillMode;
  asset: string;
  background: string;
  selectedBackground: string;
  border: string;
  selectedBorder: string;
  text: string;
  selectedText: string;
}

export type EventPopupConfirmMode = "original" | "custom" | "image";

export interface EventPopupConfirmStyle {
  mode: EventPopupConfirmMode;
  asset: string;
  background: string;
  pressedBackground: string;
  border: string;
  icon: string;
}

export interface EventPopupStyle {
  id: string;
  name: string;
  background: string;
  elementAssets: EventPopupElementAssets;
  layouts: EventPopupLayouts;
  choiceStyle: EventPopupChoiceStyle;
  confirmStyle: EventPopupConfirmStyle;
}

export interface CanonicalEventPopupLayout extends EventPopupStyle {
  version: 3;
  migratedFrom: 1 | 2 | null;
  width: 960;
  height: 640;
  styles: EventPopupStyle[];
}

export interface EventPopupLayoutUpdate {
  importId: string;
  layout: CanonicalEventPopupLayout | null;
}

export interface CanonicalEventImage {
  attributes: EventAttributes;
}

export interface CanonicalEventNotice {
  attributes: EventAttributes;
  imagesAttributes: EventAttributes;
  images: CanonicalEventImage[];
}

export interface CanonicalEventCondition {
  attributes: EventAttributes;
}

export interface CanonicalEventAction {
  attributes: EventAttributes;
}

export interface CanonicalEventChoice {
  attributes: EventAttributes;
  actionsAttributes: EventAttributes;
  actions: CanonicalEventAction[];
}

export interface CanonicalEventDefinition {
  sourceIndex: number | null;
  attributes: EventAttributes;
  triggerAttributes: EventAttributes;
  notice: CanonicalEventNotice;
  conditionsAttributes: EventAttributes;
  conditions: CanonicalEventCondition[];
  actionsAttributes: EventAttributes;
  actions: CanonicalEventAction[];
  choicesAttributes: EventAttributes;
  choices: CanonicalEventChoice[];
  extensionLocked: boolean;
}

export interface CanonicalEventScenario {
  sourceIndex: number;
  attributes: EventAttributes;
  events: CanonicalEventDefinition[];
  extensionsPresent: boolean;
}

export interface CanonicalScenarioEvents {
  fileName: "scenario_events.xml";
  scenarios: CanonicalEventScenario[];
}

export interface EventScenarioState {
  attributes: EventAttributes;
  events: CanonicalEventDefinition[];
}

export type EventTriggerMode =
  | "opening"
  | "exact"
  | "rounds"
  | "periodic"
  | "random"
  | "conditions"
  | "lifecycle";

export type EventLifecyclePhase =
  | "roundStart"
  | "countryTurnStart"
  | "countryTurnEnd"
  | "territoryChanged"
  | "countryDefeated"
  | "unitSpawned"
  | "unitRemoved"
  | "combatResolved"
  | "constructionChanged"
  | "eventResolved";

export interface EventDocumentUpdate {
  importId: string;
  document: CanonicalScenarioEvents;
}

export interface CanonicalEventTriggerRules {
  mode: EventTriggerMode | null;
  round: number | null;
  rounds: number[] | null;
  chance: number | null;
  period: number | null;
  randomStart: number | null;
  randomEnd: number | null;
  sustainTurns: number | null;
  country: string | null;
  phase: EventLifecyclePhase | null;
  area: number | null;
  sourceCountry: string | null;
  targetCountry: string | null;
  eventId: string | null;
  choiceId: string | null;
  army: string | null;
}

export interface EventTriggerUpdate {
  importId: string;
  scenarioIndex: number;
  eventIndex: number;
  rules: CanonicalEventTriggerRules;
}

export interface CanonicalPresentationAssetReference {
  name: string;
  mimeType: string;
  file: string;
  textureSampling?: "stretch" | "source" | "features";
}

export interface CanonicalPresentationObjectGroup {
  id: string;
  name: string;
}

export interface CanonicalPresentationLayerState {
  background: boolean;
  terrain: boolean;
  borders: boolean;
  annotations: boolean;
  labels: boolean;
}

export type CanonicalPresentationLineStyle = "solid" | "dashed";
export type CanonicalPresentationBoundaryPlacement = "above" | "below";
export type CanonicalPresentationTextureKind = "land" | "sea";

export interface CanonicalMapStyle {
  oceanColor: string;
  landColor: string;
  borderColor: string;
  borderWidth: number;
  borderLineStyle: CanonicalPresentationLineStyle;
  internalDashLength: number;
  internalDashGap: number;
  seaBorderColor: string;
  seaBorderWidth: number;
  seaBorderLineStyle: CanonicalPresentationLineStyle;
  seaInternalDashLength: number;
  seaInternalDashGap: number;
  coastColor: string;
  coastWidth: number;
  coastLineStyle: CanonicalPresentationLineStyle;
  coastGlowEnabled: boolean;
  coastGlowColor: string;
  coastGlowWidth: number;
  coastGlowOpacity: number;
  coastShadowEnabled: boolean;
  coastShadowColor: string;
  coastShadowWidth: number;
  coastShadowOpacity: number;
  landTextureOpacity: number;
  landTextureScale: number;
  landTextureTint: string;
  landTextureTintStrength: number;
  landTextureFollowsColor?: boolean;
  oceanTextureOpacity: number;
  oceanTextureScale: number;
  oceanTextureTint: string;
  oceanTextureTintStrength: number;
  oceanTextureFollowsColor?: boolean;
  selectedColor: string;
  blockedColor: string;
  labelColor: string;
  labelStrokeColor: string;
  objectBoundaryPlacement: CanonicalPresentationBoundaryPlacement;
}

export interface CanonicalVectorBoundary {
  id: string;
  areaA: number;
  areaB: number;
  points: AreaPoint[];
  bounds: AreaRect;
  closed: boolean;
}

export interface CanonicalVectorAreaShape {
  areaId: number;
  loops: AreaPoint[][];
}

export interface CanonicalLineworkStroke {
  id: string;
  points: AreaPoint[];
  bounds: AreaRect;
  closed: boolean;
}

export type CanonicalVisualLayerContent =
  | {
      kind: "map";
      vectorBoundaries: CanonicalVectorBoundary[];
      vectorAreaShapes: CanonicalVectorAreaShape[];
    }
  | { kind: "image"; asset: CanonicalPresentationAssetReference }
  | { kind: "linework"; strokes: CanonicalLineworkStroke[] };

export interface CanonicalVisualLayer {
  id: string;
  name: string;
  visible: boolean;
  opacity: number;
  content: CanonicalVisualLayerContent;
}

export interface CanonicalImageImportRecipe {
  mode: "smart" | "mask";
  terrainColorMode?: "auto" | "light-land" | "dark-land";
  strictSourceRegions?: boolean;
  strictSubdivision?: boolean;
  strictMinRegionPixels?: number;
  clusterCount: number;
  minComponentCells: number;
  colorTolerance: number;
  transparentThreshold: number;
  targetAreaCount: number | null;
  landAreaCountRatio: number | null;
  areaLimitMergePriority: CanonicalPresentationTextureKind | null;
  subdivideAreas: boolean;
  reuseExistingAreas: boolean;
}

export interface CanonicalTextureLibraryEntry {
  id: string;
  kind: CanonicalPresentationTextureKind;
  enabled: boolean;
  asset: CanonicalPresentationAssetReference;
}

export interface CanonicalMapPresentation {
  labelGroups: CanonicalPresentationObjectGroup[];
  annotationGroups: CanonicalPresentationObjectGroup[];
  layers: CanonicalPresentationLayerState;
  style: CanonicalMapStyle;
  visualLayers: CanonicalVisualLayer[];
  background: CanonicalPresentationAssetReference | null;
  sourceMask: CanonicalPresentationAssetReference | null;
  sourceColorGrid: CanonicalPresentationAssetReference | null;
  imageImport: CanonicalImageImportRecipe | null;
  areaTexture: CanonicalPresentationAssetReference | null;
  oceanTexture: CanonicalPresentationAssetReference | null;
  textureLibrary: CanonicalTextureLibraryEntry[];
}

export type MapPresentationAssetTarget =
  | { kind: "background" }
  | { kind: "sourceMask" }
  | { kind: "sourceColorGrid" }
  | { kind: "areaTexture" }
  | { kind: "oceanTexture" }
  | { kind: "texture"; id: string }
  | { kind: "visualLayer"; id: string };

export interface MapPresentationUpdate {
  importId: string;
  mapId: number;
  presentation: CanonicalMapPresentation;
}

export type CanonicalMapAnnotationBoundaryPlacement = "above" | "below" | "inherit";

export interface CanonicalMapAnnotation {
  id: string;
  assetId: string;
  name: string;
  groupId: string | null;
  boundaryPlacement: CanonicalMapAnnotationBoundaryPlacement;
  position: AreaPoint;
  size: number;
  rotation: number;
  scaleX: number;
  scaleY: number;
  skewX: number;
  skewY: number;
  bend: number;
  opacity: number;
  visible: boolean;
}

export interface CanonicalMapAnnotationAsset {
  id: string;
  name: string;
  mimeType: string;
  width: number;
  height: number;
  file: string;
}

export interface MapAnnotationUpdate {
  importId: string;
  mapId: number;
  annotations: CanonicalMapAnnotation[];
  annotationAssets: CanonicalMapAnnotationAsset[];
}

export interface MapWrapXUpdate {
  importId: string;
  mapId: number;
  wrapX: boolean;
}

export interface CanonicalDirectedEdge { from: number; to: number; }
export type AreaPassageMode = "both" | "outbound" | "inbound" | "blocked";

export interface CanonicalBlockedEdge {
  left: number;
  right: number;
}

export interface MapTopologyUpdate {
  movementRules?: Record<string, AreaMovementRules>;
  importId: string;
  mapId: number;
  adjacency: Record<string, number[]>;
  blockedEdges: CanonicalBlockedEdge[];
  oneWayEdges?: CanonicalDirectedEdge[];
}

export interface ImportedMapSummary {
  movementRules?: Record<string, AreaMovementRules>;
  mapId: number;
  name: string;
  width: number;
  height: number;
  gridSize: 4 | 8;
  areaCount: number;
  adjacency?: Record<string, number[]>;
  blockedEdges?: CanonicalBlockedEdge[];
  oneWayEdges?: CanonicalDirectedEdge[];
  wrapX?: boolean | null;
  presentation?: CanonicalMapPresentation;
  annotations?: CanonicalMapAnnotation[];
  annotationAssets?: CanonicalMapAnnotationAsset[];
  capabilities?: CapabilityEntry[];
}

export interface MapResizeUpdate {
  importId: string;
  map: ImportedMapSummary;
}

export interface ExportRequest {
  importId: string;
  format: ProjectArtifactFormat;
  targetPath: string;
}

export interface ExportResult {
  importId: string;
  format: ProjectArtifactFormat | "game-project-zip";
  artifactPath: string;
  entryCount: number;
  archiveBytes: number;
}

export interface PrepareProjectMapReplacementPayload {
  importId: string;
  mapIds: number[];
  removeScenarios: boolean;
  removeEvents: boolean;
  preserveCountryResources?: boolean;
}

export interface ProjectMapCatalogEntry {
  mapId: number;
  name: string;
  width: number;
  height: number;
  areaCount: number;
  scenarioFiles: string[];
}

export interface ProjectMapCatalog {
  rootPath: string;
  maps: ProjectMapCatalogEntry[];
  fingerprint: string;
  missingScenarioLists: boolean;
}

export interface MapManagementBlocker {
  importId: string;
  kind: "unsaved" | "project-map" | "imported-map" | "scenario" | "event" | "resource";
  label: string;
  mapIds: number[];
}

export interface ManageProjectMapPayload {
  rootPath: string;
  action: "add" | "import" | "rename" | "delete" | "initialize";
  mapId: number;
  fingerprint: string;
  name?: string;
  expectedName?: string;
  importId?: string;
  sourceMapId?: number;
  sourceMapIds?: number[];
  removeMapIds?: number[];
  removeBindings?: boolean;
  removeCountryProfiles?: boolean;
  confirm: boolean;
}

export interface ApplyProjectMapReplacementPayload {
  importId: string;
  mapIds: number[];
  planToken: string;
  confirmCleanup: boolean;
  removeScenarios: boolean;
  removeEvents: boolean;
  preserveCountryResources?: boolean;
}

export interface ExportProjectMapResourcesPayload {
  targetPath: string;
}

export interface ExportImportedMapResourcesPayload {
  importId: string;
  mapIds: number[];
  targetPath: string;
}

export interface MapMigrationChange {
  scope: string;
  sourceAreaIds: number[];
  targetAreaIds: number[];
  detail: string;
}

export interface MapMigrationReport {
  preservedObjects?: Array<{ scope: string; sourceAreaId: number; kind: string; countryId: string; state: unknown }>;
  mapId: number;
  oldAreaCount: number;
  newAreaCount: number;
  retained: number;
  renumbered: number;
  split: number;
  merged: number;
  added: number;
  removed: number;
  migratedScenarios: number;
  migratedArmies: number;
  migratedBuildings: number;
  updatedReferences: number;
  changes: MapMigrationChange[];
  conflicts: string[];
}

export interface ProjectMapReplacementPlan {
  importId: string;
  planToken: string;
  revision: number;
  artifactKind: string;
  mapIds: number[];
  replacementFileCount: number;
  existingMapFileCount: number;
  scenarioFileCount: number;
  eventFileCount: number;
  relatedFileCount: number;
  cleanupFileCount: number;
  cleanupSamples: string[];
  removeScenarios: boolean;
  removeEvents: boolean;
  preserveCountryResources?: boolean;
  preservedScenarioFileCount: number;
  preservedEventFileCount: number;
  conflictingScenarioCount: number;
  conflictingEventCount: number;
  conflictSamples: string[];
  notices: string[];
  migrationReports?: MapMigrationReport[];
  blocked: boolean;
  reasons: string[];
}

export interface ProjectMapReplacementResult {
  metadataUpdate?: { summary: ProjectSummary; mapId: number; name?: string; fingerprint: string; resourceState: import("./core").ProjectMapResourceState; artifact?: import("./core").ImportPreview; retiredImportIds?: string[]; changeSet?: ChangeSet };
  importId: string;
  rootPath: string;
  backupPath: string;
  mapIds: number[];
  replacedFileCount: number;
  removedMapFileCount: number;
  removedScenarioFileCount: number;
  removedEventFileCount: number;
  removedRelatedFileCount: number;
  reloadedProject?: ProjectOpenResult;
  reloadError?: DeploymentRecoveryReloadError;
}

export interface ScenarioDeployTargetBinding {
  importId: string;
  scenarioPath: string;
  areasEnablePath: string;
}

export interface EventDeployTargetBinding {
  importId: string;
  documentPath: string;
}

export type DeployPlanRequest =
  | {
      importId: string;
      sourceMapId: number;
      targetSlot: number;
    }
  | {
      kind: "project-resources";
    }
  | {
      kind: "scenario-resources";
      targetBindingVersion: 1;
      scenarioTargets: ScenarioDeployTargetBinding[];
      eventTargets: EventDeployTargetBinding[];
    }
  | {
      kind: "scenario-resources";
    };

interface DeployPlanBase {
  planId: string;
  revision: number;
  targetScope: DeployTargetScope;
  blocked: boolean;
  reasons: string[];
  managedFiles: string[];
  plannedRemovals: string[];
}

export type MapDeployPlan = DeployPlanBase & {
  kind?: never;
  importId: string;
  sourceMapId: number;
  targetSlot: number;
  gridSize: 4 | 8;
};

export type ProjectResourcesDeployPlan = DeployPlanBase & {
  kind: "project-resources";
  managedResourceIds: string[];
};

export type ScenarioResourcesDeployPlan = DeployPlanBase & {
  kind: "scenario-resources";
  scenarioImportIds: string[];
  scenarioTombstoneImportIds: string[];
  eventImportIds: string[];
  managedResourceIds: string[];
  scenarioTargets?: ScenarioDeployTargetBinding[];
  eventTargets?: EventDeployTargetBinding[];
};

export type DeployPlan =
  | MapDeployPlan
  | ProjectResourcesDeployPlan
  | ScenarioResourcesDeployPlan;

interface DeployResultBase {
  mapResourceState?: import("./core").ProjectMapResourceState;
  planId: string;
  targetScope: DeployTargetScope;
  appliedFiles: string[];
  removedFiles: string[];
  backupPath: string;
}

export type MapDeployResult = DeployResultBase & {
  kind?: never;
  sourceMapId: number;
  targetSlot: number;
};

export type ProjectResourcesDeployResult = DeployResultBase & {
  kind: "project-resources";
  appliedResourceIds: string[];
};

export type ScenarioResourcesDeployResult = DeployResultBase & {
  kind: "scenario-resources";
  deployedScenarioImportIds: string[];
  deployedScenarioTombstoneImportIds: string[];
  deployedEventImportIds: string[];
  appliedResourceIds: string[];
};

export type DeployResult =
  | MapDeployResult
  | ProjectResourcesDeployResult
  | ScenarioResourcesDeployResult;

export interface AreaPropertyPatch {
  entryCost?: { fromAreaId: number; cost: number | null };
  name?: string;
  color?: string;
  usesGlobalColor?: boolean;
  terrain?: AreaTerrain;
  areaType?: AreaType;
  tax?: number;
  industry?: number;
  bounds?: AreaRect;
  anchors?: AreaAnchors;
}

export interface AreaMovementRules {
  movementCost: number;
  entryCosts: Record<string, number>;
}

export interface RasterCellRun {
  start: number;
  length: number;
}

export type EditorCommand =
  | { type: "saveCheckpoint" }
  | { type: "saveImportCheckpoint"; importId: string }
  | {
      type: "updateArea";
      importId: string;
      mapId: number;
      areaId: number;
      patch: AreaPropertyPatch;
    }
  | {
      type: "setAreaLink";
      importId: string;
      mapId: number;
      fromAreaId: number;
      toAreaId: number;
      mode: AreaPassageMode | null;
    }
  | {
      type: "setAreaPassage";
      importId: string;
      mapId: number;
      fromAreaId: number;
      toAreaId: number;
      mode: AreaPassageMode;
    }
  | {
      type: "setAreaEdgeBlocked";
      importId: string;
      mapId: number;
      leftAreaId: number;
      rightAreaId: number;
      blocked: boolean;
    }
  | {
      type: "setAreaPhysicalEdge";
      importId: string;
      mapId: number;
      leftAreaId: number;
      rightAreaId: number;
      connected: boolean;
    }
  | {
      type: "reassignAreaCells";
      importId: string;
      mapId: number;
      targetAreaId: number;
      runs: RasterCellRun[];
    }
  | {
      type: "resizeMap";
      importId: string;
      mapId: number;
      width: number;
      height: number;
    }
  | {
      type: "setMapWrapX";
      importId: string;
      mapId: number;
      wrapX: boolean;
    }
  | {
      type: "replaceMapPresentation";
      importId: string;
      mapId: number;
      presentation: CanonicalMapPresentation;
    }
  | {
      type: "replaceMapAnnotations";
      importId: string;
      mapId: number;
      annotations: CanonicalMapAnnotation[];
    }
  | {
      type: "putMapAnnotationAsset";
      importId: string;
      mapId: number;
      sourcePath: string;
    }
  | {
      type: "replaceMapPresentationAsset";
      importId: string;
      mapId: number;
      target: MapPresentationAssetTarget;
      sourcePath: string;
    }
  | {
      type: "createScenario";
      mode: ScenarioMode;
      mapId: number;
      title: string;
      series?: string | null;
      thumbnailSourcePath?: string | null;
    }
  | {
      type: "createBattleScenario";
      mapId: number;
      title: string;
      series: string;
      entryAssetImportId?: string | null;
    }
  | {
      type: "deleteScenario";
      importId: string;
      scenarioId: string;
      confirm: true;
    }
  | {
      type: "resetScenarioToImportedSnapshot";
      importId: string;
      scenarioId: string;
      confirm: true;
    }
  | {
      type: "switchScenarioMap";
      importId: string;
      scenarioId: string;
      mapId: number;
      confirm: true;
    }
  | {
      type: "replaceScenarioAreaObjects";
      importId: string;
      scenarioId: string;
      areaId: number;
      state: ScenarioAreaObjectState;
    }
  | {
      type: "applyScenarioAreaBatch";
      importId: string;
      scenarioId: string;
      operation: ScenarioAreaBatchOperation;
    }
  | {
      type: "setScenarioAreaCountry";
      importId: string;
      scenarioId: string;
      areaId: number;
      countryId: string;
    }
  | {
      type: "setScenarioAreaEnabled";
      importId: string;
      scenarioId: string;
      areaId: number;
      enabled: boolean;
    }
  | {
      type: "paintScenarioAreas";
      importId: string;
      scenarioId: string;
      areaIds: number[];
      countryId: string;
    }
  | {
      type: "replaceScenarioDialogues";
      importId: string;
      scenarioId: string;
      dialogues: CanonicalBattleDialogue[];
    }
  | {
      type: "replaceScenarioDialoguesAndLocalizations";
      importId: string;
      scenarioId: string;
      dialogues: CanonicalBattleDialogue[];
      localizationUpdates: StringTableValuePatch[];
    }
  | {
      type: "replaceScenarioDiplomacy";
      importId: string;
      scenarioId: string;
      diplomacy: CanonicalDiplomacyRules | null;
    }
  | {
      type: "setScenarioMaintenance";
      importId: string;
      scenarioId: string;
      maintenance: CanonicalScenarioMaintenanceRules;
      inheritMoney: boolean;
      inheritIndustry: boolean;
    }
  | {
      type: "setScenarioTaxRules";
      importId: string;
      scenarioId: string;
      taxRules: CanonicalScenarioTaxRules;
    }
  | {
      type: "applyScenarioTaxBatch";
      importId: string;
      scenarioId: string;
      mapImportId: string;
      mapId: number;
      selector: ScenarioTaxBatchSelector;
      operation: ScenarioTaxBatchOperation;
    }
  | {
      type: "applyMapEconomyBatch";
      importId: string;
      mapId: number;
      scenarioImportId: string;
      scenarioId: string;
      selector: ScenarioTaxBatchSelector;
      operation: MapEconomyBatchOperation;
    }
  | {
      type: "setScenarioWorldWrap";
      importId: string;
      scenarioId: string;
      enabled: boolean;
      inherit: boolean;
    }
  | {
      type: "planScenarioCountryStructure";
      importId: string;
      scenarioId: string;
      change: ScenarioCountryStructureChange;
    }
  | {
      type: "applyScenarioCountryStructure";
      importId: string;
      scenarioId: string;
      change: ScenarioCountryStructureChange;
    }
  | {
      type: "putScenarioCountry";
      importId: string;
      scenarioId: string;
      originalId: string | null;
      country: CanonicalScenarioCountry;
    }
  | {
      type: "setScenarioCountriesAlliance";
      importId: string;
      scenarioId: string;
      countryIds: string[];
      alliance: string;
    }
  | {
      type: "removeScenarioCountry";
      importId: string;
      scenarioId: string;
      countryId: string;
      clearOwnedAreas: boolean;
    }
  | {
      type: "putArmyDefinition";
      importId: string;
      original: ArmyDefinitionIdentity | null;
      placement: CanonicalArmyDefinitionPlacement;
    }
  | {
      type: "setArmyCombatRules";
      importId: string;
      rules: import("./scenario").ArmyCombatRules;
    }
  | {
      type: "cloneArmyDefinition";
      importId: string;
      source: ArmyDefinitionIdentity;
      target: ArmyDefinitionIdentity;
    }
  | {
      type: "removeArmyCountry";
      importId: string;
      countryId: string;
    }
  | {
      type: "removeArmyDefinition";
      importId: string;
      identity: ArmyDefinitionIdentity;
    }
  | {
      type: "setArmyDefinitionCountries";
      importId: string;
      source: ArmyDefinitionIdentity;
      countryIds: string[];
    }
  | {
      type: "putCardDefinition";
      importId: string;
      original: CardDefinitionIdentity | null;
      placement: CanonicalCardDefinitionPlacement;
    }
  | {
      type: "cloneCardDefinition";
      importId: string;
      source: CardDefinitionIdentity;
      target: CardDefinitionIdentity;
    }
  | {
      type: "removeCardDefinition";
      importId: string;
      identity: CardDefinitionIdentity;
    }
  | {
      type: "setCardDefinitionCountries";
      importId: string;
      source: CardDefinitionIdentity;
      countryIds: string[];
    }
  | {
      type: "reorderCardDefinitions";
      importId: string;
      countryId: string;
      orderedIdentities: CardDefinitionIdentity[];
    }
  | {
      type: "putCardVisual";
      importId: string;
      cardIdentity: CardDefinitionIdentity;
      sourcePath: string;
      completeCard?: boolean;
    }
  | {
      type: "replaceCardUiLayout";
      importId: string;
      layout: CanonicalCardUiLayout;
    }
  | {
      type: "putCardUiAsset";
      importId: string;
      slot: CardUiAssetSlot;
      sourcePath: string;
    }
  | {
      type: "removeCardUiAsset";
      importId: string;
      slot: CardUiAssetSlot;
    }
  | {
      type: "putCardUiTitleAssets";
      importId: string;
      cardId: number;
      backgroundSourcePath: string;
      textSourcePath: string;
    }
  | {
      type: "generateCardUiTitleAssets";
      importId: string;
      cardIdentity: CardDefinitionIdentity;
      source: CardUiTitleTextSource;
      titleText: string;
      style: CanonicalCardUiTitle;
      rendererIdentity: string;
      textPngBytes: number[];
    }
  | {
      type: "removeCardUiTitleAssets";
      importId: string;
      cardId: number;
    }
  | {
      type: "replaceMainHudLayout";
      importId: string;
      layout: CanonicalMainHudLayout;
    }
  | {
      type: "putMainHudAsset";
      importId: string;
      element: MainHudElementId;
      sourcePath: string;
      countryTarget?: import("./interface-resources").CountrySelectContentTarget;
    }
  | {
      type: "removeMainHudAsset";
      importId: string;
      element: MainHudElementId;
      countryTarget?: import("./interface-resources").CountrySelectContentTarget;
    }
  | {
      type: "replaceMainMenuBackgrounds";
      importId: string;
      sourcePath: string;
    }
  | {
      type: "restoreMainMenuBackgrounds";
      importId: string;
    }
  | {
      type: "replaceMainMenuTitleAtlases";
      importId: string;
      sourcePath: string;
    }
  | {
      type: "restoreMainMenuTitleAtlases";
      importId: string;
    }
  | {
      type: "setMainMenuLayout";
      importId: string;
      layout: CanonicalMainMenuLayout;
    }
  | {
      type: "putMainMenuElementVisual";
      importId: string;
      element: MainMenuElementId;
      sourcePath: string;
    }
  | {
      type: "restoreMainMenuElementVisual";
      importId: string;
      element: MainMenuElementId;
    }
  | {
      type: "replaceGeneralPortrait";
      importId: string;
      name: string;
      sourcePath: string;
    }
  | {
      type: "addGeneralPortrait";
      importId: string;
      name: string;
      sourcePath: string;
    }
  | {
      type: "putCountryVisualSprite";
      importId: string;
      descriptorFile: string;
      spriteName: string;
      templateSpriteName?: string;
       
      sourcePath?: string;
       
      sourceKind?: "file" | "currentSprite";
      width?: number;
      height?: number;
      referenceX?: number;
      referenceY?: number;
       
      referenceAlignment?: "visibleCenterX";
    }
  | {
      type: "removeCountryVisualSprite";
      importId: string;
      descriptorFile: string;
      spriteName: string;
    }
  | {
      type: "putCountryFlagVisual";
      importId: string;
      countryId: string;
      sourcePath: string;
    }
  | {
      type: "replaceCommanderDefinition";
      importId: string;
      definition: CanonicalCommanderDefinition;
    }
  | {
      type: "addCommanderDefinition";
      importId: string;
      definition: CanonicalCommanderDefinition;
    }
  | {
      type: "renameCommanderIdentity";
      importId: string;
      currentName: string;
      newName: string;
    }
  | {
      type: "replaceCampaignCardCompleteImage";
      importId: string;
      series: CampaignCardSeries;
      sourcePath: string;
    }
  | {
      type: "putConquestButtonVisual";
      importId: string;
      index: number;
      sourcePath: string;
    }
  | {
      type: "putConquestBackground";
      importId: string;
      index: number;
      sourcePath: string;
    }
  | {
      type: "setCampaignCardComposition";
      importId: string;
      series: CampaignCardSeries;
      title: string;
      timeText: string;
      textMode: CampaignCardTextMode;
      rendererIdentity?: string;
      titlePngBytes: number[];
      timePngBytes: number[];
      cleanBasePath?: string;
    }
  | {
      type: "saveCampaignCardCompositionCheckpoint";
      importId: string;
    }
  | {
      type: "replaceBattleEntryButton";
      importId: string;
      identity: BattlePresentationIdentity;
      sourcePath: string;
    }
  | {
      type: "replaceBattleEntryTitle";
      importId: string;
      identity: BattlePresentationIdentity;
      locale: BattleEntryTitleLocale;
      sourcePath: string;
    }
  | {
      type: "generateBattleEntryTitle";
      importId: string;
      identity: BattlePresentationIdentity;
      locale: BattleEntryTitleLocale;
      source: BattleEntryTitleTextSource;
      titleText: string;
      expectedSprite: CanonicalBattleEntrySprite;
      templateSprite: CanonicalBattleEntrySprite;
      rendererIdentity: string;
      pngBytes: number[];
    }
  | {
      type: "removeOrphanBattleEntrySprites";
      importId: string;
      identity: BattlePresentationIdentity;
    }
  | {
      type: "replaceBattlePresentation";
      importId: string;
      battle: CanonicalBattlePresentation;
    }
  | {
      type: "replaceBattleGlobalRules";
      importId: string;
      rules: CanonicalBattleGlobalRules;
    }
  | {
      type: "replaceConquestGlobalRules";
      importId: string;
      rules: CanonicalScenarioGlobalRules;
    }
  | {
      type: "replaceConquestDisplayOrder";
      importId: string;
      displayIndex: number;
      displayOrder: string;
    }
  | {
      type: "replaceConquestCountrySelectStyle";
      importId: string;
      displayIndex: number;
      style: CanonicalConquestCountrySelectStyle;
    }
  | {
      type: "replaceBattlePanelCover";
      importId: string;
      identity: BattlePresentationIdentity;
      sourcePath: string;
    }
  | {
      type: "putSoundEffect";
      importId: string;
      fileName: string;
      sourcePath: string;
    }
  | {
      type: "putBattleMusic";
      importId: string;
      slot: BattleMusicSlot;
      sourcePath: string;
    }
  | {
      type: "removeBattleMusic";
      importId: string;
      slot: BattleMusicSlot | null;
    }
  | {
      type: "restoreBattleMusic";
      importId: string;
    }
  | {
      type: "putScopedBattleMusic";
      importId: string;
      scopeKind: BattleMusicScopeKind;
      scopeId: string;
      sourcePath: string;
    }
  | {
      type: "removeScopedBattleMusic";
      importId: string;
      scopeKind: BattleMusicScopeKind;
      scopeId: string;
    }
  | {
      type: "replaceMapDisplay";
      importId: string;
      globalScalePercent: number;
      scenarioOverrides: CanonicalMapDisplayOverride[];
      fogOverrides: CanonicalFogOfWarOverride[];
    }
  | {
      type: "createCountry";
      countryId: string;
      sourcePath: string;
      project: CanonicalCountryProfileProject;
      scenario?: { importId: string; scenarioId: string; copyFrom?: string } | null;
    }
  | {
      type: "replaceGameplayRules";
      project: import("../gameplay-rules").GameplayRules;
      icon?: import("../gameplay-rules").GameplayIconUpload;
    }
  | {
      type: "replaceCountryProfiles";
      materializeScenarios?: boolean;
      importId: string;
      project: CanonicalCountryProfileProject;
    }
  | {
      type: "replaceMapObjectScale";
      importId: string;
      armyScalePercent: number;
      buildingScalePercent: number;
      constructionScalePercent: number;
      flagScalePercent: number;
      flagsOnlyWithArmies?: boolean;
      placements?: Record<string, import('./project-resources').MapObjectTransform | null>;
    }
  | {
      type: "mutateAssetLibrary";
      importId: string;
      mutation: AssetLibraryMutation;
    }
  | {
      type: "replaceAppIcons";
      importId: string;
      sourcePath: string;
    }
  | {
      type: "replaceAppNames";
      importId: string;
      value: string;
    }
  | {
      type: "replaceAppBuildIdentity";
      importId: string;
      packageName: string;
      versionCode: number;
      versionName: string;
    }
  | {
      type: "replaceMedalRules";
      importId: string;
      rules: CanonicalMedalRules;
    }
  | {
      type: "resetMedalRules";
      importId: string;
    }
  | {
      type: "patchStringTableValues";
      importId: string;
      updates: StringTableValuePatch[];
    }
  | {
      type: "createEventDocument";
      states: EventScenarioState[];
    }
  | {
      type: "replaceEventScenario";
      importId: string;
      scenarioIndex: number | null;
      state: EventScenarioState | null;
    }
  | {
      type: "appendEventScenarios";
      importId: string;
      states: EventScenarioState[];
    }
  | {
      type: "setEventTrigger";
      importId: string;
      scenarioIndex: number;
      eventIndex: number;
      rules: CanonicalEventTriggerRules;
    }
  | {
      type: "putEventAsset";
      importId: string;
      sourcePath: string;
      targetPath: string;
      replace: boolean;
    }
  | {
      type: "removeEventAsset";
      importId: string;
      targetPath: string;
    }
  | {
      type: "replaceEventPopupLayout";
      importId: string;
      layout: CanonicalEventPopupLayout;
    };

export interface DirtyChunk {
  mapId: number;
  chunkX: number;
  chunkY: number;
}

export interface ChangeSet {
  revision: number;
  dirty: boolean;
  dirtyImportIds: string[];
  pendingDeploymentImportIds: string[];
  canUndo: boolean;
  canRedo: boolean;
  affectedEntities: string[];
  dirtyChunks: DirtyChunk[];
  invalidatedValidationScopes: string[];
   
  managedResources?: ManagedProjectResourceDescriptor[];
  scenarioResourceCatalog?: ScenarioResourceDescriptor[];
  scenarioAreaUpdates?: ScenarioAreaUpdate[];
  scenarioAreaRemovals?: ScenarioAreaRemoval[];
  scenarioAreaEnableUpdates?: ScenarioAreaEnableUpdate[];
  scenarioCountryUpdates?: ScenarioCountryRosterUpdate[];
  scenarioDialogueUpdates?: ScenarioDialogueUpdate[];
  scenarioDiplomacyUpdates?: ScenarioDiplomacyUpdate[];
  scenarioMaintenanceUpdates?: ScenarioMaintenanceUpdate[];
  scenarioTaxUpdates?: ScenarioTaxUpdate[];
  scenarioWorldWrapUpdates?: ScenarioWorldWrapUpdate[];
  scenarioLifecycleUpdates?: ScenarioLifecycleUpdate[];
  scenarioRuntimeIdentityUpdates?: ScenarioRuntimeIdentityUpdate[];
  mapWrapXUpdates?: MapWrapXUpdate[];
  mapTopologyUpdates?: MapTopologyUpdate[];
  mapResizeUpdates?: MapResizeUpdate[];
  mapPresentationUpdates?: MapPresentationUpdate[];
  mapAnnotationUpdates?: MapAnnotationUpdate[];
  countryStructurePlans?: ScenarioCountryStructurePlan[];
  eventArtifactUpdates?: ImportPreview[];
  eventDocumentUpdates?: EventDocumentUpdate[];
  eventTriggerUpdates?: EventTriggerUpdate[];
  eventAssetUpdates?: EventAssetInventoryUpdate[];
  eventPopupLayoutUpdates?: EventPopupLayoutUpdate[];
  armyDefinitionUpdates?: ArmyDefinitionUpdate[];
  cardDefinitionUpdates?: CardDefinitionUpdate[];
  cardUiUpdates?: CardUiProjectUpdate[];
  mainHudUpdates?: MainHudProjectUpdate[];
  mainMenuBackgroundUpdates?: MainMenuBackgroundProjectUpdate[];
  mainMenuTitleAtlasUpdates?: MainMenuTitleAtlasProjectUpdate[];
  generalPortraitUpdates?: GeneralPortraitProjectUpdate[];
  countryVisualUpdates?: CountryVisualProjectUpdate[];
  commanderDefinitionUpdates?: CommanderDefinitionProjectUpdate[];
  commanderReferenceIndexUpdates?: CommanderReferenceIndexUpdate[];
  campaignCardAtlasUpdates?: CampaignCardAtlasProjectUpdate[];
  battleEntryAtlasUpdates?: BattleEntryAtlasProjectUpdate[];
  battlePresentationUpdates?: BattlePresentationProjectUpdate[];
  conquestListUpdates?: ConquestListProjectUpdate[];
  battleMusicUpdates?: BattleMusicProjectUpdate[];
  mapDisplayUpdates?: MapDisplayProjectUpdate[];
  countryProfileUpdates?: CountryProfileProjectUpdate[];
  gameplayRulesUpdates?: import("../gameplay-rules").GameplayRules[];
  mapObjectScaleUpdates?: MapObjectScaleProjectUpdate[];
  assetLibraryUpdates?: AssetLibraryProjectUpdate[];
  appIconUpdates?: AppIconProjectUpdate[];
  appNameUpdates?: AppNameProjectUpdate[];
  appBuildIdentityUpdates?: AppBuildIdentityProjectUpdate[];
  medalRuleUpdates?: MedalRulesProjectUpdate[];
  stringTableUpdates?: StringTableProjectUpdate[];
}

export interface CommanderBundleImportResult {
  changeSet: ChangeSet;
  importedEntryCount: number;
  importedNames: string[];
  duplicateRenameCount: number;
  skippedDefinitionNames: string[];
}
