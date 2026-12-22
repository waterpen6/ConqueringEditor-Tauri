import type { ManagedAudioPreviewPayload, ManagedImagePreviewPayload, ValidationIssue } from "./core";
import type { CanonicalScenarioCountry, CanonicalScenarioGlobalRules } from "./scenario";

export type CampaignCardSeries = "axis" | "allies" | "wto" | "nato";
export type CampaignCardTextMode = "managedOverlay" | "embedded";

export interface CanonicalCampaignCardAtlasFile {
  path: string;
  byteLength: number;
  sha256: string;
}

export interface CanonicalCampaignCard {
  series: CampaignCardSeries;
  title: string;
  timeText: string;
  baseSpriteName: string;
  titleSpriteName: string;
  baseX: number;
  baseY: number;
  width: number;
  height: number;
  baseRefX: number;
  baseRefY: number;
  titleX: number;
  titleY: number;
  titleWidth: number;
  titleHeight: number;
  titleRefX: number;
  titleRefY: number;
  basePixelSha256: string;
  titlePixelSha256: string;
  textMode: CampaignCardTextMode;
}

export interface CanonicalCampaignCardAtlasProject {
  initialized: boolean;
  complete: boolean;
  completeImageEditable: boolean;
  managedTextEditingSupported: boolean;
  metadataSynchronized: boolean;
  sourceExtensionsPresent: boolean;
  metadataDocuments: string[];
  files: CanonicalCampaignCardAtlasFile[];
  cards: CanonicalCampaignCard[];
  missingPaths: string[];
}

export interface CampaignCardAtlasProjectUpdate {
  importId: string;
  project: CanonicalCampaignCardAtlasProject;
}

export type CampaignCardPreviewLayer = "base" | "title" | "composition";
export type MainMenuPreviewSprite =
  | "button"
  | "campaignLabel"
  | "conquestLabel"
  | "tutorialLabel"
  | "commanderLabel"
  | "optionsLabel"
  | "quitGameLabel"
  | "moreGameButton"
  | "mailButton"
  | "newGameTip";

export type CampaignCardAtlasPreviewSelector =
  | {
      series: CampaignCardSeries;
      layer: CampaignCardPreviewLayer;
    }
  | {
      conquestIndex: number;
    }
  | {
      conquestBackgroundIndex: number;
    }
  | {
      mainMenuSprite: MainMenuPreviewSprite;
    };

export type CampaignCardAtlasImagePreviewPayload = ManagedImagePreviewPayload<
  CampaignCardAtlasPreviewSelector
> & {
  resourceId: "project-campaign-card-atlases";
};

export type BattleEntryAtlasKind = "button" | "title";
export type BattleEntryTitleLocale = "default" | "zhCn" | "zhTw" | "ja" | "ko" | "ru";
export type BattleEntryTitleTextSource = "presentationTitle" | "presentationName";

export interface CanonicalBattleEntryAtlasFile {
  path: string;
  byteLength: number;
  sha256: string;
}

export interface CanonicalBattleEntryAtlas {
  kind: BattleEntryAtlasKind;
  locale?: BattleEntryTitleLocale;
  xmlPath: string;
  texturePath: string;
  textureFormat: string;
  textureWidth: number;
  textureHeight: number;
  xmlByteLength: number;
  xmlSha256: string;
  textureByteLength: number;
  textureSha256: string;
  sourceExtensionsPresent: boolean;
}

export interface CanonicalBattleEntrySprite {
  identity: BattlePresentationIdentity;
  kind: BattleEntryAtlasKind;
  locale?: BattleEntryTitleLocale;
  spriteName: string;
  xmlPath: string;
  texturePath: string;
  x: number;
  y: number;
  width: number;
  height: number;
  refX: number;
  refY: number;
  pixelSha256: string;
}

export interface CanonicalBattleEntryAtlasProject {
  initialized: boolean;
  complete: boolean;
  sourceExtensionsPresent: boolean;
  files: CanonicalBattleEntryAtlasFile[];
  atlases: CanonicalBattleEntryAtlas[];
  sprites: CanonicalBattleEntrySprite[];
  missingPaths: string[];
}

export interface BattleEntryAtlasProjectUpdate {
  importId: string;
  project: CanonicalBattleEntryAtlasProject;
}

