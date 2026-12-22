import type { EditorModuleContribution } from "../contracts";
import { armiesModule } from "./armies";
import { assetLibraryModule } from "./asset-library";
import { autoSaveModule } from "./autosave";
import { campaignModule } from "./campaign";
import { cardsModule } from "./cards";
import { cardUiModule } from "./card-ui";
import { conquestModule } from "./conquest";
import { countriesModule } from "./countries";
import { diplomacyModule } from "./diplomacy";
import { eventsModule } from "./events";
import { generalPortraitsModule } from "./general-portraits";
import { interfaceModule } from "./interface";
import { mapModule } from "./map";
import { mainHudModule } from "./main-hud";
import { medalsModule } from "./medals";
import { performanceModule } from "./performance";
import { resourceDashboardModule } from "./resource-dashboard";
import { settingsModule } from "./settings";
import { simulationModule } from "./simulation";
import { coreShellModule } from "./shell";
import { stringTablesModule } from "./string-tables";

export const coreWorkspaceModules = [
  mapModule,
  campaignModule,
  conquestModule,
  eventsModule,
  countriesModule,
  diplomacyModule,
  resourceDashboardModule,
  armiesModule,
  cardsModule,
  medalsModule,
  assetLibraryModule,
  generalPortraitsModule,
  cardUiModule,
  mainHudModule,
  interfaceModule,
  simulationModule,
  settingsModule
] as const satisfies readonly EditorModuleContribution[];

export type CoreModuleId = (typeof coreWorkspaceModules)[number]["id"];

export const CORE_MODULE_IDS = Object.freeze(
  coreWorkspaceModules.map((module) => module.id)
) as readonly CoreModuleId[];

export const coreModules: readonly EditorModuleContribution[] = Object.freeze([
  coreShellModule,
  autoSaveModule,
  performanceModule,
  stringTablesModule,
  ...coreWorkspaceModules
]);

export {
  armiesModule,
  assetLibraryModule,
  autoSaveModule,
  campaignModule,
  cardsModule,
  cardUiModule,
  conquestModule,
  countriesModule,
  coreShellModule,
  diplomacyModule,
  eventsModule,
  generalPortraitsModule,
  interfaceModule,
  mapModule,
  mainHudModule,
  medalsModule,
  performanceModule,
  resourceDashboardModule,
  settingsModule,
  simulationModule,
  stringTablesModule
};
