import type { ViewportArea } from '../services/viewport-patch';
import { FLAG_WIDTH, FLAG_HEIGHT, type FlagRect } from './flag-placement';
import { constrainFixedMapObjects, packFixedMapObjects, type FixedObjectSlot, type FixedObjectPlacement } from './fixed-map-object-packing';

export interface FixedLayout {
  army: FixedObjectPlacement;
  construction: FixedObjectPlacement;
  installation: FixedObjectPlacement;
  flag: FixedObjectPlacement;
  resources: ReadonlyMap<string, FixedObjectPlacement>;
}
export interface LayoutShapes {
  base: FlagRect;
  body: FlagRect;
  bodyParts?: FlagRect[];
  construction: FlagRect;
  installation: FlagRect;
  resource: FlagRect;
}
export type LayoutArea = Pick<ViewportArea, 'anchors' | 'flagRegions'> & Partial<Pick<ViewportArea, 'bounds'>>;

export function resolveFixedLayout(shapes: LayoutShapes, area: LayoutArea, flagScale: number, resourceIds: readonly string[], previous?: FixedLayout): FixedLayout {
  const regions = area.flagRegions ?? [];
  const flag = { x: -FLAG_WIDTH * flagScale / 2, y: -FLAG_HEIGHT * flagScale,
    width: FLAG_WIDTH * flagScale, height: FLAG_HEIGHT * flagScale };
  const slots: FixedObjectSlot[] = [
    { contained: shapes.base, collision: shapes.body, collisionParts: shapes.bodyParts, preferred: area.anchors.army, preserveSize: true },
    { contained: shapes.construction, collision: shapes.construction, preferred: area.anchors.construction, preserveSize: true },
    { contained: shapes.installation, collision: shapes.installation, preferred: area.anchors.installation, preserveSize: true },
    { contained: flag, collision: flag, preferred: area.anchors.construction, preserveSize: true },
    ...resourceIds.map(() => ({ contained: shapes.resource, collision: shapes.resource, preferred: area.anchors.construction, preserveSize: true }))
  ];
  const positions = previous ? constrainFixedMapObjects(regions, slots,
    [previous.army, previous.construction, previous.installation, previous.flag,
      ...resourceIds.map(id => previous.resources.get(id) ?? area.anchors.construction)])
    : packFixedMapObjects(regions, slots, area.bounds);
  return { army: positions[0]!, construction: positions[1]!, installation: positions[2]!, flag: positions[3]!,
    resources: new Map(resourceIds.map((id, i) => [id, positions[i + 4]!])) };
}
