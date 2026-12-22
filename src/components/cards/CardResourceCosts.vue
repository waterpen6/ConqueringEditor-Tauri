<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { useWorkspaceStore } from '../../stores/workspace';
import { useWorkspaceLeaveGuard } from '../../composables/use-workspace-leave-guard';
import { useGameplayRuleDraft } from '../../composables/use-gameplay-rule-draft';
import { cardResourceCosts, withCardResourceCosts } from '../../features/cards/resource-costs';
import type { CardDefinitionIdentity } from '../../types/contracts';
import type { ResourceAmount } from '../../types/gameplay-rules';
import ResourceIcon from '../gameplay/ResourceIcon.vue';
import SmartNumberControl from '../ui/SmartNumberControl.vue';

const props = defineProps<{ identity: CardDefinitionIdentity; disabled?: boolean }>();
const workspace = useWorkspaceStore();
const { draft, error, pending, save, retry: retryRules } = useGameplayRuleDraft('cards', '卡牌资源费用');
const invalidInputs = ref<Record<string, string>>({});
const resources = computed(() => workspace.gameplayRules?.resources ?? []);
const key = computed(() => JSON.stringify([props.identity.countryId, Number(props.identity.id)]));
const costs = computed(() => cardResourceCosts(draft.value, props.identity.countryId, Number(props.identity.id)));
const own = computed(() => draft.value.cardCosts?.some(row => row.country === props.identity.countryId && row.cardId === Number(props.identity.id)));
const issue = computed(() => error.value || (Object.keys(invalidInputs.value).length ? '消耗应为 0–999999 的整数。未完成的输入已保留。' : ''));
watch(() => workspace.projectSessionGeneration, () => { invalidInputs.value = {}; });
function value(resource: string): string | number {
  return invalidInputs.value[`${key.value}:${resource}`] ?? costs.value.find(cost => cost.resource === resource)?.amount ?? 0;
}
function stage(values: ResourceAmount[] | null): void {
  if (values === null) {
    for (const inputKey of Object.keys(invalidInputs.value)) if (inputKey.startsWith(`${key.value}:`)) delete invalidInputs.value[inputKey];
  }
  draft.value = withCardResourceCosts(draft.value, props.identity.countryId, Number(props.identity.id), values);
  void save();
}
function input(resource: string, value: string): void {
  const inputKey = `${key.value}:${resource}`;
  const amount = Number(value);
  if (!value.trim() || !Number.isInteger(amount) || amount < 0 || amount > 999999) { invalidInputs.value[inputKey] = value; return; }
  delete invalidInputs.value[inputKey];
  stage([...costs.value.filter(cost => cost.resource !== resource), { resource, amount }]);
}
async function retry(): Promise<boolean> {
  if (Object.keys(invalidInputs.value).length) return false;
  return retryRules();
}
useWorkspaceLeaveGuard({ id: 'cards.resource-costs', moduleId: 'cards', label: '卡牌资源费用', description: '卡牌资源费用还有未保存的输入。',
  isBlocking: () => Object.keys(invalidInputs.value).length > 0,
  canSave: () => !pending.value && !Object.keys(invalidInputs.value).length, saveWhileEditing: true, save: retry,
  discard: () => { invalidInputs.value = {}; } });
</script>
<template>
  <section v-if="resources.length" class="card-resource-costs">
    <header><strong>自定义资源消耗</strong><button v-if="own" type="button" class="button button--quiet" :disabled="disabled" @click="stage(null)">{{identity.countryId==='others'?'清除额外费用':'恢复通用费用'}}</button></header>
    <p>与金钱、工业一起扣除。0 表示不消耗；未启用所需资源的剧本无法使用该卡。</p>
    <div class="card-resource-costs__grid">
      <div v-for="resource in resources" :key="resource.id" class="card-resource-cost">
        <ResourceIcon :icon="resource.icon" :name="resource.name" :revision="workspace.summary?.revision"/>
        <span :title="resource.name">{{resource.name}}</span>
        <SmartNumberControl :min="0" :max="999999" :aria-label="`${resource.name}消耗`" :model-value="value(resource.id)" :disabled="disabled" @update="input(resource.id,$event)"/>
      </div>
    </div>
    <p v-if="issue" role="alert">{{issue}} <button type="button" class="button button--quiet" @click="retry">重试保存</button></p>
  </section>
</template>
<style scoped>
.card-resource-costs{margin-top:12px;border-top:1px solid var(--border-subtle);padding-top:12px;min-width:0;}
header{display:flex;flex-wrap:wrap;align-items:center;justify-content:space-between;gap:8px;font-size:13px;}
p{font-size:12px;color:var(--text-muted);line-height:1.5;}[role=alert]{color:var(--danger);}
.card-resource-costs__grid{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(100%,240px),1fr));gap:8px;}
.card-resource-cost{display:grid;grid-template-columns:26px minmax(0,1fr);gap:8px;align-items:center;border:1px solid var(--border-subtle);border-radius:6px;padding:10px;}
.card-resource-cost span{overflow-wrap:anywhere;font-size:13px;}.card-resource-cost .smart-number{grid-column:1/-1;}
</style>
