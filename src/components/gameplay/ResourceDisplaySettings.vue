<script setup lang="ts">
import { computed } from 'vue';
import { useGameplayRuleDraft } from '../../composables/use-gameplay-rule-draft';
import { resourceDisplayLayout, resourceDisplayNames, scaleResourceDisplay } from '../../features/gameplay/resource-display';
import type { ResourceDisplayId, ResourceDisplayLayout } from '../../types/gameplay-rules';
import SmartNumberControl from '../ui/SmartNumberControl.vue';
const props = defineProps<{ ids: ResourceDisplayId[]; moduleId: string; selected?: ResourceDisplayId | null }>();
const emit = defineEmits<{ select: [id: ResourceDisplayId] }>();
const { draft, save, error } = useGameplayRuleDraft(props.moduleId, '界面资源排布');
const id = computed(() => props.selected && props.ids.includes(props.selected) ? props.selected : props.ids[0]!);
const value = computed(() => resourceDisplayLayout(draft.value, id.value));
const fields = computed(() => [
  { id: 'x', label: '横向偏移', min: 0, max: 1100 }, { id: 'y', label: '纵向偏移', min: 0, max: 700 },
  { id: 'width', label: '宽度', min: 16, max: 1100 }, { id: 'height', label: '高度', min: 8, max: 700 },
  { id: 'fontSize', label: '字号', min: 6, max: 48 }, { id: 'gap', label: '间距', min: 0, max: 32 },
  ...(id.value === 'cardTitle' || id.value === 'cardBody' ? [] : [
    { id: 'iconSize', label: '图标大小', min: 6, max: 48 }, { id: 'columns', label: '列数（0 自动）', min: 0, max: 16 },
    { id: 'rowHeight', label: '行高（0 自动）', min: 0, max: 700 }])
] as const);
function update(field: string, input: string) {
  const spec = fields.value.find(f => f.id === field), number = Number(input);
  if (!spec || !Number.isFinite(number)) return;
  if (field === 'rowHeight' && number > 0 && number < 8) return;
  const next = { ...value.value, [field]: Math.max(spec.min, Math.min(spec.max, Math.round(number))) };
  draft.value.resourceDisplays = [...(draft.value.resourceDisplays ?? []).filter(d => d.id !== id.value), next];
  emit('select', id.value); void save();
}
function reset() { draft.value.resourceDisplays = (draft.value.resourceDisplays ?? []).filter(d => d.id !== id.value); void save(); }
function numericValue(field: string) { return Number(value.value[field as keyof ResourceDisplayLayout] ?? 0); }
function updateAlignment(event: Event) {
  const numberAlign = (event.target as HTMLSelectElement).value;
  if (numberAlign !== 'left' && numberAlign !== 'right') return;
  draft.value.resourceDisplays = [...(draft.value.resourceDisplays ?? []).filter(d => d.id !== id.value), { ...value.value, numberAlign }];
  emit('select', id.value); void save();
}
function scale(factor: number) {
  const next = scaleResourceDisplay(value.value, factor);
  if (JSON.stringify(next) === JSON.stringify(value.value)) return;
  draft.value.resourceDisplays = [...(draft.value.resourceDisplays ?? []).filter(d => d.id !== id.value), next];
  emit('select', id.value); void save();
}
</script>
<template>
  <section v-if="draft.resources?.length" class="resource-display-settings" aria-label="自定义资源与说明布局">
    <header>
      <strong>自定义资源与说明布局</strong>
      <div class="display-actions" role="group" :aria-label="resourceDisplayNames[id]+'缩放'">
        <button type="button" class="button button--quiet" @click="scale(1/1.1)">− 缩小</button>
        <button type="button" class="button button--quiet" @click="scale(1.1)">＋ 放大</button>
        <button type="button" class="button button--quiet" @click="reset">恢复此项默认布局</button>
      </div>
    </header>
    <div class="display-targets" role="group" aria-label="选择要调整的资源区域">
      <button v-for="entry in ids" :key="entry" type="button" :class="{'is-selected':selected===entry}"
        :aria-pressed="selected===entry" @click="emit('select', entry)">{{ resourceDisplayNames[entry] }}</button>
    </div>
    <div class="display-fields">
      <label v-for="field in fields" :key="field.id"><span>{{ field.label }}</span>
        <SmartNumberControl :model-value="numericValue(field.id)" :min="field.min" :max="field.max" :aria-label="resourceDisplayNames[id]+' '+field.label" @update="update(field.id,$event)"/>
      </label>
      <label v-if="id !== 'cardTitle' && id !== 'cardBody'"><span>数字对齐</span>
        <select :value="value.numberAlign ?? 'left'" @change="updateAlignment"><option value="left">左对齐</option><option value="right">右对齐</option></select>
      </label>
    </div>
    <p>点击上方区域名称进入编辑：拖动虚线框移动，拖边调整宽高，拖角或点击“放大／缩小”同步缩放文字、图标和行距。方向键微调位置，＋／− 缩放；修改自动保存。卡牌费用布局由所有卡牌共用。</p>
    <p v-if="error" role="alert">{{ error }}</p>
  </section>
</template>
<style scoped>
.resource-display-settings{padding:14px;border:1px solid var(--border-subtle);border-radius:var(--radius-control);background:var(--surface-raised);display:grid;gap:12px;min-width:0;color:var(--text-primary);}
.resource-display-settings header,.display-actions,.display-targets{display:flex;align-items:center;gap:8px;flex-wrap:wrap;}.resource-display-settings header{justify-content:space-between;}.resource-display-settings strong{font-size:13px;}.display-actions button{min-height:34px;}.display-targets button{padding:8px 12px;border:1px solid var(--border-subtle);border-radius:6px;background:var(--surface-solid);color:var(--text-secondary);font:inherit;font-size:12px;}.display-targets button.is-selected{border-color:var(--accent);background:var(--accent-soft);color:var(--accent-strong);}.resource-display-settings :focus-visible{outline:2px solid var(--focus-ring);outline-offset:2px;}
.resource-display-settings label{display:grid;gap:5px;min-width:0;font-size:12px;}.resource-display-settings select{width:100%;min-width:0;min-height:36px;padding:7px 9px;border:1px solid var(--border-subtle);border-radius:6px;background:var(--surface-solid);color:var(--text-primary);font:inherit;}.display-fields{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(100%,160px),1fr));gap:12px;}
.resource-display-settings p{margin:0;font-size:11px;line-height:1.6;color:var(--text-muted);}.resource-display-settings [role=alert]{color:var(--danger);}.resource-display-settings button{justify-content:center;}
</style>
