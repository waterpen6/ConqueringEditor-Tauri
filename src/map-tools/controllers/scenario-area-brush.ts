import { computed, ref, shallowRef, type DeepReadonly, type Ref } from "vue";
import { countryDisplayName } from "../../features/countries/model";
import { scenarioPaintCountries } from "../../features/countries/paint-targets";
import type { LocalizableMessage } from "../../i18n/contracts";
import type { CanonicalScenarioCountry, ScenarioMode } from "../../types/contracts";
import type { MapToolContext, MapToolController } from "../contracts";

export const SCENARIO_AREA_BRUSH_NEUTRAL = "__neutral__";
export const SCENARIO_AREA_BRUSH_CLOSED = "__closed__";
export const SCENARIO_AREA_BRUSH_OPEN = "__opened__";

export function isScenarioAreaBrushSpecialTarget(value: string): boolean {
  return value === SCENARIO_AREA_BRUSH_NEUTRAL || value === SCENARIO_AREA_BRUSH_CLOSED
    || value === SCENARIO_AREA_BRUSH_OPEN;
}

export interface ScenarioAreaBrushToolController extends MapToolController {
  readonly toolId: string;
  readonly mode: ScenarioMode;
  readonly countries: DeepReadonly<Ref<readonly CanonicalScenarioCountry[]>>;
  readonly countryId: Ref<string>;
  readonly radiusPercent: Ref<number>;
  readonly minimumRadiusPercent: number;
  readonly maximumRadiusPercent: number;
  readonly feedback: DeepReadonly<Ref<string>>;
  readonly error: DeepReadonly<Ref<string>>;
  readonly busy: DeepReadonly<Ref<boolean>>;
  setCountry(countryId: string): boolean;
  setRadiusPercent(value: number): boolean;
}

