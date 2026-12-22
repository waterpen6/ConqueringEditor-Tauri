<script setup lang="ts">
import { CloudFog, Save, X } from "@lucide/vue";
import { computed, onMounted, reactive, ref } from "vue";
import { useWorkspaceLeaveGuard } from "../../composables/use-workspace-leave-guard";
import type {
  CanonicalFogOfWarOverride
} from "../../types/contracts";
import {
  MAX_FOG_OF_WAR_OPACITY_PERCENT,
  MIN_FOG_OF_WAR_OPACITY_PERCENT,
  normalizeFogOfWarOverride
} from "../../features/fog-of-war/model";

const props = defineProps<{
  scenarioId: string;
  scenarioName: string;
  value: CanonicalFogOfWarOverride;
  busy?: boolean;
  persist: (value: CanonicalFogOfWarOverride) => Promise<boolean>;
}>();

const emit = defineEmits<{
  close: [];
  save: [value: CanonicalFogOfWarOverride];
}>();

const dialog = ref<HTMLDialogElement | null>(null);
const draft = reactive(normalizeFogOfWarOverride(props.scenarioId, props.value));
const baseline = ref(JSON.stringify(draft));
const dirty = computed(() => JSON.stringify(draft) !== baseline.value);
useWorkspaceLeaveGuard({
  id: "map.fog-settings-draft", moduleId: "map", label: "战争迷雾设置",
  description: "战争迷雾设置尚未保存。", isBlocking: () => dirty.value,
  save: submit, discard: () => Object.assign(draft, props.value)
});

onMounted(() => dialog.value?.showModal());

function setOpacity(event: Event): void {
  const value = Number.parseInt((event.currentTarget as HTMLInputElement).value, 10);
  draft.opacityPercent = Math.min(
    MAX_FOG_OF_WAR_OPACITY_PERCENT,
    Math.max(MIN_FOG_OF_WAR_OPACITY_PERCENT, value)
  );
}

async function submit(): Promise<boolean> {
  if (!dirty.value) return true;
  if (props.busy) return false;
  const snapshot = normalizeFogOfWarOverride(props.scenarioId, draft);
  if (!await props.persist(snapshot)) return false;
  baseline.value = JSON.stringify(snapshot);
  return true;
}

async function close(): Promise<void> {
  if (await submit()) emit("close");
}
</script>

<template>
  <dialog
    ref="dialog"
    class="scenario-fog-dialog solid-surface"
    aria-labelledby="scenario-fog-dialog-title"
    @cancel.prevent="close"
    @close="emit('close')"
  >
    <header>
      <div>
        <span><CloudFog :size="17" aria-hidden="true" />战争迷雾</span>
        <h2 id="scenario-fog-dialog-title">{{ scenarioName }}</h2>
        <p>{{ scenarioId }}</p>
      </div>
      <button class="icon-button" type="button" aria-label="关闭战争迷雾设置" title="关闭" @click="close">
        <X :size="18" aria-hidden="true" />
      </button>
    </header>

    <form method="dialog" @submit.prevent="submit">
      <label class="scenario-fog-toggle">
        <span>
          <strong>启用战争迷雾</strong>
          <small>同阵营领土全部可见，并显示其相邻地块上的敌方兵模。</small>
        </span>
        <input v-model="draft.enabled" type="checkbox" :disabled="busy" />
        <i aria-hidden="true"><span /></i>
      </label>

      <div class="scenario-fog-controls">
        <label>
          <span>迷雾颜色</span>
          <div class="scenario-fog-color-control">
            <input v-model="draft.color" type="color" :disabled="busy" aria-label="选择战争迷雾颜色" />
            <output>{{ draft.color }}</output>
          </div>
        </label>
        <label>
          <span>透明度 <output>{{ draft.opacityPercent }}%</output></span>
          <input
            :value="draft.opacityPercent"
            type="range"
            :min="MIN_FOG_OF_WAR_OPACITY_PERCENT"
            :max="MAX_FOG_OF_WAR_OPACITY_PERCENT"
            step="1"
            :disabled="busy"
            @input="setOpacity"
          />
        </label>
      </div>

    </form>
  </dialog>
