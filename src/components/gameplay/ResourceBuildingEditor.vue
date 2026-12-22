<script setup lang="ts">
import { computed } from 'vue';
import { Plus, RotateCcw, Trash2, Upload } from '@lucide/vue';
import { open } from '@tauri-apps/plugin-dialog';
import { useWorkspaceStore } from '../../stores/workspace';
import { useGameplayRuleDraft } from '../../composables/use-gameplay-rule-draft';
import { addResourceBuilding } from '../../features/gameplay/building-cards';
import type { ResourceBuildingLevel } from '../../types/gameplay-rules';
import ResourceBuildingIcon from './ResourceBuildingIcon.vue';
import ResourceBuildingCard from './ResourceBuildingCard.vue';
import CardFieldControl from '../cards/CardFieldControl.vue';
import { coreCardFields } from '../../card-fields/core-fields';
import SmartNumberControl from '../ui/SmartNumberControl.vue';
const props = withDefaults(defineProps<{ buildingId: string; disabled?: boolean }>(), { disabled: false });
const emit=defineEmits<{select:[id:string]}>();
const workspace = useWorkspaceStore();
const { draft, error, save, retry, reset } = useGameplayRuleDraft('cards', '资源建筑卡');
const building = computed(() => draft.value.buildings?.find(b => b.id === props.buildingId));
const resources = computed(() => draft.value.resources ?? []);
const commonFields = coreCardFields.filter(f => ['round', 'tech', 'max-times'].includes(f.id));
const commonKey = (id: string) => id === 'max-times' ? 'maxTimes' : id === 'tech' ? 'tech' : 'round';
function updateCommon(id: string, value: string) {
  if (!building.value || !value.trim()) return;
  building.value[commonKey(id)] = Number(value); void save();
}
const usedLevel = computed(() => Math.max(0, ...(draft.value.scenarios ?? []).flatMap(s => (s.buildings ?? []).filter(b => b.building === props.buildingId).map(b => b.level))));
function cost(level: ResourceBuildingLevel, resource: string, value: string) {
  const costs = level.costs ??= []; const found = costs.find(c => c.resource === resource);
  if (found) found.amount = Number(value); else costs.push({ resource, amount: Number(value) });
  void save();
}
async function upload(kind: 'building' | 'buildingCard' | 'buildingLevel', level?: number) {
  const id = building.value?.id, session = workspace.projectSessionGeneration;
  try {
    const sourcePath = await open({ title: kind === 'buildingCard' ? '卡面图片' : level ? `${level} 级地图建筑图标` : '通用地图建筑图标', multiple: false, filters: [{ name: '图片', extensions: ['png','jpg','jpeg','webp'] }] });
    if (id && typeof sourcePath === 'string' && session === workspace.projectSessionGeneration) await save({ kind, id, sourcePath, level });
  } catch (cause) { error.value = cause instanceof Error ? cause.message : String(cause); }
}
function addLevel() { if (!building.value) return; const next = JSON.parse(JSON.stringify(building.value.levels.at(-1))) as ResourceBuildingLevel; delete next.icon; building.value.levels.push(next); void save(); }
async function addBuilding(){
  const resource=resources.value.find(r=>r.id===building.value?.resource);if(!resource)return;
  try{const next=addResourceBuilding(draft.value,resource,(workspace.cardDefinitions?.groups??[]).flatMap(g=>g.definitions.map(c=>Number(c.id))));emit('select',next.id);await save();}
  catch(cause){error.value=cause instanceof Error?cause.message:String(cause);}
}
function remove() { draft.value.buildings = draft.value.buildings?.filter(b => b.id !== props.buildingId); void save(); }
</script>
<template>
  <section v-if="building" class="resource-building-editor">
    <header class="card-editor-header">
      <div><span class="card-editor-mark" aria-hidden="true">建设</span><div class="card-editor-heading"><h2 class="card-editor-title">{{building.name}}</h2><span>通用卡片 · #{{building.cardId}}</span></div></div>
      <div class="card-editor-actions"><button class="button button--danger" type="button" :disabled="disabled || usedLevel > 0" :title="usedLevel ? '请先移除剧本中的初始建筑' : ''" @click="remove"><Trash2 :size="17"/>删除</button></div>
    </header>
    <div class="card-editor-scroll">
      <section class="card-visual-content" aria-label="卡面与卡片说明">
        <div class="building-card-visual">
          <button type="button" class="building-card-preview" aria-label="替换卡面图片" :disabled="disabled" @click="upload('buildingCard')"><ResourceBuildingCard :building="building"/><span class="building-card-hint">点击替换卡面图片</span></button>
          <button v-if="building.cardImage" type="button" class="button button--quiet" :disabled="disabled" @click="delete building.cardImage;save()"><RotateCcw :size="15"/>恢复默认卡面</button>
        </div>
        <label class="card-description-editor"><span>卡片说明</span><textarea :value="building.intro ?? `${building.name}：建造或升级，增加资源产量`" maxlength="4096" :disabled="disabled" @input="building.intro=($event.target as HTMLTextAreaElement).value;save()"/></label>
      </section>
      <form class="card-editor-form" @submit.prevent>
        <fieldset class="card-field-group"><legend>卡片属性</legend><div class="card-field-grid building-fields">
          <label class="field"><span>卡片名称</span><input v-model="building.name" maxlength="40" :disabled="disabled" @input="save()"/></label>
          <label class="field"><span>产出资源</span><select v-model="building.resource" :disabled="disabled" @change="save()"><option v-for="resource in resources" :key="resource.id" :value="resource.id">{{resource.name}}</option></select></label>
          <label class="field"><span>允许建造的地形</span><select v-model="building.terrain" :disabled="disabled" @change="save()"><option value="land">陆地</option><option value="sea">海洋</option><option value="any">陆地和海洋</option></select></label>
          <CardFieldControl v-for="field in commonFields" :key="field.id" :contribution="field" :model-value="String(building[commonKey(field.id)] ?? (field.id === 'tech' ? 1 : 0))" :disabled="disabled" @update="updateCommon(field.id,$event)"/>
        </div></fieldset>
        <fieldset class="card-field-group"><legend>通用地图图标</legend><div class="building-map-visual">
          <button type="button" class="building-icon-preview" aria-label="替换通用地图建筑图标" :disabled="disabled" @click="upload('building')"><ResourceBuildingIcon :building="building" :resources="resources" :revision="workspace.summary?.revision"/></button>
          <div><p>未设置独立等级图标时使用。等级数字由图片提供，不再自动叠加。</p><div class="building-tools"><button class="button button--quiet" type="button" :disabled="disabled" @click="upload('building')"><Upload :size="15"/>替换通用图标</button><button class="button button--quiet" type="button" :disabled="disabled || !building.icon" @click="building.icon='';save()"><RotateCcw :size="15"/>恢复默认</button></div></div>
        </div></fieldset>
        <fieldset v-for="(level,index) in building.levels" :key="index" class="card-field-group"><legend>{{index+1}} 级 · {{index === 0 ? '建造' : '升级'}}</legend>
          <div class="building-map-visual">
            <button type="button" class="building-icon-preview" :aria-label="`替换${index+1}级地图图标`" :disabled="disabled" @click="upload('buildingLevel',index+1)"><ResourceBuildingIcon :building="building" :resources="resources" :revision="workspace.summary?.revision" :level="index+1"/></button>
            <div><p>{{level.icon?'使用本级独立图标':'继承通用图标'}} · 请在图片中包含所需罗马数字。</p><div class="building-tools"><button class="button button--quiet" type="button" :disabled="disabled" @click="upload('buildingLevel',index+1)"><Upload :size="15"/>替换本级图标</button><button class="button button--quiet" type="button" :disabled="disabled || !level.icon" @click="delete level.icon;save()"><RotateCcw :size="15"/>继承通用</button></div></div>
          </div>
          <div class="card-field-grid building-fields">
            <label class="field"><span>本级总附加收入</span><SmartNumberControl :model-value="level.income" :min="0" :max="999999" :disabled="disabled" aria-label="本级总附加收入" @update="level.income=Number($event);save()"/><small>比上一级增加 {{level.income-(building.levels[index-1]?.income??0)}}</small></label>
            <label class="field"><span>金钱消耗</span><SmartNumberControl :model-value="level.money" :min="0" :max="999999" :disabled="disabled" aria-label="金钱消耗" @update="level.money=Number($event);save()"/></label>
            <label class="field"><span>工业消耗</span><SmartNumberControl :model-value="level.industry" :min="0" :max="999999" :disabled="disabled" aria-label="工业消耗" @update="level.industry=Number($event);save()"/></label>
            <label v-for="resource in resources" :key="resource.id" class="field"><span>{{resource.name}}消耗</span><SmartNumberControl :model-value="level.costs?.find(c=>c.resource===resource.id)?.amount ?? 0" :min="0" :max="999999" :disabled="disabled" :aria-label="`${resource.name}消耗`" @update="cost(level,resource.id,$event)"/></label>
          </div>
        </fieldset>
        <p class="building-help">每块地只能保留一种建筑。本级附加收入与地块基础收入相加，升级收益不能递减。</p>
        <div class="building-tools"><button class="button button--quiet" type="button" :disabled="disabled || building.levels.length>=20" @click="addLevel"><Plus :size="15"/>增加等级</button><button class="button button--quiet" type="button" :disabled="disabled || building.levels.length<=Math.max(1,usedLevel)" @click="building.levels.pop();save()">移除最高等级</button><button class="button button--quiet" type="button" :disabled="disabled || (draft.buildings?.length??0)>=64" @click="addBuilding"><Plus :size="15"/>新增同资源建筑卡</button></div>
      </form>
    </div>
    <footer class="card-editor-footer"><span v-if="error" class="card-editor-error" role="alert">{{error}} <button class="button button--quiet" type="button" @click="retry">重试保存</button></span><span v-else></span><button class="button button--quiet" type="button" :disabled="!error" @click="reset"><RotateCcw :size="17"/>放弃未保存修改</button></footer>
  </section>
