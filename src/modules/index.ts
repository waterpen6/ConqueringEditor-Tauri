import { coreModules } from "./core-modules";
import { EditorModuleRegistry } from "./registry";
import { artifactImporterRegistry } from "../artifact-importers";
import { editorCommandRegistry } from "../commands";
import { armyFieldRegistry } from "../army-fields";
import { cardFieldRegistry } from "../card-fields";
import { campaignWorkspaceViewRegistry } from "../campaign-views";
import { countryFieldRegistry } from "../country-fields";
import { eventAssetSlotRegistry } from "../event-assets";
import { eventInspectorSectionRegistry } from "../event-inspectors";
import { eventWorkspaceViewRegistry } from "../event-workspace-views";
import { eventNodeRegistry } from "../event-nodes";
import { eventPopupRegionRegistry } from "../event-popup";
import { localeRegistry } from "../i18n";
import { interfacePanelRegistry } from "../interface-panels";
import { managedResourceExporterRegistry } from "../managed-resource-exporters";
import { mapContextActionRegistry } from "../map-context-actions";
import { mapToolRegistry } from "../map-tools";
import { scenarioEditorRegistry } from "../scenario-editors";
import { scenarioRuleRegistry } from "../scenario-rules";
import { scenarioWorkspaceActionRegistry } from "../scenario-workspace-actions";
import { shellContributionRegistry } from "../shell-contributions";
import { globalSearchProviderRegistry } from "../search-providers";

export const editorModuleRegistry = new EditorModuleRegistry(
  coreModules,
  editorCommandRegistry,
  localeRegistry,
  mapToolRegistry,
  scenarioEditorRegistry,
  eventNodeRegistry,
  eventAssetSlotRegistry,
  eventPopupRegionRegistry,
  countryFieldRegistry,
  shellContributionRegistry,
  managedResourceExporterRegistry,
  armyFieldRegistry,
  cardFieldRegistry,
  interfacePanelRegistry,
  scenarioRuleRegistry,
  artifactImporterRegistry,
  globalSearchProviderRegistry,
  eventInspectorSectionRegistry,
  eventWorkspaceViewRegistry,
  mapContextActionRegistry,
  scenarioWorkspaceActionRegistry,
  campaignWorkspaceViewRegistry
);

export * from "./contracts";
export * from "./core-modules";
export * from "./registry";
