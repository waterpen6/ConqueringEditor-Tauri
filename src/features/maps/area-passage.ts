import type { AreaPassageMode, ImportedMapSummary } from "../../types/contracts";

export interface AreaPassageNeighbor {
  areaId: number;
  mode: AreaPassageMode;
  available: boolean;
  outgoingCost: number;
  incomingCost: number;
  outgoingOverride: boolean;
  incomingOverride: boolean;
}
export interface AreaPassageDisplay {
  selectedId: number;
  wrapX?: boolean;
  neighbors: readonly AreaPassageNeighbor[];
}

export function areaPassageNeighbors(map: ImportedMapSummary | null, areaId: number,
  enabled?: readonly boolean[] | null): AreaPassageNeighbor[] {
  if (!map?.adjacency) return [];
  const neighbors = new Set(map.adjacency[String(areaId)] ?? []);
  for (const [id, row] of Object.entries(map.adjacency)) {
    if (row.includes(areaId)) neighbors.add(Number(id));
  }
  return [...neighbors].sort((a, b) => a - b).map(neighbor => {
    const edge = map.oneWayEdges?.find(edge =>
      edge.from === areaId && edge.to === neighbor || edge.to === areaId && edge.from === neighbor);
    const blocked = map.blockedEdges?.some(edge =>
      edge.left === Math.min(areaId, neighbor) && edge.right === Math.max(areaId, neighbor));
    const outgoing = map.adjacency![String(areaId)]?.includes(neighbor) ?? false;
    const incoming = map.adjacency![String(neighbor)]?.includes(areaId) ?? false;
    const mode: AreaPassageMode = blocked ? "blocked" : edge ? edge.from === areaId ? "outbound" : "inbound"
      : outgoing && incoming ? "both" : outgoing ? "outbound" : incoming ? "inbound" : "blocked";
    const outgoingCost = map.movementRules?.[neighbor]?.entryCosts[areaId];
    const incomingCost = map.movementRules?.[areaId]?.entryCosts[neighbor];
    return { areaId: neighbor, mode, available: enabled?.[areaId] !== false && enabled?.[neighbor] !== false,
      outgoingCost: outgoingCost ?? map.movementRules?.[neighbor]?.movementCost ?? 1,
      incomingCost: incomingCost ?? map.movementRules?.[areaId]?.movementCost ?? 1,
      outgoingOverride: outgoingCost !== undefined, incomingOverride: incomingCost !== undefined };
  });
}

export function passageAreaRgba(display: AreaPassageDisplay | null | undefined, id: number): number {
  if (!display) return 0;
  
  if (id === display.selectedId) return 0xf0c35b80;
  const edge = display.neighbors.find(edge => edge.areaId === id);
  if (!edge) return 0xa4a7aa30;
  if (!edge.available || edge.mode === "blocked") return 0xa4a7aa80;
  return edge.mode === "inbound" ? 0xe2a26980 : 0x66c5a080;
}
