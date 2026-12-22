import { FLAG_ARMY_GAP, type FlagPoint, type FlagRect } from './flag-placement';

export interface FixedObjectSlot {
  contained: FlagRect;
  collision: FlagRect;
  collisionParts?: readonly FlagRect[];
  preferred: FlagPoint;
  overflowWeight?: number;
  keepInside?: boolean;
  preserveSize?: boolean;
}

export interface FixedObjectPlacement extends FlagPoint { scale?: number; scaleX?: number; scaleY?: number }

export function fixedObjectBounds(footprint: FlagRect, position: FlagPoint): FlagRect {
  return { ...footprint, x: position.x + footprint.x, y: position.y + footprint.y };
}


export function fixedFootprintParts(rectangles: readonly FlagRect[]): FlagRect[] {
  const valid = rectangles.filter(r => r.width > 0 && r.height > 0);
  const ys = [...new Set(valid.flatMap(r => [r.y, r.y + r.height]))].sort((a, b) => a - b);
  const result: FlagRect[] = [];
  for (let i = 1; i < ys.length; i++) {
    const top = ys[i - 1]!, bottom = ys[i]!;
    const spans = valid.filter(r => r.y <= top && r.y + r.height >= bottom).sort((a, b) => a.x - b.x);
    const merged: FlagRect[] = [];
    for (const r of spans) {
      const last = merged.at(-1);
      if (last && r.x <= last.x + last.width) last.width = Math.max(last.x + last.width, r.x + r.width) - last.x;
      else merged.push({ x: r.x, y: top, width: r.width, height: bottom - top });
    }
    for (const r of merged) {
      const previous = result.find(p => p.x === r.x && p.width === r.width && p.y + p.height === top);
      if (previous) previous.height += r.height;
      else result.push(r);
    }
  }
  return result;
}

function anchorRegions(regions: readonly FlagRect[], footprint: FlagRect): FlagRect[] {
  return regions.flatMap(r => {
    const x = Math.max(r.x, r.x - footprint.x), y = Math.max(r.y, r.y - footprint.y);
    const right = Math.min(r.x + r.width, r.x + r.width - footprint.x - footprint.width);
    const bottom = Math.min(r.y + r.height, r.y + r.height - footprint.y - footprint.height);
    return x <= right && y <= bottom ? [{ x, y, width: right - x, height: bottom - y }] : [];
  });
}

function nearest(r: FlagRect, p: FlagPoint): FlagPoint {
  return { x: Math.max(r.x, Math.min(p.x, r.x + r.width)), y: Math.max(r.y, Math.min(p.y, r.y + r.height)) };
}
function distance(a: FlagPoint, b: FlagPoint): number { return (a.x - b.x) ** 2 + (a.y - b.y) ** 2; }

function points(regions: readonly FlagRect[], preferred: FlagPoint): FlagPoint[] {
  const unique = new Map<string, FlagPoint>();
  for (const r of regions) {
    const candidates = [nearest(r, preferred), { x: r.x + r.width / 2, y: r.y + r.height / 2 }];
    for (const x of [r.x, r.x + r.width]) for (const y of [r.y, r.y + r.height]) candidates.push({ x, y });
    for (const p of candidates) unique.set(`${p.x}:${p.y}`, p);
  }
  return [...unique.values()].sort((a, b) => distance(a, preferred) - distance(b, preferred) || a.x - b.x || a.y - b.y);
}

function forbidden(part: FlagRect, obstacle: FlagRect): FlagRect {
  return { x: obstacle.x - part.x - part.width - FLAG_ARMY_GAP,
    y: obstacle.y - part.y - part.height - FLAG_ARMY_GAP,
    width: obstacle.width + part.width + 2 * FLAG_ARMY_GAP,
    height: obstacle.height + part.height + 2 * FLAG_ARMY_GAP };
}


function subtract(regions: readonly FlagRect[], block: FlagRect): FlagRect[] {
  const result: FlagRect[] = [];
  for (const r of regions) {
    const right = r.x + r.width, bottom = r.y + r.height, br = block.x + block.width, bb = block.y + block.height;
    if (right <= block.x || r.x >= br || bottom <= block.y || r.y >= bb) { result.push(r); continue; }
    const add = (x: number, y: number, endX: number, endY: number) => {
      if (x <= endX && y <= endY) result.push({ x, y, width: endX - x, height: endY - y });
    };
    add(r.x, r.y, Math.min(right, block.x), bottom);
    add(Math.max(r.x, br), r.y, right, bottom);
    add(Math.max(r.x, block.x), r.y, Math.min(right, br), Math.min(bottom, block.y));
    add(Math.max(r.x, block.x), Math.max(r.y, bb), Math.min(right, br), bottom);
  }
  return result;
}

function avoid(regions: readonly FlagRect[], parts: readonly FlagRect[], obstacles: readonly FlagRect[]): FlagRect[] {
  let free = [...regions];
  for (const obstacle of obstacles) for (const part of parts) {
    free = subtract(free, forbidden(part, obstacle));
    if (!free.length) return free;
  }
  return free;
}

