export interface FlagRect { x: number; y: number; width: number; height: number }
export interface FlagPoint { x: number; y: number }
export interface FlagSprite { width: number; height: number; referenceX: number; referenceY: number }
export interface FlagPlacement { position: FlagPoint; scale: number }

export const FLAG_EDGE_MARGIN = 8;
export const FLAG_ARMY_GAP = 4;
export const MAX_FLAG_REGIONS = 32;
export const FLAG_WIDTH = 32.5;
export const FLAG_HEIGHT = 57.5;

export function uniformFlagSprite(_sprite: FlagSprite): FlagSprite {
  return { width: FLAG_WIDTH, height: FLAG_HEIGHT,
    referenceX: FLAG_WIDTH / 2, referenceY: FLAG_HEIGHT };
}

export function flagPlacementBounds(region: FlagRect, sprite: FlagSprite, scale: number): FlagRect {
  const bounds = spriteBounds(region, uniformFlagSprite(sprite), scale);
  return { ...bounds, width: bounds.width + region.width, height: bounds.height + region.height };
}

export function intersects(a: FlagRect, b: FlagRect): boolean {
  return a.x < b.x + b.width && a.x + a.width > b.x
    && a.y < b.y + b.height && a.y + a.height > b.y;
}

function contains(a: FlagRect, b: FlagRect): boolean {
  return a.x <= b.x && a.y <= b.y
    && a.x + a.width >= b.x + b.width && a.y + a.height >= b.y + b.height;
}

function retainRegion(regions: FlagRect[], rect: FlagRect, limit = MAX_FLAG_REGIONS): void {
  if (rect.width <= 0 || rect.height <= 0 || regions.some(r => contains(r, rect))) return;
  for (let i = regions.length - 1; i >= 0; --i) if (contains(rect, regions[i]!)) regions.splice(i, 1);
  if (regions.length < limit) { regions.push(rect); return; }
  let smallest = 0;
  for (let i = 1; i < regions.length; ++i)
    if (regions[i]!.width * regions[i]!.height < regions[smallest]!.width * regions[smallest]!.height) smallest = i;
  if (rect.width * rect.height > regions[smallest]!.width * regions[smallest]!.height) regions[smallest] = rect;
}


export function buildFlagRegions(
  cells: ArrayLike<number>, columns: number, rows: number, gridSize: number
): Map<number, FlagRect[]> {
  const result = new Map<number, FlagRect[]>();
  const narrowFallback = new Map<number, FlagRect>();
  const heights = new Uint32Array(columns);
  const stackX = new Uint32Array(columns);
  const stackH = new Uint32Array(columns);
  const margin = Math.max(FLAG_EDGE_MARGIN, gridSize);
  for (let y = 0; y < rows; ++y) {
    const offset = y * columns;
    for (let x = 0; x < columns; ++x) {
      const id = cells[offset + x]!;
      heights[x] = id < 0 ? 0 : y > 0 && cells[offset - columns + x] === id ? heights[x]! + 1 : 1;
    }
    let left = 0;
    while (left < columns) {
      const id = cells[offset + left]!;
      let right = left + 1;
      while (right < columns && cells[offset + right] === id) ++right;
      if (id >= 0) {
        if (!narrowFallback.has(id)) narrowFallback.set(id, {
          x: left * gridSize + gridSize / 4, y: y * gridSize + gridSize / 4,
          width: gridSize / 2, height: gridSize / 2
        });
        let size = 0;
        for (let x = left; x <= right; ++x) {
          const height = x < right ? heights[x]! : 0;
          let start = x;
          while (size > 0 && stackH[size - 1]! > height) {
            --size;
            start = stackX[size]!;
            const rect = { x: start * gridSize + margin, y: (y + 1 - stackH[size]!) * gridSize + margin,
              width: (x - start) * gridSize - margin * 2, height: stackH[size]! * gridSize - margin * 2 };
            if (rect.width > 0 && rect.height > 0) {
              let regions = result.get(id);
              if (!regions) { regions = []; result.set(id, regions); }
              retainRegion(regions, rect);
            }
          }
          if (height > 0 && (size === 0 || stackH[size - 1]! < height)) {
            stackX[size] = start; stackH[size] = height; ++size;
          }
        }
      }
      left = right;
    }
  }
  
  for (const [id, rect] of narrowFallback) if (!result.has(id)) result.set(id, [rect]);
  return result;
}

