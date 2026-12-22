import type { CanonicalEventPopupLayout, CanonicalScenarioEvents, EventAssetSummary, ImportedMapSummary } from "./editing";
import type { CanonicalCardUiProject, CanonicalCommanderDefinitionProject, CanonicalCommanderReferenceIndex, CanonicalCountryVisualProject, CanonicalGeneralPortraitProject, CanonicalMainHudProject, CanonicalMainMenuBackgroundProject, CanonicalMainMenuTitleAtlasProject } from "./interface-resources";
import type { CanonicalAppBuildIdentityProject, CanonicalAppIconProject, CanonicalAppNameProject, CanonicalAssetLibraryProject, CanonicalBattleEntryAtlasProject, CanonicalBattleMusicProject, CanonicalBattlePresentationProject, CanonicalCampaignCardAtlasProject, CanonicalCountryProfileProject, CanonicalMapDisplayProject, CanonicalMapObjectScaleProject, CanonicalMedalRulesProject, CanonicalStringTableProject } from "./project-resources";
import type { CanonicalArmyDefinitionCatalog, CanonicalCardDefinitionCatalog, CanonicalScenario, CanonicalScenarioCountry, CanonicalScenarioGlobalRules, ScenarioAreaEnableState, ScenarioMode, ScenarioWorldWrapEligibility } from "./scenario";

export const API_VERSION = 1 as const;
export const MAX_NATIVE_AREA_COUNT = 32_767;
export const MAX_NATIVE_AREA_ID = MAX_NATIVE_AREA_COUNT - 1;

export type AreaType = "normal" | "capital" | "port" | "large city" | "normal city";
export type AreaTerrain = "land" | "sea";

export interface AreaPoint {
  x: number;
  y: number;
}

export interface AreaRect extends AreaPoint {
  width: number;
  height: number;
}

export interface AreaAnchors {
  army: AreaPoint;
  construction: AreaPoint;
  installation: AreaPoint;
}

export interface ValidationIssue {
  code: string;
  level: "info" | "warning" | "error";
  message: string;
  messageKey?: string;
  messageParams?: Readonly<Record<string, string>>;
  field?: string;
}

export interface CommandError {
  code: string;
  message: string;
  messageKey?: string;
  messageParams?: Readonly<Record<string, string>>;
  field?: string;
  retryable: boolean;
  details?: Readonly<Record<string, unknown>>;
}

export interface ProjectSummary {
  revision: number;
  name: string;
  rootPath: string;
  gameProjectVersion?: string | null;
  mode: "conquest" | "campaign";
  activeScenario: string;
  activeMapId: number;
  mapCount: number;
  areaCount: number;
  countryCount: number;
  armyCount: number;
  dirty: boolean;
  dirtyImportIds: string[];
  pendingDeploymentImportIds: string[];
  canUndo: boolean;
  canRedo: boolean;
}

export interface ProjectMapResourceState {
  rootPath: string;
  fingerprint: string;
  fileCount: number;
  totalBytes: number;
  issue?: string;
}

export interface WorkspaceHistoryEntry {
  editId: string;
  stepsBack: number;
  descriptor: Readonly<Record<string, unknown>>;
  affectedEntities: string[];
}

export interface WorkspaceHistorySnapshot {
  revision: number;
  totalUndo: number;
  totalRedo: number;
  entries: WorkspaceHistoryEntry[];
}

export interface CapabilityEntry {
  capability: string;
  status: "supported" | "migrated" | "preserved" | "blocked";
  message: string;
}

export interface ScenarioResourceDescriptor {
  resourceId: string;
  relativePath: string;
  artifactPath: string;
  fileName: string;
  mode: ScenarioMode;
  countries: ScenarioCountryResourceSummary[];
  catalogPreview?: {
    scenario: ScenarioCatalogSummary;
    worldWrapEligibility: ScenarioWorldWrapEligibility;
  };
}

export interface ScenarioCountryResourceSummary {
  country: CanonicalScenarioCountry;
  areaCount: number;
  armyCount: number;
}

export interface ScenarioCatalogSummary extends Pick<CanonicalScenario,
  "fileName" | "mapId" | "worldWrap" | "ruleInheritance" | "maintenance"> {
  areaCount: number;
  armyLabels: Record<string, string>;
}

export interface ScenarioEventsResourceDescriptor {
  resourceId: string;
  relativePath: string;
  artifactPath: string;
  fileName: string;
}

