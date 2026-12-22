<script setup lang="ts">
import { X } from '@lucide/vue';
import { onMounted, ref } from 'vue';
import type { CanonicalScenario } from '../../types/contracts';
import ConquestVictoryConditionsForm from './ConquestVictoryConditionsForm.vue';
defineProps<{ scenario: CanonicalScenario; title: string; moduleId: string }>();
const emit = defineEmits<{ close: [] }>();
const dialog = ref<HTMLDialogElement | null>(null);
onMounted(() => dialog.value?.showModal());
function close() { if (dialog.value?.open) dialog.value.close(); else emit('close'); }
</script>
<template>
  <Teleport to="body">
    <dialog ref="dialog" class="scenario-victory-dialog solid-surface" aria-labelledby="scenario-victory-dialog-title" @cancel.prevent="close" @close="emit('close')">
      <header><div><h2 id="scenario-victory-dialog-title">征服胜利条件</h2><p>{{title}}</p></div><button class="icon-button" type="button" aria-label="关闭胜利条件" @click="close"><X :size="18"/></button></header>
      <ConquestVictoryConditionsForm :key="scenario.fileName" :scenario="scenario" :module-id="moduleId"/>
      <footer><button class="button button--quiet" type="button" @click="close">关闭</button></footer>
    </dialog>
  </Teleport>
</template>
<style scoped>
.scenario-victory-dialog{width:min(1440px,calc(100vw - 28px));max-height:calc(100dvh - 28px);padding:0;overflow:auto;border:1px solid var(--border-strong);border-radius:6px;background:var(--surface-solid);color:var(--text-primary);box-shadow:var(--shadow-modal);}
.scenario-victory-dialog::backdrop{background:var(--overlay-backdrop);}
header{position:sticky;top:0;z-index:1;display:flex;align-items:start;justify-content:space-between;gap:12px;padding:16px;border-bottom:1px solid var(--border-subtle);background:var(--surface-raised);}
h2{margin:0;font-size:16px;}p{margin:5px 0 0;color:var(--text-muted);font-size:12px;overflow-wrap:anywhere;}footer{display:flex;justify-content:flex-end;padding:0 16px 16px;}
</style>
