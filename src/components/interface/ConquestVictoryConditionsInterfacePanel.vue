<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { useWorkspaceStore } from '../../stores/workspace';
import ConquestVictoryConditionsForm from '../gameplay/ConquestVictoryConditionsForm.vue';
const workspace = useWorkspaceStore();
const selected = ref('');
const error = ref('');
const entries = computed(() => workspace.scenarioRuntimeIdentity?.entries.filter(e => e.mode === 'conquest') ?? []);
const artifact = computed(() => workspace.importedScenarioArtifacts.find(a => a.scenario?.fileName === selected.value));
watch(entries, rows => { if (!rows.some(e => e.scenarioFileName === selected.value)) selected.value = rows[0]?.scenarioFileName ?? ''; }, { immediate:true });
watch([selected, () => workspace.projectSessionGeneration, entries], async ([file]) => {
  error.value = '';
  const entry = entries.value.find(e => e.scenarioFileName === file);
  if (!entry?.resourceId || artifact.value) return;
  const session = workspace.projectSessionGeneration;
  try { const ok = await workspace.loadScenarioResource(entry.resourceId, false); if (!ok && session === workspace.projectSessionGeneration && file === selected.value) error.value = '剧本载入失败，请查看工作区日志。'; }
  catch (cause) { if (session === workspace.projectSessionGeneration && file === selected.value) error.value = String(cause); }
}, { immediate:true });
</script>
<template>
  <section class="conquest-victory-interface">
    <header><strong>征服胜利条件</strong><label>剧本<select v-model="selected"><option v-for="entry in entries" :key="entry.scenarioFileName" :value="entry.scenarioFileName">{{entry.displayName || entry.scenarioFileName}}</option></select></label></header>
    <p v-if="error" role="alert">{{error}}</p>
    <ConquestVictoryConditionsForm v-if="artifact?.scenario" :key="artifact.scenario.fileName" :scenario="artifact.scenario"/>
    <p v-else role="status">{{entries.length ? '正在载入剧本…' : '尚无征服剧本'}}</p>
  </section>
</template>
<style scoped>
.conquest-victory-interface{min-width:0;height:100%;overflow:auto;}header{display:flex;align-items:center;justify-content:space-between;gap:12px;padding:14px;flex-wrap:wrap;}label{display:flex;align-items:center;gap:8px;font-size:12px;}select{min-height:34px;max-width:100%;padding:6px 10px;border:1px solid var(--border-strong);border-radius:4px;background:var(--surface-solid);color:var(--text-primary);font:inherit;}p{padding:12px;color:var(--text-muted);}
</style>
