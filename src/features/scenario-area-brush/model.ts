import type {
  ViewportPatch,
  ViewportPoint
} from "../../services/viewport-patch";
import { MAX_NATIVE_AREA_COUNT } from "../../types/contracts";

export const MAX_SCENARIO_AREA_BRUSH_AREAS = MAX_NATIVE_AREA_COUNT;

export class ScenarioAreaBrushSampler {
  constructor(private readonly patch: ViewportPatch) {}

  appendSegment(
    destination: Set<number>,
    from: ViewportPoint,
    to: ViewportPoint,
    radius: number
  ): number[] {
    const addedAreaIds: number[] = [];
    if (!validPoint(from) || !validPoint(to) || !Number.isFinite(radius) || radius <= 0) {
      return addedAreaIds;
    }
    const distance = Math.hypot(to.x - from.x, to.y - from.y);
    const sampleDistance = Math.max(this.patch.gridSize, radius * 0.45);
    const samples = Math.max(1, Math.ceil(distance / sampleDistance));
    for (let index = 0; index <= samples; index += 1) {
      const progress = index / samples;
      this.appendCircle(
        destination,
        from.x + (to.x - from.x) * progress,
        from.y + (to.y - from.y) * progress,
        radius,
        addedAreaIds
      );
      if (destination.size >= MAX_SCENARIO_AREA_BRUSH_AREAS) return addedAreaIds;
    }
    return addedAreaIds;
  }

  private appendCircle(
    destination: Set<number>,
    centerX: number,
    centerY: number,
    radius: number,
    addedAreaIds: number[]
  ): void {
    const gridSize = this.patch.gridSize;
    const baseColumn = Math.floor(centerX / gridSize);
    const baseRow = Math.floor(centerY / gridSize);
    const columns = Math.ceil(this.patch.mapWidth / gridSize);
    const rows = Math.ceil(this.patch.mapHeight / gridSize);
    const expandedRadius = radius + Math.SQRT2 * gridSize;
    const cellRadius = Math.ceil(expandedRadius / gridSize);
    const expandedSquared = expandedRadius * expandedRadius;
    
    for (const chunk of this.patch.chunks) {
      const chunkColumn = Math.floor(chunk.worldX / gridSize);
      const chunkRow = Math.floor(chunk.worldY / gridSize);
      const left = Math.max(0, chunkColumn, baseColumn - cellRadius);
      const right = Math.min(columns - 1, chunkColumn + chunk.cellWidth - 1, baseColumn + cellRadius);
      const top = Math.max(0, chunkRow, baseRow - cellRadius);
      const bottom = Math.min(rows - 1, chunkRow + chunk.cellHeight - 1, baseRow + cellRadius);
      if (left > right || top > bottom) continue;
      for (let row = top; row <= bottom; row += 1) {
        const dy = (row - baseRow) * gridSize;
        const remaining = expandedSquared - dy * dy;
        if (remaining < 0) continue;
        const span = Math.floor(Math.sqrt(remaining) / gridSize);
        const start = Math.max(left, baseColumn - span);
        const end = Math.min(right, baseColumn + span);
        let index = (row - chunkRow) * chunk.cellWidth + start - chunkColumn;
        for (let column = start; column <= end; column += 1, index += 1) {
          const areaId = chunk.areaIds[index] ?? -1;
          if (areaId >= 0 && !destination.has(areaId)) {
            destination.add(areaId);
            addedAreaIds.push(areaId);
          }
          if (destination.size >= MAX_SCENARIO_AREA_BRUSH_AREAS) return;
        }
      }
    }
  }
}

export function scenarioAreaBrushPointThreshold(gridSize: number, radius: number): number {
  return Math.max(gridSize / 2, radius * 0.06);
}

function validPoint(point: ViewportPoint): boolean {
  return Number.isFinite(point.x) && Number.isFinite(point.y);
}
