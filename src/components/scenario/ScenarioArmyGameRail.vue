<script setup lang="ts">
import { computed, defineAsyncComponent, onScopeDispose, ref, shallowRef, watch, watchEffect } from 'vue';
import { useWorkspaceStore } from '../../stores/workspace';
import { useMapObjectTuning } from '../../composables/use-map-object-tuning';
import { useArmyVisualDefinition } from '../../composables/use-army-visual-definition';
import { loadManagedImagePreview } from '../../composables/use-managed-image-preview';
import ManagedImagePreviewSource from '../common/ManagedImagePreviewSource.vue';
import { buildArmyDefinitionIndex, resolveIndexedArmyDefinition } from '../../features/armies/model';
import { resolveArmyVisualTarget } from '../../features/country-visuals/model';
import { mergeMapPlacements, type MapTuningTarget } from '../../rendering/map-object-tuning';
import type { ScenarioArmyDraft, MapObjectTransform } from '../../types/contracts';
import type { PreviewImageLease } from '../../services/decoded-preview-image';
const MapObjectTuning = defineAsyncComponent(() => import('../map/MapObjectTuning.vue'));

const props = withDefaults(defineProps<{ armies: readonly ScenarioArmyDraft[]; countryId: string; mapId: number; areaId: number; disabled: boolean;
  draggedIndex?: number | null; dragOffset?: number; collapsed?: boolean;
}>(), { draggedIndex: null, dragOffset: 0, collapsed: false });
const workspace = useWorkspaceStore(), session = useMapObjectTuning()!;
const { resourceKey } = useArmyVisualDefinition(() => props.countryId, () => '');
const canvas = ref<HTMLCanvasElement | null>(null), error = ref(''), retry = ref(0);
const windowHeight = ref(window.innerHeight);
function resize() { windowHeight.value = window.innerHeight; }
window.addEventListener('resize', resize);
onScopeDispose(() => window.removeEventListener('resize', resize));
const atlas = computed(() => workspace.countryVisuals?.atlases.find(a => a.descriptorFile === 'army_hd.xml'));
const frames = computed(() => new Map(atlas.value?.sprites.map(frame => [frame.name, frame])));
const selector = computed(() => workspace.mainHud?.layout.elements.armySelector);
const layout = computed(() => selector.value?.layouts.normal ?? { x: 420, y: 40, width: 60, height: 240 });
const previewZoom = computed(() => Math.min(1.5, 148 / (layout.value.width + 12),
  Math.max(120, windowHeight.value * .48 - 40) / (layout.value.height + 40)));
const view = computed(() => ({ centerX: layout.value.width / 2, centerY: layout.value.height / 2,
  zoom: previewZoom.value, width: 168, height: (layout.value.height + 40) * previewZoom.value }));
const boardBounds = computed(() => selector.value?.asset
  ? { x: 0, y: 0, width: layout.value.width, height: layout.value.height }
  : { x: -6, y: -9, width: 71, height: 264.5 });
