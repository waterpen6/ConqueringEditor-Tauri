import { computed, ref } from "vue";
import { maximumConstructionLevel } from "../../features/scenario-objects/model";
import type { ScenarioAreaBatchOperation, ScenarioMode } from "../../types/contracts";
import type { ViewportArea } from "../../services/viewport-patch";
import type { MapToolContext, MapToolController } from "../contracts";

export const STRUCTURE_BRUSH_TARGETS = [
  { value: "city", label: "城市" },
  { value: "industry", label: "工厂" },
  { value: "fort", label: "要塞" },
  { value: "entrenchment", label: "战壕" },
  { value: "antiaircraft", label: "防空炮" },
  { value: "clear-armies", label: "去除兵模（全部驻军）" },
  { value: "clear-cities", label: "去除城市" },
  { value: "clear-construction", label: "清除城市 / 工厂 / 机场" },
  { value: "clear-buildings", label: "去除全部建筑（含资源建筑）" },
  { value: "clear-installation", label: "去除工事（要塞 / 战壕 / 防空炮）" },
  { value: "clear-all", label: "去除全部兵模、建筑与工事" }
] as const;
export type StructureBrushTarget = typeof STRUCTURE_BRUSH_TARGETS[number]["value"];
export type ScenarioStructureBrushToolController = ReturnType<typeof createScenarioStructureBrushToolController>;

export function createScenarioStructureBrushToolController(
  { workspace, surface }: MapToolContext, mode: ScenarioMode, toolId: string
) {
  if (surface.kind !== "scenario" || surface.mode !== mode) throw new Error("建筑笔刷挂载到了不兼容的地图表面");
  const target = ref<StructureBrushTarget>("city");
  const level = ref(1);
  const radiusPercent = ref(6.25);
  const singleArea = ref(true);
  const notice = ref("");
  let lifecycle = 0;
  const artifact = computed(() => {
    const value = surface.scenarioImportId
      ? workspace.importedScenarioArtifacts.find(item => item.importId === surface.scenarioImportId)
      : workspace.importedScenarioArtifact;
    return value?.scenario?.mode === mode ? value : null;
  });
  const map = computed(() => artifact.value && workspace.projectArtifactForScenario(artifact.value)
    ?.maps.find(item => item.mapId === artifact.value?.scenario?.mapId));
  const available = computed(() => Boolean(map.value && artifact.value?.scenarioAreaEnableState
    && artifact.value.capabilities.some(item => item.capability === "scenario-object-edit" && item.status === "supported")));
  const disabled = computed(() => !available.value || workspace.busyAction !== null);
  const disabledReason = computed(() => available.value ? "另一项操作尚未完成" : "请先载入支持建筑编辑的剧本地图");
  const maximumLevel = computed(() => target.value === "city" || target.value === "industry"
    ? maximumConstructionLevel(target.value) : 0);
  const label = computed(() => STRUCTURE_BRUSH_TARGETS.find(item => item.value === target.value)!.label);
  const clearing = computed(() => target.value.startsWith("clear-"));
  const error = computed(() => workspace.scenarioEditError);
  const feedback = computed(() => error.value || notice.value
    || `${singleArea.value ? "点击单个地块" : "按住左键扫描涂抹"}：${label.value}${maximumLevel.value ? `（${level.value}级）` : ""}；${clearing.value ? "清除扫过地块的所选对象，可撤销" : "跳过关闭地块"}`);
  const reset = () => { lifecycle += 1; notice.value = ""; };
  function setSingleArea(value: boolean): void { singleArea.value = value; reset(); }
  function setTarget(value: string): boolean {
    if (!STRUCTURE_BRUSH_TARGETS.some(item => item.value === value)) return false;
    target.value = value as StructureBrushTarget;
    if (maximumLevel.value) level.value = Math.min(level.value, maximumLevel.value);
    reset();
    return true;
  }
  function setLevel(value: number): boolean {
    if (!Number.isInteger(value) || value < 1 || value > maximumLevel.value) return false;
    level.value = value;
    reset();
    return true;
  }
  function setRadiusPercent(value: number): boolean {
    if (!Number.isFinite(value)) return false;
    radiusPercent.value = Math.min(25, Math.max(1, value));
    return true;
  }
  async function onAreaStroke(ids: number[]): Promise<void> {
    const current = artifact.value;
    if (disabled.value || !current || !ids.length) return;
    const areaIds = [...new Set(ids)];
    const requestLifecycle = lifecycle;
    const session = workspace.projectSessionGeneration;
    const selected = target.value;
    const operation: ScenarioAreaBatchOperation = selected.startsWith("clear-")
      ? { type: "clearObjects", areaIds,
          armies: selected === "clear-armies" || selected === "clear-all",
          cities: selected === "clear-cities",
          buildings: selected === "clear-buildings" || selected === "clear-construction" || selected === "clear-all",
          installations: selected === "clear-installation" || selected === "clear-all" }
        : target.value === "city" || target.value === "industry"
          ? { type: "setConstruction", areaIds, construction: { kind: target.value, level: level.value } }
          : { type: "setInstallation", areaIds, installation: target.value as "fort" | "entrenchment" | "antiaircraft" };
    const count = clearing.value ? areaIds.length : areaIds.filter(id => current.scenarioAreaEnableState?.enabledAreas[id]).length;
    notice.value = "";
    const applied = await workspace.applyScenarioAreaBatch(operation, current.importId);
    if (session !== workspace.projectSessionGeneration || requestLifecycle !== lifecycle) return;
    if (applied) notice.value = `已应用到 ${count} 个地块${count < areaIds.length ? `，跳过 ${areaIds.length - count} 个关闭地块` : ""}`;
  }
  const controller = {
    toolId, target, level, radiusPercent, singleArea, maximumLevel, label, clearing, feedback, error, available, disabled, disabledReason,
    interactionMode: computed(() => singleArea.value ? "area-target" as const : "area-brush" as const), interactionDisabled: disabled, brushSize: ref<1>(1),
    areaBrushRadius: computed(() => !singleArea.value && map.value ? Math.min(map.value.width, map.value.height) * radiusPercent.value / 100 : 0),
    setTarget, setLevel, setRadiusPercent, setSingleArea, onAreaStroke,
    adjustAreaBrushRadius: (direction: -1 | 1) => setRadiusPercent(radiusPercent.value + direction * 1.25),
    activate: () => { if (disabled.value) return false; reset(); workspace.clearScenarioEditError(); return true; },
    deactivate: reset, dispose: reset,
    onAreaActivate: (area: ViewportArea | null) => { if (singleArea.value && area) return onAreaStroke([area.id]); },
    onRasterStroke: () => {},
    readOption: (id: string) => id === "target" ? target.value : id === "level" ? level.value : undefined,
    configure: (id: string, value: string | number | boolean) => id === "target" && typeof value === "string"
      ? setTarget(value) : id === "singleArea" && typeof value === "boolean" ? (setSingleArea(value), true)
        : id === "level" && typeof value === "number" && setLevel(value)
  } satisfies MapToolController & Record<string, unknown>;
  return controller;
}
