<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { MapPinned, Plus, Trash2 } from '@lucide/vue';
import type { VictoryConditionGroup, VictoryCondition, ResourceDefinition } from '../../types/gameplay-rules';
import { newVictoryCondition, victoryArmyIds } from '../../types/gameplay-rules';
import { victoryDisplayText } from '../../features/gameplay/victory-display';
import type { CanonicalScenario, ScenarioAreaEnableState } from '../../types/contracts';
import SmartNumberControl from '../ui/SmartNumberControl.vue';
import AreaPickerGrid from '../ui/AreaPickerGrid.vue';

const props = defineProps<{
  modelValue: VictoryConditionGroup; resources: ResourceDefinition[]; enabledResourceIds: readonly string[]; areaIds: number[]; label: string;
  scenario?: CanonicalScenario; areaEnableState?: ScenarioAreaEnableState | null; great?: boolean;
}>();
const emit = defineEmits<{ 'update:modelValue': [value: VictoryConditionGroup] }>();
const picker = ref<{ id: string; file: string; mapId: number; kind: VictoryCondition['kind'] } | null>(null);
const pickerCondition = computed(() => {
  const target = picker.value;
  if (!target || props.scenario?.fileName !== target.file || props.scenario.mapId !== target.mapId) return null;
  return props.modelValue.conditions.find(c => c.id === target.id && c.kind === target.kind && (c.kind === 'defeatArmy' || c.scope === 'specified')) ?? null;
});
watch(pickerCondition, condition => { if (!condition) picker.value = null; });
const areas = computed(() => Object.values(props.scenario?.areas ?? {}));
const allowedAreaIds = computed(() => new Set(props.areaIds));
const resourceOptions = computed(() => [
  {id:'money',name:'金钱'},{id:'industry',name:'工业'},{id:'tech',name:'科技等级'},
  ...props.resources.map(resource => ({ id: resource.id, name: props.enabledResourceIds.includes(resource.id) ? resource.name : `${resource.name}（选择后启用）` }))
]);
const armyOptions = computed(() => areas.value.flatMap(area => area.armies.map((army,index) => ({
  id: army.instanceId, label: `地块 ${area.id} · ${army.displayName || army.unitType} ${index+1}`
}))));

function update(fn: (group: VictoryConditionGroup) => void) {
  const group = JSON.parse(JSON.stringify(props.modelValue)) as VictoryConditionGroup;
  fn(group); emit('update:modelValue', group);
}
function patch(index: number, value: Partial<VictoryCondition>) { update(g => {
  Object.assign(g.conditions[index]!, value);
  if (value.kind) {
    if (g.conditions.every(c => c.kind === 'holdAreas')) g.turnMode = 'minimum';
    else if (g.turnMode === 'minimum') delete g.turnMode;
  }
}); }
function setTurnMode(group: VictoryConditionGroup, mode: string) {
  if (mode === 'minimum') group.turnMode = 'minimum';
  else delete group.turnMode;
}
function text(event: Event) { return (event.target as HTMLInputElement).value; }
function openAreas(condition: VictoryCondition) {
  if (!props.scenario) return;
  picker.value = { id: condition.id, kind: condition.kind, file: props.scenario.fileName, mapId: props.scenario.mapId };
}
function confirmAreas(value: string) {
  const target = pickerCondition.value;
  if (!target) { picker.value = null; return; }
  const ids = [...new Set(value.split(',').filter(Boolean).map(Number))].sort((a,b) => a-b);
  if (!ids.length || ids.some(id => !Number.isInteger(id) || !allowedAreaIds.value.has(id))) return;
  update(group => { const condition = group.conditions.find(c => c.id === target.id); if (condition) condition.areaIds = ids; });
  picker.value = null;
}
function confirmArmies(ids: string[]) {
  const target = pickerCondition.value;
  if (!target || target.kind !== 'defeatArmy' || !props.scenario) { picker.value = null; return; }
  const selected = [...new Set(ids)];
  const available = new Set(areas.value.filter(a => allowedAreaIds.value.has(a.id)).flatMap(a => a.armies.map(army => army.instanceId)));
  if (!selected.length || selected.some(id => !available.has(id))) return;
  update(group => {
    const condition = group.conditions.find(c => c.id === target.id);
    if (!condition) return;
    condition.army = selected[0]!;
    if (selected.length > 1) condition.armyIds = selected; else delete condition.armyIds;
  });
  picker.value = null;
}
function selectedArmies(condition: VictoryCondition) {
  const ids = victoryArmyIds(condition);
  if (!ids.length) return '尚未选择目标部队';
  const names = new Map(armyOptions.value.map(a => [a.id, a.label]));
  return `已选 ${ids.length} 支（需全部击败）：${ids.slice(0,4).map(id => names.get(id) ?? `已失效：${id}`).join('；')}${ids.length>4?'…':''}`;
}
function selectedAreas(condition: VictoryCondition) {
  const ids = condition.areaIds ?? [];
  return ids.length ? `已选 ${ids.length} 个地块：${ids.slice(0,12).join('、')}${ids.length > 12 ? '…' : ''}` : '尚未选择目标地块';
}
function addResource(index: number) {
  update(group => {
    const condition = group.conditions[index]!;
    const available = resourceOptions.value.find(r => !condition.resources?.some(v => v.resource === r.id));
    if (available) (condition.resources ??= []).push({ resource: available.id, amount: available.id === 'tech' ? 1 : 100 });
  });
}
</script>

