import type { DeepReadonly, Ref } from "vue";
import type { LocaleMessageBundleContribution } from "../i18n";
import type { CanonicalScenarioCountry } from "../types/contracts";

export const COUNTRY_FIELD_API_VERSION = 1 as const;

export type CountryFieldKey = keyof CanonicalScenarioCountry;
export type CountryFieldGroup = "identity" | "command" | "economy" | "diplomacy" | "appearance";
export type CountryFieldEditorKind = "text" | "number" | "select";

export interface CountryFieldOption {
  value: string;
  label: string;
  labelKey?: string;
}

export interface CountryFieldContribution {
  apiVersion: typeof COUNTRY_FIELD_API_VERSION;
  id: string;
  field: CountryFieldKey;
  label: string;
  labelKey?: string;
  description: string;
  descriptionKey?: string;
  group: CountryFieldGroup;
  order: number;
  editor: CountryFieldEditorKind;
  readOnly?: boolean;
  required?: boolean;
  maxBytes?: number;
  min?: number;
  max?: number;
  step?: number;
  options?: readonly CountryFieldOption[];
  searchable?: boolean;
  sortable?: boolean;
  normalize?: (value: string, country: CanonicalScenarioCountry) => string;
  localeMessages?: readonly LocaleMessageBundleContribution[];
}

export interface CountryFieldRegistration {
  readonly id: string;
  dispose(): boolean;
}

export interface CountryFieldRegistryView {
  readonly revision: DeepReadonly<Ref<number>>;
  get(id: string): CountryFieldContribution | undefined;
  list(): readonly CountryFieldContribution[];
  listGroup(group: CountryFieldGroup): readonly CountryFieldContribution[];
}
