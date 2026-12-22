import type { Component, DeepReadonly, Ref } from "vue";
import type {
  LocalizableMessage,
  LocaleMessageBundleContribution,
  TranslationParams
} from "../i18n/contracts";
import type {
  AreaType,
  CanonicalScenarioArea,
  CanonicalScenario,
  ScenarioAreaObjectState,
  ScenarioMode
} from "../types/contracts";
import type { ViewportOverlayMarker } from "../rendering/viewport-overlays";

export const SCENARIO_EDITOR_API_VERSION = 1 as const;

export type ScenarioEditorSectionId = string;
export type ScenarioEditorSectionLoader = () => Promise<Component>;

export interface ScenarioEditorValidationIssue extends LocalizableMessage {
  code: string;
  path: string;
}

export interface ScenarioEditorContext {
  readonly scenario?: DeepReadonly<Ref<CanonicalScenario | undefined>>;
  readonly terrain?: DeepReadonly<Ref<"land" | "sea" | undefined>>;
  readonly moduleId?: string;
  readonly unitCapacity?: DeepReadonly<Ref<number>>;
  readonly mode: DeepReadonly<Ref<ScenarioMode>>;
  readonly area: DeepReadonly<Ref<CanonicalScenarioArea>>;
  readonly state: DeepReadonly<Ref<ScenarioAreaObjectState>>;
  readonly areaType: DeepReadonly<Ref<AreaType>>;
  readonly areaTypeDisabled: DeepReadonly<Ref<boolean>>;
  readonly disabled: DeepReadonly<Ref<boolean>>;
  updateState(next: ScenarioAreaObjectState): void;
  updateAreaType(next: AreaType): void;
  translate(key: string, params?: TranslationParams, fallback?: string): string;
  localizeMessage(message: LocalizableMessage): string;
}

export interface ScenarioEditorContribution {
  apiVersion: typeof SCENARIO_EDITOR_API_VERSION;
  id: ScenarioEditorSectionId;
  mode: ScenarioMode;
  label: string;
  labelKey?: string;
  description: string;
  descriptionKey?: string;
  order: number;
  component: ScenarioEditorSectionLoader;
  validate?: (
    state: ScenarioAreaObjectState,
    area: CanonicalScenarioArea,
    runtimeProfile?: string | null
  ) => readonly ScenarioEditorValidationIssue[];
  viewportMarkers?: (scenario: CanonicalScenario) => readonly ViewportOverlayMarker[];
  localeMessages?: readonly LocaleMessageBundleContribution[];
  capability?: string;
}

export interface ScenarioEditorRegistration {
  readonly id: ScenarioEditorSectionId;
  readonly mode: ScenarioMode;
  dispose(): boolean;
}

export interface ScenarioEditorRegistryView {
  readonly revision: DeepReadonly<Ref<number>>;
  get(mode: ScenarioMode, id: ScenarioEditorSectionId): ScenarioEditorContribution | undefined;
  list(mode: ScenarioMode): readonly ScenarioEditorContribution[];
}
