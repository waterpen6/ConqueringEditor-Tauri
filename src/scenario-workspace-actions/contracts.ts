import type { Component, DeepReadonly, Ref } from "vue";
import type { LocaleMessageBundleContribution } from "../i18n/contracts";
import type { ScenarioMode } from "../types/contracts";

export const SCENARIO_WORKSPACE_ACTION_API_VERSION = 1 as const;

export type ScenarioWorkspaceActionId = string;
export type ScenarioWorkspaceActionLoader = () => Promise<Component>;

export interface ScenarioWorkspaceActionContribution {
  apiVersion: typeof SCENARIO_WORKSPACE_ACTION_API_VERSION;
  id: ScenarioWorkspaceActionId;
  mode: ScenarioMode;
  label: string;
  labelKey?: string;
  description: string;
  descriptionKey?: string;
  order: number;
  component: ScenarioWorkspaceActionLoader;
  localeMessages?: readonly LocaleMessageBundleContribution[];
}

export interface ScenarioWorkspaceActionRegistration {
  readonly id: ScenarioWorkspaceActionId;
  readonly mode: ScenarioMode;
  dispose(): boolean;
}

export interface ScenarioWorkspaceActionRegistryView {
  readonly revision: DeepReadonly<Ref<number>>;
  get(
    mode: ScenarioMode,
    id: ScenarioWorkspaceActionId
  ): ScenarioWorkspaceActionContribution | undefined;
  list(mode: ScenarioMode): readonly ScenarioWorkspaceActionContribution[];
}
