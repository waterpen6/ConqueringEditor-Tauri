<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from 'vue';
import { X } from '@lucide/vue';
import { useWorkspaceStore } from '../../stores/workspace';
import { useMapObjectTuning } from '../../composables/use-map-object-tuning';
import { MAP_TUNING_CATEGORIES, mapTuningCategory, mergeMapPlacements, preserveArmyRailPosition, unionRects, type MapPlacementPatch, type MapTuningTarget, type MapTuningCategory } from '../../rendering/map-object-tuning';
import type { FlagRect } from '../../rendering/flag-placement';
import { armyRuntimeTypeKey } from '../../features/armies/model';
import { useArmyDisplayNames } from '../../composables/use-army-display-names';
import ManagedImageThumbnail from '../common/ManagedImageThumbnail.vue';

const props = withDefaults(defineProps<{
  targets: readonly MapTuningTarget[];
  view: { centerX: number; centerY: number; zoom: number; width: number; height: number };
  disabled: boolean;
  geometryRevision: number;
  surface?: string;
}>(), { surface: 'map' });
const emit = defineEmits<{ selectArea: [areaId: number] }>();
const workspace = useWorkspaceStore();
const { displayArmyName } = useArmyDisplayNames();
const session = useMapObjectTuning()!;
const { patch: pending, syncTypes, keepRailPosition, error, selectedKeys, preview, persist } = session;
const open = computed({ get: () => session.active.value, set: value => {
  session.surface.value = props.surface; session.active.value = value;
} });
const ownsControls = computed(() => session.surface.value === props.surface);
const root = ref<HTMLElement | null>(null);
const referenceKey = ref<string | null>(null);
const corners = ['nw', 'ne', 'se', 'sw'] as const;
type Corner = typeof corners[number];
function projectTargets(targets: readonly MapTuningTarget[]) {
  const values = mergeMapPlacements(workspace.mapObjectScale?.placements, pending.value);
  return targets.map(target => {
    
    if (target.displayScale !== undefined) return target;
    const transform = values[target.key] ?? values[target.fallbackKey ?? target.key] ?? values[target.typeKey];
    if (!transform) return target;
    const sx = transform.scaleX / target.transform.scaleX, sy = transform.scaleY / target.transform.scaleY;
    const oldX = target.anchor.x + target.transform.x, oldY = target.anchor.y + target.transform.y;
    return { ...target, transform, bounds: { x: target.anchor.x + transform.x + (target.bounds.x - oldX) * sx,
      y: target.anchor.y + transform.y + (target.bounds.y - oldY) * sy, width: target.bounds.width * sx, height: target.bounds.height * sy } };
  });
}
const liveTargets = computed(() => projectTargets(props.targets));
const allTargets = computed(() => projectTargets(session.catalogReady.value ? session.catalogTargets.value : []));
const editableTargets = computed(() => props.surface === 'map' && session.catalogReady.value ? allTargets.value : liveTargets.value);
const visible = computed(() => liveTargets.value.filter(target => {
  if (!session.isVisible(target.kind)) return false;
  const rect = screenRect(target.bounds);
  return rect.x + rect.width >= 0 && rect.y + rect.height >= 0 && rect.x <= props.view.width && rect.y <= props.view.height;
}));
const outlines = computed(() => visible.value.filter(target => session.isSelected(target)
  || target.bounds.width * props.view.zoom >= 8 && target.bounds.height * props.view.zoom >= 8));
