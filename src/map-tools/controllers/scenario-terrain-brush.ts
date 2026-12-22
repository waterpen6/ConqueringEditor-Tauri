import { computed, ref, watch, type DeepReadonly, type Ref } from "vue";
import { enqueueMapEdit } from "../../features/maps/map-edit-queue";
import type { AreaPropertyEdit } from "../../features/maps/map-edit-state";
import type { AreaTerrain, ScenarioMode } from "../../types/contracts";
import type { MapToolContext, MapToolController } from "../contracts";

export interface ScenarioTerrainBrushToolController extends MapToolController {
  readonly toolId: string;
  readonly terrain: Ref<AreaTerrain>;
  readonly radiusPercent: Ref<number>;
  readonly minimumRadiusPercent: number;
  readonly maximumRadiusPercent: number;
  readonly busy: DeepReadonly<Ref<boolean>>;
  readonly feedback: DeepReadonly<Ref<string>>;
  readonly error: DeepReadonly<Ref<string>>;
  readonly terrainOverrides: Readonly<Ref<Readonly<Record<number, AreaTerrain>>>>;
  readonly movementCostOverrides: Readonly<Ref<Readonly<Record<number, number>>>>;
  readonly unitCapacityOverrides: Readonly<Ref<Readonly<Record<number, number>>>>;
  readonly combatBonusOverrides: Readonly<Ref<Readonly<Record<number, { attackBonus?: number | null; defenseBonus?: number | null }>>>>;
  setTerrain(value: AreaTerrain): boolean;
  setRadiusPercent(value: number): boolean;
  applyTerrain(areaIds: readonly number[], terrain: AreaTerrain): Promise<boolean>;
  visualTerrainFor(areaId: number): AreaTerrain | undefined;
  applyVisualTerrain(areaId: number, terrain: AreaTerrain): Promise<boolean>;
  applyMovementCost(areaId: number, movementCost: number): Promise<boolean>;
  applyUnitCapacity(areaId: number, unitCapacity: number): Promise<boolean>;
  applyCombatBonus(areaId: number, stat: "attack" | "defense", value: number | null): Promise<boolean>;
  reconcileTerrain(snapshot: { importId: string; mapId: number; dataRevision: number }): void;
}

