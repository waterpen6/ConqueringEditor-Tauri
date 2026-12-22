<script setup lang="ts">
import { computed, ref } from 'vue';
import { useWorkspaceStore } from '../../stores/workspace';
import { useResourceDisplayLayout } from '../../composables/use-resource-display-layout';
import { activeResourceBuilding } from '../../features/gameplay/scenario-buildings';
import { cardResourceCosts } from '../../features/cards/resource-costs';
import { resourceDisplayNames } from '../../features/gameplay/resource-display';
import type { ResourceDisplayId } from '../../types/gameplay-rules';
import type { CardUiImagePreviewPayload } from '../../types/contracts';
import { CARD_UI_IMPORT_ID } from '../../features/card-ui/model';
import GameBitmapText from '../common/GameBitmapText.vue';
import CanvasResizeHandles from '../common/CanvasResizeHandles.vue';
import ResourceIcon from './ResourceIcon.vue';
const props = withDefaults(defineProps<{
  mode: 'stock' | 'income' | 'cost' | 'round'; displayId?: ResourceDisplayId; moduleId?: string;
  showAll?: boolean; interactive?: boolean; editable?: boolean; selected?: boolean; zoom?: number; scale?: number; paper?: boolean;
  cardId?: number; baseMoney?: number | string; baseIndustry?: number | string; screenWidth?: number; originX?: number;
}>(), { moduleId: 'interface', zoom: 1, scale: 1, cardId: 0, baseMoney: 300, baseIndustry: 200, paper: true });
const emit = defineEmits<{ select: [id: ResourceDisplayId] }>();
const workspace = useWorkspaceStore(), page = ref(0);
const id = computed(() => props.displayId ?? (props.mode === 'cost' ? 'cardCosts' : props.mode === 'round' ? 'roundIncome' : props.mode));
const { box, begin, beginResize, move, end, key } = useResourceDisplayLayout(props.moduleId, () => id.value, () => props, () => emit('select', id.value));
const rules = computed(() => workspace.gameplayRules);
const numericFontRequest = computed<CardUiImagePreviewPayload | null>(() => workspace.cardUi ? {
  resourceId: CARD_UI_IMPORT_ID,
  selector: { decoration: props.mode === 'round' ? 'numericFontLarge' : 'numericFont' }
} : null);
const scenario = computed(() => workspace.importedScenarioArtifact?.scenario);
const settings = computed(() => rules.value?.scenarios?.find(s => s.file === scenario.value?.fileName));
const country = computed(() => scenario.value?.countries.find(c => c.ai === '0')?.id ?? scenario.value?.countries[0]?.id ?? 'others');
const areas = computed(() => Object.values(scenario.value?.areas ?? {}).filter(a => a.countryId === country.value));
const costs = computed(() => cardResourceCosts(rules.value, country.value, props.cardId));
function income(areaId: number, resource: string) {
  const base = settings.value?.yields?.find(a => a.areaId === areaId)?.values?.find(v => v.resource === resource)?.amount
    ?? rules.value?.maps?.find(m => m.mapId === scenario.value?.mapId)?.areas?.find(a => a.areaId === areaId)?.values?.find(v => v.resource === resource)?.amount ?? 0;
  const building = activeResourceBuilding(rules.value, settings.value, areaId);
  return Math.min(999999, base + (building?.definition.resource === resource ? building.definition.levels[building.state.level - 1]?.income ?? 0 : 0));
}
function amount(resource: string) {
  if (props.mode === 'stock') return settings.value?.stocks?.find(s => s.country === country.value)?.values?.find(v => v.resource === resource)?.amount ?? 0;
  if (props.mode === 'cost') return costs.value.find(v => v.resource === resource)?.amount ?? 0;
  if (!settings.value?.enabledResources?.includes(resource)) return 0;
  if (props.mode === 'income') return areas.value[0] ? income(areas.value[0].id, resource) : 0;
  const enabled = workspace.importedScenarioArtifact?.scenarioAreaEnableState?.enabledAreas;
  return Math.min(999999, areas.value.reduce((sum, a) => sum + (!enabled || enabled[a.id] ? income(a.id, resource) : 0), 0));
}
const cells = computed(() => (rules.value?.resources ?? [])
  .filter(r => props.showAll || settings.value?.enabledResources?.includes(r.id))
  .map(r => ({ ...r, amount: amount(r.id), enabled: !!settings.value?.enabledResources?.includes(r.id) })));
