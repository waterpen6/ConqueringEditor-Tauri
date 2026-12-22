import { computed, ref, shallowRef, type DeepReadonly, type Ref } from "vue";
import type { LocalizableMessage } from "../../i18n/contracts";
import type {
  MapEconomyBatchOperation,
  ScenarioMode,
  ScenarioTaxBatchOperation
} from "../../types/contracts";
import type { ViewportArea } from "../../services/viewport-patch";
import type { MapToolContext, MapToolController } from "../contracts";

export type ScenarioIncomeBrushScope = "scenario" | "global";
export type ScenarioIncomeBrushValueKind = "tax" | "industry";

export interface ScenarioIncomeBrushToolController extends MapToolController {
  readonly toolId: string;
  readonly mode: ScenarioMode;
  readonly scope: Ref<ScenarioIncomeBrushScope>;
  readonly activeKind: Ref<ScenarioIncomeBrushValueKind | null>;
  readonly taxValue: Ref<number>;
  readonly industryValue: Ref<number>;
  readonly pendingDigits: DeepReadonly<Ref<string>>;
  readonly scenarioScopeSupported: DeepReadonly<Ref<boolean>>;
  readonly globalScopeSupported: DeepReadonly<Ref<boolean>>;
  readonly feedback: DeepReadonly<Ref<string>>;
  readonly error: DeepReadonly<Ref<string>>;
  readonly busy: DeepReadonly<Ref<boolean>>;
  setScope(value: ScenarioIncomeBrushScope): boolean;
  setTaxValue(value: number): boolean;
  setIndustryValue(value: number): boolean;
  beginValueEntry(kind: ScenarioIncomeBrushValueKind): boolean;
  inputDigit(digit: string): boolean;
  removeLastDigit(): boolean;
  exitValueEntry(): boolean;
}