const controls = computed(() => {
  const board = boardBounds.value, v = view.value;
  const x = (value: number) => (value - v.centerX) * v.zoom + v.width / 2;
  const y = (value: number) => (value - v.centerY) * v.zoom + v.height / 2;
  const collapseX = x(board.x + board.width) + 6;
  return { width: Math.max(v.width, collapseX + 24),
    collapse: { left: `${props.collapsed ? 0 : collapseX}px`, top: `${y(board.y + board.height / 2)}px` },
    add: { left: `${x(board.x + board.width / 2)}px`, top: `${y((props.armies.length + .5) * layout.value.height / 4)}px` }
  };
});
const boardRequest = { resourceId: 'project-main-hud', selector: { element: 'armySelector', variant: 'normal' } };
const boardStyle = computed(() => {
  const b = boardBounds.value, v = view.value;
  return {
    left: `${(b.x - v.centerX) * v.zoom + v.width / 2}px`,
    top: `${(b.y - v.centerY) * v.zoom + v.height / 2}px`,
    width: `${b.width * v.zoom}px`, height: `${b.height * v.zoom}px`,
    opacity: selector.value?.asset ? 1 : .7
  };
});
const placements = computed(() => mergeMapPlacements(workspace.mapObjectScale?.placements, session.patch.value));
const rows = computed(() => {
  const definitions = buildArmyDefinitionIndex(workspace.armyDefinitions);
  return props.armies.slice(0, 4).flatMap((army, index) => {
    const definition = resolveIndexedArmyDefinition(definitions, [props.countryId, resourceKey.value], army.unitType);
    const visual = resolveArmyVisualTarget(atlas.value ?? null, definition?.armyType ?? army.unitType, resourceKey.value, definition?.attributes.sprite);
    const name = visual?.templateSpriteName ?? visual?.spriteName;
    const frame = name ? frames.value.get(name) : undefined;
    if (!frame) return [];
    return [{ army, definition, frame, index, origin: { x: layout.value.width / 2, y: (index + 1) * layout.value.height / 4 } }];
  });
});
function placement(row: typeof rows.value[number], kind: 'model' | 'health') {
  const fallbackKey = `area:${props.mapId}:${props.areaId}:${kind}`;
  const key = `${fallbackKey}@${row.frame.name}`, typeKey = `type:${row.frame.name}:${kind}`;
  const stored = placements.value[key] ?? placements.value[fallbackKey] ?? placements.value[typeKey];
  const mapTarget = session.mapTargets.value.find(target => target.key === key)
    ?? session.mapTargets.value.find(target => target.areaId === props.areaId && target.kind === 'base');
  const baseline = mapTarget?.transform;
  const transform: MapObjectTransform = stored ?? { x: baseline?.x ?? 0, y: baseline?.y ?? 0,
    originX: baseline?.x ?? 0, originY: baseline?.y ?? 0, scaleX: 1, scaleY: 1 };
  const originX = transform.originX ?? 0, originY = transform.originY ?? 0;
  return { key, fallbackKey, typeKey, transform,
    anchor: { x: row.origin.x - originX, y: row.origin.y - originY },
    x: row.origin.x + transform.x - originX, y: row.origin.y + transform.y - originY };
}
const presentations = computed(() => rows.value.map(row => {
  const model = placement(row, 'model'), health = placement(row, 'health');
  
  const healthScale = Math.min(1, Math.max(1, layout.value.width - 4) / (70 * health.transform.scaleX),
    Math.max(1, layout.value.height / 4 - 4) / (73 * health.transform.scaleY));
  const healthHeight = 20 * health.transform.scaleY * healthScale;
  
  const scale = Math.min(1, Math.max(1, layout.value.width - 4) / (row.frame.width * .5 * model.transform.scaleX),
    Math.max(1, layout.value.height / 4 - 4 - healthHeight) / (row.frame.height * .5 * model.transform.scaleY));
  return { row, model, health,
    modelPreview: { scale, x: row.origin.x,
      y: row.origin.y - 2 - healthHeight + 12 * model.transform.scaleY * scale },
    healthPreview: { scale: healthScale, x: row.origin.x - 5 * health.transform.scaleX * healthScale,
      y: row.origin.y - 2 - 8 * health.transform.scaleY * healthScale } };
}));
const targets = computed<MapTuningTarget[]>(() => presentations.value.flatMap(presentation => (['model', 'health'] as const).flatMap(kind => {
  const { row } = presentation;
  const preview = kind === 'model' ? presentation.modelPreview : presentation.healthPreview;
  const { scale } = preview;
  const frame = kind === 'model' ? row.frame : frames.value.get('hpbar.png');
  if (!frame) return [];
  const value = placement(row, kind), sx = value.transform.scaleX, sy = value.transform.scaleY;
  const bounds = kind === 'model'
    ? { x: value.x - frame.width * .25 * sx, y: value.y - (12 + frame.height * .5) * sy, width: frame.width * .5 * sx, height: frame.height * .5 * sy }
    : { x: value.x + (-30 - frame.referenceX * .5) * sx, y: value.y + (-12 - frame.referenceY * .5) * sy,
      width: frame.width * .5 * sx, height: frame.height * .5 * sy };
  const projectX = (x: number) => preview.x + (x - row.origin.x) * scale;
  const projectY = (y: number) => preview.y + (y - row.origin.y) * scale;
  return [{ ...value, id: `${row.index}:${kind}`, areaId: props.areaId, kind, displayScale: scale,
    anchor: { x: projectX(value.x) - value.transform.x, y: projectY(value.y) - value.transform.y },
    bounds: { x: projectX(bounds.x), y: projectY(bounds.y), width: bounds.width * scale, height: bounds.height * scale },
    label: `第 ${row.index + 1} 层 · ${kind === 'model' ? '兵模' : '血条'}` }];
})));
const armyHits = computed(() => props.armies.map((army, index) => {
  const model = targets.value.find(target => target.id === `${index}:model`);
  const bounds = model?.bounds ?? { x: 0, y: index * layout.value.height / 4,
    width: layout.value.width, height: layout.value.height / 4 };
  const v = view.value;
  const width = Math.max(44, bounds.width * v.zoom), height = Math.max(44, bounds.height * v.zoom);
  return { army, index, missing: !model, style: {
    left: `${(bounds.x + bounds.width / 2 - v.centerX) * v.zoom + v.width / 2 - width / 2}px`,
    top: `${(bounds.y + bounds.height / 2 - v.centerY) * v.zoom + v.height / 2 - height / 2}px`,
    width: `${width}px`, height: `${height}px`
  } };
}));
watch(targets, value => { session.railTargets.value = value; }, { immediate: true });
const names = computed(() => [...new Set(['hpbar.png', 'hpbar_fill.png', 'hpbar_movementmark_e.png',
  ...rows.value.flatMap(row => [row.frame.name,
    ...((row.army.cards & 8) ? [`commander_level_${Math.floor(row.army.level / 3) + 1}_s.png`]
      : row.army.level > 0 ? [`unitlevelmark_${Math.min(4, row.army.level)}.png`] : []),
    ...[0, 1, 2].filter(bit => row.army.cards & (1 << bit)).map(bit => `cardmark_${bit + 1}.png`)])])].filter(name => frames.value.has(name)));