<template>
  <fieldset class="victory-group">
    <legend>{{label}}</legend>
    <label class="field"><span>游戏显示文字（可直接修改）</span><textarea :value="modelValue.displayText ?? victoryDisplayText(modelValue, great)" :placeholder="victoryDisplayText({...modelValue, displayText:undefined}, great)" maxlength="256" rows="2" @input="update(g => g.displayText = text($event))"/></label>
    <div class="actions copy-actions"><small>留空时自动生成；只改变显示文字，不改变判定规则。</small><button class="button button--quiet" type="button" :disabled="modelValue.displayText === undefined" @click="update(g => delete g.displayText)">恢复自动文案</button></div>
    <div class="form-grid">
      <label class="field"><span>组合方式</span><select :value="modelValue.mode" @change="update(g => g.mode = text($event) as 'all'|'any')"><option value="all">全部条件满足</option><option value="any">任一条件满足</option></select></label>
      <label class="field"><span>整组回合判定</span><select :value="modelValue.turnMode ?? 'deadline'" @change="update(g => setTurnMode(g, text($event)))"><option value="deadline">截止回合（越早越好）</option><option value="minimum">至少坚持（越久越好）</option></select></label>
      <label class="field"><span>{{modelValue.turnMode === 'minimum' ? '至少完成回合数' : '整组回合时限'}}</span><SmartNumberControl :min="0" :max="100000" :model-value="modelValue.turnLimit" aria-label="整组回合数，0表示不限" @update="update(g => g.turnLimit = Number($event))"/><small>{{modelValue.turnLimit ? `${modelValue.turnMode==='minimum'?'至少 ':''}${modelValue.turnLimit} 回合${modelValue.turnMode==='minimum'?'':'内'}` : '不限回合'}}</small></label>
    </div>
    <article v-for="(condition,index) in modelValue.conditions" :key="condition.id">
      <div class="form-grid condition-grid">
        <label class="field"><span>条件 {{index+1}}</span><select :value="condition.kind" @change="patch(index,{kind:text($event) as VictoryCondition['kind']})">
          <option value="occupyAreas">占领全部目标地块</option><option value="eliminateEnemies">击败所有敌对势力</option><option value="holdAreas">持续守住目标地块</option><option value="resources">拥有指定资源</option><option value="defeatArmy">击败指定部队</option>
        </select></label>
        <label class="field"><span>{{condition.kind === 'holdAreas' ? '守住回合数' : '条件回合时限'}}</span><SmartNumberControl :min="0" :max="100000" :model-value="condition.turnLimit" aria-label="条件回合数，0表示不限" @update="patch(index,{turnLimit:Number($event)})"/><small>{{condition.turnLimit ? `${condition.turnLimit} 回合${condition.kind==='holdAreas'?'':'内'}` : '不限回合'}}</small></label>
        <button class="button button--quiet field-action" type="button" :disabled="modelValue.conditions.length===1" @click="update(g => g.conditions.splice(index,1))"><Trash2 :size="14"/>移除条件</button>
      </div>
      <template v-if="condition.kind==='occupyAreas' || condition.kind==='holdAreas'">
        <div class="form-grid">
          <label class="field"><span>目标范围</span><select :value="condition.scope" @change="patch(index,{scope:text($event) as VictoryCondition['scope']})"><option value="specified">指定地块</option><option value="allEnabled">所有已开放地块</option><option value="initial">玩家所有初始地块</option></select></label>
          <label class="field"><span>地形范围</span><select :value="condition.terrain" @change="patch(index,{terrain:text($event) as VictoryCondition['terrain']})"><option value="land">仅陆地</option><option value="sea">仅海洋</option><option value="any">陆地和海洋</option></select></label>
        </div>
        <div v-if="condition.scope==='specified'" class="area-target">
          <div class="actions"><button class="button button--quiet" type="button" :disabled="!scenario" @click="openAreas(condition)"><MapPinned :size="16"/>{{condition.areaIds?.length ? '在地图上调整地块' : '在地图上选择地块'}}</button><button class="button button--quiet" type="button" :disabled="!condition.areaIds?.length" @click="patch(index,{areaIds:[]})">清空选择</button></div>
          <p :title="condition.areaIds?.join('、')">{{selectedAreas(condition)}}</p>
          <small v-if="!scenario">等待剧本地图载入后即可选择。</small>
        </div>
        <p v-if="condition.kind==='holdAreas'" class="help">目标必须在开局属于玩家阵营。任一目标被其它阵营占领即永久失守；普通胜利的守点失守立即失败，重大胜利的守点失守只失去重大胜利资格。不限回合时作为其它目标的持续约束。</p>
      </template>
      <template v-if="condition.kind==='resources'">
        <label class="field"><span>资源组合</span><select :value="condition.resourceMatch" @change="patch(index,{resourceMatch:text($event) as 'all'|'any'})"><option value="all">所有所选资源达标</option><option value="any">任一所选资源达标</option></select></label>
        <div v-for="(value,ri) in condition.resources" :key="ri" class="form-grid resource-grid">
          <label class="field"><span>目标资源</span><select :value="value.resource" @change="update(g => { const item=g.conditions[index]!.resources![ri]!;item.resource=text($event);if(item.resource==='tech')item.amount=Math.min(5,Math.max(1,item.amount)); })"><option v-for="r in resourceOptions" :key="r.id" :value="r.id" :disabled="condition.resources?.some((v,i)=>i!==ri && v.resource===r.id)">{{r.name}}</option><option v-if="!resourceOptions.some(r=>r.id===value.resource)" :value="value.resource" disabled>资源不可用：{{value.resource}}</option></select></label>
          <label class="field"><span>至少拥有</span><SmartNumberControl aria-label="资源目标值" :min="value.resource==='tech'?1:0" :max="value.resource==='tech'?5:999999" :model-value="value.amount" @update="update(g => g.conditions[index]!.resources![ri]!.amount=Number($event))"/></label>
          <button class="button button--quiet field-action" type="button" @click="update(g => g.conditions[index]!.resources!.splice(ri,1))"><Trash2 :size="14"/>移除资源</button>
        </div>
        <button class="button button--quiet" type="button" :disabled="resourceOptions.every(r=>condition.resources?.some(v=>v.resource===r.id))" @click="addResource(index)"><Plus :size="14"/>添加资源门槛</button>
      </template>
      <div v-if="condition.kind==='defeatArmy'" class="area-target">
        <div class="actions"><button class="button button--quiet" type="button" :disabled="!scenario" @click="openAreas(condition)"><MapPinned :size="16"/>{{victoryArmyIds(condition).length ? '在地图上调整目标部队' : '在地图上选择部队'}}</button><button class="button button--quiet" type="button" :disabled="!victoryArmyIds(condition).length" @click="patch(index,{army:'',armyIds:undefined})">清空选择</button></div>
        <p>{{selectedArmies(condition)}}</p><small>可跨地块选择一支或多支部队；点击叠兵地块后逐支选择。目标按部队身份跟踪，不随移动改变。</small>
      </div>
    </article>
    <button class="button button--quiet" type="button" :disabled="modelValue.conditions.length>=32" @click="update(g=>g.conditions.push(newVictoryCondition()))"><Plus :size="14"/>添加条件</button>
  </fieldset>
  <AreaPickerGrid v-if="pickerCondition && scenario && pickerCondition.kind !== 'defeatArmy'" :key="pickerCondition.id" :model-value="(pickerCondition.areaIds ?? []).join(',')" :areas="areas" :countries="scenario.countries" :map-id="scenario.mapId" :scenario="scenario" :area-enable-state="areaEnableState" :selectable-area-ids="areaIds" :selectable-terrain="pickerCondition.terrain" :context-label="`${label} · ${pickerCondition.kind==='holdAreas'?'守住地块':'占领地块'}`" multiple @close="picker=null" @confirm="confirmAreas"/>
  <AreaPickerGrid v-if="pickerCondition?.kind === 'defeatArmy' && scenario" :key="pickerCondition.id" model-value="" :selected-army-ids="victoryArmyIds(pickerCondition)" :areas="areas" :countries="scenario.countries" :map-id="scenario.mapId" :scenario="scenario" :area-enable-state="areaEnableState" :selectable-area-ids="areaIds" :context-label="`${label} · 击败指定部队`" multiple pick-armies @close="picker=null" @confirm-armies="confirmArmies"/>