</template>
<style scoped>
.resource-building-editor{display:flex;flex-direction:column;min-height:0;height:100%;color:var(--text-primary);}
.building-fields{grid-template-columns:repeat(auto-fit,minmax(min(100%,200px),1fr));}
.building-fields .field{display:grid;gap:7px;min-width:0;align-content:start;}
.building-fields input,.building-fields select{width:100%;min-width:0;box-sizing:border-box;min-height:34px;padding:6px 9px;border:1px solid var(--border-subtle);border-radius:var(--radius-control);background:var(--surface-solid);color:var(--text-primary);font:inherit;}
.building-card-visual{display:grid;gap:8px;max-width:240px;}
.building-card-preview{display:grid;gap:6px;border:0;padding:0;background:transparent;position:relative;width:100%;border-radius:8px;overflow:hidden;}
.building-card-preview .resource-building-card{width:100%;aspect-ratio:221/324;}
.building-card-hint{padding:4px;color:var(--text-secondary);font-size:12px;}
.building-map-visual{display:flex;flex-wrap:wrap;align-items:center;gap:16px;}
.building-icon-preview{display:grid;place-items:center;border:1px solid var(--border-subtle);border-radius:8px;background:var(--surface-inset);width:96px;height:96px;}
.building-icon-preview .resource-building-icon{width:56px;height:64px;}
.building-tools{display:flex;flex-wrap:wrap;gap:8px;align-items:center;}
.building-help,.building-map-visual p{font-size:12px;color:var(--text-muted);line-height:1.6;}
button:focus-visible,input:focus-visible,select:focus-visible{outline:2px solid var(--focus-ring,var(--accent));outline-offset:2px;}
</style>
