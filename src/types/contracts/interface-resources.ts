import type { ManagedImagePreviewPayload, ValidationIssue } from "./core";

export type CardUiMaterialMode = "overlay" | "replace";
export type CardUiTitleLayer = "background" | "text";
export type CardUiTitleTextSource =
  | "definitionTitle"
  | "chineseDesktopStringTable"
  | "definitionName";

export type CardUiAssetSlot =
  | "element/background"
  | "element/tabs"
  | "element/cardList"
  | "element/cardSlot"
  | "element/description"
  | "element/resources"
  | "element/back"
  | "element/confirm"
  | "material/army"
  | "material/navy"
  | "material/airforce"
  | "material/development"
  | "material/strategy";

export interface CanonicalCardUiElement {
  x: number;
  y: number;
  width: number;
  height: number;
  rotation: number;
  lockAspect: boolean;
  visible: boolean;
  asset: string;
}

export interface CanonicalCardUiElements {
  background: CanonicalCardUiElement;
  tabs: CanonicalCardUiElement;
  cardList: CanonicalCardUiElement;
  cardSlot: CanonicalCardUiElement;
  description: CanonicalCardUiElement;
  resources: CanonicalCardUiElement;
  back: CanonicalCardUiElement;
  confirm: CanonicalCardUiElement;
}

export interface CanonicalCardUiMaterials {
  army: string;
  navy: string;
  airforce: string;
  development: string;
  strategy: string;
}

export interface CanonicalCardUiTitle {
  x: number;
  y: number;
  width: number;
  height: number;
  fontFamily: string;
  fontSize: number;
  color: string;
  strokeColor: string;
  strokeWidth: number;
  shadowColor: string;
  shadowX: number;
  shadowY: number;
  shadowBlur: number;
}

export interface CanonicalCardUiStat {
  x: number;
  y: number;
  fontSize: number;
  color: string;
}

export interface CanonicalCardUiStats {
  attack: CanonicalCardUiStat;
  hp: CanonicalCardUiStat;
  movement: CanonicalCardUiStat;
  price: CanonicalCardUiStat;
  industry: CanonicalCardUiStat;
}

export interface CanonicalCardUiLayout {
  version: 1;
  width: 640;
  height: 320;
  materialMode: CardUiMaterialMode;
  elements: CanonicalCardUiElements;
  materials: CanonicalCardUiMaterials;
  title: CanonicalCardUiTitle;
  stats: CanonicalCardUiStats;
}

export interface CanonicalCardUiAsset {
  path: string;
  mimeType: string;
  width: number;
  height: number;
  byteLength: number;
  sha256: string;
  referencedBy: CardUiAssetSlot[];
}

export interface CanonicalCardUiProject {
  initialized: boolean;
  layout: CanonicalCardUiLayout;
  assets: CanonicalCardUiAsset[];
}

export interface CardUiProjectUpdate {
  importId: string;
  project: CanonicalCardUiProject;
}

export type CardUiAssetPreviewSelector =
  | { slot: CardUiAssetSlot; cardId?: never; layer?: never; decoration?: never }
  | { slot?: never; cardId: number; layer: CardUiTitleLayer; decoration?: never }
  | {
      slot?: never;
      cardId?: never;
      layer?: never;
      decoration: "technology" | "technologyRequirement" | "medal" | "medalAdd" | "numericFont" | "numericFontLarge";
    };

export type CardUiImagePreviewPayload = ManagedImagePreviewPayload<
  CardUiAssetPreviewSelector
> & {
  resourceId: "project-card-ui";
};

export type MainHudCoreElementId =
  | "round"
  | "card"
  | "pause"
  | "resources"
  | "tileInfo"
  | "armySelector"
  | "roundPopupBoard"
  | "roundPopupRoundText"
  | "roundPopupMoneyText"
  | "roundPopupIndustryText"
  | "roundPopupMedals"
  | "roundPopupBank"
  | "roundPopupConfirm";