export type ConquestListSourceAttributes = Record<string, string>;
export type CanonicalConquestCountrySelectStyle = "original" | "new";

export interface CanonicalConquestListFile {
  path: "conquestlist.xml";
  byteLength: number;
  sha256: string;
}

export interface CanonicalConquestListEntry {
  sourceOrdinal: number;
  displayIndex: number;
  name: string;
  displayOrder?: string;
  centerX?: string;
  centerY?: string;
  background?: string;
  countrySelectStyle?: CanonicalConquestCountrySelectStyle;
  sourceAttributes?: ConquestListSourceAttributes;
  sourceExtensionsPresent: boolean;
}

export interface CanonicalConquestListProject {
  initialized: boolean;
  file?: CanonicalConquestListFile;
  entries: CanonicalConquestListEntry[];
  globalRules: CanonicalScenarioGlobalRules;
  sourceAttributes?: ConquestListSourceAttributes;
  sourceExtensionsPresent: boolean;
  opaqueEntryCount: number;
}

export interface ConquestListProjectUpdate {
  importId: "project-conquest-list";
  project: CanonicalConquestListProject;
}

export type ScenarioRuntimeIdentityStatus =
  | "verified"
  | "blocked"
  | "missing"
  | "orphan";

export type ScenarioRuntimeIdentityEvidenceKind =
  | "compiled-call-site"
  | "list-entry"
  | "scenario-xml"
  | "runtime-file"
  | "asset-inventory";

export interface ScenarioRuntimeIdentityEvidence {
  kind: ScenarioRuntimeIdentityEvidenceKind;
  sourcePath: string;
  detail: string;
}

export interface ScenarioRuntimeIdentityEntry {
  mode: ScenarioMode;
  displayName: string;
  displayIndex?: number;
  resourceIndex?: number;
  series?: string;
  level?: number;
  scenarioFileName: string;
  runtimeFileNames?: string[];
  resourceId?: string;
  status: ScenarioRuntimeIdentityStatus;
  blockers?: string[];
  evidence?: ScenarioRuntimeIdentityEvidence[];
}

export interface ScenarioRuntimeIdentityReport {
  protocol: "scenario-runtime-identity/v1";
  lifecycleReady: boolean;
  creationReady?: boolean;
  creationBlockers?: string[];
  conquestResourceOffset?: number;
  compiledSourcePath?: string;
  blockers?: string[];
  entries: ScenarioRuntimeIdentityEntry[];
}

export interface ScenarioRuntimeIdentityUpdate {
  report: ScenarioRuntimeIdentityReport;
}

export interface ManagedProjectResourceDescriptor {
  resourceId: string;
  importId: string;
  kind: string;
  format: ProjectArtifactFormat;
  fileNames: string[];
  exportable?: boolean;
  exportBlockedReason?: string;
  exportBlockedReasonKey?: string;
}

export type DeployTargetScope = "assets" | "main" | "app";
export type DeploymentRecoveryKind = "fileBatch" | "directory";

export interface ProjectOpenResult {
  summary: ProjectSummary;
  projectMapResourceState?: ProjectMapResourceState;
  scenarioResources: ScenarioResourceDescriptor[];
  scenarioEventsResource?: ScenarioEventsResourceDescriptor;
  managedResources: ManagedProjectResourceDescriptor[];
  cachedArtifacts: ImportPreview[];
  armyDefinitions?: CanonicalArmyDefinitionCatalog;
  cardDefinitions?: CanonicalCardDefinitionCatalog;
  cardUi?: CanonicalCardUiProject;
  mainHud?: CanonicalMainHudProject;
  mainMenuBackgrounds?: CanonicalMainMenuBackgroundProject;
  mainMenuTitleAtlases?: CanonicalMainMenuTitleAtlasProject;
  generalPortraits?: CanonicalGeneralPortraitProject;
  countryVisuals?: CanonicalCountryVisualProject;
  countryProfiles?: CanonicalCountryProfileProject;
  gameplayRules?: import("../gameplay-rules").GameplayRules;
  commanderDefinitions?: CanonicalCommanderDefinitionProject;
  commanderReferenceIndex?: CanonicalCommanderReferenceIndex;
  campaignCardAtlases?: CanonicalCampaignCardAtlasProject;
  battleEntryAtlases?: CanonicalBattleEntryAtlasProject;
  battlePresentation?: CanonicalBattlePresentationProject;
  conquestList?: CanonicalConquestListProject;
  scenarioRuntimeIdentity?: ScenarioRuntimeIdentityReport;
  battleMusic?: CanonicalBattleMusicProject;
  mapDisplay?: CanonicalMapDisplayProject;
  mapObjectScale?: CanonicalMapObjectScaleProject;
  assetLibrary?: CanonicalAssetLibraryProject;
  appIcons?: CanonicalAppIconProject;
  appNames?: CanonicalAppNameProject;
  appBuildIdentity?: CanonicalAppBuildIdentityProject;
  medalRules?: CanonicalMedalRulesProject;
  stringTables?: CanonicalStringTableProject;
  recovery: WorkingCopyRecoveryOverview;
  deploymentRecovery: DeploymentRecoveryOverview;
  capabilities: CapabilityEntry[];
  warnings: ValidationIssue[];
}

