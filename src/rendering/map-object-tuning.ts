import type { MapObjectTransform } from '../types/contracts';
import type { ViewportPatch, ViewportPoint } from '../services/viewport-patch';
import type { GameSceneRenderPlan, GameSpriteCommand, ViewportGameScene } from './game-scene-render-plan';
import { spriteBounds, type FlagRect } from './flag-placement';

export type TunableKind = 'base' | 'model' | 'health' | 'construction' | 'installation' | 'flag' | `resource-${string}`;
export const MAP_TUNING_CATEGORIES = [
  { kind: 'model', label: '兵模' }, { kind: 'base', label: '兵模底座' }, { kind: 'health', label: '血条与状态' },
  { kind: 'construction', label: '建筑（含资源建筑）' }, { kind: 'installation', label: '工事' }, { kind: 'flag', label: '旗帜' }
] as const;
export type MapTuningCategory = typeof MAP_TUNING_CATEGORIES[number]['kind'];
export function mapTuningCategory(kind: TunableKind): MapTuningCategory {
  return kind.startsWith('resource-') ? 'construction' : kind as MapTuningCategory;
}
export type MapPlacementPatch = Record<string, MapObjectTransform | null>;
export interface MapTuningTarget {
  id?: string;
  key: string;
  fallbackKey?: string;
  typeKey: string;
  areaId: number;
  kind: TunableKind;
  label: string;
  anchor: ViewportPoint;
  transform: MapObjectTransform;
  bounds: FlagRect;
   
  displayScale?: number;
}
const labels: Record<string, string> = { base: '兵模底座', model: '兵模', health: '血条', construction: '建筑', installation: '工事' };

export function mergeMapPlacements(current: Record<string, MapObjectTransform> | undefined, patch: MapPlacementPatch): Record<string, MapObjectTransform> {
  const result = { ...current };
  for (const [key, value] of Object.entries(patch)) {
    if (value) result[key] = value;
    else delete result[key];
  }
  return result;
}

export function preserveArmyRailPosition(next: MapObjectTransform, previous?: MapObjectTransform): MapObjectTransform {
  
  return { ...next,
    originX: next.x - (previous ? previous.x - (previous.originX ?? 0) : 0),
    originY: next.y - (previous ? previous.y - (previous.originY ?? 0) : 0)
  };
}