</template>

<style scoped>
.victory-group{min-width:0;margin:16px 0;padding:16px;border:1px solid var(--border-subtle);border-radius:8px;background:var(--surface-solid);color:var(--text-primary);}
legend{padding:0 8px;font-size:14px;font-weight:700;}
.form-grid{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:12px;align-items:start;margin:12px 0;}
.condition-grid,.resource-grid{grid-template-columns:minmax(0,1fr) minmax(135px,1fr) auto;}
.field{display:grid;align-content:start;gap:6px;min-width:0;font-size:12px;color:var(--text-secondary);}
.field>span{min-height:18px;line-height:18px;}
.field-action{margin-top:24px;align-self:start;white-space:nowrap;}
.field select,.field textarea{width:100%;min-width:0;max-width:100%;box-sizing:border-box;padding:6px 9px;border:1px solid var(--border-subtle);border-radius:6px;background:var(--surface-solid);color:var(--text-primary);font:inherit;}
.field select{height:34px;}.field textarea{resize:vertical;line-height:1.5;}.copy-actions{justify-content:space-between;margin-top:6px;}
.field :deep(.smart-number){min-width:0;}
small,.help{font-size:11px;color:var(--text-muted);line-height:1.6;}
article{min-width:0;margin:12px 0;padding:12px;border:1px solid var(--border-subtle);border-radius:8px;background:var(--surface-raised);}
.button{display:inline-flex;align-items:center;justify-content:center;gap:6px;min-height:34px;font-size:12px;}
.actions{display:flex;align-items:center;flex-wrap:wrap;gap:8px;}
.area-target{display:grid;gap:7px;padding:8px 0;min-width:0;}.area-target p{margin:0;color:var(--text-muted);font-size:12px;overflow-wrap:anywhere;}
select:focus-visible{outline:2px solid var(--focus-ring,var(--accent));outline-offset:2px;}
@container victory (max-width:440px){.condition-grid,.resource-grid{grid-template-columns:repeat(2,minmax(0,1fr));}.field-action{grid-column:1/-1;margin-top:0;justify-self:end;}}
@container victory (max-width:330px){.form-grid{grid-template-columns:minmax(0,1fr);}.actions{align-items:stretch;}.actions>.button{flex:1 1 auto;}}
</style>
