<script setup lang="ts">
import { computed } from 'vue';
import type { CanonicalScenario } from '../../types/contracts';
import { useGameplayRuleDraft } from '../../composables/use-gameplay-rule-draft';
import SmartNumberControl from '../ui/SmartNumberControl.vue';
import ResourceIcon from './ResourceIcon.vue';
const props=defineProps<{scenario:CanonicalScenario;countryId:string;moduleId:string;disabled?:boolean}>();
const {draft,error,save}=useGameplayRuleDraft(props.moduleId,'国家初始资源');
const rules=computed(()=>draft.value.scenarios?.find(s=>s.file===props.scenario.fileName));
const resources=computed(()=>(draft.value.resources??[]).filter(r=>rules.value?.enabledResources?.includes(r.id)));
const stock=(resource:string)=>rules.value?.stocks?.find(c=>c.country===props.countryId)?.values?.find(v=>v.resource===resource)?.amount??0;
function set(resource:string,input:string){
  const value=Number(input);if(!Number.isInteger(value)||value<0||value>999999||!rules.value)return;
  let country=rules.value.stocks?.find(c=>c.country===props.countryId);
  if(!country){country={country:props.countryId,values:[]};(rules.value.stocks??=[]).push(country);}
  const values=country.values??=[];const row=values.find(v=>v.resource===resource);
  if(row)row.amount=value;else values.push({resource,amount:value});void save();
}
</script>
<template>
  <div v-if="resources.length" class="country-resource-fields">
    <label v-for="resource in resources" :key="resource.id"><span><ResourceIcon :icon="resource.icon" :name="resource.name"/>{{resource.name}}初始库存</span><SmartNumberControl :model-value="stock(resource.id)" :min="0" :max="999999" :step="1" :disabled="disabled" :aria-label="`${resource.name}初始库存`" @update="set(resource.id,$event)"/></label>
    <p v-if="error" role="alert">{{error}} <button class="button button--quiet" type="button" @click="save()">重试</button></p>
  </div>
</template>
<style scoped>
.country-resource-fields{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(100%,170px),1fr));gap:12px;grid-column:1/-1;padding-top:10px;border-top:1px solid var(--border-subtle);min-width:0;}label{display:grid;gap:7px;min-width:0;}label>span{display:flex;gap:6px;align-items:center;font-size:12px;color:var(--text-secondary);font-weight:600;}.resource-icon{width:22px;height:22px;}p{font-size:12px;color:var(--danger);grid-column:1/-1;margin:0;}
</style>