type Loaded = { image: HTMLImageElement; lease: PreviewImageLease };
const images = shallowRef(new Map<string, Loaded>());
let controller: AbortController | null = null;
function clear() { for (const entry of images.value.values()) entry.lease.release(); images.value = new Map(); }
watch(() => [workspace.projectSessionGeneration, workspace.countryVisuals, names.value.join('|'), retry.value], async () => {
  controller?.abort(); const request = new AbortController(); controller = request;
  clear(); error.value = '';
  const revision = workspace.summary?.revision;
  if (revision === undefined) return;
  for (const name of names.value) {
    let lease: PreviewImageLease | undefined;
    try {
      const content = await loadManagedImagePreview(revision, { resourceId: 'project-country-visuals',
        selector: { descriptorFile: 'army_hd.xml', spriteName: name } }, request.signal);
      if (request.signal.aborted) return;
      if (!content.image) throw new Error('游戏图集未返回图片');
      lease = content.image.acquire(); if (lease.ready) await lease.ready;
      const image = new Image(); image.src = lease.url; await image.decode();
      if (request.signal.aborted) { lease.release(); return; }
      images.value = new Map(images.value).set(name, { image, lease });
    } catch (cause) {
      lease?.release(); if (request.signal.aborted) return;
      error.value = `右栏素材读取失败：${cause instanceof Error ? cause.message : String(cause)}`;
    }
  }
}, { immediate: true });
onScopeDispose(() => { controller?.abort(); clear(); });
function sprite(ctx: CanvasRenderingContext2D, name: string, x: number, y: number, sx = 1, sy = 1) {
  const frame = frames.value.get(name), image = images.value.get(name)?.image;
  if (!frame || !image) return;
  ctx.save(); ctx.translate(x, y); ctx.scale(sx, sy);
  ctx.drawImage(image, -frame.referenceX * .5, -frame.referenceY * .5, frame.width * .5, frame.height * .5); ctx.restore();
}
watchEffect(() => {
  const element = canvas.value, v = view.value;
  const loaded = images.value, current = presentations.value;
  
  const values = [...current].sort((a, b) => Number(a.row.index === props.draggedIndex) - Number(b.row.index === props.draggedIndex));
  if (!element) return;
  const density = window.devicePixelRatio || 1;
  element.width = Math.round(v.width * density); element.height = Math.round(v.height * density);
  const ctx = element.getContext('2d'); if (!ctx) return;
  ctx.setTransform(density * v.zoom, 0, 0, density * v.zoom,
    density * (v.width / 2 - v.centerX * v.zoom), density * (v.height / 2 - v.centerY * v.zoom));
  for (const { row, model, health, modelPreview, healthPreview } of values) {
    const dragY = row.index === props.draggedIndex ? props.dragOffset / v.zoom : 0;
    ctx.save();
    ctx.translate(modelPreview.x, modelPreview.y + dragY);
    ctx.scale(modelPreview.scale, modelPreview.scale); ctx.translate(-row.origin.x, -row.origin.y);
    const image = loaded.get(row.frame.name)?.image;
    if (image && session.isVisible('model')) {
      ctx.save(); ctx.translate(model.x, model.y); ctx.scale(-model.transform.scaleX, model.transform.scaleY);
      ctx.drawImage(image, -row.frame.width * .25, -12 - row.frame.height * .5, row.frame.width * .5, row.frame.height * .5); ctx.restore();
    }
    ctx.restore();
    if (!session.isVisible('health')) continue;
    ctx.save(); ctx.translate(healthPreview.x, healthPreview.y + dragY);
    ctx.scale(healthPreview.scale, healthPreview.scale); ctx.translate(-row.origin.x, -row.origin.y);
    ctx.save(); ctx.translate(health.x, health.y); ctx.scale(health.transform.scaleX, health.transform.scaleY);
    sprite(ctx, 'hpbar.png', -30, -12);
    const hp = row.army.hp ?? row.army.strength ?? row.definition?.strength ?? 1;
    const max = Math.max(1, row.army.maxHp ?? row.definition?.strength ?? hp);
    const ratio = Math.max(0, Math.min(1, hp / max));
    const fill = loaded.get('hpbar_fill.png')?.image, frame = frames.value.get('hpbar_fill.png');
    if (fill && frame) {
      
      const tint = document.createElement('canvas'); tint.width = 2; tint.height = frame.height;
      const tintContext = tint.getContext('2d')!;
      tintContext.drawImage(fill, 2, 0, 2, frame.height, 0, 0, 2, frame.height);
      tintContext.globalCompositeOperation = 'source-in';
      const b = hp * 2 <= max ? 255 : 255 - Math.trunc(255 * (2 * Math.min(max, hp) - max) / max);
      const g = hp * 2 <= max ? 255 - Math.trunc(255 * (max - 2 * Math.max(0, hp)) / max) : 255;
      const r = hp * 2 <= max ? 0 : 128 - (b >> 1);
      tintContext.fillStyle = `rgb(${r} ${g} ${b})`;
      tintContext.fillRect(0, 0, 2, frame.height);
      ctx.drawImage(tint, -11 - frame.referenceX * .5 * ratio * 33, -4 - frame.referenceY * .5, ratio * 33, frame.height * .5);
    }
    const movement = row.army.movement ?? row.definition?.movement ?? 0;
    if (movement > 0) {
      ctx.fillStyle = '#ffdf5f'; ctx.font = 'bold 9px sans-serif'; ctx.textAlign = 'left'; ctx.textBaseline = 'alphabetic';
      const text = String(movement), metrics = ctx.measureText(text);
      
      
      const width = metrics.actualBoundingBoxLeft + metrics.actualBoundingBoxRight;
      ctx.save(); ctx.translate(-20, -2.5); ctx.scale(Math.min(1, 11 / Math.max(1, width)), 1);
      ctx.fillText(text, (metrics.actualBoundingBoxLeft - metrics.actualBoundingBoxRight) / 2,
        (metrics.actualBoundingBoxAscent - metrics.actualBoundingBoxDescent) / 2); ctx.restore();
    }
    else sprite(ctx, 'hpbar_movementmark_e.png', -23, -7);
    if (row.army.cards & 8) sprite(ctx, `commander_level_${Math.floor(row.army.level / 3) + 1}_s.png`, 8, -8);
    else if (row.army.level > 0) sprite(ctx, `unitlevelmark_${Math.min(4, row.army.level)}.png`, 8, -8);
    let cardY = -20;
    for (let bit = 0; bit < 3; bit++) if (row.army.cards & (1 << bit)) { sprite(ctx, `cardmark_${bit + 1}.png`, 16, cardY); cardY -= 15; }
    ctx.restore();
    ctx.restore();
  }
});
onScopeDispose(() => {
  if (session.railTargets.value === targets.value) session.railTargets.value = [];
  if (session.surface.value === 'rail') session.surface.value = 'map';
});
</script>

