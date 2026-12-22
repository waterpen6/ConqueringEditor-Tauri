<script setup lang="ts">
import { Minus, Plus, Waves, X } from "@lucide/vue";
import type { MapToolTranslate } from "../contracts";
import type { ScenarioTerrainBrushToolController } from "../controllers/scenario-terrain-brush";

defineProps<{ controller: ScenarioTerrainBrushToolController; translate: MapToolTranslate }>();
defineEmits<{ close: [] }>();
</script>

<template>
  <aside class="scenario-area-brush-panel glass-map-tool" :class="{ 'is-error': controller.error.value }">
    <Waves :size="18" aria-hidden="true" />
    <div class="scenario-area-brush-copy" :role="controller.error.value ? 'alert' : 'status'" aria-live="polite">
      <strong>海陆快速修改</strong>
      <span>{{ controller.feedback.value }}</span>
    </div>
    <label class="scenario-area-brush-field terrain-brush-target">
      <span>修改为</span>
      <select :value="controller.terrain.value"
        @change="controller.setTerrain(($event.target as HTMLSelectElement).value as 'land' | 'sea')">
        <option value="land">陆地</option>
        <option value="sea">海洋</option>
      </select>
    </label>
    <div class="scenario-area-brush-field scenario-area-brush-radius" role="group"
      :aria-labelledby="`${controller.toolId}-radius-label`">
      <span :id="`${controller.toolId}-radius-label`">笔刷直径 · {{ Number((controller.radiusPercent.value * 2).toFixed(1)) }}%</span>
      <span class="scenario-area-brush-radius-control">
        <button class="icon-button" type="button" aria-label="减小海陆笔刷"
          :disabled="controller.radiusPercent.value <= controller.minimumRadiusPercent"
          @click="controller.adjustAreaBrushRadius?.(-1)"><Minus :size="16" aria-hidden="true" /></button>
        <input type="range" :value="controller.radiusPercent.value"
          :aria-labelledby="`${controller.toolId}-radius-label`"
          :min="controller.minimumRadiusPercent" :max="controller.maximumRadiusPercent" step="0.25"
          @input="controller.setRadiusPercent(Number(($event.target as HTMLInputElement).value))" />
        <button class="icon-button" type="button" aria-label="增大海陆笔刷"
          :disabled="controller.radiusPercent.value >= controller.maximumRadiusPercent"
          @click="controller.adjustAreaBrushRadius?.(1)"><Plus :size="16" aria-hidden="true" /></button>
      </span>
    </div>
    <button class="icon-button scenario-area-brush-close" type="button" aria-label="退出海陆快速修改"
      @click="$emit('close')"><kbd>Esc</kbd><X :size="17" aria-hidden="true" /></button>
  </aside>
</template>

<style scoped>
.terrain-brush-target { flex: 0 0 90px; }
.terrain-brush-target select {
  min-height: 32px;
  border: 1px solid var(--border-subtle);
  border-radius: 6px;
  color: var(--text-primary);
  background: var(--surface-solid);
  font: inherit;
}
.terrain-brush-target select:focus-visible { outline: 2px solid var(--focus-ring); outline-offset: 2px; }
</style>