export function tuneMapScene(plan: GameSceneRenderPlan, patch: ViewportPatch, scene: ViewportGameScene): GameSceneRenderPlan {
  const atlas = scene.objectAtlas ?? scene.flagAtlas;
  if (!atlas) return plan;
  const placements = scene.mapObjectScale?.placements ?? {};
  const frames = new Map(atlas.sprites.map(frame => [frame.name, frame]));
  const armyAreas = new Map<string, number>();
  for (const area of patch.areas.values()) {
    for (const army of scene.scenario?.areas[String(area.id)]?.armies ?? []) armyAreas.set(army.instanceId, area.id);
  }
  const models = new Map<number, string>();
  for (const sprite of plan.sprites) {
    const id = sprite.hitTarget?.areaId;
    if (id !== undefined && sprite.id === `army-${sprite.hitTarget!.armyInstanceId}`) models.set(id, sprite.spriteName);
  }
  const targets = new Map((plan.tuningTargets ?? []).map(target => [target.key, target]));
  const spriteKinds = new Map<string, MapTuningCategory>();
  const textTransforms = new Map<string, { anchor: ViewportPoint; transform: MapObjectTransform; fit: number }>();
  const sprites = plan.sprites.map((sprite): GameSpriteCommand => {
    
    if (sprite.id.startsWith('flag-')) {
      spriteKinds.set(sprite.id, 'flag');
      return sprite;
    }
    let kind: TunableKind | undefined;
    let areaId: number | undefined;
    if (sprite.id.startsWith('construction-') || sprite.id.startsWith('port-')) {
      kind = 'construction'; areaId = Number(sprite.id.split('-').at(-1));
    } else if (sprite.id.startsWith('installation-')) {
      kind = 'installation'; areaId = Number(sprite.id.split('-').at(-1));
    } else if (sprite.hitTarget) {
      areaId = sprite.hitTarget.areaId;
      kind = sprite.id.startsWith('army-base-') ? 'base' : 'model';
    } else {
      const prefix = ['army-hpbar-', 'army-hp-', 'army-movement-', 'army-level-', 'army-card-'].find(prefix => sprite.id.startsWith(prefix));
      if (prefix) {
        let id = sprite.id.slice(prefix.length);
        if (prefix === 'army-card-') id = id.slice(0, id.lastIndexOf('-'));
        areaId = armyAreas.get(id); kind = 'health';
      }
    }
    if (areaId === undefined || !kind) return sprite;
    spriteKinds.set(sprite.id, mapTuningCategory(kind));
    const area = patch.areas.get(areaId), frame = frames.get(sprite.spriteName);
    if (!area || !frame) return sprite;
    const anchor = area.anchors[kind === 'construction' || kind === 'installation' ? kind : 'army'];
    const typeName = kind === 'model' || kind === 'health' ? models.get(areaId) ?? sprite.spriteName
      : kind === 'base' ? 'unitbase_gray_1.png' : sprite.spriteName;
    const fallbackKey = `area:${patch.mapId}:${areaId}:${kind}`;
    const key = kind === 'base' ? fallbackKey : `${fallbackKey}@${typeName}`;
    const typeKey = `type:${typeName}:${kind}`;
    const stored = placements[key] ?? placements[fallbackKey] ?? placements[typeKey];
    const settings = scene.mapObjectScale;
    const nominalScale = (kind === 'construction'
      ? sprite.id.startsWith('port-') ? settings?.buildingScalePercent : settings?.constructionScalePercent ?? settings?.buildingScalePercent
      : kind === 'installation' ? settings?.buildingScalePercent : settings?.armyScalePercent) ?? 100;
    const fit = Math.abs(sprite.scaleY) / (nominalScale / 100);
    const transform = stored ?? { x: sprite.position.x - anchor.x, y: sprite.position.y - anchor.y,
      originX: sprite.position.x - anchor.x, originY: sprite.position.y - anchor.y, scaleX: fit, scaleY: fit };
    const position = stored ? { x: anchor.x + stored.x, y: anchor.y + stored.y } : sprite.position;
    const result = stored ? { ...sprite, position, offsetX: sprite.offsetX * stored.scaleX / fit, offsetY: sprite.offsetY * stored.scaleY / fit,
      scaleX: sprite.scaleX * stored.scaleX / fit, scaleY: sprite.scaleY * stored.scaleY / fit } : sprite;
    const pixelScale = sprite.atlasDescriptorFile.toLowerCase().includes('_hd.') ? 0.5 : 1;
    const bounds = spriteBounds({ x: result.position.x + result.offsetX, y: result.position.y + result.offsetY },
      sprite.crop ? { ...frame, width: sprite.crop.width, height: sprite.crop.height } : frame,
      result.scaleX * pixelScale, result.scaleY * pixelScale);
    const previous = targets.get(key);
    
    if (!previous || kind !== 'health' || sprite.id.startsWith('army-hpbar-')) {
      const union = previous && kind !== 'health' ? unionRects([previous.bounds, bounds]) : bounds;
      targets.set(key, { key, fallbackKey, typeKey, areaId, kind, label: `${labels[kind]} · #${areaId}`, anchor, transform, bounds: union });
    }
    if (kind === 'health' && stored) {
      const army = scene.scenario?.areas[String(areaId)]?.armies[0];
      if (army) textTransforms.set(`army-movement-${army.instanceId}`, { anchor, transform: stored, fit });
    }
    return result;
  });
  const texts = plan.texts.map(text => {
    const target = textTransforms.get(text.id);
    if (!target) return text;
    return { ...text, position: { x: target.anchor.x + target.transform.x, y: target.anchor.y + target.transform.y },
      offsetX: text.offsetX * target.transform.scaleX / target.fit, offsetY: text.offsetY * target.transform.scaleY / target.fit,
      fontSize: text.fontSize * target.transform.scaleY / target.fit };
  });
  const buildingPositions = new Map(plan.buildingPositions);
  for (const marker of scene.resourceBuildingMarkers ?? []) {
    const area = patch.areas.get(marker.areaId!);
    const fixed = buildingPositions.get(marker.id);
    if (!area || !fixed || !marker.width || !marker.height) continue;
    const kind = marker.id.slice(`resource-${area.id}-`.length);
    const category = `resource-${kind}` as const;
    const anchor = area.anchors.construction;
    const key = `area:${patch.mapId}:${area.id}:${category}`, typeKey = `type:resource-${kind}.png:${category}`;
    const stored = placements[key] ?? placements[typeKey];
    const transform = stored ?? { x: fixed.x - anchor.x, y: fixed.y - anchor.y, originX: fixed.x - anchor.x,
      originY: fixed.y - anchor.y, scaleX: fixed.scale ?? 1, scaleY: fixed.scale ?? 1 };
    const center = { x: anchor.x + transform.x, y: anchor.y + transform.y };
    const width = marker.width * transform.scaleX, height = marker.height * transform.scaleY;
    if (stored) buildingPositions.set(marker.id, { ...center, scaleX: transform.scaleX, scaleY: transform.scaleY });
    targets.set(key, { key, typeKey, kind: category, areaId: area.id, label: `${marker.label ?? '资源建筑'} · #${area.id}`,
      anchor, transform, bounds: { x: center.x - width / 2, y: center.y - height / 2, width, height } });
  }
  const hidden = new Set(scene.hiddenObjectKinds);
  return { ...plan, sprites: sprites.filter(sprite => !hidden.has(spriteKinds.get(sprite.id)!)),
    texts: hidden.has('health') ? texts.filter(text => !text.id.startsWith('army-movement-')) : texts,
    buildingPositions, tuningTargets: [...targets.values()] };
}

export function unionRects(rects: readonly FlagRect[]): FlagRect {
  const x = Math.min(...rects.map(rect => rect.x)), y = Math.min(...rects.map(rect => rect.y));
  return { x, y, width: Math.max(...rects.map(rect => rect.x + rect.width)) - x,
    height: Math.max(...rects.map(rect => rect.y + rect.height)) - y };
}
