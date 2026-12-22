import type { Component } from "vue";
import type {
  LocaleMessageBundleContribution,
  TranslationParams
} from "../i18n/contracts";
import type {
  MapToolId,
  MapToolOptionValue,
  WorkspaceStore
} from "../map-tools/contracts";
import type { ViewportArea, ViewportPoint } from "../services/viewport-patch";
import type { ScenarioArmyPreset } from "../features/scenario-army-presets";
import type { ScenarioMode } from "../types/contracts";

export const MAP_CONTEXT_ACTION_API_VERSION = 1 as const;

export type MapContextActionId = string;
export type MapContextActionChoiceId = string;
export type MapContextActionGroup = string;
export type MapContextActionFocusTarget = "canvas" | "area-details";
export type MapContextTranslate = (
  key: string,
  params?: TranslationParams,
  fallback?: string
) => string;

export interface MapContextToolState {
  readonly active: boolean;
  readonly disabled: boolean;
  readonly disabledReason: string;
}

export interface MapContextMenuRequest {
  readonly x: number;
  readonly y: number;
  readonly point: ViewportPoint;
  readonly area: ViewportArea | null;
  readonly detail?: string;
}

export type MapContextSurface =
  | {
      readonly kind: "map";
      readonly importId: string;
      readonly mapId: number;
    }
  | {
      readonly kind: "scenario";
      readonly importId: string;
      readonly scenarioId: string;
      readonly mode: ScenarioMode;
      readonly mapId: number;
      readonly hostModuleId?: string;
    };

export interface MapContextActionChoice {
  readonly id: MapContextActionChoiceId;
  readonly label: string;
  readonly description?: string;
  readonly selected?: boolean;
  readonly selectionMode?: "radio" | "checkbox";
  readonly disabled?: boolean;
  readonly disabledReason?: string;
  readonly visual?:
    | {
        readonly kind: "country";
        readonly countryId: string;
        readonly alliance?: string;
      }
    | {
        readonly kind: "army";
        readonly countryId: string;
        readonly armyType: string;
      }
    | {
        readonly kind: "alliance";
        readonly alliance: string;
      }
    | {
        readonly kind: "alliance-create";
      };
}

export interface MapContextArmyPlacementSelection {
  readonly countryId: string;
  readonly preset: ScenarioArmyPreset;
  readonly brush?: boolean;
}

export interface MapContextArmyMoveSelection {
  readonly sourceAreaId: number;
  readonly sourceArmyInstanceId: string;
  readonly countryId: string;
  readonly armyType: string;
}

export type MapContextArmyEffect = "attack" | "defense" | "transport" | "rank";
export type MapContextArmyEffectOperation = "add" | "remove";

export interface MapContextActionContext {
  readonly workspace: WorkspaceStore;
  readonly surface: MapContextSurface;
  readonly area: ViewportArea | null;
  readonly point: ViewportPoint;
  readonly activeToolId: MapToolId;
  readonly signal: AbortSignal;
  readonly translate: MapContextTranslate;
  getToolState(id: MapToolId): MapContextToolState | null;
  selectArea(area: ViewportArea | null): void;
  revealAreaDetails?(sectionId?: string): void;
  beginArmyPlacement?(selection: MapContextArmyPlacementSelection): void;
  beginArmyMove?(): void;
  beginArmyEffect?(
    effect: MapContextArmyEffect,
    operation?: MapContextArmyEffectOperation
  ): void;
  beginArmyDelete?(): void;
  beginObjectTuning?(): void;
  readonly activeArmyEffect?: MapContextArmyEffect | null;
  readonly activeArmyEffectOperation?: MapContextArmyEffectOperation;
  configureArmyPreset?(countryId: string, brush?: boolean): void;
  configureAllianceCreation?(countryId: string): void;
  configureCountryAddition?(): void;
  activateTool(id: MapToolId, restart?: boolean): boolean;
  readToolOption?(id: MapToolId, optionId: string): MapToolOptionValue | undefined;
  configureTool?(id: MapToolId, optionId: string, value: MapToolOptionValue): boolean;
  activateArea(area: ViewportArea | null): Promise<void>;
  fitToView(): void;
  zoomIn(): void;
  zoomOut(): void;
}

export interface MapContextActionContribution {
  apiVersion: typeof MAP_CONTEXT_ACTION_API_VERSION;
  id: MapContextActionId;
  label: string;
  labelKey?: string;
  description: string;
  descriptionKey?: string;
  order: number;
  group: MapContextActionGroup;
  icon: Component;
  focusTarget?: MapContextActionFocusTarget;
  localeMessages?: readonly LocaleMessageBundleContribution[];
  visible?(context: MapContextActionContext): boolean;
  disabled?(context: MapContextActionContext): boolean;
  disabledReason?(context: MapContextActionContext): string;
  choices?(context: MapContextActionContext): readonly MapContextActionChoice[];
  execute(
    context: MapContextActionContext,
    choiceId?: MapContextActionChoiceId
  ): void | Promise<void>;
}

export interface MapContextActionRegistration {
  readonly id: MapContextActionId;
  dispose(): boolean;
}

export interface ResolvedMapContextAction {
  readonly contribution: MapContextActionContribution;
  readonly label: string;
  readonly description: string;
  readonly disabled: boolean;
  readonly disabledReason: string;
  readonly choices: readonly MapContextActionChoice[];
}
