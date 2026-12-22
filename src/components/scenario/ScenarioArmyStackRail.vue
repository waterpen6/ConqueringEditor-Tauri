<script setup lang="ts">
import { Check, ChevronLeft, ChevronRight, Plus, Trash2 } from "@lucide/vue";
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { useArmyDisplayNames } from "../../composables/use-army-display-names";
import type { ScenarioArmyDraft } from "../../types/contracts";
import ScenarioArmyGameRail from "./ScenarioArmyGameRail.vue";
import { useMapObjectTuning } from "../../composables/use-map-object-tuning";

const { displayArmyInstanceName } = useArmyDisplayNames();
const props = defineProps<{
  armies: readonly ScenarioArmyDraft[];
  mapId: number;
  areaId: number;
  countryId: string;
  alliance: string;
  selectedIndex: number | null;
  reorderDisabled: boolean;
  addDisabled: boolean;
  activationLabel?: string;
  moveSelection?: boolean;
  checkedArmyIds?: readonly string[];
  collapsed: boolean;
}>();
const emit = defineEmits<{
  "update:collapsed": [value: boolean];
  activate: [index: number];
  select: [index: number];
  edit: [index: number];
  remove: [index: number];
  reorder: [from: number, to: number];
  add: [];
  selectAll: [checked: boolean];
}>();
const checkedCount = computed(() => props.armies.filter(army => props.checkedArmyIds?.includes(army.instanceId ?? "")).length);
const tuningSession = useMapObjectTuning();
const tuning = computed(() => tuningSession?.active.value ?? false);
const body = ref<HTMLElement | null>(null);
const draggedIndex = ref<number | null>(null);
const dropTargetIndex = ref<number | null>(null);
const dragOffset = ref(0);
const announcement = ref("");
const removeMenu = ref<{ index: number; x: number; y: number } | null>(null);
const removeMenuButton = ref<HTMLButtonElement | null>(null);
let dragPointerId: number | null = null;
let dragOriginY = 0;
let dragMoved = false;
let dragSource: HTMLElement | null = null;
let dragCenters: { index: number; y: number }[] = [];
let suppressClickUntil = 0;
let removeMenuTrigger: HTMLElement | null = null;

function armySummary(army: ScenarioArmyDraft, index: number): string {
  const values = [
    "第 " + (index + 1) + " 层",
    displayArmyInstanceName(army.unitType, army.displayName, props.countryId),
    "等级 " + army.level
  ];
  if (army.hp !== null) values.push("生命 " + army.hp + (army.maxHp === null ? "" : " / " + army.maxHp));
  return values.join("，");
}

function beginPointerReorder(event: PointerEvent, index: number): void {
  if (tuning.value || props.activationLabel || props.reorderDisabled || event.button !== 0 || !event.isPrimary) return;
  closeRemoveMenu();
  clearDragState();
  dragSource = event.currentTarget as HTMLElement;
  dragSource.focus({ preventScroll: true });
  dragPointerId = event.pointerId;
  dragOriginY = event.clientY;
  draggedIndex.value = index;
  dropTargetIndex.value = index;
  dragCenters = [...(body.value?.querySelectorAll<HTMLElement>("[data-army-stack-index]") ?? [])].map(item => {
    const bounds = item.getBoundingClientRect();
    return { index: Number(item.dataset.armyStackIndex), y: bounds.top + bounds.height / 2 };
  });
  dragSource.setPointerCapture(event.pointerId);
  window.addEventListener("pointermove", updatePointerReorder, { passive: false });
  window.addEventListener("pointerup", finishPointerReorder);
  window.addEventListener("pointercancel", cancelPointerReorder);
  event.preventDefault();
}

function updatePointerReorder(event: PointerEvent): void {
  if (event.pointerId !== dragPointerId || draggedIndex.value === null) return;
  const delta = event.clientY - dragOriginY;
  if (!dragMoved && Math.abs(delta) < 6) return;
  const source = dragCenters.find(item => item.index === draggedIndex.value);
  if (!source || !dragCenters.length) return;
  dragMoved = true;
  const center = Math.max(Math.min(...dragCenters.map(item => item.y)),
    Math.min(Math.max(...dragCenters.map(item => item.y)), source.y + delta));
  dragOffset.value = center - source.y;
  dropTargetIndex.value = dragCenters.reduce((best, item) =>
    Math.abs(item.y - center) < Math.abs(best.y - center) ? item : best).index;
  event.preventDefault();
}

