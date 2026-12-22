import type * as Contracts from "../../types/contracts";
import type { WorkspaceCore } from "./core";
import type { WorkspaceDisplayState } from "./display-projection";

export interface ResourceDisplayState {
  mapDisplay: WorkspaceCore["mapDisplay"]["value"];
  mainMenuTitleAtlases: WorkspaceCore["mainMenuTitleAtlases"]["value"];
  battlePresentation: WorkspaceCore["battlePresentation"]["value"];
  conquestList: WorkspaceCore["conquestList"]["value"];
  appNames: WorkspaceCore["appNames"]["value"];
  appBuildIdentity: WorkspaceCore["appBuildIdentity"]["value"];
  medalRules: WorkspaceCore["medalRules"]["value"];
  stringTables: WorkspaceCore["stringTables"]["value"];
  campaignCardAtlases: WorkspaceCore["campaignCardAtlases"]["value"];
}

export function projectResourceEdit(state: WorkspaceDisplayState, kind: string | undefined, args: readonly unknown[]): WorkspaceDisplayState {
  if (kind === "setCampaignCardComposition" && state.campaignCardAtlases) {
    const [series, title, timeText, textMode] = args as [Contracts.CampaignCardSeries, string, string, Contracts.CampaignCardTextMode];
    return { ...state, campaignCardAtlases: { ...state.campaignCardAtlases,
      cards: state.campaignCardAtlases.cards.map(card => card.series === series ? { ...card, title, timeText, textMode } : card) } };
  }
  if (kind === "setMainMenuLayout" && state.mainMenuTitleAtlases) {
    return { ...state, mainMenuTitleAtlases: { ...state.mainMenuTitleAtlases,
      layout: args[0] as Contracts.CanonicalMainMenuLayout, layoutInitialized: true } };
  }
  if (kind === "replaceMapDisplay") {
    const [globalScalePercent, scenarioOverrides, fogOverrides] = args as [number, Contracts.CanonicalMapDisplayOverride[], Contracts.CanonicalFogOfWarOverride[] | undefined];
    return { ...state, mapDisplay: { ...state.mapDisplay, initialized: true, globalScalePercent,
      scenarioOverrides, fogOverrides: fogOverrides ?? state.mapDisplay?.fogOverrides ?? [] } };
  }
  if (kind === "replaceBattlePresentation" && state.battlePresentation) {
    const battle = args[0] as Contracts.CanonicalBattlePresentation;
    return { ...state, battlePresentation: { ...state.battlePresentation, battles: state.battlePresentation.battles
      .map(current => current.series === battle.series && current.level === battle.level ? battle : current) } };
  }
  if (kind === "replaceBattleGlobalRules" && state.battlePresentation) {
    return { ...state, battlePresentation: { ...state.battlePresentation, globalRules: args[0] as Contracts.CanonicalBattleGlobalRules } };
  }
  if (kind === "replaceConquestGlobalRules" && state.conquestList) {
    return { ...state, conquestList: { ...state.conquestList, globalRules: args[0] as Contracts.CanonicalScenarioGlobalRules } };
  }
  if ((kind === "replaceConquestDisplayOrder" || kind === "replaceConquestCountrySelectStyle") && state.conquestList) {
    const [displayIndex, value] = args as [number, number | Contracts.CanonicalConquestCountrySelectStyle];
    return { ...state, conquestList: { ...state.conquestList, entries: state.conquestList.entries.map(entry =>
      entry.displayIndex !== displayIndex ? entry : { ...entry, ...(kind === "replaceConquestDisplayOrder"
        ? { displayOrder: String(value) } : { countrySelectStyle: value as Contracts.CanonicalConquestCountrySelectStyle }) }) } };
  }
  if (kind === "replaceAppNames" && state.appNames) {
    const value = (args[0] as string).trim();
    return { ...state, appNames: { ...state.appNames, localizations: state.appNames.localizations.map(entry => ({ ...entry, value })) } };
  }
  if (kind === "replaceAppBuildIdentity" && state.appBuildIdentity) {
    const [packageName, versionCode, versionName] = args as [string, number, string];
    return { ...state, appBuildIdentity: { ...state.appBuildIdentity, packageName, versionCode, versionName } };
  }
  if (kind === "replaceMedalRules" && state.medalRules) {
    return { ...state, medalRules: { ...state.medalRules, rules: args[0] as Contracts.CanonicalMedalRules } };
  }
  if (kind === "patchStringTableValues" && state.stringTables) {
    const updates = args[0] as Contracts.StringTableValuePatch[];
    return { ...state, stringTables: { ...state.stringTables, documents: state.stringTables.documents.map(document => {
      const patches = updates.filter(update => update.locale === document.locale && update.device === document.device);
      if (!patches.length) return document;
      const entries = document.entries.map(entry => ({ ...entry }));
      for (const patch of patches) {
        const entry = entries.find(entry => entry.key === patch.key);
        if (entry) entry.value = patch.value;
        else entries.push({ key: patch.key, value: patch.value });
      }
      return { ...document, entries };
    }) } };
  }
  return state;
}