export function spriteBounds(position: FlagPoint, sprite: FlagSprite, scaleX: number, scaleY = scaleX): FlagRect {
  const x0 = position.x - sprite.referenceX * scaleX;
  const x1 = position.x + (sprite.width - sprite.referenceX) * scaleX;
  const y0 = position.y - sprite.referenceY * scaleY;
  const y1 = position.y + (sprite.height - sprite.referenceY) * scaleY;
  return { x: Math.min(x0, x1), y: Math.min(y0, y1), width: Math.abs(x1 - x0), height: Math.abs(y1 - y0) };
}

export function placeSpriteInsideRegions(
  regions: readonly FlagRect[], sprite: FlagSprite, preferred: FlagPoint, desiredScale: number
): FlagPlacement | null {
  if (!(sprite.width > 0 && sprite.height > 0 && desiredScale > 0)) return null;
  let best: FlagPlacement | null = null;
  let bestDistance = Infinity;
  const original = spriteBounds({ x: 0, y: 0 }, sprite, desiredScale);
  const spanWidth = Math.max(0, original.x + original.width) - Math.min(0, original.x);
  const spanHeight = Math.max(0, original.y + original.height) - Math.min(0, original.y);
  for (const region of regions) {
    const inset = Math.min(0.125, region.width / 4, region.height / 4);
    const fit = spanWidth <= region.width && spanHeight <= region.height ? 1
      : Math.min(1, (region.width - 2 * inset) / spanWidth, (region.height - 2 * inset) / spanHeight);
    if (!(fit > 0)) continue;
    const scale = desiredScale * fit;
    const bounds = spriteBounds({ x: 0, y: 0 }, sprite, scale);
    const left = Math.max(region.x, region.x - bounds.x), top = Math.max(region.y, region.y - bounds.y);
    const right = Math.min(region.x + region.width, region.x + region.width - bounds.x - bounds.width);
    const bottom = Math.min(region.y + region.height, region.y + region.height - bounds.y - bounds.height);
    if (left > right || top > bottom) continue;
    const x = Math.max(left, Math.min(preferred.x, right)), y = Math.max(top, Math.min(preferred.y, bottom));
    const distance = (x - preferred.x) ** 2 + (y - preferred.y) ** 2;
    if (!best || scale > best.scale || (scale === best.scale && distance < bestDistance)) {
      best = { position: { x, y }, scale };
      bestDistance = distance;
    }
  }
  return best;
}


