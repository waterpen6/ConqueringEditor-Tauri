<script setup lang="ts">
import { computed, nextTick, onMounted, ref } from 'vue';
import { Gem, Plus, RotateCcw, Trash2, X } from '@lucide/vue';
import { open } from '@tauri-apps/plugin-dialog';
import { useWorkspaceStore } from '../../stores/workspace';
import { useGameplayRuleDraft } from '../../composables/use-gameplay-rule-draft';
import { useDialogFocus } from '../../composables/use-dialog-focus';
import type { CanonicalScenario } from '../../types/contracts';
import ResourceIcon from './ResourceIcon.vue';
import ToggleSwitch from '../ui/ToggleSwitch.vue';
import { addResourceBuilding } from '../../features/gameplay/building-cards';
import { clearInactiveResourceTargets, removeResource, resourceRemovalSummary, resourceVictoryReferences } from '../../features/gameplay/resource-lifecycle';

const props = defineProps<{ scenario?: CanonicalScenario; moduleId: string }>();
const emit = defineEmits<{ close: [] }>();
const workspace = useWorkspaceStore();
const { draft, error, pending, save, retry, reset, dirty } = useGameplayRuleDraft(props.moduleId, '自定义资源');
const dialog = ref<HTMLDialogElement | null>(null), nameInput = ref<HTMLInputElement | null>(null);
const newName = ref('');
const removeId = ref(''), localError = ref('');
const { trapFocus } = useDialogFocus(dialog, () => nameInput.value);
const resources = computed(() => draft.value.resources ?? []);
const configured = computed(() => draft.value.scenarios?.find(s => s.file === props.scenario?.fileName));
onMounted(() => { void nextTick(() => dialog.value?.showModal()); });
function scenarioRules() {
  if (!props.scenario) return null;
  let rules = configured.value;
  if (!rules) { rules = { file: props.scenario.fileName, mapId: props.scenario.mapId, enabledResources: [] }; (draft.value.scenarios ??= []).push(rules); }
  return rules;
}
async function add() {
  if (!newName.value.trim() || resources.value.length >= 32) return;
  const id = `r-${crypto.randomUUID()}`;
  (draft.value.resources ??= []).push({ id, name: newName.value.trim(), icon: '' });
  const rules = scenarioRules(); if (rules) (rules.enabledResources ??= []).push(id);
  newName.value = ''; await save();
}
function enable(id: string, enabled: boolean) {
  const current = props.scenario ? scenarioRules() : null;
  const targets = current ? [current] : draft.value.scenarios ?? [];
  if (!targets.length) { localError.value = '请先在地图页面为剧本启用此资源。'; return; }
  const goals = enabled ? [] : resourceVictoryReferences(targets, id);
  if (goals.length) { localError.value = `此资源用于 ${goals.join('、')} 的胜利条件，请先调整目标再禁用。`; return; }
  if (!enabled) clearInactiveResourceTargets(targets, id);
  for (const rules of targets) {
    const values = new Set(rules.enabledResources); enabled ? values.add(id) : values.delete(id);
    rules.enabledResources = [...values];
  }
  localError.value = ''; void save();
}
function enabled(id: string): boolean { return props.scenario ? configured.value?.enabledResources?.includes(id) ?? false : draft.value.scenarios?.some(s => s.enabledResources?.includes(id)) ?? false; }
async function upload(id: string) {
  const session = workspace.projectSessionGeneration;
  const source = await open({ title: '上传资源图标', multiple: false, directory: false, filters: [{ name: '图片', extensions: ['png', 'jpg', 'jpeg', 'webp'] }] });
  if (typeof source === 'string' && session === workspace.projectSessionGeneration) await save({ kind: 'resource', id, sourcePath: source });
}
function requestRemove(id: string) {
  const goals = resourceVictoryReferences(draft.value.scenarios ?? [], id);
  localError.value = goals.length ? `此资源用于 ${goals.join('、')} 的胜利条件，请先调整目标再删除。` : '';
  removeId.value = goals.length ? '' : id;
}
async function remove(id: string) {
  try { removeResource(draft.value, id); } catch (cause) { localError.value = String(cause instanceof Error ? cause.message : cause); return; }
  if (await save()) removeId.value = '';
}
function addBuilding(id: string) {
  const resource = resources.value.find(r => r.id === id); if (!resource) return;
  try {
    addResourceBuilding(draft.value, resource, (workspace.cardDefinitions?.groups ?? []).flatMap(g => g.definitions.map(c => Number(c.id))));
    localError.value = ''; void save();
  } catch (cause) { localError.value = String(cause instanceof Error ? cause.message : cause); }
}
async function close() { if (pending.value) await workspace.flushPendingWrites(); if (dirty() && !await save()) return; dialog.value?.close(); emit('close'); }
</script>
<template>
  <Teleport to="body">
  <dialog ref="dialog" class="resource-manager-dialog glass-modal" @cancel.prevent="close" @keydown="trapFocus">
    <header><Gem :size="21" aria-hidden="true"/><div><h2>自定义资源</h2><p>{{scenario?'为当前剧本选择启用的资源。':'管理工程中的资源。'}}新增时自动关联建筑卡。</p></div><button class="icon-button resource-action" type="button" aria-label="关闭资源管理" @click="close"><X :size="18"/></button></header>
    <form class="resource-manager-add" @submit.prevent="add"><input ref="nameInput" v-model="newName" aria-label="新增资源名称" maxlength="40" placeholder="输入资源名称，例如：石油"/><button class="button button--primary" type="submit" :disabled="!newName.trim() || resources.length >= 32"><Plus :size="16"/>添加</button></form>
    <div class="resource-manager-list">
      <article v-for="resource in resources" :key="resource.id" class="resource-manager-item">
        <button class="resource-icon-upload" type="button" :aria-label="`更换${resource.name}图标`" title="点击更换图标" @click="upload(resource.id)"><ResourceIcon :icon="resource.icon" :name="resource.name" :revision="workspace.summary?.revision"/></button>
        <div class="resource-manager-name"><input v-model="resource.name" :aria-label="`${resource.name}的名称`" maxlength="40" @change="save()"/><span v-if="draft.buildings?.some(b=>b.resource===resource.id)">{{draft.buildings.filter(b=>b.resource===resource.id).length}} 张建筑卡 · 在卡牌页设置等级收益</span><button v-else class="resource-link" type="button" :disabled="pending>0" @click="addBuilding(resource.id)">补建关联建筑卡</button></div>
        <ToggleSwitch class="resource-manager-toggle" :model-value="enabled(resource.id)" :label="enabled(resource.id)?'已启用':'已禁用'" @update="enable(resource.id,$event)"/>
        <div class="resource-manager-tools"><button v-if="resource.icon" class="icon-button resource-action" type="button" aria-label="恢复默认图标" title="恢复默认图标" @click="resource.icon='';save()"><RotateCcw :size="15"/></button><button class="icon-button resource-action" type="button" :aria-label="`删除${resource.name}`" title="删除资源" @click="requestRemove(resource.id)"><Trash2 :size="15"/></button></div>
        <div v-if="removeId===resource.id" class="resource-manager-confirm"><p>删除“{{resource.name}}”？{{resourceRemovalSummary(draft,resource.id)}}可通过撤销恢复。</p><button class="button button--danger" type="button" @click="remove(resource.id)">确认删除</button><button class="button button--quiet" type="button" @click="removeId=''">取消</button></div>
      </article>
      <p v-if="!resources.length" class="resource-manager-empty">创建后即可在地块收入、国家库存和卡牌费用中编辑此资源。</p>
    </div>
    <p class="resource-manager-note">{{scenario?'开关仅影响当前剧本。':'开关影响所有已配置剧本。'}}禁用保留库存、收益和建筑设置，再次启用后恢复。点击图标可上传图片。</p>
    <p v-if="error" class="resource-editor-error" role="alert">{{error}} <button class="button button--quiet" type="button" @click="retry">重试</button><button class="button button--quiet" type="button" @click="reset">放弃未保存修改</button></p>
    <p v-if="localError" class="resource-editor-error" role="alert">{{localError}}</p>
    <footer><span>{{resources.length}} / 32 种资源</span><button class="button button--primary" type="button" @click="close">完成</button></footer>
  </dialog>
  </Teleport>
