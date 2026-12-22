<script setup lang="ts">
import { computed } from 'vue';
import { useScenarioRuleContext } from '../../scenario-rules';
import { useGameplayRuleDraft } from '../../composables/use-gameplay-rule-draft';
import { useWorkspaceStore } from '../../stores/workspace';
import ToggleSwitch from '../ui/ToggleSwitch.vue';

const context = useScenarioRuleContext();
const workspace = useWorkspaceStore();
const { draft, error, save, retry } = useGameplayRuleDraft(context.hostModuleId, '剧本看海模式');
const enabled = computed(() => draft.value.scenarios?.find(row => row.file === context.scenario.value.fileName)?.spectator ?? false);
function update(value: boolean) {
  const scenario = context.scenario.value;
  const rows = draft.value.scenarios ??= [];
  let row = rows.find(item => item.file === scenario.fileName);
  if (!row) { row = { file: scenario.fileName, mapId: scenario.mapId }; rows.push(row); }
  if (value) row.spectator = true;
  else delete row.spectator;
  void save();
}
</script>

<template>
  <section class="spectator-rule">
    <h2>看海模式</h2>
    <ToggleSwitch :model-value="enabled" label="本剧本允许选择看海模式" :disabled="Boolean(workspace.busyAction)" @update="update" />
    <p>开启后，新进入本剧本时可选择“正常模式”或“看海模式”。正常模式保留原玩法；看海模式下所有国家由 AI 控制，每轮由你点击“下一回合”推进。回合弹窗显示进入对局时所选国家的数据；你可以拖动地图、双指或滚轮缩放查看战况，但不能移动部队或使用卡牌。游戏检测到可用的大模型连接时，可选择本地 AI 或大模型指挥所有国家。</p>
    <p>对局持续到只剩一个国家或互为盟友的阵营。看海期间不使用玩家胜利目标和回合期限，也不发放玩家战役奖励。</p>
    <p>原有玩家国家与胜利配置会保留，关闭后恢复原玩法。部署后新开对局生效；读档沿用该局保存的模式与 AI 选择。</p>
    <p v-if="error" class="error" role="alert">{{ error }} <button type="button" class="button button--quiet" @click="retry()">重试保存</button></p>
  </section>
</template>

<style scoped>
.spectator-rule { display: grid; gap: 14px; min-width: 0; padding: 8px; }
h2 { margin: 0; font-size: 18px; }
p { margin: 0; color: var(--text-secondary); font-size: 13px; line-height: 1.6; overflow-wrap: anywhere; }
.error { color: var(--danger); }
</style>