const categories = computed(() => MAP_TUNING_CATEGORIES.map(category => {
  const targets = allTargets.value.filter(target => mapTuningCategory(target.kind) === category.kind);
  const count = targets.filter(target => session.isSelected(target)).length;
  return { ...category, targets, checked: targets.length > 0 && count === targets.length, indeterminate: count > 0 && count < targets.length };
}));
const armyGroups = computed(() => {
  const groups = new Map<string, { id: string; label: string; targets: MapTuningTarget[]; images: Map<string, MapTuningTarget[]> }>();
  const definitions = workspace.armyDefinitions?.groups.flatMap(group => group.definitions) ?? [];
  for (const target of allTargets.value.filter(target => target.kind === 'model')) {
    const id = session.typeGroup(target.typeKey), runtime = id.startsWith('model:') ? id.slice(6) : '';
    let group = groups.get(id);
    if (!group) {
      const definition = definitions.find(item => armyRuntimeTypeKey(item.armyType) === runtime);
      group = { id, label: definition ? displayArmyName(definition) : target.typeKey.split(':')[1]!, targets: [], images: new Map() };
      groups.set(id, group);
    }
    group.targets.push(target);
    const image = group.images.get(target.typeKey) ?? [];
    image.push(target); group.images.set(target.typeKey, image);
  }
  const status = (targets: readonly MapTuningTarget[]) => {
    const count = targets.filter(target => session.isSelected(target)).length;
    return { checked: count === targets.length, indeterminate: count > 0 && count < targets.length };
  };
  return [...groups.values()].map(group => ({ ...group, ...status(group.targets),
    images: [...group.images].map(([typeKey, targets]) => ({ typeKey, name: typeKey.split(':')[1]!, targets, ...status(targets) })) }));
});
const selected = computed(() => editableTargets.value.filter(target => session.isSelected(target) && session.isVisible(target.kind))
  .sort((a, b) => Number(b.key === referenceKey.value) - Number(a.key === referenceKey.value)));
const bounds = computed(() => selected.value.length ? unionRects(selected.value.map(target => target.bounds)) : null);
let gesture: { pointer: number; element: HTMLElement; x: number; y: number; zoom: number;
  targets: MapTuningTarget[]; bounds: FlagRect; corner?: Corner; uniform: boolean; before: MapPlacementPatch; changed: boolean;
  toggleTarget?: MapTuningTarget; target?: MapTuningTarget; selectionBefore: Set<string>; moved: boolean } | null = null;

