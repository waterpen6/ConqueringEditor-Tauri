import type { CanonicalCountryVisualAtlas, CanonicalArmyDefinitionCatalog } from '../types/contracts';
import type { ViewportArea } from '../services/viewport-patch';
import { shallowRef, toRaw } from 'vue';
import { spriteBounds, type FlagRect } from './flag-placement';
import { fixedFootprintParts } from './fixed-map-object-packing';
import { resolveFixedLayout, type FixedLayout, type LayoutArea, type LayoutShapes } from './fixed-map-object-resolver';

interface LayoutProfile extends LayoutShapes {
  namespace: string;
  layouts: Map<string, FixedLayout>;
  asynchronous: boolean;
}
export interface FixedLayoutLookup {
  (area: ViewportArea): FixedLayout;
  prepare(areas: readonly ViewportArea[], signal?: AbortSignal): Promise<void>;
}
const profiles = new WeakMap<CanonicalCountryVisualAtlas, Map<string, LayoutProfile>>();
const completedProfiles = new WeakMap<Map<string, LayoutProfile>, LayoutProfile>();


const MAX_CACHED_LAYOUTS = 50_000;
export const fixedMapLayoutRevision = shallowRef(0);
export const fixedMapLayoutError = shallowRef('');
let worker: Worker | null = null;
let requestId = 0;
interface LayoutJob { cache: Map<string, LayoutProfile>; profile: LayoutProfile; flagScale: number; resourceIds: string[]; areas: Map<string, LayoutArea> }
const queued = new Map<LayoutProfile, LayoutJob>();
let active: { id: number; cache: Map<string, LayoutProfile>; profile: LayoutProfile } | null = null;
let scheduled = false;

function queueLayout(cache: Map<string, LayoutProfile>, profile: LayoutProfile, key: string, area: ViewportArea, flagScale: number, resourceIds: readonly string[]): void {
  for (const [candidate, job] of queued) {
    if (candidate !== profile && job.cache === cache && candidate.namespace === profile.namespace) queued.delete(candidate);
  }
  let job = queued.get(profile);
  if (!job) { job = { cache, profile, flagScale, resourceIds: [...resourceIds], areas: new Map() }; queued.set(profile, job); }
  job.areas.set(key, { anchors: toRaw(area.anchors), flagRegions: toRaw(area.flagRegions), bounds: toRaw(area.bounds) });
  scheduleLayout();
}

function scheduleLayout(): void {
  if (scheduled) return;
  scheduled = true;
  setTimeout(() => {
    scheduled = false;
    if (active) return;
    const job = queued.values().next().value;
    if (!job) return;
    queued.delete(job.profile);
    for (const key of job.areas.keys()) if (job.profile.layouts.has(key)) job.areas.delete(key);
    if (!job.areas.size) { scheduleLayout(); return; }
    dispatchLayout(job);
  }, 0);
}

function dispatchLayout(job: LayoutJob, attempt = 0): void {
    const id = ++requestId;
    active = { id, cache: job.cache, profile: job.profile };
    fixedMapLayoutError.value = '';
    const fail = (cause: unknown) => {
      if (active?.id !== id) return;
      console.error('Fixed map object layout failed', cause);
      active = null;
      worker?.terminate(); worker = null;
      if (attempt === 0) dispatchLayout(job, 1);
      else {
        fixedMapLayoutError.value = '对象位置更新失败，当前保留上一次布局。请再次调整倍率重试。';
        scheduleLayout();
      }
    };
    try {
      worker ??= new Worker(new URL('./fixed-map-object-layout.worker.ts', import.meta.url), { type: 'module' });
      worker.onmessage = (event: MessageEvent<{ id: number; layouts: [string, FixedLayout][] }>) => {
        if (event.data.id !== active?.id) return;
        const target = active.profile;
        for (const [key, layout] of event.data.layouts) {
          if (target.layouts.size >= MAX_CACHED_LAYOUTS && !target.layouts.has(key)) target.layouts.delete(target.layouts.keys().next().value!);
          target.layouts.set(key, layout);
        }
        completedProfiles.set(active.cache, target);
        active = null;
        fixedMapLayoutRevision.value++;
        scheduleLayout();
      };
      worker.onerror = event => fail(event.message);
      worker.onmessageerror = () => fail('Invalid layout worker message');
    const { base, body, bodyParts, construction, installation, resource } = job.profile;
    worker.postMessage({ id, shapes: { base, body, bodyParts, construction, installation, resource },
      flagScale: job.flagScale, resourceIds: job.resourceIds, areas: [...job.areas] });
    } catch (cause) { fail(cause); }
}