const grid = computed(() => {
  const b = box.value, count = cells.value.length;
  const fixedRows = (b.rowHeight ?? 0) > 0;
  const columns = fixedRows && b.columns ? b.columns : Math.max(1, Math.min(count, b.columns || Math.max(1, Math.floor(b.width / 42))));
  const pitch = fixedRows ? b.rowHeight! : Math.max(b.iconSize, b.fontSize) + b.gap;
  const rows = Math.max(1, Math.min(Math.ceil(count / columns), Math.floor(b.height / pitch)));
  const capacity = columns * rows, pages = Math.max(1, Math.ceil(count / capacity));
  const width = (b.width - (!fixedRows && pages > 1 ? 10 : 0)) / columns, height = fixedRows ? Math.min(pitch, b.height) : b.height / rows;
  return { fixedRows, columns, capacity, pages, width, height, icon: Math.min(b.iconSize, height, width * .42), font: Math.min(b.fontSize, height) };
});
const visible = computed(() => cells.value.slice((page.value % grid.value.pages) * grid.value.capacity, ((page.value % grid.value.pages) + 1) * grid.value.capacity));
function numberSize(cell: (typeof cells.value)[number]) {
  const iconInside = !grid.value.fixedRows || box.value.numberAlign === 'right';
  const available = Math.max(1, grid.value.width - (cell.icon && iconInside ? grid.value.icon + box.value.gap : 0) - 2);
  const advance = props.mode === 'round' ? 19 / 38 : 17 / 24;
  return Math.min(grid.value.font, available / Math.max(1, String(cell.amount).length) / advance);
}
function next(event: Event) { event.stopPropagation(); if (props.interactive) page.value = (page.value + 1) % grid.value.pages; }
</script>
<template>
  <span v-if="cells.length" class="native-resource-strip" :class="{ 'is-editable':editable,'is-selected':selected,'has-fixed-rows':grid.fixedRows,'is-right-aligned':box.numberAlign==='right' }"
    :style="{left:box.x*scale+'px',top:box.y*scale+'px',width:box.width+'px',height:box.height+'px',transform:'scale('+scale+')',gridTemplateColumns:'repeat('+grid.columns+',minmax(0,1fr))',gridAutoRows:grid.height+'px',paddingRight:!grid.fixedRows&&grid.pages>1?'10px':'0','--resource-icon-offset':(1-grid.icon-box.gap)+'px'}"
    :data-resource-layout="id" role="group" :tabindex="editable?0:undefined" :aria-label="resourceDisplayNames[id]" @pointerdown="begin" @pointermove="move" @pointerup="end" @pointercancel="end" @lostpointercapture="end" @keydown="key">
    <span v-for="cell in visible" :key="cell.id" class="native-resource-cell" :class="{'is-disabled':!cell.enabled}"
      :style="{gap:box.gap+'px'}" :title="cell.name+'：'+cell.amount">
      <ResourceIcon v-if="cell.icon" :icon="cell.icon" :name="cell.name" :revision="workspace.summary?.revision" :style="{width:grid.icon+'px',height:grid.icon+'px'}"/>
      <GameBitmapText :text="String(cell.amount)" :font="mode === 'round' ? 'num4' : 'num3'" :font-size="numberSize(cell)" color="#0f2632" :request="numericFontRequest" :revision="workspace.summary?.revision"/>
    </span>
    <span v-if="grid.pages > 1" class="native-resource-more" role="button" :tabindex="interactive?0:undefined" aria-label="下一页资源" @pointerdown.stop @click="next" @keydown.enter="next">›</span>
    <span v-if="editable && selected" class="resource-edit-label">{{ resourceDisplayNames[id] }}</span>
    <CanvasResizeHandles v-if="editable && selected" :scale="zoom*scale" :style="{inset:-5/(zoom*scale)+'px'}" @resize-start="beginResize" />
  </span>
</template>
<style scoped>
.native-resource-strip{position:absolute;display:grid;box-sizing:border-box;background:transparent;color:#0f2632;pointer-events:none;line-height:1;z-index:10;transform-origin:top left;}
.native-resource-cell{position:relative;display:flex;align-items:center;min-width:0;padding:0 1px;overflow:hidden;}.native-resource-cell>*{flex:none;}.is-disabled{opacity:.55;}
.is-right-aligned .native-resource-cell{justify-content:flex-end;}.has-fixed-rows .native-resource-cell{overflow:visible;}.has-fixed-rows .native-resource-cell>.resource-icon{position:absolute;left:var(--resource-icon-offset);}.has-fixed-rows.is-right-aligned .native-resource-cell>.resource-icon{left:1px;}.has-fixed-rows .native-resource-more{right:-10px;}
.native-resource-more{position:absolute;right:0;top:0;width:10px;height:100%;display:grid;place-items:center;font-size:12px;cursor:pointer;pointer-events:auto;}.is-editable{pointer-events:auto;cursor:move;touch-action:none;outline:1px dashed var(--selection-guide);outline-offset:4px;}.is-editable.is-selected{outline:2px solid var(--accent);z-index:20;}
.resource-edit-label{position:absolute;bottom:calc(100% + 9px);left:0;white-space:nowrap;padding:3px 5px;border-radius:4px;background:var(--surface-solid);color:var(--text-primary);font:600 10px/1.3 sans-serif;box-shadow:var(--shadow-contact);pointer-events:none;}
.is-editable :deep(.canvas-resize-handles){inset:-4px;}
</style>