export function placeObjectAvoiding(
  regions: readonly FlagRect[], footprint: FlagRect, preferred: FlagPoint, obstacles: readonly FlagRect[],
  collisionFootprint: FlagRect = footprint, overflowWeight = Infinity
): FlagPoint {
  let best = preferred;
  let bestOverlap = Infinity, bestOverflow = Infinity, bestDistance = Infinity;
  const weightedOverflow = Number.isFinite(overflowWeight);
  let bestCost = weightedOverflow ? bestOverlap + bestOverflow * overflowWeight : bestOverflow;
  const collisionObstacles = collisionFootprint.width > 0 && collisionFootprint.height > 0
    ? obstacles.filter(obstacle => obstacle.width > 0 && obstacle.height > 0) : [];
  for (const region of regions) {
    if (bestCost === 0 && bestOverlap === 0 && (!weightedOverflow || overflowWeight >= 0)) {
      const nearestX = Math.max(region.x, Math.min(preferred.x, region.x + region.width));
      const nearestY = Math.max(region.y, Math.min(preferred.y, region.y + region.height));
      if ((nearestX - preferred.x) ** 2 + (nearestY - preferred.y) ** 2 >= bestDistance) continue;
    }
    for (const contained of [true, false]) {
      const left = region.x - (contained ? footprint.x : 0), top = region.y - (contained ? footprint.y : 0);
      const right = region.x + region.width - (contained ? footprint.x + footprint.width : 0);
      const bottom = region.y + region.height - (contained ? footprint.y + footprint.height : 0);
      
      const clampX = (x: number) => Math.max(region.x, Math.min(region.x + region.width,
        right >= left ? Math.max(left, Math.min(x, right)) : x));
      const clampY = (y: number) => Math.max(region.y, Math.min(region.y + region.height,
        bottom >= top ? Math.max(top, Math.min(y, bottom)) : y));
      const xs = new Set([clampX(preferred.x), clampX(left), clampX(right)]);
      const ys = new Set([clampY(preferred.y), clampY(top), clampY(bottom)]);
      for (const obstacle of obstacles) {
        xs.add(clampX(obstacle.x - FLAG_ARMY_GAP - collisionFootprint.x - collisionFootprint.width));
        xs.add(clampX(obstacle.x + obstacle.width + FLAG_ARMY_GAP - collisionFootprint.x));
        ys.add(clampY(obstacle.y - FLAG_ARMY_GAP - collisionFootprint.y - collisionFootprint.height));
        ys.add(clampY(obstacle.y + obstacle.height + FLAG_ARMY_GAP - collisionFootprint.y));
      }
      const candidatesY = [...ys].map(y => ({
        y,
        coveredHeight: Math.max(0, Math.min(y + footprint.y + footprint.height, region.y + region.height) - Math.max(y + footprint.y, region.y)),
        distance: (y - preferred.y) ** 2,
        overlaps: collisionObstacles.map(obstacle => Math.max(0,
          Math.min(y + collisionFootprint.y + collisionFootprint.height, obstacle.y + obstacle.height)
          - Math.max(y + collisionFootprint.y, obstacle.y) + FLAG_ARMY_GAP))
      }));
      for (const x of xs) {
        const coveredWidth = Math.max(0, Math.min(x + footprint.x + footprint.width, region.x + region.width) - Math.max(x + footprint.x, region.x));
        const collisionX = x + collisionFootprint.x;
        const xDistance = (x - preferred.x) ** 2;
        const overlapsX = collisionObstacles.map(obstacle => Math.max(0,
          Math.min(collisionX + collisionFootprint.width, obstacle.x + obstacle.width) - Math.max(collisionX, obstacle.x) + FLAG_ARMY_GAP));
        for (const candidate of candidatesY) {
          const y = candidate.y;
          const overflow = Math.max(0, footprint.width * footprint.height - coveredWidth * candidate.coveredHeight);
          const distance = xDistance + candidate.distance;
          const lowerCost = weightedOverflow ? overflow * overflowWeight : overflow;
          
          
          if (lowerCost > bestCost || (lowerCost === bestCost && bestOverlap === 0 && distance >= bestDistance)) continue;
          let overlap = 0;
          for (let index = 0; index < overlapsX.length; index++) {
            overlap += overlapsX[index]! * candidate.overlaps[index]!;
          }
          const cost = weightedOverflow ? overlap + overflow * overflowWeight : overflow;
          if (cost < bestCost || (cost === bestCost && (overlap < bestOverlap
            || (overlap === bestOverlap && distance < bestDistance)))) {
            best = { x, y }; bestOverlap = overlap; bestOverflow = overflow; bestDistance = distance;
            bestCost = cost;
            
            
            if (cost === 0 && overlap === 0 && distance === 0) return best;
          }
        }
      }
    }
  }
  return best;
}