</template>
<style scoped>
.resource-manager-dialog{width:min(640px,calc(100vw - 32px));max-height:min(780px,calc(100dvh - 32px));padding:20px;color:var(--text-primary);background:var(--surface-solid);border:1px solid var(--border-strong);border-radius:12px;overflow:auto;box-sizing:border-box;}
.resource-manager-dialog::backdrop{background:var(--modal-backdrop,rgba(0,0,0,.36));}
header{display:flex;align-items:center;gap:12px;}header>div{flex:1;min-width:0;}h2{font-size:18px;margin:0;}p{font-size:12px;line-height:1.6;color:var(--text-muted);}header p{margin:4px 0 0;}
.resource-manager-add{display:flex;align-items:center;gap:8px;margin:18px 0 14px;}.resource-manager-add>input{flex:1;}input{width:100%;min-width:0;min-height:36px;padding:7px 10px;box-sizing:border-box;border:1px solid var(--border-subtle);border-radius:6px;background:var(--surface-inset);color:var(--text-primary);font:inherit;font-size:13px;}input:focus-visible,button:focus-visible{outline:2px solid var(--focus-ring,var(--accent));outline-offset:2px;}.button{min-height:36px;padding:6px 12px;font-size:12px;font-weight:600;white-space:nowrap;}.resource-action{width:32px;height:32px;min-height:32px;min-width:32px;padding:0;border-radius:6px;}
.resource-manager-list{display:grid;gap:8px;}.resource-manager-item{display:grid;grid-template-columns:38px minmax(100px,1fr) auto auto;gap:10px;align-items:center;padding:12px;border:1px solid var(--border-subtle);border-radius:8px;background:var(--surface-raised);}.resource-icon-upload{display:grid;place-items:center;width:38px;height:38px;padding:5px;border:1px solid var(--border-subtle);border-radius:7px;background:var(--surface-solid);cursor:pointer;}.resource-icon-upload:hover{border-color:var(--accent);background:var(--accent-soft);}.resource-icon-upload .resource-icon{width:26px;height:26px;}.resource-manager-name{min-width:0;display:grid;gap:5px;}.resource-manager-name>span{font-size:11px;line-height:1.5;color:var(--text-muted);}.resource-manager-tools{display:flex;gap:2px;align-items:center;grid-column:4;}.resource-manager-toggle{white-space:nowrap;}.resource-link{justify-self:start;padding:2px 0;border:0;background:none;color:var(--accent-strong);font-size:11px;cursor:pointer;}.resource-link:hover{text-decoration:underline;}.resource-link:disabled{opacity:.45;cursor:default;}.resource-manager-confirm{grid-column:1/-1;display:flex;gap:8px;align-items:center;flex-wrap:wrap;}.resource-manager-confirm p{flex:1;margin:0;}.resource-manager-empty{padding:20px;text-align:center;border:1px dashed var(--border-subtle);border-radius:8px;}.resource-manager-note{margin:12px 0 16px;font-size:11px;}.resource-editor-error{color:var(--danger);}footer{display:flex;align-items:center;justify-content:space-between;border-top:1px solid var(--border-subtle);padding-top:12px;font-size:12px;color:var(--text-muted);}@media(max-width:560px){.resource-manager-item{grid-template-columns:38px minmax(0,1fr) auto;}.resource-manager-tools{grid-column:3;grid-row:1;}.resource-manager-toggle{grid-column:2/-1;}.resource-manager-dialog{padding:16px;}}
</style>