function commitReorder(from: number, to: number): void {
  const army = props.armies[from];
  if (!army || from === to || to < 0 || to >= props.armies.length || props.reorderDisabled) return;
  emit("reorder", from, to);
  announcement.value = displayArmyInstanceName(army.unitType, army.displayName, props.countryId) + "已移至第 " + (to + 1) + " 层";
  void nextTick(() => body.value?.querySelector<HTMLElement>('[data-army-stack-index="' + to + '"]')?.focus({ preventScroll: true }));
}

function finishPointerReorder(event: PointerEvent): void {
  if (event.pointerId !== dragPointerId) return;
  const from = draggedIndex.value, to = dropTargetIndex.value, moved = dragMoved;
  if (moved) suppressClickUntil = performance.now() + 500;
  clearDragState();
  if (moved && from !== null && to !== null) commitReorder(from, to);
}

function cancelPointerReorder(event: PointerEvent): void {
  if (event.pointerId === dragPointerId) clearDragState();
}

function clearDragState(): void {
  const source = dragSource, pointer = dragPointerId;
  dragPointerId = null;
  window.removeEventListener("pointermove", updatePointerReorder);
  window.removeEventListener("pointerup", finishPointerReorder);
  window.removeEventListener("pointercancel", cancelPointerReorder);
  if (source && pointer !== null && source.hasPointerCapture(pointer)) source.releasePointerCapture(pointer);
  dragMoved = false;
  dragSource = null;
  dragCenters = [];
  draggedIndex.value = null;
  dropTargetIndex.value = null;
  dragOffset.value = 0;
}

function activateModel(event: MouseEvent, index: number): void {
  if (event.detail > 0 && performance.now() < suppressClickUntil) return;
  if (props.activationLabel) {
    if (!props.reorderDisabled && event.detail < 2) emit("activate", index);
  } else {
    emit("select", index);
    if (event.detail === 0) emit("edit", index);
  }
}

function editModel(index: number): void {
  if (props.activationLabel || performance.now() < suppressClickUntil) return;
  clearDragState();
  emit("edit", index);
}

function onModelKeydown(event: KeyboardEvent, index: number): void {
  if (event.key === "Escape" && dragPointerId !== null) { clearDragState(); event.preventDefault(); event.stopPropagation(); return; }
  if (event.key === "F2") { event.preventDefault(); event.stopPropagation(); editModel(index); return; }
  if (tuning.value || props.activationLabel || props.reorderDisabled) return;
  if (event.key !== "ArrowUp" && event.key !== "ArrowDown") return;
  event.preventDefault();
  event.stopPropagation();
  commitReorder(index, index + (event.key === "ArrowUp" ? -1 : 1));
}

function openRemoveMenu(event: MouseEvent, index: number): void {
  if (props.reorderDisabled) return;
  clearDragState();
  removeMenuTrigger = event.currentTarget as HTMLElement;
  removeMenu.value = {
    index,
    x: Math.min(Math.max(8, event.clientX), Math.max(8, window.innerWidth - 152)),
    y: Math.min(Math.max(8, event.clientY), Math.max(8, window.innerHeight - 60))
  };
  void nextTick(() => removeMenuButton.value?.focus({ preventScroll: true }));
}

function closeRemoveMenu(restoreFocus = false): void {
  if (!removeMenu.value) return;
  removeMenu.value = null;
  if (restoreFocus) removeMenuTrigger?.focus({ preventScroll: true });
  removeMenuTrigger = null;
}

function requestRemove(): void {
  const index = removeMenu.value?.index;
  if (index === undefined || props.reorderDisabled) return;
  closeRemoveMenu();
  emit("remove", index);
}

function onWindowPointerDown(event: PointerEvent): void {
  const target = event.target instanceof Element ? event.target : null;
  if (removeMenu.value && !target?.closest(".scenario-army-stack-remove-menu")) closeRemoveMenu();
}
function onWindowKeydown(event: KeyboardEvent): void {
  if (event.key !== "Escape") return;
  if (dragPointerId !== null) { event.preventDefault(); event.stopPropagation(); clearDragState(); }
  if (removeMenu.value) { event.preventDefault(); event.stopPropagation(); closeRemoveMenu(true); }
}