export function objectOverlap(a: FlagRect, b: FlagRect): number {
  if (a.width <= 0 || a.height <= 0 || b.width <= 0 || b.height <= 0) return 0;
  return Math.max(0, Math.min(a.x + a.width, b.x + b.width) - Math.max(a.x, b.x) + FLAG_ARMY_GAP)
    * Math.max(0, Math.min(a.y + a.height, b.y + b.height) - Math.max(a.y, b.y) + FLAG_ARMY_GAP);
}

export function placeContainedConstruction(regions: readonly FlagRect[], sprite: FlagSprite,
  anchor: FlagPoint, pixelScale: number, scale: number): FlagPlacement {
  const preferred = {
    x: anchor.x + (sprite.width / 2 - sprite.referenceX) * pixelScale * scale,
    y: anchor.y + (sprite.height / 2 - sprite.referenceY) * pixelScale * scale
  };
  const contained = placeContainedBuildingGrid(regions, preferred, sprite.width * pixelScale * scale,
    sprite.height * pixelScale * scale, 0, 1);
  if (!contained) return { position: anchor, scale };
  const fit = scale * contained.scale;
  return { position: {
    x: contained.position.x + (sprite.referenceX - sprite.width / 2) * pixelScale * fit,
    y: contained.position.y + (sprite.referenceY - sprite.height / 2) * pixelScale * fit
  }, scale: fit };
}

export function placeContainedBuildingGrid(regions: readonly FlagRect[], preferred: FlagPoint,
  width: number, height: number, index: number, count: number): (FlagPlacement & { width: number; height: number }) | null {
  const columns = Math.min(4, Math.ceil(Math.sqrt(count))), rows = Math.ceil(count / columns);
  const gridWidth = columns * width + (columns - 1) * 2, gridHeight = rows * height + (rows - 1) * 2;
  const best = placeSpriteInsideRegions(regions, { width: gridWidth, height: gridHeight,
    referenceX: gridWidth / 2, referenceY: gridHeight / 2 }, preferred, 1);
  if (!best) return null;
  const position = {
    x: best.position.x + (-gridWidth / 2 + width / 2 + index % columns * (width + 2)) * best.scale,
    y: best.position.y + (-gridHeight / 2 + height / 2 + Math.floor(index / columns) * (height + 2)) * best.scale
  };
  return { scale: best.scale, width: width * best.scale, height: height * best.scale, position };
}

