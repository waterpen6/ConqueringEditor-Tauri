import type { Component, DeepReadonly, Ref } from "vue";
import type { LocalizableMessage, LocaleMessageBundleContribution, TranslationParams } from "../i18n";
import type {
  CanonicalScenario,
  CanonicalScenarioMaintenanceRules,
  CanonicalScenarioTaxRules,
  ScenarioMode,
  ScenarioRuntimeIdentityReport,
  ScenarioWorldWrapEligibility
} from "../types/contracts";
import type { ViewportArea } from "../services/viewport-patch";

export const SCENARIO_RULE_API_VERSION = 1 as const;

export type ScenarioRuleId = string;
export type ScenarioRuleLoader = () => Promise<Component>;

export interface ScenarioRuleContext {
  readonly hostModuleId: string;
  readonly importId: DeepReadonly<Ref<string>>;
  readonly mode: DeepReadonly<Ref<ScenarioMode>>;
  readonly scenario: DeepReadonly<Ref<CanonicalScenario>>;
  readonly eligibility: DeepReadonly<Ref<ScenarioWorldWrapEligibility | null>>;
  readonly selectedMapArea: DeepReadonly<Ref<ViewportArea | null>>;
  readonly runtimeIdentity: DeepReadonly<Ref<ScenarioRuntimeIdentityReport | null>>;
  readonly disabled: DeepReadonly<Ref<boolean>>;
  readonly busy: DeepReadonly<Ref<boolean>>;
  readonly error: DeepReadonly<Ref<LocalizableMessage | null>>;
  readonly commandBusy: DeepReadonly<Ref<boolean>>;
  readonly busyAction: DeepReadonly<Ref<string | null>>;
  isCapabilitySupported(capability: string): boolean;
  errorFor(ruleId: ScenarioRuleId): LocalizableMessage | null;
  setWorldWrap(enabled: boolean): Promise<boolean>;
  setMaintenance(maintenance: CanonicalScenarioMaintenanceRules): Promise<boolean>;
  setTaxRules(taxRules: CanonicalScenarioTaxRules): Promise<boolean>;
  translate(key: string, params?: TranslationParams, fallback?: string): string;
  localizeMessage(message: LocalizableMessage): string;
}

export interface ScenarioRuleContribution {
  apiVersion: typeof SCENARIO_RULE_API_VERSION;
  id: ScenarioRuleId;
  mode: ScenarioMode;
  label: string;
  labelKey?: string;
  description: string;
  descriptionKey?: string;
  order: number;
  component: ScenarioRuleLoader;
  localeMessages?: readonly LocaleMessageBundleContribution[];
  capability?: string;
}

export interface ScenarioRuleRegistration {
  readonly id: ScenarioRuleId;
  readonly mode: ScenarioMode;
  dispose(): boolean;
}

export interface ScenarioRuleRegistryView {
  readonly revision: DeepReadonly<Ref<number>>;
  get(mode: ScenarioMode, id: ScenarioRuleId): ScenarioRuleContribution | undefined;
  list(mode: ScenarioMode): readonly ScenarioRuleContribution[];
}