export function createScenarioIncomeBrushToolController(
  { workspace, surface, translate, localizeMessage }: MapToolContext,
  mode: ScenarioMode,
  toolId: string
): ScenarioIncomeBrushToolController {
  if (surface.kind !== "scenario" || surface.mode !== mode) {
    throw new Error(`场景收入工具 ${toolId} 被挂载到了不兼容的地图表面。`);
  }
  const t = translate ?? ((key, _params, fallback) => fallback ?? key);
  const localize = localizeMessage ?? ((message: LocalizableMessage) => message.message);
  const prefix = `map.tool.${toolId}`;
  const scope = ref<ScenarioIncomeBrushScope>("scenario");
  const activeKind = ref<ScenarioIncomeBrushValueKind | null>(null);
  const taxValue = ref(0);
  const industryValue = ref(0);
  const pendingDigits = ref("");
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
  const mapArtifact = computed(() => {
    const currentArtifact = artifact.value;
    return currentArtifact ? workspace.projectArtifactForScenario(currentArtifact) : null;
  });
  const map = computed(() => {
    const currentScenario = scenario.value;
    return currentScenario
      ? mapArtifact.value?.maps.find((candidate) => candidate.mapId === currentScenario.mapId) ?? null
      : null;
  });
  const scenarioScopeSupported = computed(() => artifact.value?.capabilities.some(
    (entry) => entry.capability === "scenario-tax-override-edit" && entry.status === "supported"
  ) ?? false);
  const globalScopeSupported = computed(() => {
    const targetArtifact = mapArtifact.value;
    const targetMap = map.value;
    if (!targetArtifact || !targetMap || !targetArtifact.artifactKind.startsWith("native-package-")) {
      return false;
    }
    return workspace.mapCapability(
      targetArtifact.importId,
      targetMap.mapId,
      "area-property-edit"
    )?.status === "supported";
  });
  const available = computed(() =>
    Boolean(artifact.value && map.value)
    && (scenarioScopeSupported.value || globalScopeSupported.value)
  );
  const busy = computed(() => workspace.busyAction !== null);
  const disabled = computed(() => !available.value || busy.value);
  const interactionMode = computed(() => "area-target" as const);
  const interactionDisabled = computed(() => disabled.value || activeKind.value === null);
  const brushSize = ref<1>(1);
  const disabledReason = computed(() => {
    if (!artifact.value) return t(`${prefix}.disabled.no-scenario`, {}, "请先载入当前地图剧本");
    if (!map.value) return t(`${prefix}.disabled.no-map`, {}, "请先载入剧本引用的地图");
    if (!scenarioScopeSupported.value && !globalScopeSupported.value) {
      return t(`${prefix}.disabled.unsupported`, {}, "当前剧本和地图都不支持收入写回");
    }
    if (busy.value) return t(`${prefix}.disabled.busy`, {}, "当前操作完成后才能继续设置收入");
    return t(`${prefix}.disabled.ready`, {}, "按 M 设置金钱，按 F 设置工业");
  });
  const error = computed(() => {
    const message = workspace.scenarioRuleMessageFor("tax");
    return message ? localize(message) : "";
  });
  const feedback = computed(() => {
    if (error.value) return error.value;
    if (notice.value) return localize(notice.value);
    const kind = activeKind.value;
    if (!kind) return "按 M 进入金钱设置，按 F 进入工业设置";
    const label = kind === "tax" ? "金钱" : "工业";
    const value = kind === "tax" ? taxValue.value : industryValue.value;
    const input = pendingDigits.value ? `输入值 ${pendingDigits.value}` : `默认值 ${value}`;
    return `${label}设置 · ${input} · 左键点击地块应用，Esc 退出子模式`;
  });
  let lifecycle = 0;

  function normalizeScope(): boolean {
    if (scope.value === "scenario" && scenarioScopeSupported.value) return true;
    if (scope.value === "global" && globalScopeSupported.value) return true;
    if (scenarioScopeSupported.value) scope.value = "scenario";
    else if (globalScopeSupported.value) scope.value = "global";
    return available.value;
  }

  function setScope(value: ScenarioIncomeBrushScope): boolean {
    if (value === "scenario" && !scenarioScopeSupported.value) return false;
    if (value === "global" && !globalScopeSupported.value) return false;
    scope.value = value;
    notice.value = null;
    return true;
  }

  function setTaxValue(value: number): boolean {
    const normalized = normalizeIncome(value);
    if (normalized === null) return false;
    taxValue.value = normalized;
    pendingDigits.value = "";
    notice.value = null;
    return true;
  }

  function setIndustryValue(value: number): boolean {
    const normalized = normalizeIncome(value);
    if (normalized === null) return false;
    industryValue.value = normalized;
    pendingDigits.value = "";
    notice.value = null;
    return true;
  }

  function beginValueEntry(kind: ScenarioIncomeBrushValueKind): boolean {
    if (disabled.value || !normalizeScope()) return false;
    activeKind.value = kind;
    pendingDigits.value = "";
    notice.value = null;
    return true;
  }

  function inputDigit(digit: string): boolean {
    const kind = activeKind.value;
    if (!kind || !/^\d$/u.test(digit)) return false;
    const next = `${pendingDigits.value}${digit}`.replace(/^0+(?=\d)/u, "").slice(0, 4);
    const value = Number(next);
    if (!Number.isInteger(value) || value > 9999) return false;
    pendingDigits.value = next;
    if (kind === "tax") taxValue.value = value;
    else industryValue.value = value;
    notice.value = null;
    return true;
  }

  function removeLastDigit(): boolean {
    const kind = activeKind.value;
    if (!kind || !pendingDigits.value) return false;
    pendingDigits.value = pendingDigits.value.slice(0, -1);
    const value = Number(pendingDigits.value || 0);
    if (kind === "tax") taxValue.value = value;
    else industryValue.value = value;
    notice.value = null;
    return true;
  }

  function exitValueEntry(): boolean {
    if (!activeKind.value) return false;
    activeKind.value = null;
    pendingDigits.value = "";
    notice.value = null;
    return true;
  }

  async function onAreaActivate(area: ViewportArea | null): Promise<void> {
    const kind = activeKind.value;
    if (!area || !kind || interactionDisabled.value || !normalizeScope()) return;
    const targetArtifact = artifact.value;
    const targetScenario = scenario.value;
    const targetMapArtifact = mapArtifact.value;
    if (!targetArtifact || !targetScenario || !targetMapArtifact) return;
    const requestLifecycle = lifecycle;
    const session = workspace.projectSessionGeneration;
    const value = kind === "tax" ? taxValue.value : industryValue.value;
    const selector = { type: "areaIds" as const, areaIds: [area.id] };
    pendingDigits.value = "";
    notice.value = null;
    const applied = scope.value === "scenario"
      ? await workspace.applyScenarioTaxBatch(targetArtifact.importId, targetScenario.id,
          targetMapArtifact.importId, targetScenario.mapId, selector, scenarioOperation(kind, value))
      : await workspace.applyMapEconomyBatch(targetArtifact.importId, targetScenario.id,
          targetMapArtifact.importId, targetScenario.mapId, selector, globalOperation(kind, value));
    if (session === workspace.projectSessionGeneration && requestLifecycle === lifecycle && applied) {
      notice.value = { message: `已设置地块 ${area.id} 的${kind === "tax" ? "金钱" : "工业"}`,
        messageKey: `${prefix}.feedback.success`, messageParams: { count: 1 } };
    }
  }

  function scenarioOperation(
    kind: ScenarioIncomeBrushValueKind,
    value: number
  ): ScenarioTaxBatchOperation {
    return {
      type: "patch",
      areaType: { action: "keep" },
      tax: kind === "tax" ? { action: "set", value } : { action: "keep" },
      industry: kind === "industry" ? { action: "set", value } : { action: "keep" }
    };
  }

  function globalOperation(
    kind: ScenarioIncomeBrushValueKind,
    value: number
  ): MapEconomyBatchOperation {
    return {
      type: "patch",
      areaType: { action: "keep" },
      tax: kind === "tax" ? { action: "set", value } : { action: "keep" },
      industry: kind === "industry" ? { action: "set", value } : { action: "keep" }
    };
  }

  function resetInteraction(): void {
    lifecycle += 1;
    activeKind.value = null;
    pendingDigits.value = "";
    notice.value = null;
  }

  return {
    toolId,
    mode,
    scope,
    activeKind,
    taxValue,
    industryValue,
    pendingDigits,
    scenarioScopeSupported,
    globalScopeSupported,
    available,
    disabled,
    disabledReason,
    interactionMode,
    interactionDisabled,
    brushSize,
    feedback,
    error,
    busy,
    activate: () => {
      if (disabled.value || !normalizeScope()) return false;
      resetInteraction();
      return true;
    },
    deactivate: resetInteraction,
    onAreaActivate,
    onRasterStroke: () => {},
    readOption: (optionId) => {
      if (optionId === "scope") return scope.value;
      if (optionId === "activeKind") return activeKind.value ?? "";
      return undefined;
    },
    configure: (optionId, value) => {
      if (optionId === "scope" && (value === "scenario" || value === "global")) {
        return setScope(value);
      }
      if (optionId === "activeKind" && (value === "tax" || value === "industry")) {
        return beginValueEntry(value);
      }
      return false;
    },
    setScope,
    setTaxValue,
    setIndustryValue,
    beginValueEntry,
    inputDigit,
    removeLastDigit,
    exitValueEntry,
    dispose: resetInteraction
  };
}

function normalizeIncome(value: number): number | null {
  if (!Number.isFinite(value)) return null;
  return Math.min(9999, Math.max(0, Math.round(value)));
}
