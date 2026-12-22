<script setup lang="ts">
import { X } from '@lucide/vue';
import { computed, onMounted, ref } from 'vue';
import type { CanonicalScenario, ImportPreview } from '../../types/contracts';
import ScenarioRuleHost from './ScenarioRuleHost.vue';

const props = withDefaults(defineProps<{
  artifact: ImportPreview & { scenario: CanonicalScenario };
  title: string;
  moduleId: string;
  ruleId?: 'llm' | 'spectator';
}>(), { ruleId: 'llm' });
const heading = computed(() => props.ruleId === 'spectator' ? '看海模式' : '剧本提示词');
const emit = defineEmits<{ close: [] }>();
const dialog = ref<HTMLDialogElement | null>(null);
onMounted(() => dialog.value?.showModal());
function close() {
  if (dialog.value?.open) dialog.value.close();
  else emit('close');
}
</script>

<template>
  <Teleport to="body">
    <dialog
      ref="dialog"
      class="scenario-llm-dialog solid-surface"
      aria-labelledby="scenario-llm-dialog-title"
      @cancel.prevent="close"
      @close="emit('close')"
    >
      <header>
        <div><h2 id="scenario-llm-dialog-title">{{ heading }}</h2><p>{{ title }}</p></div>
        <button class="icon-button" type="button" :aria-label="`关闭${heading}`" @click="close"><X :size="18" aria-hidden="true" /></button>
      </header>
      <div class="scenario-llm-dialog-content">
        <ScenarioRuleHost
          :key="artifact.importId"
          :host-module-id="moduleId"
          :mode="artifact.scenario.mode"
          :import-id="artifact.importId"
          :scenario="artifact.scenario"
          :eligibility="artifact.scenarioWorldWrapEligibility ?? null"
          :selected-map-area="null"
          :capabilities="artifact.capabilities ?? []"
          :rule-ids="[ruleId]"
        />
      </div>
      <footer><span>修改自动保存到当前剧本。</span><button class="button button--quiet" type="button" @click="close">关闭</button></footer>
    </dialog>
  </Teleport>
</template>

<style scoped>
.scenario-llm-dialog{width:min(860px,calc(100vw - 28px));max-height:calc(100dvh - 28px);padding:0;overflow:auto;border:1px solid var(--border-strong);border-radius:6px;background:var(--surface-solid);color:var(--text-primary);box-shadow:var(--shadow-modal)}
.scenario-llm-dialog::backdrop{background:var(--overlay-backdrop)}
header{position:sticky;top:0;z-index:1;display:flex;align-items:start;justify-content:space-between;gap:12px;padding:16px;border-bottom:1px solid var(--border-subtle);background:var(--surface-raised)}
h2{margin:0;font-size:16px}p{margin:5px 0 0;color:var(--text-muted);font-size:12px;overflow-wrap:anywhere}
.scenario-llm-dialog-content{min-width:0;padding:10px}
.scenario-llm-dialog-content :deep(.scenario-rule-host){max-height:none;overflow:visible;scrollbar-gutter:auto;border-bottom:0}
footer{display:flex;align-items:center;justify-content:space-between;gap:12px;padding:0 18px 18px}footer span{font-size:12px;color:var(--text-muted)}
</style>