function screenRect(rect: FlagRect): FlagRect {
  const view = props.view;
  return { x: (rect.x - view.centerX) * view.zoom + view.width / 2,
    y: (rect.y - view.centerY) * view.zoom + view.height / 2,
    width: rect.width * view.zoom, height: rect.height * view.zoom };
}
function rectStyle(rect: FlagRect) {
  const box = screenRect(rect);
  return { left: `${box.x}px`, top: `${box.y}px`, width: `${Math.max(1, box.width)}px`, height: `${Math.max(1, box.height)}px` };
}
function selectCategory(kind: MapTuningCategory, checked: boolean) {
  if (!checked) { session.clearCategorySelection(kind); return; }
  selectCatalogTargets(allTargets.value.filter(target => mapTuningCategory(target.kind) === kind), true);
}
function selectCatalogTargets(targets: readonly MapTuningTarget[], checked: boolean, expandTypes = true) {
  session.surface.value = 'map';
  session.selectTargets(targets, checked, expandTypes);
}
function transformed(targets: readonly MapTuningTarget[], origin: { x: number; y: number }, dx: number, dy: number, sx: number, sy: number,
  initial = pending.value): MapPlacementPatch {
  if (syncTypes.value && !session.catalogReady.value) throw new Error('全图对象尚未读取完成，请稍候再调整。');
  const patch = { ...initial };
  const synchronized = new Set<string>();
  const changedKeys = new Set<string>();
  const existing = mergeMapPlacements(workspace.mapObjectScale?.placements, initial);
  const selectionBounds = unionRects(targets.map(target => target.bounds));
  for (const target of targets) {
    if (changedKeys.has(target.key)) continue;
    if (syncTypes.value && synchronized.has(target.typeKey)) continue;
    changedKeys.add(target.key);
    const scaleX = target.transform.scaleX * sx, scaleY = target.transform.scaleY * sy;
    if (scaleX < 0.01 || scaleX > 100 || scaleY < 0.01 || scaleY > 100) throw new Error('尺寸倍率必须在 1% 到 10000% 之间。');
    const pivot = syncTypes.value ? {
      x: target.bounds.x + (origin.x - selectionBounds.x) / Math.max(.01, selectionBounds.width) * target.bounds.width,
      y: target.bounds.y + (origin.y - selectionBounds.y) / Math.max(.01, selectionBounds.height) * target.bounds.height
    } : origin;
    const displayScale = target.displayScale ?? 1;
    const value = { ...target.transform, typeKey: target.typeKey,
      x: target.transform.x + ((pivot.x - target.anchor.x - target.transform.x) * (1 - sx) + dx) / displayScale,
      y: target.transform.y + ((pivot.y - target.anchor.y - target.transform.y) * (1 - sy) + dy) / displayScale, scaleX, scaleY };
    const keepRail = keepRailPosition.value && props.surface === 'map' && (target.kind === 'model' || target.kind === 'health');
    if (![value.x, value.y, scaleX, scaleY].every(Number.isFinite)) throw new Error('请输入有效坐标和尺寸。');
    if (syncTypes.value) {
      const types = session.synchronizedTypes(target);
      for (const typeKey of types) {
        synchronized.add(typeKey);
        const next = { ...value, typeKey };
        patch[typeKey] = keepRail ? preserveArmyRailPosition(next, existing[typeKey]) : next;
      }
      for (const [key, current] of Object.entries(existing)) {
        if (!key.startsWith('area:')) continue;
        const suffix = key.split(':').at(-1)!;
        const [kind, sprite] = suffix.split('@');
        if ((current.typeKey && types.has(current.typeKey)) || (sprite && types.has(`type:${sprite}:${kind}`))
          || ((target.kind === 'flag' || target.kind === 'base') && kind === target.kind)) {
          if (!keepRail) patch[key] = null;
          else if (sprite) patch[key] = preserveArmyRailPosition({ ...value, typeKey: `type:${sprite}:${kind}` }, current);
        }
      }
      
      for (const instance of [...liveTargets.value, ...session.knownTargets.value]) if (types.has(instance.typeKey)) {
        if (keepRail) {
          const fallback = instance.fallbackKey ? existing[instance.fallbackKey] : undefined;
          const previous = existing[instance.key] ?? fallback ?? existing[instance.typeKey] ?? instance.transform;
          const next = preserveArmyRailPosition({ ...value, typeKey: instance.typeKey }, previous);
          const typeValue = patch[instance.typeKey]!;
          if (fallback || next.originX !== typeValue.originX || next.originY !== typeValue.originY) patch[instance.key] = next;
          else if (existing[instance.key]) patch[instance.key] = null;
        } else {
          patch[instance.key] = null;
          if (instance.fallbackKey && workspace.mapObjectScale?.placements?.[instance.fallbackKey]) patch[instance.fallbackKey] = null;
        }
      }
    } else patch[target.key] = keepRail ? preserveArmyRailPosition(value, target.transform) : value;
  }
  return patch;
}
function begin(event: PointerEvent, target?: MapTuningTarget, corner?: Corner) {
  if (event.button !== 0 || props.disabled) return;
  session.surface.value = props.surface;
  if (target) referenceKey.value = target.key;
  root.value?.focus({ preventScroll: true });
  if (target && (event.ctrlKey || event.metaKey)) {
    session.selectTargets([target], !session.isSelected(target)); emit('selectArea', target.areaId); event.preventDefault(); return;
  }
  const selectionBefore = new Set(selectedKeys.value);
  const toggleTarget = event.shiftKey && target && !corner ? target : undefined;
  if (target && !toggleTarget && !session.isSelected(target)) selectedKeys.value = session.selectionFor([target], true, new Set());
  const keys = toggleTarget ? session.selectionFor([toggleTarget], true) : selectedKeys.value;
  const targets = editableTargets.value.filter(item => session.isSelected(item, keys) && session.isVisible(item.kind))
    .sort((a, b) => Number(b.key === referenceKey.value) - Number(a.key === referenceKey.value));
  if (!targets.length) return;
  const element = event.currentTarget as HTMLElement;
  root.value?.focus({ preventScroll: true });
  element.setPointerCapture(event.pointerId);
  gesture = { pointer: event.pointerId, element, x: event.clientX, y: event.clientY, zoom: props.view.zoom,
    targets: targets.map(item => ({ ...item, transform: { ...item.transform }, bounds: { ...item.bounds } })),
    bounds: unionRects(targets.map(item => item.bounds)), corner, uniform: event.shiftKey, before: { ...pending.value }, changed: false,
    toggleTarget, target, selectionBefore, moved: false };
  event.preventDefault();
}
function move(event: PointerEvent) {
  const state = gesture;
  if (!state || state.pointer !== event.pointerId) return;
  if (!state.moved && Math.hypot(event.clientX - state.x, event.clientY - state.y) < 4) return;
  if (state.toggleTarget && !state.moved) selectedKeys.value = session.selectionFor([state.toggleTarget], true, state.selectionBefore);
  state.moved = true;
  const dx = (event.clientX - state.x) / state.zoom, dy = (event.clientY - state.y) / state.zoom;
  const rect = state.bounds;
  let origin = { x: rect.x, y: rect.y }, sx = 1, sy = 1, tx = dx, ty = dy;
  if (state.corner) {
    const west = state.corner.includes('w'), north = state.corner.includes('n');
    origin = { x: west ? rect.x + rect.width : rect.x, y: north ? rect.y + rect.height : rect.y };
    sx = Math.max(0.01, 1 + (west ? -dx : dx) / Math.max(0.01, rect.width));
    sy = Math.max(0.01, 1 + (north ? -dy : dy) / Math.max(0.01, rect.height));
    if (event.shiftKey || state.uniform) sx = sy = Math.abs(sx - 1) >= Math.abs(sy - 1) ? sx : sy;
    tx = ty = 0;
  } else if (state.uniform || event.shiftKey) {
    sx = sy = Math.max(0.01, 1 + (dx - dy) / Math.max(1, rect.width, rect.height));
    origin = { x: rect.x + rect.width / 2, y: rect.y + rect.height / 2 }; tx = ty = 0;
  }
  try { preview(transformed(state.targets, origin, tx, ty, sx, sy, state.before)); state.changed = true; error.value = ''; }
  catch (cause) { error.value = String(cause instanceof Error ? cause.message : cause); }
}
function finish(event?: PointerEvent) {
  const state = gesture;
  if (!state || (event && state.pointer !== event.pointerId)) return;
  gesture = null;
  if (state.element.hasPointerCapture(state.pointer)) state.element.releasePointerCapture(state.pointer);
  if (!state.moved && event?.type === 'pointerup') {
    if (state.toggleTarget) session.selectTargets([state.toggleTarget], !session.isSelected(state.toggleTarget, state.selectionBefore));
    if (state.target) emit('selectArea', state.target.areaId);
  }
  if (state.changed) void persist();
}
function cancel() {
  const state = gesture;
  if (!state) return;
  gesture = null;
  if (state.element.hasPointerCapture(state.pointer)) state.element.releasePointerCapture(state.pointer);
  selectedKeys.value = state.selectionBefore;
  preview(state.before);
}
function change(field: 'x' | 'y' | 'width' | 'height', event: Event) {
  if (!bounds.value || props.disabled) return;
  const input = event.target as HTMLInputElement, value = input.valueAsNumber, box = bounds.value;
  if (!Number.isFinite(value) || ((field === 'width' || field === 'height') && value <= 0)) { error.value = '坐标必须有效，宽高必须大于零。'; return; }
  try {
    preview(transformed(selected.value, box, field === 'x' ? value - box.x : 0, field === 'y' ? value - box.y : 0,
      field === 'width' ? value / box.width : 1, field === 'height' ? value / box.height : 1));
    error.value = ''; void persist();
  } catch (cause) { error.value = String(cause instanceof Error ? cause.message : cause); }
}
function keydown(event: KeyboardEvent) {
  if (!open.value || !ownsControls.value) return;
  if (event.target instanceof Element && event.target.closest('input:not([type="checkbox"]), select, textarea, [contenteditable="true"]')) return;
  if (event.key === 'Escape') { if (gesture) cancel(); else open.value = false; event.preventDefault(); return; }
  const vector = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[event.key];
  if (!vector || !bounds.value || props.disabled) return;
  event.preventDefault();
  const step = event.altKey ? 0.1 : event.shiftKey ? 10 : 1;
  try { preview(transformed(selected.value, bounds.value, vector[0]! * step, vector[1]! * step, 1, 1)); void persist(); }
  catch (cause) { error.value = cause instanceof Error ? cause.message : String(cause); }
}
watch(() => props.geometryRevision, () => { cancel(); if (props.surface === 'map') selectedKeys.value = new Set(); });
watch(() => workspace.displayHistoryEpoch, () => { gesture = null; selectedKeys.value = new Set(); });
watch(open, value => { if (!value) finish(); });
watch(keepRailPosition, cancel);
onBeforeUnmount(() => { finish(); });
defineExpose({ keydown });
</script>