watch([() => props.armies, () => props.areaId, () => props.mapId, () => props.reorderDisabled,
  () => props.activationLabel, () => props.collapsed, tuning], () => {
  clearDragState(); closeRemoveMenu();
});
watch(() => props.collapsed, value => {
  if (value && tuningSession?.surface.value === "rail") tuningSession.surface.value = "map";
});
onMounted(() => {
  window.addEventListener("pointerdown", onWindowPointerDown, true);
  window.addEventListener("keydown", onWindowKeydown, true);
  window.addEventListener("blur", clearDragState);
  window.addEventListener("resize", clearDragState);
});
onBeforeUnmount(() => {
  clearDragState();
  window.removeEventListener("pointerdown", onWindowPointerDown, true);
  window.removeEventListener("keydown", onWindowKeydown, true);
  window.removeEventListener("blur", clearDragState);
  window.removeEventListener("resize", clearDragState);
});
</script>

<template>
  <aside class="scenario-army-stack-rail" :class="{ 'is-collapsed': collapsed }" aria-label="当前地块兵模顺序">
    <div ref="body" class="scenario-army-stack-body">
      <ScenarioArmyGameRail :armies="armies" :country-id="countryId" :map-id="mapId" :area-id="areaId"
        :disabled="reorderDisabled" :dragged-index="draggedIndex" :drag-offset="dragOffset" :collapsed="collapsed">
        <template #army="{ army, index, style, missing }">
          <button type="button" class="scenario-army-model-hit" :style="style"
            :class="{ 'is-selected': selectedIndex === index, 'is-dragging': draggedIndex === index && dragOffset !== 0,
              'is-drop-target': dropTargetIndex === index && draggedIndex !== index,
              'is-checked': moveSelection && checkedArmyIds?.includes(army.instanceId ?? '') }"
            :data-army-stack-index="index"
            :aria-label="armySummary(army, index) + '；' + (activationLabel ?? '双击编辑属性，拖动或方向键调整上下顺序')"
            :title="armySummary(army, index) + '；' + (activationLabel ?? '双击编辑，拖动排序')"
            :aria-current="selectedIndex === index ? 'true' : undefined"
            :aria-pressed="moveSelection ? Boolean(checkedArmyIds?.includes(army.instanceId ?? '')) : undefined"
            :aria-haspopup="activationLabel ? undefined : 'dialog'"
            @pointerdown.stop="beginPointerReorder($event, index)"
            @lostpointercapture="cancelPointerReorder"
            @click.stop="activateModel($event, index)" @dblclick.stop.prevent="editModel(index)"
            @keydown="onModelKeydown($event, index)" @contextmenu.prevent.stop="openRemoveMenu($event, index)"
            @dragstart.prevent>
            <span v-if="missing" class="scenario-army-model-fallback">{{ displayArmyInstanceName(army.unitType, army.displayName, countryId) }}</span>
            <Check v-if="moveSelection && checkedArmyIds?.includes(army.instanceId ?? '')" class="scenario-army-model-check" :size="18" aria-hidden="true" />
          </button>
        </template>
        <template #add="{ style }">
          <button v-if="!tuning && !moveSelection" class="scenario-army-stack-add" type="button" :style="style"
            :disabled="addDisabled" aria-label="添加兵模" title="添加兵模" @click="emit('add')">
            <Plus :size="18" aria-hidden="true" />
          </button>
        </template>
        <template #collapse="{ style }">
          <button type="button" class="scenario-army-stack-collapse" :style="style" :aria-expanded="!collapsed"
            :aria-controls="'army-stack-body-' + mapId + '-' + areaId" :aria-label="collapsed ? '展开部队栏' : '折叠部队栏'"
            :title="collapsed ? '展开部队栏' : '折叠部队栏'" @click="emit('update:collapsed', !collapsed)">
            <component :is="collapsed ? ChevronLeft : ChevronRight" :size="16" aria-hidden="true" />
          </button>
        </template>
      </ScenarioArmyGameRail>
      <div v-if="!collapsed && !tuning && moveSelection" class="scenario-army-stack-actions">
        <label class="scenario-army-stack-select-all">
          <input type="checkbox" :checked="checkedCount === armies.length && armies.length > 0"
            :indeterminate="checkedCount > 0 && checkedCount < armies.length" :disabled="reorderDisabled"
            @change="emit('selectAll', ($event.target as HTMLInputElement).checked)" />
          <span>全选 {{ checkedCount }} / {{ armies.length }}</span>
        </label>
      </div>
    </div>
    <span class="scenario-army-stack-announcement" role="status" aria-live="polite">{{ announcement }}</span>
  </aside>
  <Teleport to="body">
    <div v-if="removeMenu" class="scenario-army-stack-remove-menu" role="menu" aria-label="兵模操作"
      :style="{ left: removeMenu.x + 'px', top: removeMenu.y + 'px' }">
      <button ref="removeMenuButton" type="button" role="menuitem" data-tooltip-disabled="true" @click="requestRemove">
        <Trash2 :size="17" aria-hidden="true" /><span>删除兵模</span>
      </button>
    </div>
  </Teleport>