function overlap(parts: readonly FlagRect[], position: FlagPoint, obstacles: readonly FlagRect[]): number {
  let total = 0;
  for (const part of parts) for (const obstacle of obstacles) {
    const b = forbidden(part, obstacle);
    const dx = Math.min(position.x - b.x, b.x + b.width - position.x, part.width + FLAG_ARMY_GAP, obstacle.width + FLAG_ARMY_GAP);
    const dy = Math.min(position.y - b.y, b.y + b.height - position.y, part.height + FLAG_ARMY_GAP, obstacle.height + FLAG_ARMY_GAP);
    total += Math.max(0, dx) * Math.max(0, dy);
  }
  return total;
}

function overflow(regions: readonly FlagRect[], footprint: FlagRect, position: FlagPoint): number {
  const b = fixedObjectBounds(footprint, position);
  let covered = 0;
  for (const r of regions) covered = Math.max(covered,
    Math.max(0, Math.min(b.x + b.width, r.x + r.width) - Math.max(b.x, r.x))
    * Math.max(0, Math.min(b.y + b.height, r.y + r.height) - Math.max(b.y, r.y)));
  return Math.max(0, b.width * b.height - covered);
}

function fitSlot(regions: readonly FlagRect[], slot: FixedObjectSlot) {
  const original = anchorRegions(regions, slot.contained);
  if (original.length) return { slot, domains: original, scale: 1 };
  const b = slot.contained;
  if (slot.preserveSize) {
    
    const domains = regions.map(r => {
      const a = nearest(r, { x: Math.min(r.x - b.x, r.x + r.width - b.x - b.width),
        y: Math.min(r.y - b.y, r.y + r.height - b.y - b.height) });
      const z = nearest(r, { x: Math.max(r.x - b.x, r.x + r.width - b.x - b.width),
        y: Math.max(r.y - b.y, r.y + r.height - b.y - b.height) });
      return { ...a, width: z.x - a.x, height: z.y - a.y };
    });
    const costs = domains.map((r, i) => overflow([regions[i]!], b, nearest(r, slot.preferred)));
    const minimum = Math.min(...costs);
    return { slot, domains: domains.filter((_, i) => costs[i]! <= minimum + 0.001), scale: 1 };
  }
  const width = Math.max(0, b.x + b.width) - Math.min(0, b.x);
  const height = Math.max(0, b.y + b.height) - Math.min(0, b.y);
  let scale = 0;
  for (const r of regions) {
    
    const inset = Math.min(0.125, r.width / 4, r.height / 4);
    scale = Math.max(scale, Math.min(1, width > 0 ? (r.width - 2 * inset) / width : 1,
      height > 0 ? (r.height - 2 * inset) / height : 1));
  }
  const scaled = (r: FlagRect): FlagRect => ({ x: r.x * scale, y: r.y * scale, width: r.width * scale, height: r.height * scale });
  const parts = (slot.collisionParts ?? [slot.collision]).map(scaled);
  const collision = parts.reduce((a, r) => {
    const x = Math.min(a.x, r.x), y = Math.min(a.y, r.y);
    return { x, y, width: Math.max(a.x + a.width, r.x + r.width) - x,
      height: Math.max(a.y + a.height, r.y + r.height) - y };
  }, scaled(slot.collision));
  const fitted = { ...slot, contained: scaled(b), collision, collisionParts: fixedFootprintParts(parts) };
  const domains = anchorRegions(regions, fitted.contained);
  if (!(scale > 0) || !domains.length) throw new Error('地块缺少有效的对象内置区域');
  return { slot: fitted, domains, scale };
}

function better(a: readonly number[], b: readonly number[]): boolean {
  for (let i = 0; i < a.length; i++) if (Math.abs(a[i]! - b[i]!) > 0.001) return a[i]! < b[i]!;
  return false;
}
function freedom(regions: readonly FlagRect[]): number {
  return regions.reduce((sum, r) => sum + (r.width + 1) * (r.height + 1), 0);
}


function search(domains: readonly FlagRect[][], slots: readonly FixedObjectSlot[], parts: readonly FlagRect[][]): FlagPoint[] | null {
  const positions: (FlagPoint | undefined)[] = slots.map(() => undefined);
  let remaining = 1024;
  const visit = (free: readonly FlagRect[][], depth: number): boolean => {
    if (depth === slots.length) return true;
    if (remaining <= 0) return false;
    let selected = -1, smallest = Infinity;
    for (let i = 0; i < slots.length; i++) if (!positions[i]) {
      if (!free[i]!.length) return false;
      const value = freedom(free[i]!) / Math.max(1, slots[i]!.collision.width * slots[i]!.collision.height);
      if (value < smallest) { selected = i; smallest = value; }
    }
    for (const p of points(free[selected]!, slots[selected]!.preferred)) {
      if (--remaining < 0) return false;
      const obstacles = parts[selected]!.map(part => fixedObjectBounds(part, p));
      const next = [...free];
      let valid = true;
      for (let i = 0; i < slots.length; i++) if (i !== selected && !positions[i]) {
        next[i] = avoid(free[i]!, parts[i]!, obstacles);
        if (!next[i]!.length) { valid = false; break; }
      }
      if (!valid) continue;
      positions[selected] = p;
      if (visit(next, depth + 1)) return true;
      positions[selected] = undefined;
      if (remaining < 0) break;
    }
    return false;
  };
  return visit(domains, 0) ? positions as FlagPoint[] : null;
}