function union(bounds: FlagRect[]): FlagRect {
  if (!bounds.length) return { x: 0, y: 0, width: 0, height: 0 };
  const x = Math.min(...bounds.map(b => b.x)), y = Math.min(...bounds.map(b => b.y));
  return { x, y, width: Math.max(...bounds.map(b => b.x + b.width)) - x,
    height: Math.max(...bounds.map(b => b.y + b.height)) - y };
}



export function createFixedMapObjectLayout(atlas: CanonicalCountryVisualAtlas,
  armyScale: number, constructionScale: number, buildingScale: number, flagScale: number,
  resourceIds: readonly string[], definitions?: CanonicalArmyDefinitionCatalog | null, namespace = ''): FixedLayoutLookup {
  atlas = toRaw(atlas);
  definitions = toRaw(definitions);
  let cache = profiles.get(atlas);
  if (!cache) { cache = new Map(); profiles.set(atlas, cache); }
  const explicitSprites = [...new Set(definitions?.groups.flatMap(group => group.definitions
    .flatMap(definition => definition.attributes.sprite?.trim() ? [definition.attributes.sprite.trim()] : [])) ?? [])].sort();
  const profileKey = JSON.stringify([namespace, armyScale, constructionScale, buildingScale, flagScale, resourceIds, explicitSprites]);
  let profile = cache.get(profileKey);
  if (!profile) {
    const pixelScale = atlas.descriptorFile.toLowerCase().includes('_hd.') ? 0.5 : 1;
    const bounds = (pattern: RegExp, scale: number) => atlas.sprites.filter(s => pattern.test(s.name))
      .map(s => spriteBounds({ x: 0, y: 0 }, s, scale * pixelScale));
    const cities = atlas.sprites.filter(s => /^buildmark_city_[1-4]\.png$/.test(s.name));
    const width = Math.max(40.5 * constructionScale, ...cities.map(s => s.width * constructionScale * pixelScale));
    const height = Math.max(45.5 * constructionScale, ...cities.map(s => s.height * constructionScale * pixelScale));
    const base = union(bounds(/^unitbase_gray_[1-4]\.png$/, armyScale));
    const models = atlas.sprites.filter(s => explicitSprites.includes(s.name)
      || /^(soldier|panzer|cannon|rocketlauncher|tank|heavytank|eliteinfantry|destroyer|cruiser|battleship|aircraftcarrier)_.*\.png$/.test(s.name)
      || s.name === 'transportship.png');
    const bodyParts = fixedFootprintParts([base, { x: -30 * armyScale, y: -29 * armyScale, width: 64 * armyScale, height: 31 * armyScale },
      ...models.flatMap(s => [-1, 1].flatMap(direction => [10, 17].map(offset =>
        spriteBounds({ x: 0, y: -offset * armyScale }, s, direction * armyScale * pixelScale, armyScale * pixelScale))))]);
    profile = {
      namespace,
      base, body: union(bodyParts), bodyParts,
      construction: union([...bounds(/^buildmark_(city_[1-4]|factory_[1-3]|airport)\.png$/, constructionScale),
        ...bounds(/^buildmark_port\.png$/, buildingScale)]),
      installation: union(bounds(/^buildmark_(fortress|wire|aagun|radar)\.png$/, buildingScale)),
      resource: { x: -width / 2, y: -height / 2, width, height }, layouts: new Map(),
      asynchronous: typeof Worker !== 'undefined' && completedProfiles.has(cache)
    };
    if (cache.size >= 8) cache.delete(cache.keys().next().value!);
    cache.set(profileKey, profile);
  }
  const selected = profile;
  const previousProfiles = [completedProfiles.get(cache), ...[...cache.values()].reverse()].filter(p => p && p !== selected);
  const lookup = (area: ViewportArea) => {
    area = toRaw(area);
    const key = JSON.stringify([area.anchors, area.flagRegions, area.bounds]);
    const cached = selected.layouts.get(key);
    if (cached) return cached;
    let previous: FixedLayout | undefined;
    if (selected.asynchronous) for (const candidate of previousProfiles) {
      previous = candidate!.layouts.get(key);
      if (previous) break;
    }
    if (previous) {
      queueLayout(cache!, selected, key, area, flagScale, resourceIds);
      return resolveFixedLayout(selected, area, flagScale, resourceIds, previous);
    }
    const layout = resolveFixedLayout(selected, area, flagScale, resourceIds);
    if (selected.layouts.size >= MAX_CACHED_LAYOUTS) selected.layouts.delete(selected.layouts.keys().next().value!);
    selected.layouts.set(key, layout);
    completedProfiles.set(cache!, selected);
    return layout;
  };
  return Object.assign(lookup, {
    async prepare(areas: readonly ViewportArea[], signal?: AbortSignal): Promise<void> {
      if (signal?.aborted) throw signal.reason;
      
      
      if (typeof Worker === 'undefined' || areas.length < 128) return;
      const pending = new Map<string, LayoutArea>();
      for (const area of areas) {
        const raw = toRaw(area);
        const key = JSON.stringify([raw.anchors, raw.flagRegions, raw.bounds]);
        if (!selected.layouts.has(key)) pending.set(key, {
          anchors: toRaw(raw.anchors), flagRegions: toRaw(raw.flagRegions), bounds: toRaw(raw.bounds)
        });
      }
      if (!pending.size) return;
      const entries = [...pending];
      const count = Math.min(4, Math.max(1, Math.floor((navigator.hardwareConcurrency || 4) / 2)), Math.ceil(entries.length / 128));
      const pool: Worker[] = [];
      const removeListeners: (() => void)[] = [];
      const { base, body, bodyParts, construction, installation, resource } = selected;
      try {
        const batches = Array.from({ length: count }, (_, index) => entries.filter((_, item) => item % count === index));
        const results = await Promise.all(batches.map(areas => new Promise<[string, FixedLayout][]>((resolve, reject) => {
          const worker = new Worker(new URL('./fixed-map-object-layout.worker.ts', import.meta.url), { type: 'module' });
          pool.push(worker);
          const id = ++requestId;
          const clean = () => signal?.removeEventListener('abort', abort);
          removeListeners.push(clean);
          const abort = () => { clean(); reject(signal?.reason); };
          signal?.addEventListener('abort', abort, { once: true });
          worker.onmessage = (event: MessageEvent<{ id: number; layouts: [string, FixedLayout][] }>) => {
            clean();
            if (event.data.id !== id || event.data.layouts.length !== areas.length
              || event.data.layouts.some(([key], index) => key !== areas[index]![0])) {
              reject(new Error('初始对象布局回执与请求不一致')); return;
            }
            resolve(event.data.layouts);
          };
          worker.onerror = event => { clean(); reject(new Error(event.message)); };
          worker.onmessageerror = () => { clean(); reject(new Error('初始对象布局消息无效')); };
          try { worker.postMessage({ id, shapes: { base, body, bodyParts, construction, installation, resource },
            flagScale, resourceIds: [...resourceIds], areas, continuous: true }); }
          catch (error) { clean(); reject(error); }
        })));
        if (signal?.aborted) throw signal.reason;
        for (const batch of results) for (const [key, layout] of batch) {
          if (selected.layouts.size >= MAX_CACHED_LAYOUTS && !selected.layouts.has(key)) selected.layouts.delete(selected.layouts.keys().next().value!);
          selected.layouts.set(key, layout);
        }
        completedProfiles.set(cache!, selected);
      } finally {
        for (const clean of removeListeners) clean();
        for (const worker of pool) worker.terminate();
      }
    }
  });
}
