import type {
  CanonicalMainHudAsset,
  CanonicalMainHudElement,
  CanonicalMainHudLayout,
  CanonicalMainHudProject,
  CanonicalMainHudRect,
  InterfaceScreenElementId,
  MainHudElementId,
  MainHudCoreElementId,
  MainHudVariantId
} from "../../types/contracts";

export const MAIN_HUD_IMPORT_ID = "project-main-hud" as const;
export const MAIN_HUD_MIN_ZOOM = 0.25 as const;
export const MAIN_HUD_MAX_ZOOM = 2 as const;
export const MAIN_HUD_ZOOM_STEP = 0.05 as const;

export const MAIN_HUD_BATTLE_ELEMENT_IDS = Object.freeze([
  "round",
  "card",
  "pause",
  "resources",
  "tileInfo",
  "armySelector"
] as const satisfies readonly MainHudCoreElementId[]);

export type MainHudBattleElementId = (typeof MAIN_HUD_BATTLE_ELEMENT_IDS)[number];

export const ROUND_START_UI_ELEMENT_IDS = Object.freeze([
  "roundPopupBoard",
  "roundPopupRoundText",
  "roundPopupMoneyText",
  "roundPopupIndustryText",
  "roundPopupMedals",
  "roundPopupBank",
  "roundPopupConfirm"
] as const satisfies readonly MainHudCoreElementId[]);

export type RoundStartUiElementId = (typeof ROUND_START_UI_ELEMENT_IDS)[number];

export const LOADING_SCREEN_ELEMENT_IDS = Object.freeze([
  "loadingScreenBackground",
  "loadingScreenTitleDefault",
  "loadingScreenTitleCn",
  "loadingScreenIndicatorDefault",
  "loadingScreenIndicatorCn",
  "loadingScreenTip"
] as const satisfies readonly InterfaceScreenElementId[]);

export type LoadingScreenElementId = (typeof LOADING_SCREEN_ELEMENT_IDS)[number];

export const BANK_SCREEN_ELEMENT_IDS = Object.freeze([
  "bankScreenBackground",
  "bankScreenTitle",
  "bankScreenMoney20",
  "bankScreenMoney100",
  "bankScreenIndustrial10",
  "bankScreenIndustrial50",
  "bankScreenAssetCounter",
  "bankScreenMedalCounter",
  "bankScreenMedalAdd",
  "bankScreenTip",
  "bankScreenBack"
] as const satisfies readonly InterfaceScreenElementId[]);

export const FLOATING_OVERLAY_ASSET_ELEMENT_IDS = Object.freeze([
  "floatingOverlayAutoPlayButton",
  "floatingOverlayAutoPlayBackground",
  "floatingOverlayAutoPlayCloseButton",
  "floatingOverlayDiplomacyButton",
  "floatingOverlayDiplomacyBackground",
  "floatingOverlayDiplomacyCloseButton",
  "floatingOverlayWarEventButton",
  "floatingOverlayWarEventBackground",
  "floatingOverlayWarEventCloseButton",
  "floatingOverlaySituationButton",
  "floatingOverlaySituationBackground",
  "floatingOverlaySituationCloseButton",
  "floatingOverlayLlmJournalButton",
  "floatingOverlayLlmJournalBackground",
  "floatingOverlayLlmJournalCloseButton",
  "floatingOverlayCommandStatus",
  "floatingOverlayAutoPlayStatusBar"
] as const satisfies readonly InterfaceScreenElementId[]);

export type FloatingOverlayAssetElementId =
  (typeof FLOATING_OVERLAY_ASSET_ELEMENT_IDS)[number];

export const FLOATING_OVERLAY_LAYOUT_ELEMENT_IDS = Object.freeze([
  "floatingOverlayCommandStatus",
  "floatingOverlayAutoPlayStatusBar"
] as const satisfies readonly FloatingOverlayAssetElementId[]);