function bestEffort(regions: readonly FlagRect[], domains: readonly FlagRect[][],
  slots: readonly FixedObjectSlot[], parts: readonly FlagRect[][]): FlagPoint[] {
  const score = (positions: readonly FlagPoint[]) => {
    let collisions = 0, outside = 0, travel = 0;
    const blocked: FlagRect[] = [];
    slots.forEach((slot, i) => {
      const p = positions[i]!;
      collisions += overlap(parts[i]!, p, blocked);
      outside += overflow(regions, slot.contained, p);
      travel += distance(p, slot.preferred);
      blocked.push(...parts[i]!.map(part => fixedObjectBounds(part, p)));
    });
    return [collisions, outside, travel];
  };
  const choose = (i: number, obstacles: readonly FlagRect[]): FlagPoint => {
    const slot = slots[i]!, candidates = points(domains[i]!, slot.preferred);
    for (const r of domains[i]!) for (const part of parts[i]!) for (const obstacle of obstacles) {
      const b = forbidden(part, obstacle), p = nearest(r, slot.preferred);
      for (const x of [b.x, b.x + b.width]) candidates.push(nearest(r, { x, y: p.y }));
      for (const y of [b.y, b.y + b.height]) candidates.push(nearest(r, { x: p.x, y }));
      
      for (const x of [b.x, b.x + b.width]) for (const y of [b.y, b.y + b.height]) candidates.push(nearest(r, { x, y }));
    }
    let best = candidates[0]!, bestScore = [Infinity, Infinity, Infinity];
    for (const p of candidates) {
      const value = [overlap(parts[i]!, p, obstacles), overflow(regions, slot.contained, p), distance(p, slot.preferred)];
      if (better(value, bestScore)) { best = p; bestScore = value; }
    }
    return best;
  };
  const order = slots.map((_, i) => i).sort((a, b) => freedom(domains[a]!) - freedom(domains[b]!) || a - b);
  let best: FlagPoint[] = [], bestScore = [Infinity, Infinity, Infinity];
  for (const indices of [order, [...order].reverse()]) {
    const positions = slots.map(slot => slot.preferred), blocked: FlagRect[] = [];
    for (const i of indices) {
      positions[i] = choose(i, blocked);
      blocked.push(...parts[i]!.map(part => fixedObjectBounds(part, positions[i]!)));
    }
    let value = score(positions);
    for (let pass = 0; pass < 3 && value[0]! > 0.001; pass++) {
      let changed = false;
      for (const i of indices) {
        const obstacles = parts.flatMap((shape, j) => i === j ? [] : shape.map(part => fixedObjectBounds(part, positions[j]!)));
        const old = positions[i]!;
        positions[i] = choose(i, obstacles);
        const candidate = score(positions);
        if (better(candidate, value)) { value = candidate; changed = true; }
        else positions[i] = old;
      }
      if (!changed) break;
    }
    if (better(value, bestScore)) { best = positions; bestScore = value; }
  }
  return best;
}

export function packFixedMapObjects(regions: readonly FlagRect[], slots: readonly FixedObjectSlot[], _boundary?: FlagRect): FixedObjectPlacement[] {
  if (!regions.length || !slots.length) return slots.map(slot => ({ ...slot.preferred, scale: 1 }));
  const fitted = slots.map(slot => fitSlot(regions, slot));
  const shapes = fitted.map(value => value.slot), inside = fitted.map(value => value.domains);
  const parts = shapes.map(slot => [...(slot.collisionParts ?? [slot.collision])].filter(r => r.width > 0 && r.height > 0));
  
  const positions = search(inside, shapes, parts) ?? bestEffort(regions, inside, shapes, parts);
  return positions.map((p, i) => ({ ...p, scale: fitted[i]!.scale }));
}

export function constrainFixedMapObjects(regions: readonly FlagRect[], slots: readonly FixedObjectSlot[], previous: readonly FlagPoint[]): FixedObjectPlacement[] {
  if (!regions.length) return previous.map(p => ({ ...p, scale: 1 }));
  return slots.map((slot, i) => {
    const fitted = fitSlot(regions, slot), preferred = previous[i]!;
    let best = nearest(fitted.domains[0]!, preferred);
    for (const r of fitted.domains) {
      const candidate = nearest(r, preferred);
      if (distance(candidate, preferred) < distance(best, preferred)) best = candidate;
    }
    return { ...best, scale: fitted.scale };
  });
}
