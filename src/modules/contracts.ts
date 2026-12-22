import type { Component } from "vue";
import type { ArmyFieldContribution } from "../army-fields/contracts";
import type { ArtifactImporterContribution } from "../artifact-importers/contracts";
import type { CardFieldContribution } from "../card-fields/contracts";
import type { CampaignWorkspaceViewContribution } from "../campaign-views/contracts";
import type { EditorCommandContribution, EditorCommandRuntime } from "../commands/contracts";
import type { CountryFieldContribution } from "../country-fields/contracts";
import type { EventAssetSlotContribution } from "../event-assets/contracts";
import type { EventInspectorSectionContribution } from "../event-inspectors/contracts";
import type { EventWorkspaceViewContribution } from "../event-workspace-views/contracts";
import type { EventNodeContribution } from "../event-nodes/contracts";
import type { EventPopupRegionContribution } from "../event-popup/contracts";
import type { LocaleMessageBundleContribution } from "../i18n/contracts";
import type { InterfacePanelContribution } from "../interface-panels/contracts";
import type { ManagedResourceExporterContribution } from "../managed-resource-exporters/contracts";
import type { MapContextActionContribution } from "../map-context-actions/contracts";
import type { MapToolContribution } from "../map-tools/contracts";
import type { ScenarioEditorContribution } from "../scenario-editors/contracts";
import type { ScenarioRuleContribution } from "../scenario-rules/contracts";
import type { ScenarioWorkspaceActionContribution } from "../scenario-workspace-actions/contracts";
import type { GlobalSearchProviderContribution } from "../search-providers/contracts";
import type { ShellContribution } from "../shell-contributions/contracts";

export const EDITOR_MODULE_API_VERSION = 1 as const;
export const EDITOR_EXTENSION_PACKAGE_API_VERSION = 1 as const;

export type ModuleId = string;
export type ExtensionPackageId = string;
export type ModuleSurfaceLoader = () => Promise<Component>;
export type EditorModuleDisposer = () => void;
export type EditorModuleBeforePublish = () => void;

export interface EditorModuleBackgroundTaskDescriptor {
  readonly id: string;
  readonly label: string;
  readonly labelKey?: string;
}

export interface EditorModuleBackgroundTaskSnapshot
  extends EditorModuleBackgroundTaskDescriptor {
  readonly sequence: number;
  readonly moduleId: ModuleId;
  readonly ownerId: string;
  readonly packageId?: ExtensionPackageId;
  readonly startedAt: number;
}

export interface EditorModuleBackgroundTaskDrain {
  readonly tasks: readonly EditorModuleBackgroundTaskSnapshot[];
  resume(): void;
}

export interface EditorModuleLifecycleContext {
  readonly moduleId: ModuleId;
  readonly ownerId: string;
  readonly packageId?: ExtensionPackageId;
  readonly packageVersion?: string;
  readonly signal: AbortSignal;
  onDispose(disposer: EditorModuleDisposer): void;
  runTask<T>(
    descriptor: EditorModuleBackgroundTaskDescriptor,
    runner: (signal: AbortSignal) => PromiseLike<T>
  ): Promise<T>;
}

export interface EditorModuleLifecycleContribution {
  activate(context: EditorModuleLifecycleContext): void | EditorModuleDisposer;
}

export interface EditorModuleLifecycleIssue {
  readonly id: number;
  readonly moduleId: ModuleId;
  readonly ownerId: string;
  readonly packageId?: ExtensionPackageId;
  readonly phase: "deactivate";
  readonly reason: "replace" | "unregister";
  readonly message: string;
}

export type EditorModuleCommandContext = EditorCommandRuntime;
export type EditorModuleCommand = Omit<EditorCommandContribution, "apiVersion">;

export interface EditorModuleContribution {
  apiVersion: typeof EDITOR_MODULE_API_VERSION;
  id: ModuleId;
  label: string;
  labelKey?: string;
  description: string;
  descriptionKey?: string;
  order: number;
  icon: Component;
  navigation?: boolean;
  defaultWorkspace?: boolean;
  workspace?: ModuleSurfaceLoader;
  workspaceProps?: Readonly<Record<string, unknown>>;
  inspector?: ModuleSurfaceLoader;
  commands?: readonly EditorModuleCommand[];
  localeMessages?: readonly LocaleMessageBundleContribution[];
  mapTools?: readonly MapToolContribution[];
  mapContextActions?: readonly MapContextActionContribution[];
  scenarioEditors?: readonly ScenarioEditorContribution[];
  scenarioRules?: readonly ScenarioRuleContribution[];
  scenarioWorkspaceActions?: readonly ScenarioWorkspaceActionContribution[];
  eventNodes?: readonly EventNodeContribution[];
  eventAssetSlots?: readonly EventAssetSlotContribution[];
  eventPopupRegions?: readonly EventPopupRegionContribution[];
  eventInspectorSections?: readonly EventInspectorSectionContribution[];
  eventWorkspaceViews?: readonly EventWorkspaceViewContribution[];
  countryFields?: readonly CountryFieldContribution[];
  armyFields?: readonly ArmyFieldContribution[];
  cardFields?: readonly CardFieldContribution[];
  campaignViews?: readonly CampaignWorkspaceViewContribution[];
  shellContributions?: readonly ShellContribution[];
  managedResourceExporters?: readonly ManagedResourceExporterContribution[];
  artifactImporters?: readonly ArtifactImporterContribution[];
  interfacePanels?: readonly InterfacePanelContribution[];
  searchProviders?: readonly GlobalSearchProviderContribution[];
  lifecycle?: EditorModuleLifecycleContribution;
  capabilities?: readonly string[];
  requires?: readonly string[];
}

export interface RegisteredModuleCommand extends EditorModuleCommand {
  moduleId: ModuleId;
}

export interface ModuleRegistration {
  readonly id: ModuleId;
  dispose(): boolean;
}

export interface EditorExtensionPackage {
  apiVersion: typeof EDITOR_EXTENSION_PACKAGE_API_VERSION;
  id: ExtensionPackageId;
  version: string;
  label: string;
  description: string;
  modules: readonly EditorModuleContribution[];
}

export interface ExtensionPackageRegistration {
  readonly id: ExtensionPackageId;
  dispose(): boolean;
}
