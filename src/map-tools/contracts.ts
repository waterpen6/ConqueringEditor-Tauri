import type { Component, DeepReadonly, Ref } from "vue";
import type { RasterBrushSize } from "../features/map-raster/model";
import type {
  LocalizableMessage,
  LocaleMessageBundleContribution,
  TranslationParams
} from "../i18n/contracts";
import type { ViewportArea } from "../services/viewport-patch";
import type { useWorkspaceStore } from "../stores/workspace";
import type { ScenarioMode } from "../types/contracts";

export const MAP_TOOL_API_VERSION = 1 as const;

export type MapToolId = string;
export type MapToolOptionValue = string | number | boolean;
export type MapCanvasInteractionMode =
  | "navigate"
  | "raster"
  | "area-brush"
  | "army-select"
  | "area-target"
  | "overlay-transform";
export type MapToolSurfaceKind = "map" | "scenario";
export type MapToolSurface =
  | { readonly kind: "map" }
  | {
      readonly kind: "scenario";
      readonly mode: ScenarioMode;
      readonly scenarioImportId?: string;
      readonly hostModuleId?: string;
    };
export type WorkspaceStore = ReturnType<typeof useWorkspaceStore>;
export type MapToolTranslate = (
  key: string,
  params?: TranslationParams,
  fallback?: string
) => string;

export interface MapToolContext {
  workspace: WorkspaceStore;
  surface: MapToolSurface;
  translate?: MapToolTranslate;
  localizeMessage?(message: LocalizableMessage): string;
}

export interface MapToolController {
  readonly available: DeepReadonly<Ref<boolean>>;
  readonly disabled: DeepReadonly<Ref<boolean>>;
  readonly disabledReason: DeepReadonly<Ref<string>>;
  readonly interactionMode: DeepReadonly<Ref<MapCanvasInteractionMode>>;
  readonly interactionDisabled: DeepReadonly<Ref<boolean>>;
  readonly brushSize: Ref<RasterBrushSize>;
  readonly areaBrushRadius?: DeepReadonly<Ref<number>>;
  activate(): boolean;
  deactivate(): void;
  onAreaActivate(area: ViewportArea | null): void | Promise<void>;
  onRasterStroke(indices: number[]): void | Promise<void>;
  onAreaStroke?(areaIds: number[]): void | Promise<void>;
  adjustAreaBrushRadius?(direction: -1 | 1): boolean;
  readOption?(optionId: string): MapToolOptionValue | undefined;
  configure?(optionId: string, value: MapToolOptionValue): boolean;
  dispose(): void;
}

export interface MapToolContribution {
  apiVersion: typeof MAP_TOOL_API_VERSION;
  id: MapToolId;
  label: string;
  labelKey?: string;
  description: string;
  descriptionKey?: string;
  order: number;
  icon: Component;
  surfaceKinds?: readonly MapToolSurfaceKind[];
  scenarioModes?: readonly ScenarioMode[];
  capability?: string;
  panel?: Component;
  localeMessages?: readonly LocaleMessageBundleContribution[];
  createController(context: MapToolContext): MapToolController;
}

export interface MapToolRegistration {
  readonly id: MapToolId;
  dispose(): boolean;
}

export interface ActiveMapTool {
  contribution: MapToolContribution;
  controller: MapToolController;
}