</template>

<style scoped>
.scenario-fog-dialog {
  width: min(640px, calc(100vw - 32px));
  max-height: calc(100vh - 32px);
  padding: 0;
  overflow: auto;
  border: 1px solid var(--border-strong);
  border-radius: 6px;
  background: var(--surface-solid);
  color: var(--text-primary);
  box-shadow: var(--shadow-modal);
}

.scenario-fog-dialog::backdrop {
  background: var(--overlay-backdrop);
}

.scenario-fog-dialog > header,
.scenario-fog-dialog form,
.scenario-fog-controls {
  display: grid;
}

.scenario-fog-dialog > header {
  grid-template-columns: minmax(0, 1fr) auto;
  gap: 16px;
  align-items: start;
  padding: 18px 20px 14px;
  border-bottom: 1px solid var(--border-subtle);
}

.scenario-fog-dialog header span {
  display: flex;
  align-items: center;
  gap: 7px;
  color: var(--accent);
  font-size: 0.75rem;
  font-weight: 700;
}

.scenario-fog-dialog h2,
.scenario-fog-dialog p {
  margin: 0;
}

.scenario-fog-dialog h2 {
  margin-top: 4px;
  font-size: 1rem;
}

.scenario-fog-dialog p {
  margin-top: 3px;
  color: var(--text-muted);
  font: 0.72rem ui-monospace, SFMono-Regular, Consolas, monospace;
}

.scenario-fog-dialog form {
  gap: 18px;
  padding: 18px 20px 20px;
}

.scenario-fog-toggle {
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto;
  gap: 4px 18px;
  align-items: center;
}

.scenario-fog-toggle > span {
  display: grid;
  gap: 3px;
  color: inherit;
  font-size: 0.82rem;
}

.scenario-fog-toggle small {
  color: var(--text-muted);
  font-size: 0.72rem;
  font-weight: 400;
}

.scenario-fog-toggle input {
  position: absolute;
  opacity: 0;
}

.scenario-fog-toggle > i {
  grid-column: 2;
  grid-row: 1;
  width: 38px;
  height: 22px;
  padding: 2px;
  border: 1px solid var(--border-strong);
  border-radius: 999px;
  background: var(--surface-inset);
  transition: background-color 150ms ease;
}

.scenario-fog-toggle > i span {
  display: block;
  width: 16px;
  height: 16px;
  border-radius: 50%;
  background: var(--surface-solid);
  box-shadow: var(--shadow-contact);
  transition: transform 150ms ease;
}

.scenario-fog-toggle input:checked + i {
  background: var(--accent);
}

.scenario-fog-toggle input:checked + i span {
  transform: translateX(16px);
}

.scenario-fog-controls {
  grid-template-columns: minmax(0, 0.75fr) minmax(0, 1.25fr);
  gap: 18px;
}

.scenario-fog-controls > label {
  display: grid;
  gap: 8px;
  min-width: 0;
  color: var(--text-muted);
  font-size: 0.72rem;
  font-weight: 700;
}

.scenario-fog-controls > label > span {
  display: flex;
  justify-content: space-between;
}

.scenario-fog-color-control {
  display: flex;
  align-items: center;
  gap: 10px;
  min-height: 34px;
}

.scenario-fog-color-control input {
  width: 48px;
  height: 32px;
  padding: 2px;
  border: 1px solid var(--border-strong);
  border-radius: 3px;
  background: transparent;
}

.scenario-fog-color-control output {
  font: 0.76rem ui-monospace, SFMono-Regular, Consolas, monospace;
}

.scenario-fog-controls input[type="range"] {
  width: 100%;
  accent-color: var(--accent);
}

.scenario-fog-dialog footer {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
  padding-top: 4px;
}

@media (max-width: 560px) {
  .scenario-fog-controls {
    grid-template-columns: 1fr;
  }
}
</style>
