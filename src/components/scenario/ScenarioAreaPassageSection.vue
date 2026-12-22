<script setup lang="ts">
import { computed, onActivated, onBeforeUnmount, onDeactivated, ref, watch } from "vue";
import type { AreaPassageMode } from "../../types/contracts";
import type { AreaPassageNeighbor } from "../../features/maps/area-passage";
import ToggleSwitch from "../ui/ToggleSwitch.vue";

const props = withDefaults(defineProps<{
  areaId: number;
  visible: boolean;
  neighbors: readonly AreaPassageNeighbor[];
  disabled: boolean;
  linkDisabled: boolean;
  areaIds: readonly number[];
  showOverlayControl?: boolean;
  reason: string;
  error: string;
}>(), { showOverlayControl: true });
const emit = defineEmits<{
  toggle: [value: boolean];
  change: [neighborId: number, mode: AreaPassageMode];
  cost: [fromAreaId: number, toAreaId: number, value: number | null];
  link: [neighborId: number, mode: AreaPassageMode | null];
  preview: [areaId: number | null];
}>();
const targetId = ref("");
const linkMode = ref<AreaPassageMode>("both");
const inputError = ref("");
const previewActive = ref(true);
const previewTarget = computed(() => {
  const text = targetId.value.trim(), id = Number(text);
  return !props.linkDisabled && /^\d+$/.test(text) && Number.isSafeInteger(id)
    && id !== props.areaId && props.areaIds.includes(id) ? id : null;
});
watch(() => previewActive.value ? previewTarget.value : null, id => emit("preview", id), { immediate: true });
onActivated(() => { previewActive.value = true; });
onDeactivated(() => { previewActive.value = false; });
onBeforeUnmount(() => emit("preview", null));
const existingLink = computed(() => props.neighbors.find(edge => edge.areaId === Number(targetId.value)));
watch(() => props.areaId, () => { targetId.value = ""; inputError.value = ""; linkMode.value = "both"; });
watch(targetId, () => { inputError.value = ""; if (existingLink.value) linkMode.value = existingLink.value.mode; });
function saveLink(): void {
  if (props.linkDisabled) return;
  const id = Number(targetId.value);
  if (!/^\d+$/.test(targetId.value.trim()) || !Number.isSafeInteger(id) || !props.areaIds.includes(id)) {
    inputError.value = "请输入当前地图中存在的地块编号。"; return;
  }
  if (id === props.areaId) { inputError.value = "不能链接地块自身。"; return; }
  inputError.value = "";
  emit("link", id, linkMode.value);
}

function changeCost(event: Event, from: number, to: number, previous: number): void {
  const input = event.target as HTMLInputElement;
  const value = input.valueAsNumber;
  if (!Number.isInteger(value) || value < 1 || value > 99) { input.value = String(previous); return; }
  emit("cost", from, to, value);
}
</script>

