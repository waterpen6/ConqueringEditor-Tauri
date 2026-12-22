<script setup lang="ts">
import { ChevronLeft, ChevronRight, Layers } from '@lucide/vue';
import { computed, nextTick, onBeforeUnmount, onMounted, reactive, ref, watch } from 'vue';
import type { MapContextActionChoice, MapContextActionChoiceId, MapContextActionId, MapContextMenuRequest, ResolvedMapContextAction } from '../../map-context-actions';
import { useLocaleStore } from '../../stores/locale';
import MapContextChoiceList from './MapContextChoiceList.vue';

const BATCH_ACTION_ID = '__batch-operations__';
const props = defineProps<{ request: MapContextMenuRequest; actions: readonly ResolvedMapContextAction[]; initialActionId?: MapContextActionId | null }>();
const emit = defineEmits<{ close: []; invoke: [id: MapContextActionId, choiceId?: MapContextActionChoiceId] }>();
const locale = useLocaleStore();
const shell = ref<HTMLElement | null>(null), mainMenu = ref<HTMLElement | null>(null);
const submenu = ref<HTMLElement | null>(null), tertiary = ref<HTMLElement | null>(null);
const position = reactive({ left: '8px', top: '8px' });
const secondPosition = reactive({ left: '0px', top: '0px', maxHeight: '440px' });
const thirdPosition = reactive({ left: '0px', top: '0px', maxHeight: '440px' });
const secondOverlay = ref(false), thirdOverlay = ref(false);
const rootId = ref<string | null>(null), batchId = ref<string | null>(null);
let resizeObserver: ResizeObserver | null = null;
const batchActions = computed(() => props.actions.filter(a => a.contribution.group === 'batch-operation'));
const batchAction = computed<ResolvedMapContextAction>(() => ({
  contribution: { apiVersion: 1, id: BATCH_ACTION_ID, label: '批量操作', description: '', order: 30, group: 'batch-operation', icon: Layers, execute: () => {} },
  label: locale.t('map.context.batch.label', {}, '批量操作'), description: '', disabled: false, disabledReason: '', choices: []
}));
const rootActions = computed(() => {
  let added = false;
  return props.actions.flatMap(action => action.contribution.group !== 'batch-operation' ? [action] : added ? [] : (added = true, [batchAction.value]));
});
const activeRoot = computed(() => rootActions.value.find(a => a.contribution.id === rootId.value) ?? null);
const activeBatch = computed(() => rootId.value === BATCH_ACTION_ID ? batchActions.value.find(a => a.contribution.id === batchId.value) ?? null : null);
const title = computed(() => {
  const area = props.request.area;
  if (!area) return locale.t('map.context.title.canvas', {}, '地图画布');
  const name = area.name.trim(), compact = name.replace(/\s+/g, '').toLowerCase();
  const redundant = !name || [String(area.id), `地块${area.id}`, `地块#${area.id}`, `area${area.id}`, `area#${area.id}`].includes(compact);
  return redundant ? locale.t('map.context.title.area-id', { id: area.id }, `地块 #${area.id}`)
    : locale.t('map.context.title.area', { id: area.id, name }, `地块 #${area.id} · ${name}`);
});
const hasSubmenu = (a: ResolvedMapContextAction) => a.contribution.id === BATCH_ACTION_ID || a.choices.length > 0;
function buttons(scope: HTMLElement | null) {
  return scope ? [...scope.querySelectorAll<HTMLButtonElement>("[role='menuitem']:not(:disabled), [role='menuitemradio']:not(:disabled), [role='menuitemcheckbox']:not(:disabled)")] : [];
}
function focusInitial(scope: HTMLElement | null) {
  (scope?.querySelector<HTMLButtonElement>("[aria-checked='true']:not(:disabled)") ?? buttons(scope).find(b => !b.hasAttribute('data-menu-back')))?.focus({ preventScroll: true });
}
function arrange(focus?: 'second' | 'third') {
  void nextTick(() => { observeMenus(); updatePosition(); if (focus) focusInitial(focus === 'third' ? tertiary.value : submenu.value); });
}
function openRoot(action: ResolvedMapContextAction, focus = false) {
  if (action.disabled) return;
  if (rootId.value !== action.contribution.id) batchId.value = null;
  rootId.value = hasSubmenu(action) ? action.contribution.id : null;
  arrange(focus ? 'second' : undefined);
}
function openBatch(action: ResolvedMapContextAction, focus = false) {
  batchId.value = !action.disabled && hasSubmenu(action) ? action.contribution.id : null;
  arrange(focus ? 'third' : undefined);
}
function invoke(action: ResolvedMapContextAction, level: 'root' | 'batch') {
  if (action.disabled) return;
  if (!hasSubmenu(action)) emit('invoke', action.contribution.id);
  else if (level === 'root') openRoot(action, true);
  else openBatch(action, true);
}
function choose(action: ResolvedMapContextAction, choice: MapContextActionChoice) {
  if (!action.disabled && !choice.disabled) emit('invoke', action.contribution.id, choice.id);
}
function back(level: number) {
  const id = level === 2 ? batchId.value : rootId.value;
  if (level === 2) batchId.value = null; else { rootId.value = null; batchId.value = null; }
  void nextTick(() => { updatePosition(); buttons(level === 2 ? submenu.value : mainMenu.value).find(b => b.dataset.actionId === id)?.focus({ preventScroll: true }); });
}
function onKeydown(event: KeyboardEvent) {
  const target = event.target instanceof HTMLElement ? event.target : null;
  const scope = target?.closest<HTMLElement>("[role='menu']") ?? mainMenu.value;
  const level = scope === tertiary.value ? 2 : scope === submenu.value ? 1 : 0;
  if (event.key === 'Escape' || event.key === 'Tab' || event.key === 'ArrowLeft' && level > 0) {
    event.preventDefault(); event.stopPropagation();
    if (event.key === 'Tab' || !level) emit('close'); else back(level);
    return;
  }
  if (event.key === 'ArrowRight' && level < 2) {
    const action = (level ? batchActions.value : rootActions.value).find(a => a.contribution.id === target?.dataset.actionId);
    if (action && hasSubmenu(action)) { event.preventDefault(); event.stopPropagation(); invoke(action, level ? 'batch' : 'root'); }
    return;
  }
  const items = buttons(scope), index = items.indexOf(target as HTMLButtonElement);
  if (!items.length) return;
  const next = event.key === 'Home' ? 0 : event.key === 'End' ? items.length - 1
    : event.key === 'ArrowDown' ? (index + 1) % items.length : event.key === 'ArrowUp' ? (index < 0 ? items.length - 1 : (index - 1 + items.length) % items.length) : -1;
  if (next >= 0) { event.preventDefault(); event.stopPropagation(); items[next]?.focus({ preventScroll: true }); }
}
function updatePosition() {
  const root = shell.value, menu = mainMenu.value, container = root?.parentElement;
  if (!root || !menu || !container) return;
  const margin = 8, gap = 4, width = container.clientWidth, height = container.clientHeight;
  const maximumHeight = Math.max(80, height - margin * 2);
  root.style.setProperty('--context-menu-max-height', `${maximumHeight}px`);
  root.style.setProperty('--context-menu-max-width', `${Math.max(100, width - margin * 2)}px`);
  const left = Math.min(Math.max(margin, width - menu.offsetWidth - margin), Math.max(margin, props.request.x));
  const top = Math.min(Math.max(margin, height - menu.offsetHeight - margin), Math.max(margin, props.request.y));
  position.left = `${left}px`; position.top = `${top}px`;
  function place(child: HTMLElement, parent: HTMLElement, id: string | null, x: number, y: number) {
    const childWidth = child.offsetWidth, childHeight = Math.min(440, maximumHeight, child.scrollHeight);
    const right = x + parent.offsetWidth + gap, leftSide = x - childWidth - gap;
    const overlay = right + childWidth > width - margin && leftSide < margin;
    const nextX = right + childWidth <= width - margin ? right : leftSide >= margin ? leftSide : Math.max(margin, Math.min(x, width - margin - childWidth));
    const button = buttons(parent).find(b => b.dataset.actionId === id);
    const nextY = Math.max(margin, Math.min(y + (button?.offsetTop ?? 0) - parent.scrollTop, height - margin - childHeight));
    return { x: nextX, y: nextY, overlay, style: { left: `${nextX - left}px`, top: `${nextY - top}px`, maxHeight: `${Math.min(440, maximumHeight)}px` } };
  }
  if (submenu.value && activeRoot.value) {
    const second = place(submenu.value, menu, rootId.value, left, top);
    Object.assign(secondPosition, second.style); secondOverlay.value = second.overlay;
    if (tertiary.value && activeBatch.value) {
      const third = place(tertiary.value, submenu.value, batchId.value, second.x, second.y);
      Object.assign(thirdPosition, third.style); thirdOverlay.value = third.overlay;
    }
  }
}
function observeMenus() {
  if (typeof ResizeObserver === 'undefined') return;
  resizeObserver?.disconnect(); resizeObserver = new ResizeObserver(updatePosition);
  for (const element of [mainMenu.value, submenu.value, tertiary.value, shell.value?.parentElement]) if (element) resizeObserver.observe(element);
}
function outside(event: Event) { if (!shell.value?.contains(event.target as Node)) emit('close'); }
function blur() { emit('close'); }
function initialize() {
  const action = props.actions.find(a => a.contribution.id === props.initialActionId);
  rootId.value = action && hasSubmenu(action) ? action.contribution.group === 'batch-operation' ? BATCH_ACTION_ID : action.contribution.id : null;
  batchId.value = action?.contribution.group === 'batch-operation' && hasSubmenu(action) ? action.contribution.id : null;
  arrange(batchId.value ? 'third' : rootId.value ? 'second' : undefined);
}
watch(() => props.request, initialize);
watch(() => [props.actions, locale.locale], () => { if (!activeRoot.value) { rootId.value = null; batchId.value = null; } if (!activeBatch.value) batchId.value = null; arrange(); });
onMounted(() => {
  document.addEventListener('pointerdown', outside, true); document.addEventListener('contextmenu', outside, true); window.addEventListener('blur', blur);
  initialize(); if (!rootId.value) void nextTick(() => focusInitial(mainMenu.value));
});
onBeforeUnmount(() => { document.removeEventListener('pointerdown', outside, true); document.removeEventListener('contextmenu', outside, true); window.removeEventListener('blur', blur); resizeObserver?.disconnect(); });
</script>
<template>
  <div ref="shell" class="map-context-menu-shell" :style="position" @wheel.stop @keydown="onKeydown">
    <div ref="mainMenu" class="map-context-menu" role="menu" :aria-label="locale.t('map.context.menu-label', {}, '地图快捷操作')" @scroll="updatePosition">
      <header class="map-context-menu__header"><strong>{{ title }}</strong></header>
      <button v-for="action in rootActions" :key="action.contribution.id" class="map-context-menu__action" type="button" role="menuitem" data-tooltip-disabled="true"
        :data-action-id="action.contribution.id" :aria-haspopup="hasSubmenu(action) ? 'menu' : undefined" :aria-expanded="hasSubmenu(action) ? rootId === action.contribution.id : undefined"
        :disabled="action.disabled" @pointerenter="openRoot(action)" @click="invoke(action, 'root')">
        <component :is="action.contribution.icon" :size="18" aria-hidden="true" /><span><strong>{{ action.label }}</strong><small v-if="action.disabled">{{ action.disabledReason }}</small></span><ChevronRight v-if="hasSubmenu(action)" :size="17" aria-hidden="true" />
      </button>
    </div>
    <div v-if="activeRoot" ref="submenu" class="map-context-submenu" role="menu" :aria-label="activeRoot.label" :style="secondPosition" @scroll="updatePosition">
      <button v-if="secondOverlay" class="map-context-menu__action" type="button" role="menuitem" data-menu-back @click="back(1)"><ChevronLeft :size="18" /><span>返回地图操作</span></button>
      <header class="map-context-menu__header"><strong>{{ activeRoot.label }}</strong></header>
      <template v-if="rootId === BATCH_ACTION_ID">
        <button v-for="action in batchActions" :key="action.contribution.id" class="map-context-menu__action" type="button" role="menuitem" data-tooltip-disabled="true"
          :data-action-id="action.contribution.id" :aria-haspopup="hasSubmenu(action) ? 'menu' : undefined" :aria-expanded="hasSubmenu(action) ? batchId === action.contribution.id : undefined"
          :disabled="action.disabled" @pointerenter="openBatch(action)" @click="invoke(action, 'batch')">
          <component :is="action.contribution.icon" :size="18" aria-hidden="true" /><span><strong>{{ action.label }}</strong><small v-if="action.disabled">{{ action.disabledReason }}</small></span><ChevronRight v-if="hasSubmenu(action)" :size="17" aria-hidden="true" />
        </button>
      </template>
      <MapContextChoiceList v-else :action="activeRoot" @choose="choose(activeRoot, $event)" />
    </div>
    <div v-if="activeBatch" ref="tertiary" class="map-context-submenu map-context-submenu--third" role="menu" :aria-label="activeBatch.label" :style="thirdPosition">
      <button v-if="thirdOverlay" class="map-context-menu__action" type="button" role="menuitem" data-menu-back @click="back(2)"><ChevronLeft :size="18" /><span>返回批量操作</span></button>
      <header class="map-context-menu__header"><strong>{{ activeBatch.label }}</strong></header>
      <MapContextChoiceList :action="activeBatch" @choose="choose(activeBatch, $event)" />
    </div>
  </div>
</template>