export type WorkingCopyRecoveryStatus =
  | "pending-partial"
  | "pending-adoption"
  | "legacy"
  | "invalid";

export type WorkingCopyRecoveryAction = "confirm-adoption" | "quarantine";

export interface WorkingCopyRecoveryItem {
  entryId: string;
  operationId: string | null;
  status: WorkingCopyRecoveryStatus;
  path: string;
  message: string;
  messageKey?: string;
  messageParams?: Readonly<Record<string, string | number>>;
  referencedSessionIds: string[];
  inUseByCurrentSession: boolean;
  allowedActions: WorkingCopyRecoveryAction[];
}

export interface WorkingCopyRecoveryOverview {
  revision: number;
  items: WorkingCopyRecoveryItem[];
  checkpointIssues: ValidationIssue[];
}

export interface ResolveWorkingCopyRecoveryPayload {
  entryId: string;
  action: WorkingCopyRecoveryAction;
}

export interface ScanDeploymentRecoveryPayload {
  rootPath: string;
}

export interface RecoverDeploymentPayload {
  rootPath: string;
  transactionOperationId: string;
  transactionKind: DeploymentRecoveryKind;
  targetScope: DeployTargetScope;
  manifestSha256: string;
  confirmRecovery: boolean;
}

export interface DeploymentRecoveryItem {
  operationId: string;
  transactionPath: string;
  targetRoot: string;
  transactionKind: DeploymentRecoveryKind;
  targetScope: DeployTargetScope;
  state: string;
  fileCount: number;
  manifestSha256?: string;
  recoverable: boolean;
  requiresAttention: boolean;
  message: string;
}

export interface DeploymentRecoveryOverview {
  rootPath: string;
  entries: DeploymentRecoveryItem[];
  requiresAttention: boolean;
}

export interface DeploymentRecoveryReceipt {
  transactionOperationId: string;
  transactionKind: DeploymentRecoveryKind;
  targetScope: DeployTargetScope;
  restoredFileCount: number;
  manifestPath: string;
}

export interface DeploymentRecoveryReloadError {
  code: string;
  message: string;
  retryable: boolean;
}

export interface DeploymentRecoveryResult {
  receipt: DeploymentRecoveryReceipt;
  overview: DeploymentRecoveryOverview;
  reloadAttempted: boolean;
  reloadedProject?: ProjectOpenResult;
  reloadError?: DeploymentRecoveryReloadError;
}

export interface ProjectSessionDescriptor {
  sessionId: string;
  revision: number;
  updatedAtUnixMs: number;
  resourceCount: number;
  historyEventCount: number;
  current: boolean;
  canRestore: boolean;
  issues: ValidationIssue[];
}

export interface ProjectSessionOverview {
  revision: number;
  sessions: ProjectSessionDescriptor[];
}

export interface RestoreProjectSessionPayload {
  sessionId: string;
  confirmReplaceCurrent: boolean;
}

