import {
  computed,
  onScopeDispose,
  ref,
  shallowRef,
  watch,
  type ComputedRef,
  type Ref
} from "vue";
import type { RasterBrushSize } from "../features/map-raster/model";
import type { ViewportArea } from "../services/viewport-patch";
import type {
  ActiveMapTool,
  MapCanvasInteractionMode,
  MapToolContext,
  MapToolId,
  MapToolOptionValue
} from "./contracts";
import type { MapToolRegistry } from "./registry";
import { registerMapToolShortcutHost } from "./shortcuts";

const TOOL_OPTION_ID_PATTERN = /^[a-z][A-Za-z0-9-]{0,63}$/;
const MAX_TOOL_OPTION_STRING_LENGTH = 4_000;

export interface MapToolHost {
  readonly tools: Readonly<Ref<readonly ActiveMapTool[]>>;
  readonly activeTool: ComputedRef<ActiveMapTool | null>;
  readonly activeToolId: Readonly<Ref<MapToolId>>;
  readonly interactionMode: ComputedRef<MapCanvasInteractionMode>;
  readonly interactionDisabled: ComputedRef<boolean>;
  readonly brushSize: ComputedRef<RasterBrushSize>;
  readonly areaBrushRadius: ComputedRef<number>;
  activate(id: MapToolId): boolean;
  restart(id: MapToolId): boolean;
  readOption(id: MapToolId, optionId: string): MapToolOptionValue | undefined;
  configure(id: MapToolId, optionId: string, value: MapToolOptionValue): boolean;
  reset(): void;
  onAreaActivate(area: ViewportArea | null): Promise<void>;
  onRasterStroke(indices: number[]): Promise<void>;
  onAreaStroke(areaIds: number[]): Promise<void>;
  adjustAreaBrushRadius(direction: -1 | 1): boolean;
}