export type InterfaceScreenElementId =
  | "pausePopupBoard"
  | "pausePopupResume"
  | "pausePopupSave"
  | "pausePopupOptions"
  | "pausePopupRestart"
  | "pausePopupQuit"
  | "saveScreenBackground"
  | "saveScreenAutoSlot"
  | "saveScreenLeftTop"
  | "saveScreenLeftMiddle"
  | "saveScreenLeftBottom"
  | "saveScreenRightTop"
  | "saveScreenRightMiddle"
  | "saveScreenRightBottom"
  | "saveScreenBack"
  | "saveScreenConfirm"
  | "optionsScreenBackground"
  | "optionsScreenBoard"
  | "optionsScreenMusic"
  | "optionsScreenEffects"
  | "optionsScreenAnimation"
  | "optionsScreenHighDefinition"
  | "optionsScreenSpeed"
  | "optionsScreenBack"
  | "optionsScreenConfirm"
  | "commanderScreenBackground"
  | "commanderScreenPortrait"
  | "commanderScreenInfoBoard"
  | "commanderScreenWoodenBox"
  | "commanderScreenIntroBoard"
  | "commanderScreenRankMedal"
  | "commanderScreenWarMedals"
  | "commanderScreenMedalCounter"
  | "commanderScreenUpgrade"
  | "commanderScreenBack"
  | "countrySelectMap"
  | "countrySelectFlags"
  | "countrySelectIntroBoard"
  | "countrySelectList"
  | "countrySelectMedalCounter"
  | "countrySelectBack"
  | "countrySelectConfirm"
  | "countrySelectNewBackground"
  | "countrySelectNewFlagStrip"
  | "countrySelectNewPortrait"
  | "countrySelectNewDescriptionBoard"
  | "countrySelectNewDescriptionImage"
  | "countrySelectNewTitleText"
  | "countrySelectNewDescriptionText"
  | "victoryResultBackground"
  | "victoryResultBoard"
  | "victoryResultCommander"
  | "victoryResultRankStars"
  | "victoryResultMedal"
  | "victoryResultBack"
  | "victoryResultNext"
  | "victoryResultRestart"
  | "battleIntroBoard"
  | "battleIntroConfirm"
  | "battleIntroTitle"
  | "battleIntroAge"
  | "battleIntroDescription"
  | "battleIntroVictory"
  | "battleIntroGreatVictory"
  | "countrySelectVictoryText"
  | "loadingScreenBackground"
  | "loadingScreenTitleDefault"
  | "loadingScreenTitleCn"
  | "loadingScreenIndicatorDefault"
  | "loadingScreenIndicatorCn"
  | "loadingScreenTip"
  | "bankScreenBackground"
  | "bankScreenTitle"
  | "bankScreenMoney20"
  | "bankScreenMoney100"
  | "bankScreenIndustrial10"
  | "bankScreenIndustrial50"
  | "bankScreenAssetCounter"
  | "bankScreenMedalCounter"
  | "bankScreenMedalAdd"
  | "bankScreenTip"
  | "bankScreenBack"
  | "floatingOverlayAutoPlayButton"
  | "floatingOverlayDiplomacyButton"
  | "floatingOverlayWarEventButton"
  | "floatingOverlaySituationButton"
  | "floatingOverlaySituationBackground"
  | "floatingOverlayAutoPlayBackground"
  | "floatingOverlayDiplomacyBackground"
  | "floatingOverlayWarEventBackground"
  | "floatingOverlayAutoPlayCloseButton"
  | "floatingOverlayDiplomacyCloseButton"
  | "floatingOverlayWarEventCloseButton"
  | "floatingOverlaySituationCloseButton"
  | "floatingOverlayLlmJournalButton"
  | "floatingOverlayLlmJournalBackground"
  | "floatingOverlayLlmJournalCloseButton"
  | "floatingOverlayCommandStatus"
  | "floatingOverlayAutoPlayStatusBar";

export type MainHudElementId = MainHudCoreElementId | InterfaceScreenElementId;

export type MainHudVariantId = "normal" | "wide";