<template>
  <div ref="root" class="map-tuning" tabindex="-1" @keydown.stop="keydown" @keyup.stop>
    <template v-if="open">
      <div v-for="target in outlines" :key="target.id ?? target.key" class="map-tuning-box"
        :class="{ selected: session.isSelected(target) }" :style="rectStyle(target.bounds)"
        :title="target.label" @pointerdown.stop="begin($event, target)" @pointermove.stop="move"
        @pointerup.stop="finish" @pointercancel.stop="cancel" @lostpointercapture="finish"
      />
      <div v-if="bounds" class="map-tuning-selection" :style="rectStyle(bounds)">
        <button v-for="corner in corners" :key="corner" type="button" class="map-tuning-handle" :class="corner"
          :aria-label="`从${{ nw: '左上', ne: '右上', se: '右下', sw: '左下' }[corner]}角调整大小`"
          @pointerdown.stop="begin($event, undefined, corner)" @pointermove.stop="move"
          @pointerup.stop="finish" @pointercancel.stop="cancel" @lostpointercapture="finish" />
      </div>
      <Teleport v-if="ownsControls && session.panelHost.value" :to="session.panelHost.value">
      <section class="map-tuning-panel glass-panel" aria-label="微调位置" tabindex="-1" @pointerdown.stop @pointerup.stop @wheel.stop @click.stop @contextmenu.stop @keydown.stop="keydown" @keyup.stop>
        <header><strong>微调位置</strong><button class="icon-button" type="button" aria-label="退出微调" @click="open = false"><X :size="16" /></button></header>
        <p>拖动虚线框移动，方向键移动 1 像素。Shift 点击添加或取消选择；拖动四角变形，Shift 拖动等比缩放。</p>
        <p>{{ keepRailPosition ? '地图坐标（地图像素）；边栏位置保持不变，尺寸仍同步。' : surface === 'rail' ? '右栏坐标（游戏像素）；与地图共用位置和尺寸。' : '地图坐标（地图像素）；与右栏共用位置和尺寸。' }}</p>
        <label class="map-tuning-check"><input v-model="syncTypes" type="checkbox" />同步同类型的尺寸和位置</label>
        <label class="map-tuning-check"><input v-model="keepRailPosition" type="checkbox" />不调整边栏兵模位置</label>
        <p v-if="keepRailPosition">调整地图兵模或血条时，保留边栏当前的位置。取消勾选后，后续位置调整恢复同步。</p>
        <p v-if="syncTypes">同类型跨国家一起选中，按各地块锚点同步位置和尺寸。</p>
        <div v-if="bounds" class="map-tuning-fields">
          <label v-for="field in (['x', 'y', 'width', 'height'] as const)" :key="field">
            {{ { x: 'X 坐标', y: 'Y 坐标', width: '宽度', height: '高度' }[field] }}
            <input type="number" step="0.1" :min="field === 'width' || field === 'height' ? 0.1 : undefined"
              :value="Number(bounds[field].toFixed(2))" :disabled="disabled" @input="change(field, $event)" />
          </label>
        </div>
        <p v-if="selected.length > 1">已选 {{ selected.length }} 项，坐标和宽高对应整个选区。</p>
        <div class="map-tuning-actions"><strong>按类型勾选全图对象</strong>
          <button type="button" class="button button--quiet" @click="selectedKeys = new Set()">清空选择</button></div>
        <p v-if="!session.catalogReady.value && !session.catalogError.value" role="status">正在读取全图对象…</p>
        <p v-if="session.catalogError.value" class="form-error" role="alert">{{ session.catalogError.value }} <button type="button" @click="session.catalogRetry.value++">重新读取</button></p>
        <div class="map-tuning-category-head"><span>类型 / 全图数量</span><span>显示</span></div>
        <div v-for="category in categories" :key="category.kind" class="map-tuning-category">
          <label class="map-tuning-check">
            <input type="checkbox" :checked="category.checked" :indeterminate="category.indeterminate" :disabled="!session.catalogReady.value || !category.targets.length || !session.isVisible(category.kind)"
              :aria-label="`选择整张地图的全部${category.label}`" @change="selectCategory(category.kind, ($event.target as HTMLInputElement).checked)" />
            <span>{{ category.label }} <small>{{ category.targets.length }}</small></span>
          </label>
          <input type="checkbox" :checked="session.isVisible(category.kind)" :aria-label="`显示${category.label}`"
            @change="session.setVisible(category.kind, ($event.target as HTMLInputElement).checked)" />
        </div>
        <details v-if="armyGroups.length" class="map-tuning-army-types" open>
          <summary>按兵种和兵模图片选择</summary>
          <details v-for="group in armyGroups" :key="group.id" class="map-tuning-army-group">
            <summary><label class="map-tuning-check" @click.stop>
              <input type="checkbox" :checked="group.checked" :indeterminate="group.indeterminate" :disabled="!session.isVisible('model')"
                :aria-label="`选择全图${group.label}`" @change="selectCatalogTargets(group.targets, ($event.target as HTMLInputElement).checked)" />
              <span>{{ group.label }} <small>{{ group.targets.length }} · {{ group.images.length }} 种图片</small></span>
            </label></summary>
            <label v-for="item in group.images" :key="item.typeKey" class="map-tuning-check map-tuning-army-image">
              <input type="checkbox" :checked="item.checked" :indeterminate="item.indeterminate" :disabled="!session.isVisible('model')"
                :aria-label="`选择全图使用${item.name}的兵模`" @change="selectCatalogTargets(item.targets, ($event.target as HTMLInputElement).checked, false)" />
              <ManagedImageThumbnail class="map-tuning-army-thumbnail"
                :request="{ resourceId: 'project-country-visuals', selector: { descriptorFile: 'army_hd.xml', spriteName: item.name } }"
                :revision="workspace.summary?.revision" :alt="`${item.name} 兵模缩略图`"
                loading-label="正在读取兵模" unavailable-label="没有兵模图片" error-label="兵模预览失败"
                :interactive="false" />
              <span :title="item.name">{{ item.name }} <small>{{ item.targets.length }}</small></span>
            </label>
          </details>
        </details>
        <p>选择覆盖整张地图，包含窗口外和叠放部队。展开兵种可按图片单独勾选。“显示”仅控制微调视图。</p>
        <div v-if="error" class="form-error" role="alert">{{ error }}<button type="button" class="button" @click="persist">重试保存</button></div>
      </section>
      </Teleport>
    </template>
  </div>