<template>
  <section class="area-passage" aria-label="地块通行关系">
    <strong class="area-passage__title">地块链接</strong>
    <p>输入目标编号即可连接相邻或不相邻地块。游戏中两端视为相邻，直接前往并按目标地块或方向费用扣除行动力。</p>
    <div class="area-passage__link-form">
      <label>目标地块编号<input v-model="targetId" type="text" inputmode="numeric" pattern="[0-9]*" class="area-passage__target" :disabled="linkDisabled" aria-label="链接目标地块编号" placeholder="地块编号" @keydown.enter.prevent="saveLink" /></label>
      <label>链接关系<select v-model="linkMode" :disabled="linkDisabled" aria-label="新地块链接关系">
        <option value="both">↔ 双向</option><option value="outbound">→ 仅可前往</option><option value="inbound">← 仅可进入</option><option value="blocked">× 阻断</option>
      </select></label>
      <button type="button" class="button button--quiet" :disabled="linkDisabled || !targetId" @click="saveLink">{{ existingLink ? '更新链接' : '添加链接' }}</button>
    </div>
    <p v-if="inputError" class="area-passage__error" role="alert">{{ inputError }}</p>
    <ToggleSwitch v-if="showOverlayControl" :model-value="visible" label="显示相连地块与通行箭头" @update="emit('toggle', $event)" />
    <p v-if="showOverlayControl">以地块 {{ areaId }} 为起点。金色为当前地块，绿色可前往，橙色仅能进入，灰色不可通行。</p>
    <div v-if="visible" class="area-passage__list">
      <p v-if="!neighbors.length">当前地块没有相邻连接。</p>
      <div v-for="neighbor in neighbors" :key="neighbor.areaId" class="area-passage__row">
        <span>#{{ areaId }} {{ neighbor.mode === 'both' ? '↔' : neighbor.mode === 'outbound' ? '→' : neighbor.mode === 'inbound' ? '←' : '×' }} #{{ neighbor.areaId }}<small v-if="!neighbor.available"> 未启用</small></span>
        <select :value="neighbor.mode" :disabled="disabled"
          :aria-label="`地块 ${areaId} 与 ${neighbor.areaId} 的通行方向`"
          @change="emit('change', neighbor.areaId, ($event.target as HTMLSelectElement).value as AreaPassageMode)">
          <option value="both">↔ 双向通行</option>
          <option value="outbound">→ 仅可前往</option>
          <option value="inbound">← 仅可进入</option>
          <option value="blocked">× 阻断通行</option>
        </select>
        <button type="button" class="area-passage__remove" :disabled="linkDisabled" :aria-label="`删除地块 ${areaId} 与 ${neighbor.areaId} 的链接`" @click="emit('link', neighbor.areaId, null)">删除</button>
      </div>
    </div>
    <details v-if="visible && neighbors.length" class="area-passage__advanced">
      <summary>高级设置</summary>
      <p>分别设置每条连接的行动力消耗。恢复默认后，使用目标地块的进入消耗。</p>
      <div v-for="neighbor in neighbors" :key="neighbor.areaId" class="area-passage__costs">
        <div v-for="direction in [
          { from: areaId, to: neighbor.areaId, value: neighbor.outgoingCost, custom: neighbor.outgoingOverride, allowed: neighbor.mode === 'both' || neighbor.mode === 'outbound' },
          { from: neighbor.areaId, to: areaId, value: neighbor.incomingCost, custom: neighbor.incomingOverride, allowed: neighbor.mode === 'both' || neighbor.mode === 'inbound' }
        ]" :key="direction.from" class="area-passage__cost-row">
          <label :for="`passage-cost-${direction.from}-${direction.to}`">#{{ direction.from }} → #{{ direction.to }}<small v-if="!direction.allowed"> 不可通行</small></label>
          <input :id="`passage-cost-${direction.from}-${direction.to}`" type="number" min="1" max="99" step="1"
            :value="direction.value" :disabled="disabled" :aria-label="`地块 ${direction.from} 到 ${direction.to} 的行动力消耗`"
            @change="changeCost($event, direction.from, direction.to, direction.value)" />
          <button type="button" :disabled="disabled || !direction.custom" @click="emit('cost', direction.from, direction.to, null)">恢复默认</button>
        </div>
      </div>
    </details>
    <p>通行规则属于共享地图，会影响引用该地图的所有剧本。</p>
    <p v-if="error" class="area-passage__error" role="alert">{{ error }}</p>
    <p v-else-if="reason" role="status">{{ reason }}</p>
  </section>
</template>

<style scoped>
.area-passage { display: grid; align-content: start; gap: 8px; min-width: 0; margin: 0 22px; padding-bottom: 12px; border-bottom: 1px solid var(--border-subtle); }
.area-passage p { margin: 0; font-size: 0.6875rem; color: var(--text-muted); line-height: 1.5; }
.area-passage__title { font-size: 0.8125rem; color: var(--text-primary); }
.area-passage__link-form { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); gap: 8px; align-items: end; }
.area-passage__link-form label { display: grid; gap: 5px; min-width: 0; font-size: 0.6875rem; color: var(--text-secondary); }
.area-passage__link-form > button { grid-column: 1 / -1; justify-content: center; }
.area-passage__target, .area-passage__remove { min-width: 0; min-height: 36px; padding: 4px 8px; border: 1px solid var(--border-subtle); border-radius: 6px; background: var(--surface-solid); color: var(--text-primary); font: inherit; }
.area-passage__target:focus-visible, .area-passage__remove:focus-visible { outline: 2px solid var(--focus-ring); outline-offset: 2px; }
.area-passage__remove { margin-left: auto; }
.area-passage__list { display: grid; grid-template-columns: minmax(0, 1fr); gap: 6px; min-width: 0; }
.area-passage__row { display: flex; align-items: center; justify-content: space-between; flex-wrap: wrap; gap: 6px; font-size: 0.75rem; color: var(--text-primary); }
.area-passage select { min-height: 36px; max-width: 100%; padding: 4px 8px; border: 1px solid var(--border-subtle); border-radius: 6px; background: var(--surface-solid); color: var(--text-primary); font: inherit; }
.area-passage select:focus-visible { outline: 2px solid var(--focus-ring); outline-offset: 2px; }
.area-passage small { color: var(--text-muted); }
.area-passage .area-passage__error { color: var(--danger); }
.area-passage__advanced { min-width: 0; }
.area-passage__advanced summary { cursor: pointer; font-size: 0.75rem; padding: 8px 0; color: var(--text-primary); }
.area-passage__costs { display: grid; gap: 6px; padding-top: 8px; }
.area-passage__cost-row { display: grid; grid-template-columns: minmax(0, 1fr) 58px auto; gap: 6px; align-items: center; font-size: 0.6875rem; }
.area-passage__cost-row input, .area-passage__cost-row button { min-width: 0; min-height: 32px; padding: 4px 6px; border: 1px solid var(--border-subtle); border-radius: 6px; background: var(--surface-solid); color: var(--text-primary); font: inherit; }
.area-passage__cost-row button:disabled { opacity: 0.5; }
.area-passage__advanced :focus-visible { outline: 2px solid var(--focus-ring); outline-offset: 2px; }
@container (max-width: 390px) { .area-passage { margin-inline: 16px; } }
</style>