export interface CanonicalMainHudRect {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface CanonicalMainHudVariantLayouts {
  normal: CanonicalMainHudRect;
  wide: CanonicalMainHudRect;
}

export interface CanonicalMainHudElement {
  visible: boolean;
  asset: string;
  layouts: CanonicalMainHudVariantLayouts;
}

export interface CanonicalMainHudElements {
  round: CanonicalMainHudElement;
  card: CanonicalMainHudElement;
  pause: CanonicalMainHudElement;
  resources: CanonicalMainHudElement;
  tileInfo: CanonicalMainHudElement;
  armySelector: CanonicalMainHudElement;
  roundPopupBoard: CanonicalMainHudElement;
  roundPopupRoundText: CanonicalMainHudElement;
  roundPopupMoneyText: CanonicalMainHudElement;
  roundPopupIndustryText: CanonicalMainHudElement;
  roundPopupMedals: CanonicalMainHudElement;
  roundPopupBank: CanonicalMainHudElement;
  roundPopupConfirm: CanonicalMainHudElement;
}

export interface CanonicalCountrySelectNewPage {
  starCount: number;
  descriptionText: string;
  descriptionVisible: boolean;
  countries?: CanonicalCountrySelectContent[];
}

export interface CountrySelectContentTarget {
  conquestIndex: number;
  countryId: string;
}

export interface CanonicalCountrySelectContent extends CountrySelectContentTarget {
  title: string;
  description: string;
  portrait: string;
  descriptionImage: string;
}

export interface CanonicalFloatingOverlaySettings {
  autoPlay: boolean;
  diplomacy: boolean;
  warEvent: boolean;
  situation: boolean;
  llmJournal?: boolean;
}

export interface CanonicalMainHudLayout {
  version: 1;
  elements: CanonicalMainHudElements;
  interfaceScreens: Record<InterfaceScreenElementId, CanonicalMainHudElement>;
  countrySelectNewPage: CanonicalCountrySelectNewPage;
  floatingOverlay: CanonicalFloatingOverlaySettings;
}

export interface CanonicalMainHudAsset {
  path: string;
  mimeType: string;
  width: number;
  height: number;
  byteLength: number;
  sha256: string;
  referencedBy: MainHudElementId[];
}

export interface CanonicalMainHudProject {
  initialized: boolean;
  layout: CanonicalMainHudLayout;
  assets: CanonicalMainHudAsset[];
}

export interface MainHudProjectUpdate {
  importId: string;
  project: CanonicalMainHudProject;
}

export type VictoryResultPreviewDecoration =
  | "victoryResultRoundLabel"
  | "victoryResultRatingLabel"
  | "victoryResultMedalsLabel"
  | "victoryResultRankBadge"
  | "victoryResultCommanderMedal";

export type MainHudAssetPreviewSelector =
  | {
      element: MainHudElementId;
      variant?: "normal" | "wide";
      countryTarget?: CountrySelectContentTarget;
    }
  | {
      decoration: VictoryResultPreviewDecoration;
    };

export type MainHudImagePreviewPayload = ManagedImagePreviewPayload<
  MainHudAssetPreviewSelector
> & {
  resourceId: "project-main-hud";
};

export type MainMenuBackgroundSlot = "standard" | "wide" | "ultraWide" | "tablet";

export interface CanonicalMainMenuBackground {
  slot: MainMenuBackgroundSlot;
  path: string;
  width: number;
  height: number;
  byteLength: number;
  sha256: string;
}

export interface CanonicalMainMenuBackgroundProject {
  initialized: boolean;
  complete: boolean;
  backgrounds: CanonicalMainMenuBackground[];
  missingSlots: MainMenuBackgroundSlot[];
}

export interface MainMenuBackgroundProjectUpdate {
  importId: string;
  project: CanonicalMainMenuBackgroundProject;
}

export interface MainMenuBackgroundPreviewSelector {
  slot: MainMenuBackgroundSlot;
}

export type MainMenuBackgroundImagePreviewPayload = ManagedImagePreviewPayload<
  MainMenuBackgroundPreviewSelector
> & {
  resourceId: "project-main-menu-backgrounds";
};

export type MainMenuTitleAtlasLocale = "zhCn" | "default";
export type MainMenuElementId =
  | "title"
  | "campaign"
  | "conquest"
  | "tutorial"
  | "commander"
  | "options"
  | "quitGame"
  | "moreGame"
  | "mail";

export interface CanonicalMainMenuElementPosition {
  id: MainMenuElementId;
  x: number;
  y: number;
  width: number;
  height: number;
  visible: boolean;
}

export interface CanonicalMainMenuLayout {
  version: 1;
  width: 1136;
  height: 640;
  elements: CanonicalMainMenuElementPosition[];
}

export interface CanonicalMainMenuTitleAtlas {
  locale: MainMenuTitleAtlasLocale;
  xmlPath: string;
  texturePath: string;
  spriteName: string;
  width: number;
  height: number;
  refX: number;
  refY: number;
  xmlByteLength: number;
  xmlSha256: string;
  textureByteLength: number;
  textureSha256: string;
  sourceExtensionsPresent: boolean;
}

export interface CanonicalMainMenuTitleAtlasProject {
  initialized: boolean;
  complete: boolean;
  synchronized: boolean;
  layoutInitialized: boolean;
  layout: CanonicalMainMenuLayout;
  atlases: CanonicalMainMenuTitleAtlas[];
  missingPaths: string[];
}

export interface MainMenuTitleAtlasProjectUpdate {
  importId: string;
  project: CanonicalMainMenuTitleAtlasProject;
}

export interface MainMenuTitleAtlasPreviewSelector {
  locale: MainMenuTitleAtlasLocale;
}

export type MainMenuTitleAtlasImagePreviewPayload = ManagedImagePreviewPayload<
  MainMenuTitleAtlasPreviewSelector
> & {
  resourceId: "project-main-menu-title-atlases";
};

export type GeneralPortraitAssetScale = "oneX" | "twoX";

export interface CanonicalGeneralPortraitConfigFile {
  path: "generalphotos.xml";
  byteLength: number;
  sha256: string;
}

export interface CanonicalGeneralPortrait {
  name: string;
  logicalFileName: string;
  logicalWidth: string;
  logicalHeight: string;
  referenceX: string;
  resolvedFileName?: string;
  assetScale?: GeneralPortraitAssetScale;
  pixelWidth?: number;
  pixelHeight?: number;
  byteLength?: number;
  sha256?: string;
}

export interface CanonicalGeneralPortraitProject {
  initialized: boolean;
  complete: boolean;
  configFile?: CanonicalGeneralPortraitConfigFile;
  portraits: CanonicalGeneralPortrait[];
  missingAssets: string[];
}

export interface GeneralPortraitProjectUpdate {
  importId: string;
  project: CanonicalGeneralPortraitProject;
}

export interface GeneralPortraitPreviewSelector {
  name: string;
}

export type GeneralPortraitImagePreviewPayload = ManagedImagePreviewPayload<
  GeneralPortraitPreviewSelector
> & {
  resourceId: "project-general-portraits";
};

export interface CanonicalCountryVisualSprite {
  name: string;
  x: number;
  y: number;
  width: number;
  height: number;
  referenceX: number;
  referenceY: number;
  pixelSha256: string;
}

export interface CanonicalCountryVisualAtlas {
  descriptorFile: string;
  textureFile: string;
  textureWidth: number;
  textureHeight: number;
  sprites: CanonicalCountryVisualSprite[];
}

export interface CanonicalCountryVisualProject {
  atlases: CanonicalCountryVisualAtlas[];
}

export interface CountryVisualProjectUpdate {
  importId: string;
  project: CanonicalCountryVisualProject;
}

export interface CountryVisualPreviewSelector {
  descriptorFile: string;
  spriteName: string;
  innerSpriteName?: string;
  cardType?: string;
  completeCard?: boolean;
}

export type CountryVisualImagePreviewPayload = ManagedImagePreviewPayload<
  CountryVisualPreviewSelector
> & {
  resourceId: "project-country-visuals";
};

export interface CanonicalCommanderDefinitionFile {
  path: "commanderdef.xml";
  byteLength: number;
  sha256: string;
}

export interface CanonicalCommanderDefinition {
  name: string;
  country: string;
  rank: number;
  infantry: number;
  airForce: number;
  artillery: number;
  armour: number;
  navy: number;
  honour: number;
  extensionsPresent?: boolean;
  sourceAttributes?: Record<string, string>;
}

export interface CanonicalCommanderDefinitionProject {
  initialized: boolean;
  file?: CanonicalCommanderDefinitionFile;
  commanders: CanonicalCommanderDefinition[];
  extensionsPresent?: boolean;
  sourceAttributes?: Record<string, string>;
}

export interface CommanderBundleInspectPayload {
  sourcePath: string;
}

export interface CommanderBundleImportEntry {
  originalName: string;
  targetName: string;
  portraitSourcePath?: string;
  definition?: CanonicalCommanderDefinition;
}

export interface CommanderBundleInspection {
  sourcePath: string;
  entries: CommanderBundleImportEntry[];
  duplicateRenameCount: number;
  skippedDefinitionNames: string[];
}

export interface CommanderDefinitionProjectUpdate {
  importId: string;
  project: CanonicalCommanderDefinitionProject;
}

export type CommanderReferenceKind =
  | "commander-definition"
  | "general-portrait"
  | "scenario-country"
  | "scenario-dialogue"
  | "scenario-army-portrait"
  | "tutorial-country"
  | "tutorial-dialogue"
  | "string-table-key";

export type CommanderStructuralOperation = "rename" | "remove" | "country-migration";

export interface CommanderOperationBlocker {
  code: string;
  message: string;
  messageKey?: string;
  messageParams?: Readonly<Record<string, string>>;
}

export interface CommanderOperationGate {
  operation: CommanderStructuralOperation;
  supported: boolean;
  blockers: CommanderOperationBlocker[];
}

export interface CanonicalCommanderReference {
  identity: string;
  kind: CommanderReferenceKind;
  resourcePath: string;
  locator: string;
}

export interface CanonicalCommanderIdentityIndex {
  name: string;
  definitionPresent: boolean;
  portraitPresent: boolean;
  definitionCountry?: string;
  countryReferenceCount: number;
  dialogueReferenceCount: number;
  tutorialReferenceCount: number;
  stringKeyReferenceCount: number;
  usageReferenceCount: number;
  totalReferenceCount: number;
  operationGates: CommanderOperationGate[];
}

export interface CanonicalCommanderReferenceIndex {
  complete: boolean;
  consistent: boolean;
  scenarioDocumentCount: number;
  indexedScenarioDocumentCount: number;
  tutorialDocumentPresent: boolean;
  stringTableDocumentCount: number;
  identities: CanonicalCommanderIdentityIndex[];
  references: CanonicalCommanderReference[];
  issues: ValidationIssue[];
}

export interface CommanderReferenceIndexUpdate {
  resourceId: string;
  index: CanonicalCommanderReferenceIndex;
}
