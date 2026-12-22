import type { Component, DeepReadonly, Ref } from "vue";
import type { LocaleMessageBundleContribution, TranslationParams } from "../i18n";
import type { CapabilityEntry, EventAssetSummary, EventScenarioState } from "../types/contracts";

export const EVENT_WORKSPACE_VIEW_API_VERSION = 1 as const;

export type EventWorkspaceViewId = string;
export type EventWorkspaceViewLoader = () => Promise<Component>;

export interface EventWorkspaceViewContext {
  readonly scenario: DeepReadonly<Ref<EventScenarioState>>;
  readonly scenarioLabel: DeepReadonly<Ref<string>>;
  readonly selectedEventIndex: DeepReadonly<Ref<number>>;
  readonly disabled: DeepReadonly<Ref<boolean>>;
  readonly busyAction: DeepReadonly<Ref<string | null>>;
  readonly capabilities: DeepReadonly<Ref<readonly CapabilityEntry[]>>;
  readonly assets: DeepReadonly<Ref<readonly EventAssetSummary[]>>;
  readonly importId: DeepReadonly<Ref<string>>;
  readonly revision: DeepReadonly<Ref<number | undefined>>;
  readonly stateScope: string;
  updateScenario(state: EventScenarioState): void;
  selectEvent(index: number): void;
  openEventEditor(index: number): void;
  activateView(id: EventWorkspaceViewId): void;
  isCapabilitySupported(capability: string): boolean;
  readState<T>(fallback: T, validate: (value: unknown) => value is T): T;
  writeState<T>(state: T): void;
  translate(key: string, params?: TranslationParams, fallback?: string): string;
}

export interface EventWorkspaceViewContribution {
  apiVersion: typeof EVENT_WORKSPACE_VIEW_API_VERSION;
  id: EventWorkspaceViewId;
  label: string;
  labelKey?: string;
  description: string;
  descriptionKey?: string;
  order: number;
  component: EventWorkspaceViewLoader;
  localeMessages?: readonly LocaleMessageBundleContribution[];
  capability?: string;
}

export interface EventWorkspaceViewRegistration {
  readonly id: EventWorkspaceViewId;
  dispose(): boolean;
}

export interface EventWorkspaceViewRegistryView {
  readonly revision: DeepReadonly<Ref<number>>;
  get(id: EventWorkspaceViewId): EventWorkspaceViewContribution | undefined;
  list(): readonly EventWorkspaceViewContribution[];
}