export type BattlePresentationSourceAttributes = Record<string, string>;

export interface BattlePresentationIdentity {
  series: string;
  level: number;
}

export interface BattleEntryButtonPreviewSelector {
  kind: "button";
  identity: BattlePresentationIdentity;
  locale?: never;
}

export interface BattleEntryTitlePreviewSelector {
  kind: "title";
  identity: BattlePresentationIdentity;
  locale: BattleEntryTitleLocale;
}

export type BattleEntryAtlasPreviewSelector =
  | BattleEntryButtonPreviewSelector
  | BattleEntryTitlePreviewSelector;

export type BattleEntryAtlasImagePreviewPayload = ManagedImagePreviewPayload<
  BattleEntryAtlasPreviewSelector
> & {
  resourceId: "project-battle-entry-atlases";
};

export interface CanonicalBattlePresentationFile {
  path: "battlelist.xml";
  byteLength: number;
  sha256: string;
}

export interface CanonicalBattlePresentationCoverAsset {
  path: string;
  managed: boolean;
  available: boolean;
  format?: string;
  width?: number;
  height?: number;
  byteLength?: number;
  sha256?: string;
  editingBlockedReason?: string;
}

export interface CanonicalBattlePresentationMarker {
  sourceOrdinal?: number;
  name?: string;
  x?: string;
  y?: string;
  rotation?: string;
  scale?: string;
  sourceAttributes?: BattlePresentationSourceAttributes;
  sourceExtensionsPresent: boolean;
}

export interface CanonicalBattlePresentationMarkerList {
  sourcePresent: boolean;
  markers: CanonicalBattlePresentationMarker[];
  sourceAttributes?: BattlePresentationSourceAttributes;
  sourceExtensionsPresent: boolean;
  editingBlockedReason?: string;
}

export type CanonicalBattleVictoryConditionType =
  | "eliminateEnemies"
  | "occupyArea"
  | "defeatArmy"
  | "turnLimit";

export interface CanonicalBattlePresentation {
  name: string;
  series: string;
  level: number;
  displayOrder?: string;
  centerX?: string;
  centerY?: string;
  age?: string;
  ageX?: string;
  ageY?: string;
  victory?: string;
  greatVictory?: string;
  victoryCondition: CanonicalBattleVictoryConditionType;
  victoryTarget?: string;
  greatVictoryCondition: CanonicalBattleVictoryConditionType;
  greatVictoryTarget?: string;
  title?: string;
  titleVisible: boolean;
  panelMode?: string;
  buttonImage?: string;
  titleImage?: string;
  background?: string;
  coverAsset?: CanonicalBattlePresentationCoverAsset;
  flags: CanonicalBattlePresentationMarkerList;
  arrows: CanonicalBattlePresentationMarkerList;
  sourceAttributes?: BattlePresentationSourceAttributes;
  sourceExtensionsPresent: boolean;
}

export type BattlePanelPreviewSelector =
  | { kind: "map" }
  | { kind: "introBoard" }
  | { kind: "introConfirm" }
  | { kind: "marker"; markerKind: "flag" | "arrow"; name: string }
  | { kind: "cover"; identity: BattlePresentationIdentity };

export type BattlePanelImagePreviewPayload = ManagedImagePreviewPayload<
  BattlePanelPreviewSelector
> & {
  resourceId: "project-battle-presentation";
};

export type CanonicalBattleGlobalRules = CanonicalScenarioGlobalRules;

export interface CanonicalBattlePresentationProject {
  initialized: boolean;
  file?: CanonicalBattlePresentationFile;
  battles: CanonicalBattlePresentation[];
  globalRules: CanonicalBattleGlobalRules;
  sourceAttributes?: BattlePresentationSourceAttributes;
  sourceExtensionsPresent: boolean;
  opaqueBattleCount: number;
}

export interface BattlePresentationProjectUpdate {
  importId: string;
  project: CanonicalBattlePresentationProject;
}

export type BattleMusicSlot = "battle1" | "battle2" | "battle3" | "battle4";

export interface CanonicalBattleMusicTrack {
  slot: BattleMusicSlot;
  path: string;
  mimeType: "audio/mpeg";
  byteLength: number;
  sha256: string;
  frameCount: number;
}

export type BattleMusicScopeKind = "campaign" | "conquest" | "scenario";