export function useMapToolHost(
  registry: MapToolRegistry,
  context: MapToolContext,
  fallbackToolId: MapToolId = "select"
): MapToolHost {
  const tools = shallowRef<readonly ActiveMapTool[]>([]);
  const activeToolId = ref<MapToolId>(fallbackToolId);
  const activeTool = computed(
    () => tools.value.find((entry) => entry.contribution.id === activeToolId.value) ?? null
  );
  const interactionMode = computed(
    () => activeTool.value?.controller.interactionMode.value ?? "navigate"
  );
  const interactionDisabled = computed(
    () => activeTool.value?.controller.interactionDisabled.value ?? true
  );
  const brushSize = computed(() => activeTool.value?.controller.brushSize.value ?? 1);
  const areaBrushRadius = computed(
    () => activeTool.value?.controller.areaBrushRadius?.value ?? 0
  );

  function synchronize(): void {
    const previous = new Map(
      tools.value.map((entry) => [entry.contribution.id, entry] as const)
    );
    let activeReplaced = false;
    const next = registry
      .list()
      .filter((contribution) =>
        (contribution.surfaceKinds ?? ["map"]).includes(context.surface.kind)
        && (
          context.surface.kind !== "scenario"
          || !contribution.scenarioModes
          || contribution.scenarioModes.includes(context.surface.mode)
        )
        && !(
          context.surface.kind === "scenario"
          && context.surface.hostModuleId === "map"
          && contribution.id === `income-brush-${context.surface.mode}`
        )
      )
      .map((contribution) => {
        const existing = previous.get(contribution.id);
        previous.delete(contribution.id);
        if (existing?.contribution === contribution) return existing;
        if (existing) {
          existing.controller.dispose();
          if (contribution.id === activeToolId.value) activeReplaced = true;
        }
        return {
          contribution,
          controller: contribution.createController(context)
        };
      });
    previous.forEach((entry) => entry.controller.dispose());
    const activeRemoved = !next.some(
      (entry) => entry.contribution.id === activeToolId.value
    );
    tools.value = next;
    if (activeRemoved || activeReplaced) activateFallback();
  }

  function activate(id: MapToolId): boolean {
    const next = tools.value.find((entry) => entry.contribution.id === id);
    if (!next) return false;
    if (id === activeToolId.value) return !next.controller.disabled.value;
    if (next.controller.disabled.value || !next.controller.activate()) return false;
    activeTool.value?.controller.deactivate();
    activeToolId.value = id;
    return true;
  }

  function activateFallback(): void {
    const fallback = tools.value.find((entry) => entry.contribution.id === fallbackToolId);
    if (!fallback) {
      activeToolId.value = "";
      return;
    }
    if (activeTool.value && activeTool.value !== fallback) {
      activeTool.value.controller.deactivate();
    }
    activeToolId.value = fallbackToolId;
    fallback.controller.activate();
  }

  function restart(id: MapToolId): boolean {
    if (id !== activeToolId.value) return activate(id);
    const current = activeTool.value;
    if (!current || current.controller.disabled.value) return false;
    current.controller.deactivate();
    if (current.controller.activate()) return true;
    activateFallback();
    return false;
  }

  function readOption(id: MapToolId, optionId: string): MapToolOptionValue | undefined {
    if (!TOOL_OPTION_ID_PATTERN.test(optionId)) return undefined;
    const target = tools.value.find((entry) => entry.contribution.id === id);
    const value = target?.controller.readOption?.(optionId);
    return isValidOptionValue(value) ? value : undefined;
  }

  function configure(
    id: MapToolId,
    optionId: string,
    value: MapToolOptionValue
  ): boolean {
    if (!TOOL_OPTION_ID_PATTERN.test(optionId) || !isValidOptionValue(value)) return false;
    const target = tools.value.find((entry) => entry.contribution.id === id);
    return target?.controller.configure?.(optionId, value) ?? false;
  }

  function reset(): void {
    if (activeToolId.value === fallbackToolId) {
      activeTool.value?.controller.deactivate();
      activeTool.value?.controller.activate();
      return;
    }
    activate(fallbackToolId);
  }

  async function onAreaActivate(area: ViewportArea | null): Promise<void> {
    await activeTool.value?.controller.onAreaActivate(area);
  }

  async function onRasterStroke(indices: number[]): Promise<void> {
    await activeTool.value?.controller.onRasterStroke(indices);
  }

  async function onAreaStroke(areaIds: number[]): Promise<void> {
    await activeTool.value?.controller.onAreaStroke?.(areaIds);
  }

  function adjustAreaBrushRadius(direction: -1 | 1): boolean {
    return activeTool.value?.controller.adjustAreaBrushRadius?.(direction) ?? false;
  }

  const shortcutHostRegistration = registerMapToolShortcutHost({
    canActivate(id) {
      const target = tools.value.find((entry) => entry.contribution.id === id);
      return Boolean(
        target
        && target.controller.available.value
        && !target.controller.disabled.value
      );
    },
    activate
  });

  watch(registry.revision, synchronize, { immediate: true });
  watch(
    () => activeTool.value?.controller.available.value,
    (available) => {
      if (available === false && activeToolId.value !== fallbackToolId) activateFallback();
    }
  );
  onScopeDispose(() => {
    shortcutHostRegistration.dispose();
    tools.value.forEach((entry) => entry.controller.dispose());
    tools.value = [];
  });

  return {
    tools,
    activeTool,
    activeToolId,
    interactionMode,
    interactionDisabled,
    brushSize,
    areaBrushRadius,
    activate,
    restart,
    readOption,
    configure,
    reset,
    onAreaActivate,
    onRasterStroke,
    onAreaStroke,
    adjustAreaBrushRadius
  };
}

function isValidOptionValue(value: unknown): value is MapToolOptionValue {
  return typeof value === "boolean"
    || (typeof value === "number" && Number.isFinite(value))
    || (typeof value === "string" && value.length <= MAX_TOOL_OPTION_STRING_LENGTH);
}