<template>
  <section class="game-army-rail" aria-label="游戏右侧部队栏实际布局"
    :style="{ width: `${collapsed ? 24 : controls.width}px`, minHeight: `${view.height}px` }">
    <div v-show="!collapsed" :id="`army-stack-body-${mapId}-${areaId}`" class="game-army-rail-canvas" :style="{ width: `${view.width}px`, height: `${view.height}px` }">
      <ManagedImagePreviewSource v-if="workspace.mainHud" :key="workspace.projectSessionGeneration"
        class="game-army-rail-board" :style="boardStyle" :request="boardRequest"
        :revision="workspace.summary?.revision" :interactive="false" alt="" loading-label=""
        unavailable-label="右栏背景素材不可用" error-label="右栏背景读取失败" />
      <canvas ref="canvas" :style="{ width: `${view.width}px`, height: `${view.height}px` }" aria-label="按游戏像素坐标绘制的兵模与血条" />
      <template v-if="!session.active.value">
        <slot v-for="hit in armyHits" :key="hit.army.instanceId ?? hit.index" name="army" v-bind="hit" />
      </template>
      <MapObjectTuning :targets="session.keepRailPosition.value ? [] : targets" :view="view"
        :disabled="disabled || session.keepRailPosition.value" :geometry-revision="areaId" surface="rail" />
      <slot v-if="armies.length < 4" name="add" :style="controls.add" />
    </div>
    <slot name="collapse" :style="controls.collapse" />
    <p v-if="error && !collapsed" role="alert">{{ error }} <button type="button" @click="retry++">重新加载</button></p>
  </section>
</template>

<style scoped>
.game-army-rail { position: relative; margin: 0 auto; }
.game-army-rail-canvas { position: relative; }
.game-army-rail-board { position: absolute; pointer-events: none; padding: 0; background: transparent; border: 0; }
.game-army-rail-board :deep(img) { width: 100%; height: 100%; object-fit: fill; }
.game-army-rail-canvas canvas { position: relative; display: block; pointer-events: none; }
.game-army-rail p { font-size: 12px; color: var(--danger); overflow-wrap: anywhere; }
</style>
