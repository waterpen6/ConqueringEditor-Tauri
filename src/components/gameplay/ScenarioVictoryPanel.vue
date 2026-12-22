<script setup lang="ts">
import { computed, watch } from 'vue';
import type { CanonicalScenario, CanonicalBattlePresentation } from '../../types/contracts';
import type { ScenarioGameplayRules, VictoryConditionGroup } from '../../types/gameplay-rules';
import { victoryArmyIds } from '../../types/gameplay-rules';
import { effectiveVictoryGroups, victoryDisplayText } from '../../features/gameplay/victory-display';
import { useWorkspaceStore } from '../../stores/workspace';
import { useGameplayRuleDraft } from '../../composables/use-gameplay-rule-draft';
import VictoryGroupEditor from './VictoryGroupEditor.vue';

const props = defineProps<{ scenario: CanonicalScenario; moduleId?: string; battle?: CanonicalBattlePresentation | null; embedded?: boolean }>();
const emit = defineEmits<{ preview: [value: { normal: string; great: string }] }>();
const workspace = useWorkspaceStore();
const clone = <T,>(value: T): T => JSON.parse(JSON.stringify(value));
const { draft: project, error, pending, save, dirty, reset } = useGameplayRuleDraft(props.moduleId ?? (props.scenario.mode === 'battle' ? 'campaign' : 'conquest'), `${props.scenario.fileName} 胜利条件`);
const draft = computed<ScenarioGameplayRules>(() => project.value.scenarios?.find(s => s.file === props.scenario.fileName)
  ?? { file: props.scenario.fileName, mapId: props.scenario.mapId, enabledResources: [] });
