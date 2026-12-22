import type { RasterCellRun } from "../../types/contracts";

export const RASTER_BRUSH_SIZES = [1, 3, 5] as const;
export const MAX_RASTER_STROKE_CELLS = 65_536;
export const MAX_RASTER_STROKE_RUNS = 4_096;

export type RasterBrushSize = (typeof RASTER_BRUSH_SIZES)[number];

export interface RasterGrid {
  width: number;
  height: number;
  gridSize: number;
}

export interface RasterCell {
  column: number;
  row: number;
  index: number;
}

export function worldPointToRasterCell(
  grid: RasterGrid,
  point: { x: number; y: number }
): RasterCell | null {
  if (
    !Number.isFinite(point.x) ||
    !Number.isFinite(point.y) ||
    grid.gridSize <= 0 ||
    point.x < 0 ||
    point.y < 0 ||
    point.x >= grid.width ||
    point.y >= grid.height
  ) {
    return null;
  }

  const columns = Math.trunc(grid.width / grid.gridSize);
  const rows = Math.trunc(grid.height / grid.gridSize);
  const column = Math.floor(point.x / grid.gridSize);
  const row = Math.floor(point.y / grid.gridSize);
  if (columns <= 0 || rows <= 0 || column >= columns || row >= rows) return null;
  return { column, row, index: row * columns + column };
}

export function appendRasterBrushSegment(
  destination: Set<number>,
  grid: RasterGrid,
  start: RasterCell,
  end: RasterCell,
  brushSize: RasterBrushSize
): void {
  const columns = Math.trunc(grid.width / grid.gridSize);
  const rows = Math.trunc(grid.height / grid.gridSize);
  const radius = Math.floor(brushSize / 2);
  let column = start.column;
  let row = start.row;
  const columnDistance = Math.abs(end.column - start.column);
  const rowDistance = Math.abs(end.row - start.row);
  const columnStep = start.column < end.column ? 1 : -1;
  const rowStep = start.row < end.row ? 1 : -1;
  let error = columnDistance - rowDistance;

  while (true) {
    appendBrushFootprint(destination, columns, rows, column, row, radius);
    if (column === end.column && row === end.row) break;
    const doubledError = error * 2;
    if (doubledError > -rowDistance) {
      error -= rowDistance;
      column += columnStep;
    }
    if (doubledError < columnDistance) {
      error += columnDistance;
      row += rowStep;
    }
  }
}

export function compressRasterCellIndices(indices: Iterable<number>): RasterCellRun[] {
  const sorted = [...new Set(indices)]
    .filter((index) => Number.isSafeInteger(index) && index >= 0)
    .sort((left, right) => left - right);
  const [first, ...remaining] = sorted;
  if (first === undefined) return [];

  const runs: RasterCellRun[] = [];
  let start = first;
  let previous = start;
  for (const index of remaining) {
    if (index === previous + 1) {
      previous = index;
      continue;
    }
    runs.push({ start, length: previous - start + 1 });
    start = index;
    previous = index;
  }
  runs.push({ start, length: previous - start + 1 });
  return runs;
}

function appendBrushFootprint(
  destination: Set<number>,
  columns: number,
  rows: number,
  centerColumn: number,
  centerRow: number,
  radius: number
): void {
  for (let row = centerRow - radius; row <= centerRow + radius; row += 1) {
    if (row < 0 || row >= rows) continue;
    for (let column = centerColumn - radius; column <= centerColumn + radius; column += 1) {
      if (column < 0 || column >= columns) continue;
      destination.add(row * columns + column);
    }
  }
}