</template>

<style scoped>
.scenario-army-stack-rail {
  position: relative; width: max-content; min-width: 0; min-height: 0;
  color: var(--text-primary);
}
.scenario-army-stack-body { min-height: 0; max-height: 100%; overflow: auto; }
.scenario-army-stack-rail.scenario-army-stack-rail { pointer-events: none; }
.scenario-army-stack-body, .scenario-army-stack-collapse { pointer-events: auto; }
.scenario-army-stack-rail.is-collapsed .scenario-army-stack-body { pointer-events: none; }
.scenario-army-stack-actions { display: flex; justify-content: center; padding: 4px; }
.scenario-army-stack-add, .scenario-army-stack-collapse {
  display: grid; place-items: center; padding: 0; border: 1px solid var(--border-subtle);
  border-radius: 4px; color: var(--text-primary); background: var(--surface-inset); cursor: pointer;
}
.scenario-army-stack-add { position: absolute; z-index: 3; transform: translate(-50%, -50%); width: 32px; height: 32px; }
.scenario-army-stack-collapse {
  position: absolute; transform: translateY(-50%); width: 24px; height: 56px;
  box-shadow: var(--shadow-floating);
}
.scenario-army-stack-add:hover:not(:disabled), .scenario-army-stack-collapse:hover {
  border-color: var(--accent); background: var(--accent-soft);
}
.scenario-army-stack-add:focus-visible, .scenario-army-stack-collapse:focus-visible {
  outline: 2px solid var(--focus-ring); outline-offset: 2px;
}
.scenario-army-stack-add:disabled { opacity: .38; cursor: not-allowed; }
.scenario-army-model-hit {
  position: absolute; z-index: 2; min-width: 0; min-height: 0; padding: 0; border: 1px solid transparent;
  border-radius: 5px; background: transparent; color: var(--text-primary);
  cursor: grab; touch-action: none; user-select: none;
}
.scenario-army-model-hit:hover, .scenario-army-model-hit.is-selected { border-color: var(--accent); }
.scenario-army-model-hit:focus-visible { outline: 2px solid var(--focus-ring); outline-offset: -2px; }
.scenario-army-model-hit.is-dragging { cursor: grabbing; border-style: dashed; }
.scenario-army-model-hit.is-drop-target { border-top: 3px solid var(--accent-strong); background: var(--accent-soft); }
.scenario-army-model-hit.is-checked { border: 2px solid var(--accent); }
.scenario-army-model-check { position: absolute; top: 2px; right: 2px; background: var(--surface-inset); color: var(--accent); }
.scenario-army-model-fallback { font-size: 12px; background: var(--surface-inset); border-radius: 4px; padding: 4px; }
.scenario-army-stack-select-all { display: flex; align-items: center; gap: 6px; min-height: 32px; font-size: 12px; }
.scenario-army-stack-select-all input { width: 16px; height: 16px; accent-color: var(--accent); }
.scenario-army-stack-announcement { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); }
.scenario-army-stack-remove-menu {
  position: fixed; z-index: 1200; min-width: 136px; padding: 4px; border: 1px solid var(--border-strong);
  border-radius: 6px; color: var(--text-primary); background: var(--glass-modal);
  box-shadow: var(--shadow-floating); backdrop-filter: blur(14px) saturate(118%);
}
.scenario-army-stack-remove-menu button {
  width: 100%; min-height: 44px; display: flex; align-items: center; gap: 9px; padding: 0 10px;
  border: 0; border-radius: 4px; color: var(--danger); background: transparent; font: inherit;
  font-weight: 700; text-align: left; cursor: pointer;
}
.scenario-army-stack-remove-menu button:hover, .scenario-army-stack-remove-menu button:focus-visible {
  outline: none; background: color-mix(in srgb, var(--danger) 10%, var(--surface-raised));
}
.scenario-army-stack-remove-menu button:focus-visible { box-shadow: inset 0 0 0 2px var(--focus-ring); }
</style>