const resources = computed(() => project.value.resources ?? []);
const effective = computed(() => effectiveVictoryGroups(project.value, props.scenario.fileName, props.battle));
const timingWarning = computed(() => {
  const normal = effective.value.victory, great = effective.value.greatVictory;
  if (!great) return '';
  const holds = great.conditions.filter(c => c.kind === 'holdAreas' && c.turnLimit > 0).map(c => c.turnLimit);
  const required = Math.max(great.turnMode === 'minimum' ? great.turnLimit : 0, holds.length ? (great.mode === 'all' ? Math.max(...holds) : Math.min(...holds)) : 0);
  return required && normal.turnMode !== 'minimum' && normal.turnLimit > 0 && required > normal.turnLimit
    ? '重大胜利所需的坚持回合超过普通胜利截止时限。游戏会在普通目标达成时结算；若要继续争取重大胜利，请将普通整组回合判定改为“至少坚持”或延长截止时限。' : '';
});
const preview = computed(() => ({ normal: victoryDisplayText(effective.value.victory), great: victoryDisplayText(effective.value.greatVictory, true) }));
watch(preview, value => emit('preview', value), { immediate: true });
const scenarioArtifact = computed(() => Object.values(workspace.scenarioArtifactsById).find(a => a.scenario?.fileName === props.scenario.fileName));
const areaEnableState = computed(() => scenarioArtifact.value?.scenarioAreaEnableState ?? null);
const areaIds = computed(() => {
  const enabled = areaEnableState.value;
  if (enabled) return enabled.enabledAreas.flatMap((v, id) => v ? [id] : []);
  const count = scenarioArtifact.value?.scenarioWorldWrapEligibility?.areaCount
    ?? [workspace.importedArtifact, ...Object.values(workspace.projectArtifactsById)]
      .flatMap(a => a?.maps ?? []).find(m => m.mapId === props.scenario.mapId)?.areaCount;
  return count ? Array.from({ length: count }, (_, id) => id) : Object.keys(props.scenario.areas).map(Number);
});
function incomplete(value: ScenarioGameplayRules): string {
  for (const group of [value.victory, value.greatVictory]) if (group) for (const condition of group.conditions) {
    if ((condition.kind === 'occupyAreas' || condition.kind === 'holdAreas') && condition.scope === 'specified' && !condition.areaIds?.length) return '请选择至少一个目标地块，草稿已保留。';
    if (condition.kind === 'resources' && !condition.resources?.length) return '请添加至少一种资源门槛，草稿已保留。';
    if (condition.kind === 'defeatArmy' && !victoryArmyIds(condition).length) return '请选择至少一支目标部队，草稿已保留。';
  }
  return '';
}
async function saveAll(): Promise<boolean> {
  const issue = incomplete(draft.value);
  if (issue) { error.value = issue; return false; }
  return !dirty() || await save();
}
function set(great: boolean, value?: VictoryConditionGroup) {
  const previous = clone(effective.value);
  if (!project.value.scenarios?.some(s => s.file === props.scenario.fileName)) (project.value.scenarios ??= []).push(draft.value);
  if (!draft.value.victory) { draft.value.victory = previous.victory; draft.value.greatVictory = previous.greatVictory; }
  if (great) draft.value.greatVictory = value;
  else if (value) draft.value.victory = value;
  const customIds = new Set(resources.value.map(resource => resource.id));
  for (const group of [draft.value.victory, draft.value.greatVictory]) {
    for (const condition of group?.conditions ?? []) {
      if (condition.kind !== 'resources') continue;
      for (const target of condition.resources ?? []) {
        if (customIds.has(target.resource) && !draft.value.enabledResources?.includes(target.resource)) {
          (draft.value.enabledResources ??= []).push(target.resource);
        }
      }
    }
  }
  void saveAll();
}
defineExpose({ reset, saveAll: async () => { if (pending.value) await workspace.flushPendingWrites(); return saveAll(); } });
</script>
<template>
  <section class="scenario-victory-rules" :class="{'is-embedded': embedded}">
    <h3 v-if="!embedded">胜利条件</h3>
    <p>0 回合表示不限；守点按完整回合累计，可用“至少坚持”设置下限。显示文字与规则分别保存。</p>
    <p v-if="timingWarning" class="timing-warning" role="status">{{timingWarning}}</p>
    <div v-if="error" class="rule-error" role="alert"><p>{{error}}</p><div class="rule-actions"><button class="button button--quiet" type="button" @click="saveAll">重试保存</button><button class="button button--quiet" type="button" @click="reset">放弃未保存修改</button></div></div>
    <VictoryGroupEditor :model-value="effective.victory" :resources="resources" :enabled-resource-ids="draft.enabledResources ?? []" :area-ids="areaIds" :area-enable-state="areaEnableState" :scenario="scenario" label="胜利目标" @update:model-value="set(false,$event)" />
    <template v-if="scenario.mode === 'battle'">
      <label class="great-toggle"><input type="checkbox" :checked="Boolean(effective.greatVictory)" @change="set(true, ($event.target as HTMLInputElement).checked ? clone(effective.victory) : undefined)" />启用重大胜利目标</label>
      <p v-if="effective.greatVictory">普通胜利达成后，若重大胜利仍需坚持更久，将继续守点；普通目标失守仍会失败，重大目标失守只失去重大胜利资格。</p>
      <VictoryGroupEditor v-if="effective.greatVictory" :model-value="effective.greatVictory" :resources="resources" :enabled-resource-ids="draft.enabledResources ?? []" :area-ids="areaIds" :area-enable-state="areaEnableState" :scenario="scenario" great label="重大胜利目标（同时满足普通胜利）" @update:model-value="set(true,$event)" />
    </template>
  </section>
</template>
<style scoped>
.scenario-victory-rules{padding:16px;min-width:0;color:var(--text-primary);container: victory / inline-size;}.scenario-victory-rules.is-embedded{padding:0;}h3{margin:0;font-size:14px;}p{font-size:12px;color:var(--text-muted);line-height:1.6;}.rule-error p{color:var(--danger);}.rule-actions{display:flex;align-items:center;gap:8px;flex-wrap:wrap;}.great-toggle{display:flex;align-items:center;gap:7px;font-size:12px;font-weight:600;}.great-toggle input{accent-color:var(--accent);}.is-embedded :deep(.victory-group){margin:10px 0;padding:12px;}
</style>
