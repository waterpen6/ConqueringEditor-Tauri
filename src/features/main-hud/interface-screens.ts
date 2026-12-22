import type { InterfaceScreenElementId, MainHudVariantId } from "../../types/contracts";

export type InterfaceScreenId =
  | "battleIntro"
  | "pause"
  | "save"
  | "commander"
  | "options"
  | "countrySelect"
  | "countrySelectNew"
  | "victoryResult"
  | "loading"
  | "bank"
  | "floatingOverlay";

export interface InterfaceScreenElementSpec {
  id: InterfaceScreenElementId;
  labelKey: string;
  zIndex: number;
  background?: boolean;
  assetEditable?: boolean;
  resizable?: boolean;
  visibilityEditable?: boolean;
  artworkVariant?: "default" | "cn";
}

export interface InterfaceScreenSpec {
  id: InterfaceScreenId;
  labelKey: string;
  descriptionKey: string;
  elements: readonly InterfaceScreenElementSpec[];
  mapBackdrop?: boolean;
  variants?: readonly MainHudVariantId[];
}

function element(
  id: InterfaceScreenElementId,
  zIndex: number,
  background = false,
  options: Partial<Pick<
    InterfaceScreenElementSpec,
    "assetEditable" | "resizable" | "visibilityEditable" | "artworkVariant"
  >> = {}
): InterfaceScreenElementSpec {
  return {
    id,
    labelKey: `main-hud.element.${id.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`)}`,
    zIndex,
    background,
    ...options
  };
}

export const INTERFACE_SCREEN_SPECS = Object.freeze({
  battleIntro: {
    id: "battleIntro", labelKey: "main-hud.screen.battle-intro", descriptionKey: "main-hud.screen.battle-intro",
    elements: [element("battleIntroBoard", 0, true), element("battleIntroConfirm", 2),
      element("battleIntroTitle", 3, false, { assetEditable: false }),
      element("battleIntroAge", 3, false, { assetEditable: false }),
      element("battleIntroDescription", 3, false, { assetEditable: false }),
      element("battleIntroVictory", 3, false, { assetEditable: false }),
      element("battleIntroGreatVictory", 3, false, { assetEditable: false })]
  },
  pause: {
    id: "pause",
    labelKey: "main-hud.pause-popup.tab",
    descriptionKey: "main-hud.pause-popup.description",
    mapBackdrop: true,
    elements: [
      element("pausePopupBoard", 1),
      element("pausePopupResume", 2),
      element("pausePopupSave", 2),
      element("pausePopupOptions", 2),
      element("pausePopupRestart", 2),
      element("pausePopupQuit", 2)
    ]
  },
  save: {
    id: "save",
    labelKey: "main-hud.save-screen.tab",
    descriptionKey: "main-hud.save-screen.description",
    elements: [
      element("saveScreenBackground", 0, true),
      element("saveScreenAutoSlot", 2),
      element("saveScreenLeftTop", 1),
      element("saveScreenLeftMiddle", 1),
      element("saveScreenLeftBottom", 1),
      element("saveScreenRightTop", 1),
      element("saveScreenRightMiddle", 1),
      element("saveScreenRightBottom", 1),
      element("saveScreenBack", 3),
      element("saveScreenConfirm", 3)
    ]
  },
  commander: {
    id: "commander",
    labelKey: "main-hud.commander-screen.tab",
    descriptionKey: "main-hud.commander-screen.description",
    elements: [
      element("commanderScreenBackground", 0, true),
      element("commanderScreenInfoBoard", 1),
      element("commanderScreenWoodenBox", 1),
      element("commanderScreenIntroBoard", 2),
      element("commanderScreenPortrait", 2),
      element("commanderScreenRankMedal", 3),
      element("commanderScreenWarMedals", 3),
      element("commanderScreenMedalCounter", 4),
      element("commanderScreenUpgrade", 4),
      element("commanderScreenBack", 4)
    ]
  },
  options: {
    id: "options",
    labelKey: "main-hud.options-screen.tab",
    descriptionKey: "main-hud.options-screen.description",
    elements: [
      element("optionsScreenBackground", 0, true),
      element("optionsScreenBoard", 1),
      element("optionsScreenMusic", 2),
      element("optionsScreenEffects", 2),
      element("optionsScreenAnimation", 2),
      element("optionsScreenHighDefinition", 2, false, { assetEditable: false }),
      element("optionsScreenSpeed", 2),
      element("optionsScreenBack", 3),
      element("optionsScreenConfirm", 3)
    ]
  },
  countrySelect: {
    id: "countrySelect",
    labelKey: "main-hud.country-select.tab",
    descriptionKey: "main-hud.country-select.description",
    elements: [
      element("countrySelectMap", 0, true),
      element("countrySelectFlags", 1),
      element("countrySelectIntroBoard", 2),
      element("countrySelectList", 3),
      element("countrySelectMedalCounter", 4),
      element("countrySelectBack", 4),
      element("countrySelectConfirm", 4),
    ]
  },
  countrySelectNew: {
    id: "countrySelectNew",
    labelKey: "main-hud.country-select-new.tab",
    descriptionKey: "main-hud.country-select-new.description",
    elements: [
      element("countrySelectNewBackground", 0, true),
      element("countrySelectNewFlagStrip", 1, false, { assetEditable: false }),
      element("countrySelectNewPortrait", 2),
      element("countrySelectNewDescriptionBoard", 2),
      element("countrySelectNewTitleText", 4, false, { assetEditable: false }),
      element("countrySelectNewDescriptionText", 4, false, { assetEditable: false }),
      element("countrySelectMedalCounter", 4),
      element("countrySelectBack", 4),
      element("countrySelectConfirm", 4),
    ]
  },
  victoryResult: {
    id: "victoryResult",
    labelKey: "main-hud.victory-result.tab",
    descriptionKey: "main-hud.victory-result.description",
    elements: [
      element("victoryResultBackground", 0, true),
      element("victoryResultBoard", 1),
      element("victoryResultCommander", 2),
      element("victoryResultRankStars", 3),
      element("victoryResultMedal", 3),
      element("victoryResultBack", 4),
      element("victoryResultNext", 4),
      element("victoryResultRestart", 4)
    ]
  },
  loading: {
    id: "loading",
    labelKey: "main-hud.loading-screen.tab",
    descriptionKey: "main-hud.loading-screen.description",
    variants: ["normal", "wide"],
    elements: [
      element("loadingScreenBackground", 0, true, { visibilityEditable: false }),
      element("loadingScreenTitleDefault", 1, false, { artworkVariant: "default" }),
      element("loadingScreenTitleCn", 1, false, { artworkVariant: "cn" }),
      element("loadingScreenIndicatorDefault", 2, false, { artworkVariant: "default" }),
      element("loadingScreenIndicatorCn", 2, false, { artworkVariant: "cn" }),
      element("loadingScreenTip", 3, false, { assetEditable: false, resizable: false })
    ]
  },
  bank: {
    id: "bank",
    labelKey: "main-hud.bank-screen.tab",
    descriptionKey: "main-hud.bank-screen.description",
    elements: [
      element("bankScreenBackground", 0, true),
      element("bankScreenTitle", 1),
      element("bankScreenMoney20", 2),
      element("bankScreenMoney100", 2),
      element("bankScreenIndustrial10", 2),
      element("bankScreenIndustrial50", 2),
      element("bankScreenAssetCounter", 3),
      element("bankScreenMedalCounter", 3),
      element("bankScreenMedalAdd", 4),
      element("bankScreenTip", 3),
      element("bankScreenBack", 4)
    ]
  },
  floatingOverlay: {
    id: "floatingOverlay",
    labelKey: "main-hud.floating-overlay.layout-title",
    descriptionKey: "main-hud.floating-overlay.layout-description",
    mapBackdrop: true,
    elements: [
      element("floatingOverlayAutoPlayStatusBar", 2, false, {
        visibilityEditable: false
      })
    ]
  }
} as const satisfies Readonly<Record<InterfaceScreenId, InterfaceScreenSpec>>);

export const INTERFACE_SCREEN_IDS = Object.freeze(
  Object.keys(INTERFACE_SCREEN_SPECS) as InterfaceScreenId[]
);