export interface ProjectSessionRestoreResult {
  summary: ProjectSummary;
  importedArtifacts: ImportPreview[];
  scenarioResources: ScenarioResourceDescriptor[];
  managedResources: ManagedProjectResourceDescriptor[];
  armyDefinitions?: CanonicalArmyDefinitionCatalog;
  cardDefinitions?: CanonicalCardDefinitionCatalog;
  cardUi?: CanonicalCardUiProject;
  mainHud?: CanonicalMainHudProject;
  mainMenuBackgrounds?: CanonicalMainMenuBackgroundProject;
  mainMenuTitleAtlases?: CanonicalMainMenuTitleAtlasProject;
  generalPortraits?: CanonicalGeneralPortraitProject;
  countryVisuals?: CanonicalCountryVisualProject;
  countryProfiles?: CanonicalCountryProfileProject;
  gameplayRules?: import("../gameplay-rules").GameplayRules;
  commanderDefinitions?: CanonicalCommanderDefinitionProject;
  commanderReferenceIndex?: CanonicalCommanderReferenceIndex;
  campaignCardAtlases?: CanonicalCampaignCardAtlasProject;
  battleEntryAtlases?: CanonicalBattleEntryAtlasProject;
  battlePresentation?: CanonicalBattlePresentationProject;
  conquestList?: CanonicalConquestListProject;
  scenarioRuntimeIdentity?: ScenarioRuntimeIdentityReport;
  battleMusic?: CanonicalBattleMusicProject;
  mapDisplay?: CanonicalMapDisplayProject;
  mapObjectScale?: CanonicalMapObjectScaleProject;
  assetLibrary?: CanonicalAssetLibraryProject;
  appIcons?: CanonicalAppIconProject;
  appNames?: CanonicalAppNameProject;
  appBuildIdentity?: CanonicalAppBuildIdentityProject;
  medalRules?: CanonicalMedalRulesProject;
  stringTables?: CanonicalStringTableProject;
  recoveredUndoCount: number;
  recoveredRedoCount: number;
}

export interface CommandEnvelope<T> {
  apiVersion: typeof API_VERSION;
  operationId: string;
  expectedRevision?: number;
  payload: T;
}

export interface ManagedImagePreviewPayload<
  TSelector extends object = Record<string, unknown>
> {
  resourceId: string;
  selector: TSelector;
}

export interface ExportManagedImagePreviewPayload<
  TSelector extends object = Record<string, unknown>
> extends ManagedImagePreviewPayload<TSelector> {
  targetPath: string;
}

export interface ManagedAudioPreviewPayload<
  TSelector extends object = Record<string, unknown>
> {
  resourceId: string;
  selector: TSelector;
}

export interface EventAssetPreviewPayload {
  importId: string;
  relativePath: string;
}

export type EventRuntimePreviewKind = "popup-background" | "confirm-button";

export interface EventRuntimePreviewPayload {
  importId: string;
  kind: EventRuntimePreviewKind;
}

export interface AssetLibraryItemPayload {
  importId: "project-asset-library" | "global-asset-library";
  assetId: string;
}

export interface ExportAssetLibraryItemPayload extends AssetLibraryItemPayload {
  targetPath: string;
}

export interface CommandResult<T> {
  operationId: string;
  revision: number;
  value: T;
  warnings: ValidationIssue[];
}

export type ViewportLayer = "areas" | "boundaries" | "anchors" | "labels";

export interface ViewportQuery {
  operationId: string;
  importId: string;
  mapId: number;
  revision: number;
  left: number;
  top: number;
  right: number;
  bottom: number;
  zoom: number;
  layers: ViewportLayer[];
}

export interface MapVisualManifestPayload {
  importId: string;
  mapId: number;
}

export interface MapVisualAreaMaskRegion {
  left: number;
  top: number;
  width: number;
  height: number;
  sampleStep: number;
}

export interface MapVisualAreaMaskPayload extends MapVisualManifestPayload {
  region: MapVisualAreaMaskRegion;
}

export interface MapVisualAssetPayload extends MapVisualManifestPayload {
  assetKey: string;
}

export interface MapAnnotationAssetPayload extends MapVisualManifestPayload {
  assetId: string;
}

export interface CountryVisualAtlasTexturePayload {
  descriptorFile: "army_hd.xml" | "flag_hd.xml";
}

export interface MapVisualBackgroundTile {
  assetKey: string;
  x: number;
  y: number;
  width: number;
  height: number;
  textureX: number;
  textureY: number;
}

export interface MapVisualAreaFrame {
  areaId: number;
  x: number;
  y: number;
  width: number;
  height: number;
  referenceX: number;
  referenceY: number;
   
  renderScaleUnits?: number;
}

export interface MapVisualAreaAtlas {
  assetKey: string;
  frames: MapVisualAreaFrame[];
}

export interface MapVisualOverview {
  assetKey: string;
  pixelWidth: number;
  pixelHeight: number;
}

export interface MapVisualManifest {
  mapId: number;
  width: number;
  height: number;
  displayBounds?: [number, number, number, number];
  overview?: MapVisualOverview;
  backgroundTiles: MapVisualBackgroundTile[];
  areaAtlases: MapVisualAreaAtlas[];
  textureDimensions?: Record<string, [number, number]>;
  retainedBackground?: {
    sourceIdentity: string;
    bakedLabelIds: readonly string[];
    bakedAnnotationIds: readonly string[];
  };
}