export type BankScreenElementId = (typeof BANK_SCREEN_ELEMENT_IDS)[number];

export const INTERFACE_SCREEN_ELEMENT_IDS = Object.freeze([
  "pausePopupBoard",
  "pausePopupResume",
  "pausePopupSave",
  "pausePopupOptions",
  "pausePopupRestart",
  "pausePopupQuit",
  "saveScreenBackground",
  "saveScreenAutoSlot",
  "saveScreenLeftTop",
  "saveScreenLeftMiddle",
  "saveScreenLeftBottom",
  "saveScreenRightTop",
  "saveScreenRightMiddle",
  "saveScreenRightBottom",
  "saveScreenBack",
  "saveScreenConfirm",
  "optionsScreenBackground",
  "optionsScreenBoard",
  "optionsScreenMusic",
  "optionsScreenEffects",
  "optionsScreenAnimation",
  "optionsScreenHighDefinition",
  "optionsScreenSpeed",
  "optionsScreenBack",
  "optionsScreenConfirm",
  "commanderScreenBackground",
  "commanderScreenPortrait",
  "commanderScreenInfoBoard",
  "commanderScreenWoodenBox",
  "commanderScreenIntroBoard",
  "commanderScreenRankMedal",
  "commanderScreenWarMedals",
  "commanderScreenMedalCounter",
  "commanderScreenUpgrade",
  "commanderScreenBack",
  "countrySelectMap",
  "countrySelectFlags",
  "countrySelectIntroBoard",
  "countrySelectList",
  "countrySelectMedalCounter",
  "countrySelectBack",
  "countrySelectConfirm",
  "countrySelectNewBackground",
  "countrySelectNewFlagStrip",
  "countrySelectNewPortrait",
  "countrySelectNewDescriptionBoard",
  "countrySelectNewDescriptionImage",
  "countrySelectNewTitleText",
  "countrySelectNewDescriptionText",
  "victoryResultBackground",
  "victoryResultBoard",
  "victoryResultCommander",
  "victoryResultRankStars",
  "victoryResultMedal",
  "victoryResultBack",
  "victoryResultNext",
  "victoryResultRestart",
  "battleIntroBoard",
  "battleIntroConfirm",
  "battleIntroTitle",
  "battleIntroAge",
  "battleIntroDescription",
  "battleIntroVictory",
  "battleIntroGreatVictory",
  "countrySelectVictoryText",
  ...LOADING_SCREEN_ELEMENT_IDS,
  ...BANK_SCREEN_ELEMENT_IDS,
  ...FLOATING_OVERLAY_ASSET_ELEMENT_IDS
] as const satisfies readonly InterfaceScreenElementId[]);

export const MAIN_HUD_ELEMENT_IDS = Object.freeze([
  ...MAIN_HUD_BATTLE_ELEMENT_IDS,
  ...ROUND_START_UI_ELEMENT_IDS,
  ...INTERFACE_SCREEN_ELEMENT_IDS
] as const satisfies readonly MainHudElementId[]);

export const ROUND_START_UI_SIZE = Object.freeze({ width: 193, height: 282 });
export const INTERFACE_SCREEN_SIZE = Object.freeze({ width: 640, height: 360 });
export const BATTLE_INTRO_SIZE = Object.freeze({ width: 480, height: 320 });

export const MAIN_HUD_VARIANTS = Object.freeze({
  normal: { width: 480, height: 320 },
  wide: { width: 1024, height: 768 }
} as const satisfies Readonly<Record<MainHudVariantId, { width: number; height: number }>>);

export interface MainHudDraftIssue {
  field: string;
  code: "asset-path" | "bounds" | "version" | "country-select-new" | "floating-overlay";
}

export function cloneMainHudProject(project: CanonicalMainHudProject): CanonicalMainHudProject {
  return typeof structuredClone === "function"
    ? structuredClone(project)
    : JSON.parse(JSON.stringify(project)) as CanonicalMainHudProject;
}