export interface CanonicalBattleMusicAssignment {
  scopeKind: BattleMusicScopeKind;
  scopeId: string;
  path: string;
  mimeType: "audio/mpeg";
  byteLength: number;
  sha256: string;
  frameCount: number;
  durationMs: number;
}

export interface CanonicalBattleMusicProject {
  initialized: boolean;
  complete: boolean;
  tracks: CanonicalBattleMusicTrack[];
  missingSlots: BattleMusicSlot[];
  assignments: CanonicalBattleMusicAssignment[];
}

export type BattleMusicAudioPreviewSelector =
  | { slot: BattleMusicSlot; scopeKind?: never; scopeId?: never }
  | { slot?: never; scopeKind: BattleMusicScopeKind; scopeId: string };

export type BattleMusicAudioPreviewPayload = ManagedAudioPreviewPayload<
  BattleMusicAudioPreviewSelector
> & {
  resourceId: "project-battle-music";
};

export interface BattleMusicProjectUpdate {
  importId: string;
  project: CanonicalBattleMusicProject;
}

export interface CanonicalMapDisplayFile {
  path: "mapdisplay.xml";
  byteLength: number;
  sha256: string;
}

export interface CanonicalMapDisplayOverride {
  scenarioId: string;
  scalePercent: number;
}

export interface CanonicalFogOfWarOverride {
  scenarioId: string;
  enabled: boolean;
  color: string;
  opacityPercent: number;
}

export interface CanonicalMapDisplayProject {
  initialized: boolean;
  file?: CanonicalMapDisplayFile;
  globalScalePercent: number;
  scenarioOverrides: CanonicalMapDisplayOverride[];
  fogOverrides: CanonicalFogOfWarOverride[];
}

export interface MapDisplayProjectUpdate {
  importId: string;
  project: CanonicalMapDisplayProject;
}

export type CountryProfileField = Exclude<keyof CanonicalScenarioCountry, "id">;

export interface CanonicalCountryProfile {
  displayName: string;
  country: CanonicalScenarioCountry;
}

export interface CanonicalCountryScenarioOverride {
  scenarioFileName: string;
  countryId: string;
  fields: CountryProfileField[];
}

export interface CanonicalCountryProfileProject {
  initialized: boolean;
  version: 1;
  profiles: CanonicalCountryProfile[];
  scenarioOverrides: CanonicalCountryScenarioOverride[];
}

export interface CountryProfileProjectUpdate {
  importId: string;
  project: CanonicalCountryProfileProject;
}

export interface CanonicalMapObjectScaleFile {
  path: "mapobjectscale.xml";
  byteLength: number;
  sha256: string;
}

export interface CanonicalMapObjectScaleProject {
  initialized: boolean;
  file?: CanonicalMapObjectScaleFile;
  armyScalePercent: number;
  buildingScalePercent: number;
  constructionScalePercent?: number;
  flagScalePercent: number;
  flagsOnlyWithArmies?: boolean;
  placements?: Record<string, MapObjectTransform>;
}

export interface MapObjectTransform {
  typeKey?: string;
  originX?: number;
  originY?: number;
  x: number;
  y: number;
  scaleX: number;
  scaleY: number;
}

export interface MapObjectScaleProjectUpdate {
  importId: string;
  project: CanonicalMapObjectScaleProject;
}

export type AssetLibraryKind = "image" | "sound" | "music";

export interface CanonicalAssetLibraryGroup {
  id: string;
  name: string;
  order: number;
}

export interface AssetLibraryTrimMetadata {
  sourceAssetId: string;
  requestedStartMs: number;
  requestedEndMs: number;
  actualStartMicros: number;
  actualEndMicros: number;
}

export interface CanonicalAssetLibraryItem {
  id: string;
  name: string;
  groupId: string | null;
  kind: AssetLibraryKind;
  path: string;
  mimeType: "image/png" | "image/jpeg" | "image/webp" | "audio/mpeg" | "audio/wav";
  byteLength: number;
  sha256: string;
  width?: number;
  height?: number;
  durationMs?: number;
  frameCount?: number;
  trim?: AssetLibraryTrimMetadata;
}

export interface CanonicalAssetLibraryProject {
  initialized: boolean;
  groups: CanonicalAssetLibraryGroup[];
  items: CanonicalAssetLibraryItem[];
  totalBytes: number;
}

