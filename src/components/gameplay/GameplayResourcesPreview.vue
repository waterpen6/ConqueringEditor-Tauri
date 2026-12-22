<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { useWorkspaceStore } from '../../stores/workspace';
import { activeResourceBuildings } from '../../features/gameplay/scenario-buildings';
import ResourceIcon from './ResourceIcon.vue';
import type { GameplayRules } from '../../types/gameplay-rules';
type Layout = GameplayRules['layout'];
const props = withDefaults(defineProps<{ width: number; height: number; scale?: number; cardMode?: boolean; layoutOverride?:Layout; showAll?:boolean; interactive?:boolean; selected?:boolean; zoom?:number }>(), { scale: 1, cardMode: false, zoom:1 });
const emit=defineEmits<{select:[]; 'update:layout':[value:Layout]; commit:[]}>();
const workspace = useWorkspaceStore();
const page = ref(0);
const rules = computed(() => workspace.gameplayRules);
const scenario = computed(() => workspace.importedScenarioArtifact?.scenario);
const current = computed(() => rules.value?.scenarios?.find(s => s.file === scenario.value?.fileName));
const resources = computed(() => (rules.value?.resources ?? []).filter(r => props.showAll || !scenario.value || current.value?.enabledResources?.includes(r.id)));
const country = computed(() => scenario.value?.countries.find(c => c.ai==='0')?.id ?? scenario.value?.countries[0]?.id);
const stock = (id: string): number => current.value?.stocks?.find(s => s.country === country.value)?.values?.find(v => v.resource === id)?.amount ?? 0;
const layout=computed(()=>props.layoutOverride??rules.value?.layout??{x:16,y:68,width:540,rowHeight:28,iconSize:22,columns:3});
const customLayout=computed(()=>{const l=layout.value;return l.x!==16||l.y!==68||l.width!==540||l.rowHeight!==28||l.iconSize!==22||l.columns!==3;});
const incomes=computed(()=>{
  const values=new Map<string,number>();
  const shared=new Map(rules.value?.maps?.find(m=>m.mapId===scenario.value?.mapId)?.areas?.map(a=>[a.areaId,a.values]));
  const overrides=new Map(current.value?.yields?.map(a=>[a.areaId,a.values]));
  const extras=new Map<number,Map<string,number>>();
   for(const {definition,state} of activeResourceBuildings(rules.value,current.value).values())extras.set(state.areaId,new Map([[definition.resource,definition.levels[state.level-1]?.income??0]]));
  const enabled=workspace.importedScenarioArtifact?.scenarioAreaEnableState?.enabledAreas;
  for(const area of Object.values(scenario.value?.areas??{}))if(area.countryId===country.value&&(!enabled||enabled[area.id]))for(const resource of resources.value){
    const base=overrides.get(area.id)?.find(v=>v.resource===resource.id)?.amount??shared.get(area.id)?.find(v=>v.resource===resource.id)?.amount??0;
    values.set(resource.id,Math.min(999999,(values.get(resource.id)??0)+Math.min(999999,base+(extras.get(area.id)?.get(resource.id)??0))));
  }
  return values;
});
const box = computed(() => {
  if(props.cardMode)return {x:0,y:0,width:props.width,columns:1,count:Math.max(1,Math.floor(props.height/22)-1),row:22,icon:18};
  const value = layout.value;
  const scale = props.scale;
  const x = Math.min(value.x * scale, Math.max(0, props.width - 160 * scale));
  const y = Math.min(value.y * scale, Math.max(0, props.height - 160 * scale));
  const width = Math.max(1, Math.min(value.width * scale, props.width - x - 8 * scale));
  const columns = Math.max(1, Math.min(value.columns, Math.floor(width / (170 * scale))));
  const rows = Math.max(1, Math.min(3, Math.floor((props.height - y - 32 * scale) / (value.rowHeight * scale))));
  return { x, y, width, columns, count: columns * rows, row: value.rowHeight * scale, icon: value.iconSize * scale };
});
const pages = computed(() => Math.max(1, Math.ceil(resources.value.length / box.value.count)));
const visible = computed(() => resources.value.slice(page.value * box.value.count, (page.value + 1) * box.value.count));
watch(pages, value => { page.value %= value; });
let drag:{pointer:number;x:number;y:number;layout:Layout;resize:boolean}|null=null;
function begin(event:PointerEvent,resize=false){if(!props.interactive||event.button!==0)return;emit('select');drag={pointer:event.pointerId,x:event.clientX,y:event.clientY,layout:{...layout.value,x:box.value.x/props.scale,y:box.value.y/props.scale,width:resize?box.value.width/props.scale:layout.value.width},resize};(event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);event.preventDefault();}
function move(event:PointerEvent){if(!drag||drag.pointer!==event.pointerId)return;const dx=(event.clientX-drag.x)/(props.zoom*props.scale),dy=(event.clientY-drag.y)/(props.zoom*props.scale);const value={...drag.layout};if(drag.resize)value.width=Math.round(Math.max(160,Math.min(1100,drag.layout.width+dx)));else{value.x=Math.round(Math.max(0,Math.min(1100,props.width/props.scale-160,drag.layout.x+dx)));value.y=Math.round(Math.max(0,Math.min(600,props.height/props.scale-160,drag.layout.y+dy)));}emit('update:layout',value);}
function end(event:PointerEvent){if(drag?.pointer!==event.pointerId)return;drag=null;emit('commit');}
function key(event:KeyboardEvent){if(!props.interactive)return;const delta=({ArrowLeft:[-1,0],ArrowRight:[1,0],ArrowUp:[0,-1],ArrowDown:[0,1]} as Record<string,number[]>)[event.key];if(!delta)return;event.preventDefault();event.stopPropagation();const step=event.shiftKey?10:1;emit('update:layout',{...layout.value,x:Math.max(0,Math.min(1100,layout.value.x+delta[0]!*step)),y:Math.max(0,Math.min(600,layout.value.y+delta[1]!*step))});emit('commit');}
</script>
<template>
  <div v-if="resources.length && (cardMode || customLayout || interactive && selected)" class="gameplay-resource-preview" :class="{ 'is-card': cardMode, 'is-interactive':interactive, 'is-selected':selected }"
    :style="cardMode ? {} : { left: `${box.x}px`, top: `${box.y}px`, width: `${box.width}px`, fontSize: `${12*scale}px` }"
    :tabindex="interactive?0:undefined" :role="interactive?'group':undefined" aria-label="自定义资源栏，可拖动或用方向键移动" @pointerdown.stop="begin($event)" @pointermove="move" @pointerup="end" @pointercancel="end" @lostpointercapture="end" @keydown="key">
    <header><span>{{cardMode?'资源库存':'资源 / 回合收入'}}</span><button type="button" @pointerdown.stop @click.stop="page=(page+1)%pages">{{page+1}} / {{pages}}{{pages>1?' 下一页':''}}</button></header>
    <div class="gameplay-resource-preview__grid" :style="{gridTemplateColumns:`repeat(${cardMode?1:box.columns},minmax(0,1fr))`}">
      <div v-for="resource in visible" :key="resource.id" :style="{ minHeight: `${box.row}px` }">
        <ResourceIcon :icon="resource.icon" :name="resource.name" :revision="workspace.summary?.revision" :style="{width:`${box.icon}px`,height:`${box.icon}px`}"/>
        <span :title="resource.name">{{resource.name}}</span><b>{{stock(resource.id)}}<small v-if="!cardMode"> (+{{incomes.get(resource.id)??0}})</small></b>
      </div>
    </div>
    <button v-if="interactive && selected" class="resource-width-handle" type="button" aria-label="拖动调整资源栏宽度" @pointerdown.stop="begin($event,true)" @pointermove="move" @pointerup="end" @pointercancel="end" @lostpointercapture="end"/>
  </div>
