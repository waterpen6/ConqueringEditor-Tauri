<script setup lang="ts">
import { AlertTriangle, RotateCcw } from '@lucide/vue';
import { computed, ref } from 'vue';
import { useCampaignIntroDraft } from '../../composables/use-campaign-intro-draft';
import { effectiveVictoryGroups, victoryDisplayText } from '../../features/gameplay/victory-display';
import { useWorkspaceStore } from '../../stores/workspace';
import type { CanonicalBattlePresentation, CanonicalScenario, ScenarioAreaEnableState } from '../../types/contracts';
import ScenarioVictoryPanel from '../gameplay/ScenarioVictoryPanel.vue';
import InterfaceScreenDesigner from '../main-hud/InterfaceScreenDesigner.vue';

const props = withDefaults(defineProps<{
  battle: CanonicalBattlePresentation; scenario?: CanonicalScenario | null; areaEnableState?: ScenarioAreaEnableState | null;
  busy?: boolean; error?: string; compact?: boolean; showCancel?: boolean;
}>(), { scenario: null, areaEnableState: null, busy: false, error: '', compact: false, showCancel: false });
const emit = defineEmits<{ cancel: [] }>();
const workspace = useWorkspaceStore();
const retained = useCampaignIntroDraft(() => props.battle);
const copy = computed(() => retained.value.draft.value);
const victoryEditor = ref<InstanceType<typeof ScenarioVictoryPanel> | null>(null);
const liveSummary = ref<{ file: string; normal: string; great: string } | null>(null);
const summary = computed(() => {
  if (liveSummary.value && liveSummary.value.file === props.scenario?.fileName) return liveSummary.value;
  const groups = effectiveVictoryGroups(workspace.gameplayRules, props.scenario?.fileName ?? '', props.battle);
  return { normal: victoryDisplayText(groups.victory), great: victoryDisplayText(groups.greatVictory, true) };
});
const textContent = computed(() => ({
  battleIntroTitle: copy.value.title || props.battle.name, battleIntroAge: copy.value.age,
  battleIntroDescription: copy.value.intro, battleIntroVictory: summary.value.normal,
  battleIntroGreatVictory: summary.value.great
}));
const message = computed(() => retained.value.error.value || props.error);
function setCopy(field: 'title' | 'intro' | 'age', event: Event) { retained.value.set(field, (event.target as HTMLInputElement).value); }
function resetDrafts() { retained.value.reset(); victoryEditor.value?.reset(); }
</script>

<template>
  <div class="campaign-victory-form" :class="{ 'is-compact': compact }">
    <section class="campaign-victory-visual" aria-label="战役游戏界面设计">
      <InterfaceScreenDesigner screen-id="battleIntro" host-module-id="campaign" :text-content="textContent" compact>
        <template #stage-help><p class="preview-help">拖动文字或图片调整位置，选中后拖动边角调整大小；双击或右键图片替换素材。与界面页共用布局。</p></template>
      </InterfaceScreenDesigner>
    </section>
    <div class="campaign-victory-form__editor">
      <header><strong>{{copy.title || battle.name}}</strong><small>{{battle.series.toUpperCase()}} · 第 {{battle.level}} 关</small></header>
      <section class="copy-grid">
        <label><span>中文显示标题</span><input :value="copy.title" maxlength="512" :disabled="busy" @input="setCopy('title',$event)"/></label>
        <label><span>年代</span><input :value="copy.age" maxlength="64" :disabled="busy" @input="setCopy('age',$event)"/></label>
        <label class="intro-field"><span>中文战役介绍</span><textarea :value="copy.intro" rows="5" maxlength="8192" :disabled="busy" @input="setCopy('intro',$event)"/></label>
      </section>
      <ScenarioVictoryPanel v-if="scenario" :key="scenario.fileName" ref="victoryEditor" :scenario="scenario" :battle="battle" embedded module-id="campaign"
        @preview="liveSummary={file:scenario.fileName,...$event}"/>
      <p v-else role="status">正在载入对应剧本，载入后即可编辑目标。</p>
      <p v-if="message" class="error" role="alert"><AlertTriangle :size="16"/>{{message}}<button class="button button--quiet" type="button" @click="retained.save">重试保存</button></p>
      <footer><button class="button button--quiet" type="button" @click="resetDrafts"><RotateCcw :size="16"/>放弃未保存修改</button><button v-if="showCancel" class="button button--quiet" type="button" @click="emit('cancel')">关闭</button></footer>
    </div>
  </div>
</template>

<style scoped>
.campaign-victory-form{min-width:0;display:grid;grid-template-columns:minmax(0,1.15fr) minmax(320px,1fr);gap:14px;padding:16px;color:var(--text-primary);background:var(--surface-solid);}
.is-compact{padding:12px;}.campaign-victory-visual{min-width:0;align-self:start;}
.preview-help{margin:8px 0;color:var(--text-muted);font-size:11px;line-height:1.6;}
.campaign-victory-form__editor{min-width:0;display:grid;align-content:start;gap:10px;}
header{display:grid;gap:3px;}header small{color:var(--text-muted);font-size:11px;}
.copy-grid{display:grid;grid-template-columns:minmax(0,1fr) minmax(90px,.32fr);gap:8px;padding-bottom:12px;border-bottom:1px solid var(--border-subtle);}
label{display:grid;gap:6px;min-width:0;color:var(--text-muted);font-size:12px;}.intro-field{grid-column:1/-1;}
input,textarea{box-sizing:border-box;width:100%;min-width:0;border:1px solid var(--border-strong);border-radius:4px;padding:7px 9px;color:var(--text-primary);background:var(--surface-solid);font:inherit;}
input{height:34px;}textarea{resize:vertical;line-height:1.5;}input:focus-visible,textarea:focus-visible{outline:2px solid var(--focus-ring);outline-offset:1px;}
.error{display:flex;gap:6px;align-items:center;color:var(--danger);font-size:12px;}footer{display:flex;align-items:center;justify-content:space-between;gap:8px;flex-wrap:wrap;}
@media(max-width:1100px){.campaign-victory-form{grid-template-columns:minmax(0,1fr);}}
</style>