</template>

<style scoped>
.map-tuning { position: absolute; inset: 0; z-index: 8; pointer-events: none; outline: none; }
.map-tuning-panel { width: 100%; min-width: 0; max-height: 100%; overflow: auto; border-radius: var(--radius-panel); padding: 12px; box-sizing: border-box; pointer-events: auto; }
.map-tuning-panel header, .map-tuning-actions { display: flex; justify-content: space-between; align-items: center; gap: 8px; }
.map-tuning-panel p { margin: 8px 0; font-size: 12px; line-height: 1.5; color: var(--text-secondary); }
.map-tuning-check { display: flex; align-items: center; gap: 8px; min-height: 32px; font-size: 13px; }
.map-tuning-check input { flex: 0 0 auto; width: 16px; height: 16px; }
.map-tuning-fields { display: grid; grid-template-columns: 1fr 1fr; gap: 8px; margin: 10px 0; }
.map-tuning-fields label { display: grid; gap: 4px; font-size: 12px; min-width: 0; }
.map-tuning-fields input { width: 100%; min-width: 0; box-sizing: border-box; min-height: 32px; }
.map-tuning-actions strong { font-size: 12px; }
.map-tuning-category, .map-tuning-category-head { display: grid; grid-template-columns: minmax(0, 1fr) 32px; gap: 8px; align-items: center; }
.map-tuning-category-head { margin-top: 10px; font-size: 11px; color: var(--text-secondary); }
.map-tuning-category > input { width: 16px; height: 16px; margin: auto; }
.map-tuning-category small { color: var(--text-secondary); }
.map-tuning-army-types { margin-top: 10px; font-size: 12px; }
.map-tuning-army-types summary { cursor: pointer; padding-block: 5px; }
.map-tuning-army-group { margin-left: 8px; border-top: 1px solid var(--border-subtle); }
.map-tuning-army-group summary .map-tuning-check { display: inline-flex; vertical-align: middle; }
.map-tuning-army-image { display: grid; grid-template-columns: 16px 48px minmax(0, 1fr); margin-left: 16px; padding-block: 4px; }
.map-tuning-army-image > span { min-width: 0; overflow-wrap: anywhere; }
.map-tuning-army-thumbnail { width: 48px; height: 48px; border-radius: 4px; box-shadow: none; }
.map-tuning-army-types small { color: var(--text-secondary); }
.map-tuning-box { position: absolute; box-sizing: border-box; border: 1px dashed #d8ad50; pointer-events: auto; cursor: move; touch-action: none; }
.map-tuning-box.selected { border: 3px solid #13845b; background: rgb(86 188 153 / 14%); box-shadow: 0 0 0 1px #fff, 0 0 0 3px rgb(19 132 91 / 35%); z-index: 1; }
.map-tuning-selection { position: absolute; border: 2px solid #13845b; box-sizing: border-box; pointer-events: none; z-index: 2; }
.map-tuning-handle { position: absolute; width: 14px; height: 14px; min-width: 0; min-height: 0; padding: 0; background: var(--surface-solid, #fff); border: 2px solid #278265; pointer-events: auto; touch-action: none; }
.map-tuning-handle.nw { left: -7px; top: -7px; cursor: nwse-resize; }
.map-tuning-handle.ne { right: -7px; top: -7px; cursor: nesw-resize; }
.map-tuning-handle.se { right: -7px; bottom: -7px; cursor: nwse-resize; }
.map-tuning-handle.sw { left: -7px; bottom: -7px; cursor: nesw-resize; }
.map-tuning :focus-visible, .map-tuning-panel :focus-visible { outline: 2px solid #278265; outline-offset: 2px; }
</style>