</template>
<style scoped>
.gameplay-resource-preview{position:absolute;z-index:9;color:#fff;background:#152525ed;padding:6px 8px;box-sizing:border-box;pointer-events:none;overflow:hidden;}
.gameplay-resource-preview header{display:flex;align-items:center;justify-content:space-between;gap:8px;min-height:22px;font-size:inherit;}
button{pointer-events:auto;color:inherit;background:none;border:0;font:inherit;cursor:pointer;}
.gameplay-resource-preview__grid{display:grid;gap:0 8px;}.gameplay-resource-preview__grid>div{min-width:0;display:flex;align-items:center;gap:5px;}
.gameplay-resource-preview__grid span{min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;}.gameplay-resource-preview__grid b{font-variant-numeric:tabular-nums;flex:none;}
.is-card{position:relative;width:100%;color:#0b1f31;background:#d9d3bb;font-size:12px;}
.resource-icon :deep(img){object-fit:contain;}.resource-icon :deep(svg){max-width:100%;max-height:100%;}
.is-interactive{pointer-events:auto;cursor:move;touch-action:none;overflow:visible;}.is-selected{outline:2px solid var(--accent);outline-offset:2px;}.resource-width-handle{position:absolute;right:-5px;top:50%;width:10px;height:22px;margin-top:-11px;padding:0;background:var(--surface-solid);border:1px solid var(--accent);border-radius:3px;cursor:ew-resize;touch-action:none;}small{font-size:inherit;font-weight:400;}
</style>