export interface BuildSlimmingReport {
  baselinePath: string;
  baselineBytes: number;
  slimBytes: number;
  savedBytes: number;
  savedBasisPoints: number;
  baselineSha256: string;
  slimSha256: string;
  baselineEntryCount: number;
  slimEntryCount: number;
  removedEntryCount: number;
  addedEntryCount: number;
  removedEntries: string[];
  addedEntries: string[];
  removedEntriesTruncated: boolean;
  addedEntriesTruncated: boolean;
}

export interface OperationProgress {
  operationId: string;
  state: "queued" | "running" | "succeeded" | "failed" | "canceled";
  phase: string;
  completed: number;
  total: number;
  message: string;
  messageKey?: string;
  messageParams?: Readonly<Record<string, string | number>>;
  cancelable: boolean;
  outputPath: string | null;
  errorCode: string | null;
  errorDetails?: { exitCode?: number; logTail?: string[]; diagnostics?: string[]; [key: string]: unknown };
  buildReport?: BuildSlimmingReport;
}

export interface SystemResourceSnapshot {
  capturedAtUnixMs: number;
  processCpuPercent: number;
  processPhysicalMemoryBytes: number;
  processWorkingSetBytes: number;
  systemMemoryUsedBytes: number;
  systemMemoryTotalBytes: number;
  diskUsedBytes: number;
  diskTotalBytes: number;
  diskAvailableBytes: number;
  diskPath: string;
  projectDirectoryPhysicalBytes: number | null;
}

export type MumuDeviceState = "stopped" | "starting" | "ready" | "unavailable";

export interface MumuDeviceDescriptor {
  targetId: string;
  instanceIndex: number;
  name: string;
  androidVersion: string;
  state: MumuDeviceState;
  errorCode: number;
}

export interface MumuDeviceList {
  devices: MumuDeviceDescriptor[];
}

export type RemakeBuildVariant = "coexist" | "debug" | "slimDebug" | "slimCoexist";
export type RemakeBuildTargetAbi = "universal" | "armeabi-v7a" | "x86";

export interface BuildEnvironmentInspection {
  rootPath: string;
  javaHome: string;
  androidSdkRoot: string;
  androidNdkRoot: string;
}

export type BuildRequest =
  | {
      variant: RemakeBuildVariant;
      targetAbi: RemakeBuildTargetAbi;
      installToMumu: false;
      mumuTargetId?: never;
      environmentRoot?: string;
      outputDirectory?: string;
    }
  | {
      variant: RemakeBuildVariant;
      targetAbi: RemakeBuildTargetAbi;
      installToMumu: true;
      mumuTargetId: string;
      mumuInstallDirectory?: string;
      environmentRoot?: string;
      outputDirectory?: string;
    };

export type ModOrphanResourceCategory = "image" | "audio";

export interface ModOrphanResourceCandidate {
  relativePath: string;
  byteLength: number;
  sha256: string;
  category: ModOrphanResourceCategory;
  reason: string;
}

export interface ModOrphanResourceScan {
  scanId: string;
  candidates: ModOrphanResourceCandidate[];
  candidateBytes: number;
  scannedMediaFiles: number;
  referencedMediaFiles: number;
  protectedDynamicFiles: number;
  scannedReferenceFiles: number;
}

export interface RemoveModOrphanResourcesRequest {
  scanId: string;
  relativePaths: string[];
}

export interface ModOrphanRemovalReceipt {
  scanId: string;
  removedFiles: string[];
  removedBytes: number;
  backupPath: string;
}

export interface OperationAccepted {
  operationId: string;
  accepted: boolean;
  message: string;
}

export type NativePackageFormat = "native-v1" | "native-v2" | "native-v3" | "native-v4";
export type Wc2ProjectFormat =
  | "wc2map-v1"
  | "wc2map-v2"
  | "wc2map-v3"
  | "wc2map-v4"
  | "wc2map-v5"
  | "wc2map-v6"
  | "wc2map-v7"
  | "wc2map-v8";