export function createScenarioTerrainBrushToolController(
  { workspace, surface, localizeMessage }: MapToolContext,
  mode: ScenarioMode,
  toolId: string
): ScenarioTerrainBrushToolController {
  if (surface.kind !== "scenario" || surface.mode !== mode) {
    throw new Error(`海陆属性工具 ${toolId} 被挂载到了不兼容的地图表面。`);
  }
  const terrain = ref<AreaTerrain>("land");
  const radiusPercent = ref(6.25);
  const minimumRadiusPercent = 1;
  const maximumRadiusPercent = 25;
  const submittingCount = ref(0);
  const properties = computed(() => mapArtifact.value && map.value
    ? workspace.mapAreaDisplayProperties(mapArtifact.value.importId, map.value.mapId) : {});
  const terrainOverrides = computed(() => Object.fromEntries(Object.entries(properties.value).map(([id, value]) => [id, value.terrain])));
  const movementCostOverrides = computed(() => Object.fromEntries(Object.entries(properties.value).map(([id, value]) => [id, value.movementCost ?? 1])));
  const error = ref("");
  const unitCapacityOverrides = computed(() => Object.fromEntries(Object.entries(properties.value).map(([id, value]) => [id, value.unitCapacity ?? 4])));
  const notice = ref("");
  const artifact = computed(() => {
    const candidate = surface.scenarioImportId
      ? workspace.importedScenarioArtifacts.find(entry => entry.importId === surface.scenarioImportId)
      : workspace.importedScenarioArtifact;
    return candidate?.scenario?.mode === mode ? candidate : null;
  });
  const mapArtifact = computed(() => artifact.value
    ? workspace.projectArtifactForScenario(artifact.value) : null);
  const map = computed(() => mapArtifact.value?.maps.find(
    entry => entry.mapId === artifact.value?.scenario?.mapId
  ) ?? null);
  const available = computed(() => Boolean(
    artifact.value && map.value && mapArtifact.value?.artifactKind.startsWith("native-package-")
    && workspace.mapCapability(mapArtifact.value.importId, map.value.mapId, "area-property-edit")?.status === "supported"
  ));
  const busy = computed(() => submittingCount.value > 0);
  const disabled = computed(() => !available.value || Boolean(workspace.busyAction
    && !["apply-map-economy-batch", "set-area-passage"].includes(workspace.busyAction)));
  const disabledReason = computed(() => !available.value
    ? "当前地图不支持海陆属性写回"
    : "按住左键扫过地块修改海陆属性");
  const feedback = computed(() => error.value || notice.value
    || `修改为${terrain.value === "land" ? "陆地" : "海洋"} · 按住左键涂抹 · Esc 退出`);
  const areaBrushRadius = computed(() => map.value
    ? Math.min(map.value.width, map.value.height) * radiusPercent.value / 100 : 0);
  let lifecycle = 0;
  const scope = computed(() => `${workspace.projectSessionGeneration}:${mapArtifact.value?.importId}:${map.value?.mapId}`);
  watch(scope, () => {
    resetFeedback();
  });
  function reconcileTerrain(_snapshot: { importId: string; mapId: number; dataRevision: number }): void {
    
  }

  function resetFeedback(): void {
    lifecycle += 1;
    error.value = "";
    notice.value = "";
  }

  function setTerrain(value: AreaTerrain): boolean {
    if (value !== "land" && value !== "sea") return false;
    terrain.value = value;
    resetFeedback();
    return true;
  }

  function setRadiusPercent(value: number): boolean {
    if (!Number.isFinite(value)) return false;
    radiusPercent.value = Math.min(maximumRadiusPercent, Math.max(minimumRadiusPercent, value));
    notice.value = "";
    return true;
  }

  async function applyAreaProperty(areaIds: readonly number[], operation: AreaPropertyEdit): Promise<boolean> {
    const target = artifact.value;
    const scenario = target?.scenario;
    const targetMap = mapArtifact.value;
    if (disabled.value || !target || !scenario || !targetMap || areaIds.length === 0) return false;
    const scenarioImportId = target.importId, scenarioId = scenario.id;
    const mapImportId = targetMap.importId, mapId = scenario.mapId;
    const ids = [...new Set(areaIds)];
    const requestLifecycle = lifecycle;
    const requestScope = scope.value;
    submittingCount.value += 1;
    error.value = "";
    notice.value = "";
    try {
      const applied = await enqueueMapEdit(workspace, () => workspace.applyMapEconomyBatch(
        scenarioImportId, scenarioId, mapImportId, mapId,
        { type: "areaIds", areaIds: ids },
        operation
      ));
      if (requestScope !== scope.value) return applied;
      if (applied && requestLifecycle === lifecycle) {
        error.value = "";
        notice.value = operation.type === "setTerrain"
          ? `已将 ${ids.length} 个地块设置为${operation.terrain === "land" ? "陆地" : "海洋"}`
          : operation.type === "setVisualTerrain" ? "已更新地块外观"
          : operation.type === "setMovementCost"
            ? `进入地块消耗 ${operation.movementCost} 点行动力`
            : operation.type === "setCombatBonus" ? "地块攻防增益已保存"
              : `地块叠兵上限为 ${operation.unitCapacity} 个单位`;
      } else if (!applied) {
        const message = workspace.scenarioRuleMessageFor("tax");
        error.value = message
          ? localizeMessage?.(message) ?? message.message
          : "地块属性保存失败，已恢复未保存的修改，请重试。";
      }
      return applied;
    } catch (cause) {
      if (requestScope === scope.value) error.value = cause instanceof Error ? cause.message : "地块属性保存失败，请重试。";
      return false;
    } finally {
      submittingCount.value -= 1;
    }
  }

  function applyTerrain(areaIds: readonly number[], value: AreaTerrain): Promise<boolean> {
    return applyAreaProperty(areaIds, { type: "setTerrain", terrain: value });
  }

  function applyMovementCost(areaId: number, movementCost: number): Promise<boolean> {
    if (!Number.isInteger(movementCost) || movementCost < 1 || movementCost > 99) return Promise.resolve(false);
    return applyAreaProperty([areaId], { type: "setMovementCost", movementCost });
  }

  return {
    toolId, terrain, radiusPercent, minimumRadiusPercent, maximumRadiusPercent,
    unitCapacityOverrides,
    combatBonusOverrides: properties,
    visualTerrainFor: id => properties.value[id]?.visualTerrain,
    applyVisualTerrain: (id, terrain) => applyAreaProperty([id], { type: "setVisualTerrain", terrain }),
    applyCombatBonus: (areaId, stat, value) => {
      if (value !== null && (!Number.isInteger(value) || value < -99 || value > 99)) return Promise.resolve(false);
      return applyAreaProperty([areaId], { type: "setCombatBonus", stat, value });
    },
    applyUnitCapacity: (areaId, unitCapacity) => {
      if (!Number.isInteger(unitCapacity) || unitCapacity < 1 || unitCapacity > 4) return Promise.resolve(false);
      return applyAreaProperty([areaId], { type: "setUnitCapacity", unitCapacity });
    },
    available, busy, disabled, disabledReason, feedback, error, areaBrushRadius, terrainOverrides, movementCostOverrides,
    interactionMode: computed(() => "area-brush" as const),
    interactionDisabled: disabled,
    brushSize: ref<1>(1),
    activate: () => {
      if (disabled.value) return false;
      resetFeedback();
      return true;
    },
    deactivate: () => { notice.value = ""; },
    dispose: () => { lifecycle += 1; },
    onAreaActivate: () => {},
    onRasterStroke: () => {},
    onAreaStroke: async areaIds => { await applyTerrain(areaIds, terrain.value); },
    adjustAreaBrushRadius: direction => setRadiusPercent(radiusPercent.value + direction * 1.25),
    readOption: optionId => optionId === "terrain" ? terrain.value : undefined,
    configure: (optionId, value) => optionId === "terrain"
      && (value === "land" || value === "sea") && setTerrain(value),
    setTerrain, setRadiusPercent, applyTerrain, applyMovementCost, reconcileTerrain
  };
}