export function placeFlag(
  regions: readonly FlagRect[], sprite: FlagSprite, preferred: FlagPoint,
  desiredScale: number, obstacles: readonly FlagRect[]
): FlagPlacement | null {
  if (!(sprite.width > 0 && sprite.height > 0 && desiredScale > 0)) return null;
  const footprint = spriteBounds({ x: 0, y: 0 }, uniformFlagSprite(sprite), desiredScale);
  let best: FlagPlacement | null = null;
  let bestDistance = Infinity;
  
  const blocks = obstacles.map(obstacle => ({
    x: obstacle.x - FLAG_ARMY_GAP - footprint.x - footprint.width,
    y: obstacle.y - FLAG_ARMY_GAP - footprint.y - footprint.height,
    width: obstacle.width + FLAG_ARMY_GAP * 2 + footprint.width,
    height: obstacle.height + FLAG_ARMY_GAP * 2 + footprint.height }))
    .sort((a, b) => a.x - b.x || a.y - b.y || a.width - b.width || a.height - b.height);
  for (const region of regions) {
    let free: FlagRect[] = [region];
    for (const block of blocks) {
      const next: FlagRect[] = [];
      for (const rect of free) {
        if (!intersects(rect, block)) { retainRegion(next, rect); continue; }
        const right = rect.x + rect.width, bottom = rect.y + rect.height;
        retainRegion(next, { ...rect, width: block.x - rect.x });
        retainRegion(next, { ...rect, x: block.x + block.width, width: right - block.x - block.width });
        retainRegion(next, { ...rect, height: block.y - rect.y });
        retainRegion(next, { ...rect, y: block.y + block.height, height: bottom - block.y - block.height });
      }
      free = next;
      if (!free.length) break;
    }
    for (const rect of free) {
      const x = Math.max(rect.x, Math.min(preferred.x, rect.x + rect.width));
      const y = Math.max(rect.y, Math.min(preferred.y, rect.y + rect.height));
      const distance = (x - preferred.x) ** 2 + (y - preferred.y) ** 2;
      if (!best || distance < bestDistance) {
        best = { position: { x, y }, scale: desiredScale }; bestDistance = distance;
      }
    }
  }
  if (best) return best;
  
  let bestOverlap = Infinity;
  for (const region of regions) {
    const xs = [region.x, Math.max(region.x, Math.min(preferred.x, region.x + region.width)), region.x + region.width];
    const ys = [region.y, Math.max(region.y, Math.min(preferred.y, region.y + region.height)), region.y + region.height];
    for (const x of xs) for (const y of ys) {
      const bounds = { ...footprint, x: x + footprint.x, y: y + footprint.y };
      let overlap = 0;
      for (const obstacle of obstacles) {
        overlap += Math.max(0, Math.min(bounds.x + bounds.width, obstacle.x + obstacle.width + FLAG_ARMY_GAP)
          - Math.max(bounds.x, obstacle.x - FLAG_ARMY_GAP))
          * Math.max(0, Math.min(bounds.y + bounds.height, obstacle.y + obstacle.height + FLAG_ARMY_GAP)
          - Math.max(bounds.y, obstacle.y - FLAG_ARMY_GAP));
      }
      const distance = (x - preferred.x) ** 2 + (y - preferred.y) ** 2;
      if (overlap < bestOverlap || (overlap === bestOverlap && distance < bestDistance)) {
        best = { position: { x, y }, scale: desiredScale };
        bestOverlap = overlap;
        bestDistance = distance;
      }
    }
  }
  return best;
}

export class FlagObstacleIndex {
  private readonly buckets = new Map<string, FlagRect[]>();
  private readonly large: FlagRect[] = [];
  private readonly all: FlagRect[] = [];
  private readonly cellSize = 128;

  add(rect: FlagRect): void {
    this.all.push(rect);
    const [left, top, right, bottom] = this.cells(rect);
    if ((right - left + 1) * (bottom - top + 1) > 256) { this.large.push(rect); return; }
    for (let y = top; y <= bottom; ++y) for (let x = left; x <= right; ++x) {
      const key = `${x}:${y}`;
      const bucket = this.buckets.get(key);
      if (bucket) bucket.push(rect); else this.buckets.set(key, [rect]);
    }
  }

  query(regions: readonly FlagRect[]): FlagRect[] {
    const found = new Set<FlagRect>();
    for (const rect of regions) {
      const padded = { x: rect.x - FLAG_ARMY_GAP, y: rect.y - FLAG_ARMY_GAP,
        width: rect.width + FLAG_ARMY_GAP * 2, height: rect.height + FLAG_ARMY_GAP * 2 };
      const [left, top, right, bottom] = this.cells(padded);
      if ((right - left + 1) * (bottom - top + 1) > 256) {
        for (const item of this.all) if (intersects(padded, item)) found.add(item);
      } else {
        for (let y = top; y <= bottom; ++y) for (let x = left; x <= right; ++x)
          for (const item of this.buckets.get(`${x}:${y}`) ?? []) if (intersects(padded, item)) found.add(item);
        for (const item of this.large) if (intersects(padded, item)) found.add(item);
      }
    }
    return [...found].sort((a, b) => a.x - b.x || a.y - b.y || a.width - b.width || a.height - b.height);
  }

  private cells(rect: FlagRect): [number, number, number, number] {
    return [Math.floor(rect.x / this.cellSize), Math.floor(rect.y / this.cellSize),
      Math.floor((rect.x + rect.width) / this.cellSize), Math.floor((rect.y + rect.height) / this.cellSize)];
  }
}
