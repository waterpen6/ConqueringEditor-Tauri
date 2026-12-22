<script setup lang="ts">
import { Building2, Minus, Plus, X } from "@lucide/vue";
import { STRUCTURE_BRUSH_TARGETS, type ScenarioStructureBrushToolController } from "../controllers/scenario-structure-brush";
defineProps<{ controller: ScenarioStructureBrushToolController }>();
defineEmits<{ close: [] }>();
</script>

<template>
  <aside class="scenario-area-brush-panel scenario-structure-brush-panel glass-map-tool" :class="{ 'is-error': controller.error.value }">
    <Building2 :size="18" aria-hidden="true" />
    <div class="scenario-area-brush-copy" :role="controller.error.value ? 'alert' : 'status'">
      <strong>{{ controller.clearing.value ? '扫描式批量去除' : '建筑与设施' }}</strong><span>{{ controller.feedback.value }}</span>
    </div>
    <label class="scenario-area-brush-field">
      <span>操作</span>
      <select :value="controller.target.value" :disabled="controller.disabled.value"
        @change="controller.setTarget(($event.target as HTMLSelectElement).value)">
        <option v-for="item in STRUCTURE_BRUSH_TARGETS" :key="item.value" :value="item.value">{{ item.label }}</option>
      </select>
    </label>
    <label v-if="controller.maximumLevel.value" class="scenario-area-brush-field">
      <span>{{ controller.label.value }}等级</span>
      <select :value="controller.level.value" :disabled="controller.disabled.value"
        @change="controller.setLevel(Number(($event.target as HTMLSelectElement).value))">
        <option v-for="value in controller.maximumLevel.value" :key="value" :value="value">{{ value }}级</option>
      </select>
    </label>
    <label class="scenario-area-brush-field">
      <span>范围</span>
      <select :value="controller.singleArea.value ? 'single' : 'brush'" :disabled="controller.disabled.value"
        @change="controller.setSingleArea(($event.target as HTMLSelectElement).value === 'single')">
        <option value="single">单个地块</option>
        <option value="brush">扫描式圆形笔刷</option>
      </select>
    </label>
    <div v-if="!controller.singleArea.value" class="scenario-area-brush-field scenario-area-brush-radius" role="group" :aria-labelledby="`${controller.toolId}-radius`">
      <span :id="`${controller.toolId}-radius`">笔刷直径 · {{ Number((controller.radiusPercent.value * 2).toFixed(1)) }}%</span>
      <span class="scenario-area-brush-radius-control">
        <button type="button" class="icon-button" aria-label="减小笔刷" :disabled="controller.radiusPercent.value <= 1" @click="controller.adjustAreaBrushRadius(-1)"><Minus :size="16" /></button>
        <input type="range" min="1" max="25" step="1.25" :value="controller.radiusPercent.value" :aria-labelledby="`${controller.toolId}-radius`"
          @input="controller.setRadiusPercent(Number(($event.target as HTMLInputElement).value))" />
        <button type="button" class="icon-button" aria-label="增大笔刷" :disabled="controller.radiusPercent.value >= 25" @click="controller.adjustAreaBrushRadius(1)"><Plus :size="16" /></button>
      </span>
    </div>
    <button type="button" class="icon-button scenario-area-brush-close" aria-label="退出建筑与设施笔刷" @click="$emit('close')"><kbd>Esc</kbd><X :size="17" /></button>
  </aside>
</template>

<style scoped>
.scenario-batch-tool-dock > .scenario-structure-brush-panel { display: flex; flex-wrap: wrap; }
.scenario-structure-brush-panel .scenario-area-brush-copy { flex: 1 1 190px; }
.scenario-structure-brush-panel select { min-width: 88px; }
.scenario-structure-brush-panel .scenario-area-brush-radius { flex: 1 1 225px; }
</style>