export function migrateLegacyFloatingOverlayLayout(
  layout: CanonicalMainHudLayout
): CanonicalMainHudLayout {
  const next = cloneMainHudProject({ initialized: true, layout, assets: [] }).layout;
  const element = next.interfaceScreens.floatingOverlayCommandStatus;
  if (!element) return next;
  for (const variant of ["normal", "wide"] as const) {
    const rect = element.layouts[variant];
    if (rect.x === 56 && rect.y === 32 && rect.width === 28 && rect.height === 28) {
      rect.x = 155;
      rect.y = 159;
      rect.width = 330;
      rect.height = 42;
    }
  }
  return next;
}

export function mainHudLayoutFingerprint(layout: CanonicalMainHudLayout): string {
  return JSON.stringify(layout);
}

export function mainHudElementLabelKey(element: MainHudElementId): string {
  return `main-hud.element.${localeSegment(element)}`;
}

export function mainHudAssetForElement(
  project: CanonicalMainHudProject,
  element: MainHudElementId
): CanonicalMainHudAsset | null {
  const path = mainHudElement(project.layout, element).asset;
  return path ? project.assets.find((asset) => asset.path === path) ?? null : null;
}

export function validateMainHudLayoutDraft(layout: CanonicalMainHudLayout): MainHudDraftIssue[] {
  const issues: MainHudDraftIssue[] = [];
  if (layout.version !== 1) issues.push({ field: "version", code: "version" });
  for (const elementId of MAIN_HUD_ELEMENT_IDS) {
    const element = mainHudElement(layout, elementId);
    const textOnlyElement = elementId === "loadingScreenTip"
      || elementId === "optionsScreenHighDefinition"
      || elementId === "countrySelectNewTitleText"
      || elementId === "countrySelectNewDescriptionText";
    if (!validAssetReference(element.asset)
      || (textOnlyElement && Boolean(element.asset))) {
      issues.push({ field: `elements.${elementId}.asset`, code: "asset-path" });
    }
    const minimumSize = (LOADING_SCREEN_ELEMENT_IDS as readonly MainHudElementId[]).includes(elementId)
      ? 1
      : 16;
    for (const variant of Object.keys(MAIN_HUD_VARIANTS) as MainHudVariantId[]) {
      if (!validRect(
        element.layouts[variant],
        mainHudElementCanvasSize(elementId, variant),
        minimumSize
      )) {
        issues.push({ field: `elements.${elementId}.layouts.${variant}`, code: "bounds" });
      }
    }
  }
  const countrySelectNewPage = layout.countrySelectNewPage;
  if (!countrySelectNewPage
    || !Number.isInteger(countrySelectNewPage.starCount)
    || countrySelectNewPage.starCount < 0
    || countrySelectNewPage.starCount > 6
  ) {
    issues.push({ field: "countrySelectNewPage.starCount", code: "country-select-new" });
  }
  if (!countrySelectNewPage
    || typeof countrySelectNewPage.descriptionText !== "string"
    || Array.from(countrySelectNewPage.descriptionText).length > 4096
    || typeof countrySelectNewPage.descriptionVisible !== "boolean"
  ) {
    issues.push({ field: "countrySelectNewPage", code: "country-select-new" });
  }
  const floatingOverlay = layout.floatingOverlay;
  const countryKeys = new Set<string>();
  for (const entry of countrySelectNewPage?.countries ?? []) {
    const key = `${entry.conquestIndex}:${entry.countryId.toLowerCase()}`;
    if (!Number.isInteger(entry.conquestIndex) || entry.conquestIndex < 1 || entry.conquestIndex > 128
      || !/^[a-z0-9_-]{1,64}$/i.test(entry.countryId) || countryKeys.has(key)
      || Array.from(entry.title).length > 128 || Array.from(entry.description).length > 4096) {
      issues.push({ field: "countrySelectNewPage.countries", code: "country-select-new" });
    }
    countryKeys.add(key);
  }
  if (!floatingOverlay || [
    floatingOverlay.autoPlay,
    floatingOverlay.diplomacy,
    floatingOverlay.warEvent,
    floatingOverlay.situation
  ].some((value) => typeof value !== "boolean")) {
    issues.push({ field: "floatingOverlay", code: "floating-overlay" });
  }
  return issues;
}

