<script setup lang="ts">
import { computed, ref } from "vue";
import { useGameplayRuleDraft } from '../../composables/use-gameplay-rule-draft';
import { useWorkspaceStore } from "../../stores/workspace";
import type { CanonicalScenario } from "../../types/contracts";
import type { ResourceAreaYield } from "../../types/gameplay-rules";
import { activeResourceBuilding } from '../../features/gameplay/scenario-buildings';
import ResourceIcon from "./ResourceIcon.vue";
import { Plus, RotateCcw } from '@lucide/vue';
import SmartNumberControl from '../ui/SmartNumberControl.vue';
import ResourceManagerDialog from './ResourceManagerDialog.vue';
const props=withDefaults(defineProps<{scenario:CanonicalScenario;areaId:number;scope?:'scenario'|'global';moduleId?:string}>(),{scope:'scenario'});
const managerOpen=ref(false);
const workspace=useWorkspaceStore();
const {draft,error,save}=useGameplayRuleDraft(props.moduleId??(props.scenario.mode==='battle'?'campaign':'conquest'),'地块资源');
const rules=computed(()=>draft.value.scenarios?.find(s=>s.file===props.scenario.fileName));
const resources=computed(()=>(draft.value.resources??[]).filter(r=>props.scope==='global'||rules.value?.enabledResources?.includes(r.id)));
const shared=computed(()=>draft.value.maps?.find(m=>m.mapId===props.scenario.mapId)?.areas?.find(a=>a.areaId===props.areaId)?.values??[]);
const overrides=computed(()=>rules.value?.yields?.find(a=>a.areaId===props.areaId)?.values??[]);
function base(id:string){return (props.scope==='scenario'?overrides.value.find(v=>v.resource===id)?.amount:undefined)??shared.value.find(v=>v.resource===id)?.amount??0;}
const activeBuilding=computed(()=>activeResourceBuilding(draft.value,rules.value,props.areaId));
function extra(id:string){const current=activeBuilding.value;return props.scope==='global'||current?.definition.resource!==id?0:current.definition.levels[current.state.level-1]?.income??0;}
function yieldAreas():ResourceAreaYield[]|null{
  if(props.areaId<0)return null;
  if(props.scope==='scenario')return rules.value?(rules.value.yields??=[]):null;
  let map=draft.value.maps?.find(m=>m.mapId===props.scenario.mapId);
  if(!map){map={mapId:props.scenario.mapId,areas:[]};(draft.value.maps??=[]).push(map);}
  return map.areas??=[];
}
function set(id:string,input:string){
  const amount=Number(input);if(!Number.isInteger(amount)||amount<0||amount>999999)return;
  const areas=yieldAreas();if(!areas)return;
  let area=areas.find(a=>a.areaId===props.areaId);if(!area){area={areaId:props.areaId,values:[]};areas.push(area);}
  const values=area.values??=[];const value=values.find(v=>v.resource===id);if(value)value.amount=amount;else values.push({resource:id,amount});void save();
}
function inherit(id:string){const area=yieldAreas()?.find(a=>a.areaId===props.areaId);if(area){area.values=area.values?.filter(v=>v.resource!==id);void save();}}
</script>
<template>
  <section class="resource-economy">
    <div v-if="resources.length" class="resource-economy-grid">
      <article v-for="r in resources" :key="r.id" class="resource-income-card">
        <header><ResourceIcon :icon="r.icon" :name="r.name" :revision="workspace.summary?.revision"/><strong>{{r.name}}</strong><b>{{Math.min(999999,base(r.id)+extra(r.id))}}</b></header>
        <label><span>基础收入</span><SmartNumberControl :model-value="base(r.id)" :min="0" :max="999999" :step="1" :aria-label="`${r.name}基础收入`" @update="set(r.id,$event)"/></label>
        <dl><div><dt>基础收入</dt><dd>{{base(r.id)}}</dd></div><div><dt>建筑收入</dt><dd>+{{extra(r.id)}}</dd></div></dl>
        <button v-if="scope==='scenario'&&overrides.some(v=>v.resource===r.id)" class="button button--quiet resource-inherit" type="button" @click="inherit(r.id)"><RotateCcw :size="13"/>继承地图 {{shared.find(v=>v.resource===r.id)?.amount??0}}</button>
      </article>
    </div>
    <div class="resource-economy-add"><button class="button button--quiet" type="button" aria-label="添加或管理自定义资源" @click="managerOpen=true"><Plus :size="17"/>自定义资源</button></div>
    <p v-if="error" role="alert">{{error}} <button class="button button--quiet" type="button" @click="save()">重试保存</button></p>
    <ResourceManagerDialog v-if="managerOpen" :scenario="scenario" :module-id="moduleId??(scenario.mode==='battle'?'campaign':'conquest')" @close="managerOpen=false"/>
  </section>
</template>
<style scoped>
.resource-economy{margin:0 22px 18px;padding:12px 0 14px;border-bottom:1px solid var(--border-subtle);min-width:0;display:grid;gap:12px;}.resource-economy-grid{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(100%,160px),1fr));gap:12px;}.resource-income-card{min-width:0;display:grid;gap:8px;padding:10px;border:1px solid var(--border-subtle);border-radius:7px;background:var(--surface-raised);}.resource-income-card header{display:flex;align-items:center;gap:6px;font-size:12px;}.resource-income-card header strong{min-width:0;overflow-wrap:anywhere;flex:1;}.resource-income-card header b{font-size:16px;color:var(--accent-strong);font-variant-numeric:tabular-nums;}.resource-income-card .resource-icon{width:22px;height:22px;}label{display:grid;gap:6px;min-width:0;color:var(--text-secondary);font-size:12px;}dl{margin:0;display:grid;gap:5px;font-size:11px;color:var(--text-muted);}dl>div{display:flex;justify-content:space-between;gap:8px;}dd{margin:0;font-variant-numeric:tabular-nums;}.resource-inherit{justify-self:start;font-size:11px;}.resource-economy-add{display:flex;justify-content:center;align-items:center;gap:8px;min-height:34px;padding-top:0;}.resource-building-levels summary{cursor:pointer;font-size:12px;color:var(--text-secondary);}.resource-building-levels label{margin-top:10px;}p{margin:0;font-size:11px;line-height:1.5;color:var(--text-muted);}[role=alert]{color:var(--danger);}@container(max-width:390px){.resource-economy{margin-inline:16px;}}
.resource-economy-add .button{min-height:34px;padding:5px 10px;font-size:12px;font-weight:600;}
</style>