export type ProjectArtifactFormat =
  | NativePackageFormat
  | Wc2ProjectFormat
  | "scenario-xml"
  | "scenario-events-xml"
  | "country-definitions-v1"
  | "country-profiles-v1"
  | "country-visuals-v1"
  | "card-ui-v1"
  | "main-hud-v1"
  | "main-menu-backgrounds-v1"
  | "main-menu-title-atlases-v1"
  | "general-portraits-v1"
  | "commander-definitions-v1"
  | "commander-bundle-v1"
  | "campaign-card-atlases-v1"
  | "battle-entry-atlases-v1"
  | "battle-presentation-v1"
  | "conquest-list-v1"
  | "battle-music-v2"
  | "sound-effects-v1"
  | "map-display-v1"
  | "map-object-scale-v1"
  | "asset-library-v1"
  | "asset-library-item-original"
  | "managed-image-preview-png"
  | "app-icons-v1"
  | "app-names-v1"
  | "app-build-identity-v1"
  | "medal-rules-v1"
  | "string-tables-v1";
export type ProjectImportFormatHint =
  | "auto"
  | NativePackageFormat
  | Wc2ProjectFormat
  | "scenario-xml"
  | "scenario-events-xml"
  | "battle-entry-candidates-v1"
  | "native-source";
export type NativePackageArtifactKind =
  | "native-package-v1"
  | "native-package-v2"
  | "native-package-v3"
  | "native-package-v4";
export type Wc2ProjectArtifactKind =
  | "wc2-project-v1"
  | "wc2-project-v2"
  | "wc2-project-v3"
  | "wc2-project-v4"
  | "wc2-project-v5"
  | "wc2-project-v6"
  | "wc2-project-v7"
  | "wc2-project-v8";
export type ProjectArtifactKind =
  | NativePackageArtifactKind
  | Wc2ProjectArtifactKind
  | "remake-scenario-xml"
  | "remake-scenario-events-xml"
  | "battle-entry-candidates-v1";

export type ArtifactMigrationOperation =
  | "canonical-name"
  | "etc1-pkm-to-lossless-webp"
  | "downsample-2x-webp-to-lossless-webp"
  | "downsample-2x-png-to-lossless-webp"
  | "preserve-2x-webp"
  | "preserve-2x-png-to-lossless-webp"
  | "png-to-lossless-webp"
  | "rename-webp"
  | "legacy-tail-row-split"
  | "canonical-map-list"
  | "normalize-legacy-adjacency"
  | "normalize-area-economy"
  | "zero-area-economy-fallback"
  | "repack-legacy-atlas-to-zone-webp"
  | "extract-atlas-area-mask-png"
  | "repair-incompatible-area-records"
  | "rebuild-area-visuals-from-verified-grid"
  | "compose-minimap-overview"
  | "exclude-stale-area-atlas-declarations";

export interface ArtifactFileMigration {
  sourcePath: string;
  targetPath: string;
  operation: ArtifactMigrationOperation;
}

export interface ArtifactMigrationReport {
  protocol:
    | "native-source-migration/v1"
    | "native-source-migration/v2"
    | "native-source-migration/v3"
    | "native-source-migration/v4"
    | "native-source-migration/v5"
    | "native-source-migration/v6"
    | "native-source-migration/v7";
  sourceKind: "archive" | "apk" | "directory" | "loose-file";
  sourceRoot: string;
  sourceFingerprint: string;
  selectedFiles: string[];
  generatedFiles: string[];
  convertedFiles: ArtifactFileMigration[];
  ignoredFileCount: number;
  ignoredFiles: string[];
}

export interface ImportPreview {
  importId: string;
  artifactPath: string;
  artifactKind: ProjectArtifactKind;
  workingCopyPath: string;
  mapIds: number[];
  gridSizes: Array<4 | 8>;
  mapCount: number;
  maps: ImportedMapSummary[];
  scenario?: CanonicalScenario;
  scenarioWorldWrapEligibility?: ScenarioWorldWrapEligibility;
  scenarioAreaEnableState?: ScenarioAreaEnableState;
  scenarioEvents?: CanonicalScenarioEvents;
  eventAssets?: EventAssetSummary[];
  eventPopupLayout?: CanonicalEventPopupLayout | null;
  migrationReport?: ArtifactMigrationReport;
  capabilities: CapabilityEntry[];
}

export interface MapEditorHandoffV1 {
  version: 1;
  requestId: string;
  createdAt: string;
  artifactPath: string;
  artifactBytes: number;
  sha256: string;
  format: "native-package-v3" | "native-package-v4";
}

export interface PendingMapEditorHandoffV1 extends MapEditorHandoffV1 {
  receivedAt: string;
}

export interface MapEditorHandoffIngressErrorV1 {
  code: string;
  message: string;
  occurredAt: string;
}
