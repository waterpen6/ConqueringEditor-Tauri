<script setup lang="ts">
import { computed } from 'vue';
import type { CanonicalScenario } from '../../types/contracts';
import { useWorkspaceStore } from '../../stores/workspace';
import InterfaceScreenDesigner from '../main-hud/InterfaceScreenDesigner.vue';
import ScenarioVictoryPanel from './ScenarioVictoryPanel.vue';
const props = withDefaults(defineProps<{ scenario: CanonicalScenario; moduleId?: string }>(), { moduleId: 'conquest' });
const workspace = useWorkspaceStore();
const artifact = computed(() => workspace.importedScenarioArtifacts.find(a => a.scenario?.fileName === props.scenario.fileName));
</script>
<template>
  <div class="conquest-victory-form">
    <div class="preview">
      <InterfaceScreenDesigner screen-id="countrySelect" :host-module-id="moduleId" :scenario-import-id="artifact?.importId" compact>
        <template #stage-help><p>选国界面共用界面页的位置和素材。胜利条件按当前征服剧本保存，不在选国页额外显示。</p></template>
      </InterfaceScreenDesigner>
    </div>
    <ScenarioVictoryPanel :key="scenario.fileName" :scenario="scenario" module-id="conquest"/>
  </div>
</template>
<style scoped>
.conquest-victory-form{display:grid;grid-template-columns:minmax(0,1fr) minmax(320px,1fr);gap:12px;padding:12px;min-width:0;}.preview{min-width:0;align-self:start;}.preview p{font-size:11px;color:var(--text-muted);line-height:1.6;}@media(max-width:1050px){.conquest-victory-form{grid-template-columns:minmax(0,1fr);}}
</style>
