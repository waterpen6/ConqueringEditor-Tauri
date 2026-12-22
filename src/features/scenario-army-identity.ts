import type { CanonicalScenario, ScenarioArmyDraft, ScenarioAreaBatchOperation, ScenarioAreaObjectState } from "../types/contracts";

export function isArmyInstanceIdentity(value: string): boolean {
  if (value.startsWith("area:")) return /^area:(0|[1-9]\d*):army:(0|[1-9]\d*)$/.test(value) && value.length <= 64;
  return /^[\x21-\x7e]{1,64}$/.test(value);
}

export function createArmyInstanceIdentity(): string {
  return `unit:${crypto.randomUUID()}`;
}

export function prepareArmyWriteArguments(kind: string | undefined, args: unknown[], scenario?: CanonicalScenario): void {
  const stable = scenario ? Boolean(scenario.stableArmyIds) : true;
  const prepare = (army: ScenarioArmyDraft, fresh: boolean, area: number, index: number): ScenarioArmyDraft => {
    if (!fresh && army.instanceId) return army;
    return { ...army, instanceId: null,
      clientInstanceId: !stable ? `area:${area}:army:${index}`
        : fresh ? createArmyInstanceIdentity() : army.clientInstanceId ?? createArmyInstanceIdentity() };
  };
  if (kind === "replaceScenarioAreaObjects") {
    const state = args[1] as ScenarioAreaObjectState;
    args[1] = { ...state, armies: state.armies.map((army, index) => prepare(army, false, args[0] as number, index)) };
  } else if (kind === "applyScenarioAreaBatch") {
    const operation = args[0] as ScenarioAreaBatchOperation;
    if (operation.type === "placeArmies") {
      const counts = new Map<number, number>();
      args[0] = { ...operation, placements: operation.placements.map(item => {
        const index = counts.get(item.areaId) ?? scenario?.areas[String(item.areaId)]?.armies.length ?? 0;
        counts.set(item.areaId, index + 1);
        return { ...item, army: prepare(item.army, true, item.areaId, index) };
      }) };
    }
  }
}