export function createScenarioAreaBrushToolController(
  { workspace, surface, translate, localizeMessage }: MapToolContext,
  mode: ScenarioMode,
  toolId: string
): ScenarioAreaBrushToolController {
  if (surface.kind !== "scenario" || surface.mode !== mode) {
    throw new Error(`场景快速填色工具 ${toolId} 被挂载到了不兼容的地图表面。`);
  }
  const t = translate ?? ((key, _params, fallback) => fallback ?? key);
  const localize = localizeMessage ?? ((message: LocalizableMessage) => message.message);
  const prefix = `map.tool.${toolId}`;
  const minimumRadiusPercent = 1;
  const maximumRadiusPercent = 25;
  const radiusStep = 1.25;
  const countryId = ref("");
  const radiusPercent = ref(6.25);
  const submittingAreaCount = ref(0);
  const notice = shallowRef<LocalizableMessage | null>(null);
  const artifact = computed(() => {
    const candidate = surface.scenarioImportId
      ? workspace.importedScenarioArtifacts.find(
          (entry) => entry.importId === surface.scenarioImportId
        ) ?? null
      : workspace.importedScenarioArtifact;
    return candidate?.scenario?.mode === mode ? candidate : null;
  });
  const scenario = computed(() => artifact.value?.scenario ?? null);
  const map = computed(() => {
    const mapId = scenario.value?.mapId;
    return mapId === undefined || !artifact.value
      ? null
      : workspace.projectArtifactForScenario(artifact.value)?.maps.find((candidate) => candidate.mapId === mapId) ?? null;
  });
  const countries = computed(() => scenarioPaintCountries(scenario.value?.countries ?? []));
  const capability = computed(() => artifact.value?.capabilities.find(
    (entry) => entry.capability === "scenario-area-brush-edit"
  ));
  const available = computed(() =>
    capability.value?.status === "supported"
    && map.value !== null
  );
  const busy = computed(() => submittingAreaCount.value > 0);
  const disabled = computed(() => !available.value || workspace.busyAction !== null);
  const disabledReason = computed(() => {
    if (!artifact.value) {
      return t(`${prefix}.disabled.no-scenario`, {}, "请先载入匹配的场景 XML");
    }
    if (capability.value?.status !== "supported") {
      return t(
        `${prefix}.disabled.unsupported`,
        {},
        capability.value?.message ?? "当前场景缺少可验证的地块启用表"
      );
    }
    if (!map.value) {
      return t(`${prefix}.disabled.no-map`, {}, "请先载入场景引用的地图");
    }
    if (workspace.busyAction !== null) {
      return t(`${prefix}.disabled.busy`, {}, "当前操作完成后才能继续快速填色");
    }
    return t(`${prefix}.disabled.ready`, {}, "按住并拖动快速填色");
  });
  const interactionMode = computed(() => "area-brush" as const);
  const interactionDisabled = computed(() => disabled.value);
  const brushSize = ref<1>(1);
  const areaBrushRadius = computed(() => {
    const currentMap = map.value;
    if (!currentMap) return 0;
    return Math.min(currentMap.width, currentMap.height) * radiusPercent.value / 100;
  });
  const error = computed(() => workspace.scenarioEditMessage
    ? localize(workspace.scenarioEditMessage)
    : workspace.scenarioEditError
  );
  const feedback = computed(() => {
    if (error.value) return error.value;
    if (notice.value) return localize(notice.value);
    if (countryId.value === SCENARIO_AREA_BRUSH_NEUTRAL) {
      return t(
        `${prefix}.feedback.neutral`,
        { diameter: formatDiameter(radiusPercent.value) },
        `目标为中立地块，笔刷直径为地图短边的 ${formatDiameter(radiusPercent.value)}`
      );
    }
    if (countryId.value === SCENARIO_AREA_BRUSH_OPEN || countryId.value === SCENARIO_AREA_BRUSH_CLOSED) {
      const enabled = countryId.value === SCENARIO_AREA_BRUSH_OPEN;
      return t(
        `${prefix}.feedback.${enabled ? "opened" : "closed"}`,
        { diameter: formatDiameter(radiusPercent.value) },
        `按住左键批量${enabled ? "开放" : "关闭"}地块，保留归属与驻军；笔刷直径为地图短边的 ${formatDiameter(radiusPercent.value)}`
      );
    }
    const country = countries.value.find((candidate) => candidate.id === countryId.value);
    const fallbackName = t(`${prefix}.panel.unnamed-country`, {}, "未命名国家");
    const resolvedName = country ? countryDisplayName(country, fallbackName).trim() : "";
    const name = country && resolvedName.toLocaleLowerCase() === country.id.trim().toLocaleLowerCase()
      ? fallbackName
      : resolvedName;
    return country
      ? t(
          `${prefix}.feedback.ready`,
          { name, diameter: formatDiameter(radiusPercent.value) },
          `目标国家 ${name}，笔刷直径为地图短边的 ${formatDiameter(radiusPercent.value)}`
        )
      : t(`${prefix}.feedback.select-country`, {}, "请选择快速填色的目标国家");
  });
  let lifecycle = 0;

  function normalizeCountry(): boolean {
    if (
      isScenarioAreaBrushSpecialTarget(countryId.value)
      || countries.value.some((country) => country.id === countryId.value)
    ) return true;
    countryId.value = countries.value[0]?.id ?? SCENARIO_AREA_BRUSH_NEUTRAL;
    return true;
  }

  function setCountry(value: string): boolean {
    if (
      !isScenarioAreaBrushSpecialTarget(value)
      && !countries.value.some((country) => country.id === value)
    ) return false;
    countryId.value = value;
    lifecycle += 1;
    notice.value = null;
    return true;
  }

  function setRadiusPercent(value: number): boolean {
    if (!Number.isFinite(value)) return false;
    radiusPercent.value = clamp(value, minimumRadiusPercent, maximumRadiusPercent);
    notice.value = null;
    return true;
  }

  function adjustAreaBrushRadius(direction: -1 | 1): boolean {
    return setRadiusPercent(radiusPercent.value + radiusStep * direction);
  }

  async function onAreaStroke(areaIds: number[]): Promise<void> {
    const target = artifact.value;
    if (disabled.value || !target || !normalizeCountry() || areaIds.length === 0) return;
    const requestLifecycle = lifecycle;
    const requestSession = workspace.projectSessionGeneration;
    const selectedCountryId = countryId.value;
    const targetAreaIds = [...areaIds];
    submittingAreaCount.value += targetAreaIds.length;
    notice.value = null;
    try {
      const availabilityOnly = selectedCountryId === SCENARIO_AREA_BRUSH_OPEN
        || selectedCountryId === SCENARIO_AREA_BRUSH_CLOSED;
      const applied = availabilityOnly
        ? await workspace.applyScenarioAreaBatch({
            type: "setEnabled",
            enabled: selectedCountryId === SCENARIO_AREA_BRUSH_OPEN,
            areaIds: [...new Set(targetAreaIds)]
          }, target.importId)
        : await workspace.paintScenarioAreas(targetAreaIds, selectedCountryId, target.importId);
      if (requestSession !== workspace.projectSessionGeneration) return;
      if (requestLifecycle === lifecycle && applied) {
        notice.value = {
          message: `已更新 ${targetAreaIds.length} 个地块`,
          messageKey: `${prefix}.feedback.${availabilityOnly ? "availability-success" : "success"}`,
          messageParams: { count: targetAreaIds.length }
        };
      }
    } finally {
      submittingAreaCount.value -= targetAreaIds.length;
    }
  }

  return {
    toolId,
    mode,
    countries,
    countryId,
    radiusPercent,
    minimumRadiusPercent,
    maximumRadiusPercent,
    available,
    disabled,
    disabledReason,
    interactionMode,
    interactionDisabled,
    brushSize,
    areaBrushRadius,
    feedback,
    error,
    busy,
    activate: () => {
      if (disabled.value || !normalizeCountry()) return false;
      lifecycle += 1;
      notice.value = null;
      workspace.clearScenarioEditError();
      return true;
    },
    deactivate: () => {
      lifecycle += 1;
      notice.value = null;
      workspace.clearScenarioEditError();
    },
    onAreaActivate: () => {},
    onRasterStroke: () => {},
    onAreaStroke,
    adjustAreaBrushRadius,
    readOption: (optionId) => optionId === "countryId" ? countryId.value : undefined,
    configure: (optionId, value) =>
      optionId === "countryId" && typeof value === "string" && setCountry(value),
    setCountry,
    setRadiusPercent,
    dispose: () => {
      lifecycle += 1;
      notice.value = null;
    }
  };
}

function clamp(value: number, minimum: number, maximum: number): number {
  return Math.min(maximum, Math.max(minimum, value));
}

function formatDiameter(radiusPercent: number): string {
  return `${Number((radiusPercent * 2).toFixed(1))}%`;
}