export type AssetLibraryMutation =
  | {
      type: "importFiles";
      sourcePaths: string[];
      kind: AssetLibraryKind;
      groupId: string | null;
    }
  | { type: "renameAsset"; assetId: string; name: string }
  | { type: "moveAsset"; assetId: string; groupId: string | null }
  | {
      type: "trimMusic";
      assetId: string;
      startMs: number;
      endMs: number;
      name: string;
    }
  | { type: "removeAssets"; assetIds: string[] }
  | { type: "createGroup"; name: string }
  | { type: "renameGroup"; groupId: string; name: string }
  | { type: "removeGroup"; groupId: string; moveAssetsTo: string | null }
  | { type: "mergeDirectory"; sourcePath: string };

export interface AssetLibraryProjectUpdate {
  importId: string;
  project: CanonicalAssetLibraryProject;
}

export type AppIconDensity = "mdpi" | "hdpi" | "xhdpi" | "xxhdpi" | "xxxhdpi";
export type AppIconShape = "standard" | "round";

export interface CanonicalAppIcon {
  density: AppIconDensity;
  shape: AppIconShape;
  path: string;
  width: number;
  height: number;
  byteLength: number;
  sha256: string;
}

export interface CanonicalAppIconProject {
  initialized: boolean;
  complete: boolean;
  icons: CanonicalAppIcon[];
  missingPaths: string[];
}

export interface AppIconProjectUpdate {
  importId: string;
  project: CanonicalAppIconProject;
}

export interface AppIconPreviewSelector {
  density: AppIconDensity;
  shape: AppIconShape;
}

export type AppIconImagePreviewPayload = ManagedImagePreviewPayload<AppIconPreviewSelector> & {
  resourceId: "project-app-icons";
};

export type AppNameLocale = "default" | "zhCn" | "zhTw" | "ja" | "ko" | "ru";

export interface CanonicalAppNameLocalization {
  locale: AppNameLocale;
  path: string;
  value: string;
  byteLength: number;
  sha256: string;
}

export interface CanonicalAppNameProject {
  initialized: boolean;
  complete: boolean;
  synchronized: boolean;
  localizations: CanonicalAppNameLocalization[];
  missingLocales: AppNameLocale[];
}

export interface AppNameProjectUpdate {
  importId: string;
  project: CanonicalAppNameProject;
}

export interface CanonicalAppBuildIdentityProject {
  initialized: boolean;
  complete: boolean;
  synchronized: boolean;
  packageName: string;
  versionCode: number;
  versionName: string;
  manifestPackageName: string;
  manifestVersionCode: number;
  manifestVersionName: string;
  gradleApplicationId: string;
  gradleVersionCode: number;
  gradleVersionName: string;
  coexistApplicationId?: string;
  conflicts: string[];
}

export interface ApplicationBuildIdentityFileContract {
  path: string;
  byteLength: number;
  sha256: string;
}

export interface AppBuildIdentityProjectUpdate {
  importId: string;
  project: CanonicalAppBuildIdentityProject;
}

export type MedalSourceAttributes = Readonly<Record<string, string>>;

export interface CanonicalMedalRulesFile {
  path: string;
  byteLength: number;
  sha256: string;
}

interface CanonicalMedalLevelBase {
  level: number;
  sourceAttributes?: MedalSourceAttributes;
}

export interface CanonicalInfantryMedalLevel extends CanonicalMedalLevelBase {
  infantryUpgrade: number;
  infantryAssault: boolean;
  infantryDefence: boolean;
}

export interface CanonicalAirForceMedalLevel extends CanonicalMedalLevelBase {
  airAttackBonus: number;
  airRangeBonus: number;
  airNoCooldown: boolean;
}

export interface CanonicalArtilleryMedalLevel extends CanonicalMedalLevelBase {
  artilleryUpgrade: number;
  rocketUpgrade: number;
  artilleryDefence: boolean;
}

export interface CanonicalArmourMedalLevel extends CanonicalMedalLevelBase {
  armourUpgrade: number;
  tankUpgrade: number;
  heavyTankUpgrade: number;
}

export interface CanonicalNavyMedalLevel extends CanonicalMedalLevelBase {
  navyLandTransport: boolean;
  destroyerUpgrade: number;
  cruiserUpgrade: number;
  battleshipUpgrade: number;
  carrierUpgrade: number;
}