export function moveMainHudElement(
  layout: CanonicalMainHudLayout,
  element: MainHudElementId,
  variant: MainHudVariantId,
  deltaX: number,
  deltaY: number
): CanonicalMainHudLayout {
  if (!Number.isInteger(deltaX) || !Number.isInteger(deltaY)) return layout;
  const next = cloneMainHudProject({ initialized: true, layout, assets: [] }).layout;
  const rect = mainHudElement(next, element).layouts[variant];
  const board = mainHudElementCanvasSize(element, variant);
  rect.x = clamp(rect.x + deltaX, 0, board.width - rect.width);
  rect.y = clamp(rect.y + deltaY, 0, board.height - rect.height);
  return next;
}

export function resizeMainHudElement(
  layout: CanonicalMainHudLayout,
  element: MainHudElementId,
  variant: MainHudVariantId,
  width: number,
  height: number
): CanonicalMainHudLayout {
  const next = cloneMainHudProject({ initialized: true, layout, assets: [] }).layout;
  const rect = mainHudElement(next, element).layouts[variant];
  const board = mainHudElementCanvasSize(element, variant);
  const minimumSize = (LOADING_SCREEN_ELEMENT_IDS as readonly MainHudElementId[]).includes(element)
    ? 1
    : 16;
  rect.width = clamp(Math.round(width), minimumSize, board.width - rect.x);
  rect.height = clamp(Math.round(height), minimumSize, board.height - rect.y);
  return next;
}

export function mainHudElementCanvasSize(
  element: MainHudElementId,
  variant: MainHudVariantId
): { width: number; height: number } {
  return (LOADING_SCREEN_ELEMENT_IDS as readonly MainHudElementId[]).includes(element)
    ? MAIN_HUD_VARIANTS[variant]
    : (ROUND_START_UI_ELEMENT_IDS as readonly MainHudElementId[]).includes(element)
    ? ROUND_START_UI_SIZE
    : element.startsWith("battleIntro")
      ? BATTLE_INTRO_SIZE
    : (INTERFACE_SCREEN_ELEMENT_IDS as readonly MainHudElementId[]).includes(element)
      ? INTERFACE_SCREEN_SIZE
    : MAIN_HUD_VARIANTS[variant];
}

export function mainHudElement(
  layout: CanonicalMainHudLayout,
  element: MainHudElementId
): CanonicalMainHudElement {
  return (INTERFACE_SCREEN_ELEMENT_IDS as readonly MainHudElementId[]).includes(element)
    ? layout.interfaceScreens[element as InterfaceScreenElementId]
    : layout.elements[element as MainHudCoreElementId];
}

function validRect(
  rect: CanonicalMainHudRect,
  board: { width: number; height: number },
  minimumSize = 16
): boolean {
  return integerInRange(rect.width, minimumSize, board.width)
    && integerInRange(rect.height, minimumSize, board.height)
    && integerInRange(rect.x, 0, board.width - rect.width)
    && integerInRange(rect.y, 0, board.height - rect.height);
}

function validAssetReference(value: string): boolean {
  if (!value) return true;
  return /^main_hud\/(?!\.)[^/\\:]{1,160}\.(?:png|jpe?g|webp)$/i.test(value)
    && !value.includes("..");
}

function integerInRange(value: number, minimum: number, maximum: number): boolean {
  return Number.isInteger(value) && value >= minimum && value <= maximum;
}

function clamp(value: number, minimum: number, maximum: number): number {
  return Math.min(Math.max(value, minimum), Math.max(minimum, maximum));
}

function localeSegment(value: string): string {
  return value.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`);
}
