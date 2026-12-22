import { shallowRef } from "vue";
import type { AreaPassageMode, AreaTerrain } from "../../types/contracts";
export type AreaPropertyEdit = { type: "setTerrain"; terrain: AreaTerrain }
  | { type: "setVisualTerrain"; terrain: AreaTerrain }
  | { type: "setMovementCost"; movementCost: number }
  | { type: "setUnitCapacity"; unitCapacity: number }
  | { type: "setCombatBonus"; stat: "attack" | "defense"; value: number | null };

function createMapEditState() {
  return {
    pending: shallowRef<readonly { ids: readonly number[]; operation: AreaPropertyEdit }[]>([]),
    saved: shallowRef<Readonly<Record<number, { terrain: AreaTerrain; revision: number }>>>({}),
    savedMovementCosts: shallowRef<Readonly<Record<number, { value: number; revision: number }>>>({}),
    savedUnitCapacities: shallowRef<Readonly<Record<number, { value: number; revision: number }>>>({}),
    pendingPassages: shallowRef<readonly { from: number; to: number; mode: AreaPassageMode }[]>([]),
    passageError: shallowRef("")
  };
}

const workspaces = new WeakMap<object, { generation: number; maps: Map<string, ReturnType<typeof createMapEditState>> }>();


export function mapEditState(workspace: object, generation: number, scope: string) {
  let state = workspaces.get(workspace);
  if (!state || state.generation !== generation) {
    state = { generation, maps: new Map() };
    workspaces.set(workspace, state);
  }
  let map = state.maps.get(scope);
  if (!map) { map = createMapEditState(); state.maps.set(scope, map); }
  return map;
}