export interface CanonicalCommerceMedalLevel extends CanonicalMedalLevelBase {
  moneyPercent: number;
  industryPercent: number;
}

export type CanonicalMedal =
  | {
      id: "infantry";
      levels: CanonicalInfantryMedalLevel[];
      sourceAttributes?: MedalSourceAttributes;
    }
  | {
      id: "airForce";
      levels: CanonicalAirForceMedalLevel[];
      sourceAttributes?: MedalSourceAttributes;
    }
  | {
      id: "artillery";
      levels: CanonicalArtilleryMedalLevel[];
      sourceAttributes?: MedalSourceAttributes;
    }
  | {
      id: "armour";
      levels: CanonicalArmourMedalLevel[];
      sourceAttributes?: MedalSourceAttributes;
    }
  | {
      id: "navy";
      levels: CanonicalNavyMedalLevel[];
      sourceAttributes?: MedalSourceAttributes;
    }
  | {
      id: "commerce";
      levels: CanonicalCommerceMedalLevel[];
      sourceAttributes?: MedalSourceAttributes;
    };

export interface CanonicalCommanderRankRule {
  level: number;
  attack: number;
  defence: number;
  turnRecovery: number;
  instantRecovery: number;
  maxHpPercentage: number;
  coolDown: number;
  sourceAttributes?: MedalSourceAttributes;
}

export interface CanonicalMedalRules {
  initialMedals: number;
  medals: CanonicalMedal[];
  commanderRanks: CanonicalCommanderRankRule[];
  sourceAttributes?: MedalSourceAttributes;
}

export interface CanonicalMedalRulesProject {
  initialized: boolean;
  file?: CanonicalMedalRulesFile;
  rules: CanonicalMedalRules;
}

export interface MedalRulesProjectUpdate {
  importId: string;
  project: CanonicalMedalRulesProject;
}

export type StringTableLocale = "cn" | "en" | "ja" | "kr" | "ru" | "tw";
export type StringTableDevice = "desktop" | "ipad";

export interface CanonicalStringTableEntry {
  key: string;
  value: string;
}

export interface CanonicalStringTableDocument {
  fileName: string;
  locale: StringTableLocale;
  device: StringTableDevice;
  byteLength: number;
  sha256: string;
  entries: CanonicalStringTableEntry[];
}

export interface CanonicalStringTableProject {
  complete: boolean;
  documents: CanonicalStringTableDocument[];
  missingFileNames: string[];
}

export interface StringTableValuePatch {
  locale: StringTableLocale;
  device: StringTableDevice;
  key: string;
  value: string;
}

export interface StringTableProjectUpdate {
  importId: string;
  project: CanonicalStringTableProject;
}

export type ScenarioCountryStructureChange =
  | { type: "add"; country: CanonicalScenarioCountry }
  | {
      type: "rename";
      countryId: string;
      country: CanonicalScenarioCountry;
    }
  | {
      type: "remove";
      countryId: string;
      clearOwnedAreas: boolean;
    }
  | {
      type: "removeAndReassign";
      countryId: string;
      replacementCountryId: string;
    };

export type CountryReferenceKind =
  | "scenario-country"
  | "scenario-area-ownership"
  | "shared-scenario-identity"
  | "event-trigger"
  | "event-condition"
  | "event-action"
  | "event-choice-action"
  | "army-definition-group"
  | "card-definition-group"
  | "flag-atlas-sprite"
  | "country-selection-sprite"
  | "army-atlas-sprite"
  | "army-visual-file";

export type CountryReferenceDisposition =
  | "create"
  | "update"
  | "clear"
  | "remove"
  | "reuse"
  | "preserve"
  | "blocked";

export interface CountryReferenceImpact {
  kind: CountryReferenceKind;
  resourceId: string;
  relativePath: string;
  locator: string;
  value: string;
  count: number;
  disposition: CountryReferenceDisposition;
  message: string;
}

export interface ScenarioCountryStructurePlan {
  importId: string;
  scenarioId: string;
  revision: number;
  change: ScenarioCountryStructureChange;
  blocked: boolean;
  impacts: CountryReferenceImpact[];
  issues: ValidationIssue[];
}
