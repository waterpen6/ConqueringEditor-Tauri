import type { Component, DeepReadonly, Ref } from "vue";
import type {
  LocaleMessageBundleContribution,
  TranslationParams
} from "../i18n";
import type {
  CanonicalEventDefinition,
  CanonicalEventTriggerRules,
  CanonicalScenarioCountry
} from "../types/contracts";

export const EVENT_INSPECTOR_SECTION_API_VERSION = 1 as const;

export type EventInspectorSectionId = string;
export type EventInspectorSectionLoader = () => Promise<Component>;

export interface EventInspectorContext {
  readonly event: DeepReadonly<Ref<CanonicalEventDefinition>>;
  readonly disabled: DeepReadonly<Ref<boolean>>;
  readonly busyAction: DeepReadonly<Ref<string | null>>;
  readonly countries: DeepReadonly<Ref<readonly CanonicalScenarioCountry[]>>;
  readonly events: DeepReadonly<Ref<readonly CanonicalEventDefinition[]>>;
  isCapabilitySupported(capability: string): boolean;
  updateDraft(event: CanonicalEventDefinition): void;
  applyTrigger(rules: CanonicalEventTriggerRules): Promise<void>;
  translate(key: string, params?: TranslationParams, fallback?: string): string;
}

export interface EventInspectorSectionContribution {
  apiVersion: typeof EVENT_INSPECTOR_SECTION_API_VERSION;
  id: EventInspectorSectionId;
  label: string;
  labelKey?: string;
  description: string;
  descriptionKey?: string;
  order: number;
  component: EventInspectorSectionLoader;
  localeMessages?: readonly LocaleMessageBundleContribution[];
  capability?: string;
}

export interface EventInspectorSectionRegistration {
  readonly id: EventInspectorSectionId;
  dispose(): boolean;
}

export interface EventInspectorSectionRegistryView {
  readonly revision: DeepReadonly<Ref<number>>;
  get(id: EventInspectorSectionId): EventInspectorSectionContribution | undefined;
  list(): readonly EventInspectorSectionContribution[];
}
