import type { EditorModuleNavigationTarget } from "../commands/contracts";

export const INTERFACE_VIEW_NAVIGATION_KIND = "interface-view";
export const INTERFACE_MAIN_MENU_VIEW_ID = "interface.main-menu-preview";
export const CARD_UI_INTERFACE_VIEW_ID = "card-ui.workspace";
export const MAIN_HUD_INTERFACE_VIEW_ID = "main-hud.workspace";
export const ROUND_START_UI_INTERFACE_VIEW_ID = "main-hud.round-popup";
export const PAUSE_POPUP_INTERFACE_VIEW_ID = "main-hud.pause-popup";
export const SAVE_SCREEN_INTERFACE_VIEW_ID = "main-hud.save-screen";
export const COMMANDER_SCREEN_INTERFACE_VIEW_ID = "main-hud.commander-screen";
export const OPTIONS_SCREEN_INTERFACE_VIEW_ID = "main-hud.options-screen";
export const COUNTRY_SELECT_INTERFACE_VIEW_ID = "main-hud.country-select";
export const VICTORY_RESULT_INTERFACE_VIEW_ID = "main-hud.victory-result";
export const LOADING_SCREEN_INTERFACE_VIEW_ID = "main-hud.loading-screen";
export const BANK_SCREEN_INTERFACE_VIEW_ID = "main-hud.bank-screen";
export const FLOATING_OVERLAY_INTERFACE_VIEW_ID = "main-hud.floating-overlay";
export const CAMPAIGN_VICTORY_CONDITIONS_INTERFACE_VIEW_ID = "interface.campaign-victory-conditions";
export const APP_INFORMATION_INTERFACE_VIEW_ID = "interface.app-information";

const LEGACY_APP_INFORMATION_VIEW_IDS = new Set([
  "interface.app-icons",
  "interface.app-names",
  "interface.app-build-identity"
]);

export function createInterfaceViewNavigationTarget(
  viewId: string
): EditorModuleNavigationTarget {
  return {
    kind: INTERFACE_VIEW_NAVIGATION_KIND,
    params: { viewId }
  };
}

export function interfaceViewIdFromNavigationTarget(
  target: EditorModuleNavigationTarget
): string | null {
  if (target.kind !== INTERFACE_VIEW_NAVIGATION_KIND) return null;
  const viewId = target.params.viewId;
  if (typeof viewId !== "string") return null;
  return LEGACY_APP_INFORMATION_VIEW_IDS.has(viewId)
    ? APP_INFORMATION_INTERFACE_VIEW_ID
    : viewId;
}
