<script setup lang="ts">
import { computed } from 'vue';
import CountryVisualSpriteEditor from '../country-visuals/CountryVisualSpriteEditor.vue';
import SmartNumberControl from '../ui/SmartNumberControl.vue';
import { useGameplayRuleDraft } from '../../composables/use-gameplay-rule-draft';
import type { ConstructionLevel, ConstructionRule } from '../../types/gameplay-rules';
const props = defineProps<{ cardId: string; money: string; industry: string; disabled?: boolean }>();
const { draft, error, save, retry, reset } = useGameplayRuleDraft('cards', '城市与工业等级');
const construction = computed(() => props.cardId === '14' ? { id: 'city' as const, name: '城市', prefix: 'city', levels: 4 }
  : props.cardId === '15' ? { id: 'industry' as const, name: '工业', prefix: 'factory', levels: 3 } : null);
const rule = computed(() => draft.value.constructionRules?.find(rule => rule.id === construction.value?.id));
const resources = computed(() => draft.value.resources ?? []);
function value(level: number, key: 'income' | 'money' | 'industry'): number {
  return rule.value?.levels[level - 1]?.[key] ?? (key === 'income' ? level * 5 : Number(props[key]));
}
function edit(level: number, change: (target: ConstructionLevel) => void): void {
  if (!construction.value) return;
  const rules = draft.value.constructionRules ??= [];
  let current = rule.value;
  if (!current) {
    current = { id: construction.value.id, levels: Array.from({ length: construction.value.levels }, () => ({})) } satisfies ConstructionRule;
    rules.push(current);
  }
  change(current.levels[level - 1]!);
  void save();
}
function cost(level: number, resource: string, input: string): void {
  edit(level, target => {
    target.costs = [...target.costs?.filter(cost => cost.resource !== resource) ?? [], { resource, amount: Number(input) }];
  });
}
function restore(): void {
  if (construction.value && rule.value && rule.value.levels.length > construction.value.levels) {
    rule.value.levels = rule.value.levels.map(() => ({}));
    void save();
    return;
  }
  draft.value.constructionRules = draft.value.constructionRules?.filter(row => row.id !== construction.value?.id);
  void save();
}
</script>
<template>
  <fieldset v-if="construction" class="card-field-group construction-visuals">
    <legend>建筑等级 · 图标、收入与消耗</legend>
    <p class="construction-help">收入为本级总附加收入，升级后替换前一级加成。费用为建造或升级到本级时支付的金额；未设置时沿用当前国家的卡片费用，科技门槛与冷却仍由卡片属性控制。自定义资源费用与卡片通用费用相加。等级设置对所有国家生效。</p>
    <div class="construction-levels">
      <fieldset v-for="level in (rule?.levels.length ?? construction.levels)" :key="`${construction.id}:${level}`" class="construction-level">
        <legend>{{construction.name}} · {{level}} 级</legend>
        <CountryVisualSpriteEditor descriptor-file="army_hd.xml" :sprite-name="`buildmark_${construction.prefix}_${level}.png`"
          :title="`${construction.name} ${level} 级地图图标`" action-label="替换本级图标" picker-title="选择地图建筑图标"
          :disabled="disabled" :show-copy="false" compact />
        <div class="construction-fields">
          <label><span>本级总附加{{construction.id === 'city' ? '金钱' : '工业'}}收入</span><SmartNumberControl :model-value="value(level,'income')" :min="0" :max="999999" :disabled="disabled" :aria-label="`${level}级总附加收入`" @update="edit(level,target => target.income=Number($event))"/><small>比上一级增加 {{value(level,'income')-(level > 1 ? value(level-1,'income') : 0)}}</small></label>
          <label v-for="key in (['money','industry'] as const)" :key="key"><span>{{key === 'money' ? '金钱' : '工业'}}消耗</span><SmartNumberControl :model-value="value(level,key)" :min="0" :max="999999" :disabled="disabled" :aria-label="`${level}级${key === 'money' ? '金钱' : '工业'}消耗`" @update="edit(level,target => target[key]=Number($event))"/><button v-if="rule?.levels[level-1]?.[key] !== undefined" type="button" class="button button--quiet" :disabled="disabled" @click="edit(level,target => { delete target[key]; })">沿用卡片费用 {{Number(props[key])}}</button></label>
          <label v-for="resource in resources" :key="resource.id"><span>{{resource.name}}额外消耗</span><SmartNumberControl :model-value="rule?.levels[level-1]?.costs?.find(cost => cost.resource === resource.id)?.amount ?? 0" :min="0" :max="999999" :disabled="disabled" :aria-label="`${level}级${resource.name}额外消耗`" @update="cost(level,resource.id,$event)"/></label>
        </div>
      </fieldset>
    </div>
    <div class="construction-actions"><button v-if="rule" type="button" class="button button--quiet" :disabled="disabled" @click="restore">恢复原版等级收入与费用</button><template v-if="error"><span role="alert">{{error}}</span><button type="button" class="button button--quiet" @click="retry">重试保存</button><button type="button" class="button button--quiet" @click="reset">放弃未保存修改</button></template></div>
  </fieldset>
</template>
<style scoped>
.construction-levels{display:grid;gap:14px;min-width:0;}
.construction-level{min-width:0;margin:0;padding:12px;border:1px solid var(--border-subtle);border-radius:var(--radius-control);}
.construction-level legend{font-size:12px;color:var(--text-secondary);padding:0 6px;}
.construction-fields{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(100%,190px),1fr));gap:12px;margin-top:12px;}
.construction-fields label{display:grid;gap:7px;min-width:0;align-content:start;font-size:12px;}
.construction-fields small,.construction-help{color:var(--text-muted);font-size:12px;line-height:1.6;}
.construction-actions{display:flex;flex-wrap:wrap;align-items:center;gap:8px;margin-top:12px;}
[role=alert]{color:var(--danger);font-size:12px;}
</style>
