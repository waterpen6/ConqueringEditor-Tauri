<script setup lang="ts">
import { Paintbrush } from "@lucide/vue";
import { computed } from "vue";
import type { ScenarioTerrainBrushToolController } from "../../map-tools/controllers/scenario-terrain-brush";
import type { ViewportArea } from "../../services/viewport-patch";
import type { AreaTerrain } from "../../types/contracts";
import ToggleSwitch from "../ui/ToggleSwitch.vue";
import SmartNumberControl from "../ui/SmartNumberControl.vue";

const props = defineProps<{
  controller: ScenarioTerrainBrushToolController;
  mapArea: ViewportArea;
  active: boolean;
}>();
const emit = defineEmits<{
  "quick-edit": [];
}>();
const displayedTerrain = computed(() => props.controller.terrainOverrides.value[props.mapArea.id] ?? props.mapArea.terrain);
const visualTerrain = computed(() => props.controller.visualTerrainFor(props.mapArea.id)
  ?? props.mapArea.visualTerrain ?? props.mapArea.terrain);
const displayedUnitCapacity = computed(() => props.controller.unitCapacityOverrides.value[props.mapArea.id] ?? props.mapArea.unitCapacity ?? 4);
const combatBonuses = computed(() => props.controller.combatBonusOverrides.value[props.mapArea.id] ?? props.mapArea);
function updateCombatBonus(stat: "attack" | "defense", value: string): void {
  void props.controller.applyCombatBonus(props.mapArea.id, stat, value.trim() === "" ? null : Number(value));
}

async function updateTerrain(sea: boolean): Promise<void> {
  const areaId = props.mapArea.id;
  const terrain = sea ? "sea" : "land";
  await props.controller.applyTerrain([areaId], terrain);
}
</script>

<template>
  <section class="scenario-area-terrain" aria-label="海陆属性">
    <div class="scenario-area-terrain__row">
      <strong>海陆属性 · {{ displayedTerrain === 'land' ? '陆地' : '海洋' }}</strong>
      <ToggleSwitch :model-value="displayedTerrain === 'sea'" label="海洋"
        :disabled="controller.disabled.value" @update="updateTerrain" />
    </div>
    <div class="scenario-area-terrain__row">
      <button class="button button--quiet" :class="{ 'is-active': active }" type="button" :aria-pressed="active"
        :disabled="!active && controller.disabled.value" @click="emit('quick-edit')">
        <Paintbrush :size="16" aria-hidden="true" />{{ active ? '退出快速修改' : '快速修改' }}
      </button>
      <label class="scenario-area-terrain__target">
        <span>默认修改为</span>
        <select :value="controller.terrain.value" aria-label="海陆快速修改的目标属性"
          @change="controller.setTerrain(($event.target as HTMLSelectElement).value as AreaTerrain)">
          <option value="land">陆地</option>
          <option value="sea">海洋</option>
        </select>
      </label>
    </div>
    <div class="scenario-area-terrain__row">
      <strong>地块外观 · {{ visualTerrain === 'land' ? '陆地' : '海洋' }}</strong>
      <ToggleSwitch :model-value="visualTerrain === 'land'" label="归属着色"
        :disabled="controller.disabled.value" @update="controller.applyVisualTerrain(mapArea.id, $event ? 'land' : 'sea')" />
    </div>
    <div class="scenario-area-terrain__row scenario-area-terrain__movement">
      <strong>地块叠兵上限</strong>
      <SmartNumberControl :key="`capacity-${mapArea.id}`" :model-value="displayedUnitCapacity" :min="1" :max="4" :step="1"
        :live="false" aria-label="地块叠兵上限" :disabled="controller.disabled.value"
        @update="controller.applyUnitCapacity(mapArea.id, Number($event))" />
    </div>
    <p>允许 1–4 个单位，默认 4 个。降低上限会保留已有部队；达到上限后无法继续进入或生产。</p>
    <div class="scenario-area-terrain__row scenario-area-terrain__movement">
      <strong>地块攻击增益</strong>
      <SmartNumberControl :key="`attack-${mapArea.id}`" :model-value="combatBonuses.attackBonus ?? ''"
        :min="-99" :max="99" :step="1" :default-value="0" optional empty-label="原版默认"
        :live="false" aria-label="地块攻击增益" :disabled="controller.disabled.value"
        @update="updateCombatBonus('attack', $event)" />
    </div>
    <div class="scenario-area-terrain__row scenario-area-terrain__movement">
      <strong>地块防御增益</strong>
      <SmartNumberControl :key="`defense-${mapArea.id}`" :model-value="combatBonuses.defenseBonus ?? ''"
        :min="-99" :max="99" :step="1" :default-value="mapArea.areaType === 'capital' ? 1 : 0" optional empty-label="原版默认"
        :live="false" aria-label="地块防御增益" :disabled="controller.disabled.value"
        @update="updateCombatBonus('defense', $event)" />
    </div>
    <p>作用于本地块的部队，可设正负整数。留空沿用原版；自定义防御替换首都、堡垒或战壕的默认 +1，卡牌等加成独立叠加。修改适用于共用此地图的剧本。</p>
    <p v-if="controller.error.value" class="scenario-area-terrain__error" role="alert">{{ controller.error.value }}</p>
    <p v-else-if="!controller.available.value" role="status">{{ controller.disabledReason.value }}</p>
  </section>
</template>

<style scoped>
.scenario-area-terrain {
  display: grid;
  gap: 8px;
  min-width: 0;
  margin: 0 22px 12px;
  padding-bottom: 14px;
  border-bottom: 1px solid var(--border-subtle);
}
.scenario-area-terrain__row { display: flex; align-items: center; justify-content: space-between; flex-wrap: wrap; gap: 8px; }
.scenario-area-terrain strong { color: var(--text-primary); font-size: 0.8rem; }
.scenario-area-terrain .button { font-size: 0.75rem; }
.scenario-area-terrain .button.is-active { color: var(--accent-strong); background: var(--surface-hover); }
.scenario-area-terrain__target { display: flex; align-items: center; gap: 8px; color: var(--text-secondary); font-size: 0.75rem; }
.scenario-area-terrain__movement { padding-top: 8px; }
.scenario-area-terrain__movement .smart-number { width: 150px; max-width: 100%; }
.scenario-area-terrain select {
  min-height: 36px;
  padding: 4px 8px;
  border: 1px solid var(--border-subtle);
  border-radius: 6px;
  color: var(--text-primary);
  background: var(--surface-solid);
  font: inherit;
}
.scenario-area-terrain select:focus-visible { outline: 2px solid var(--focus-ring); outline-offset: 2px; }
.scenario-area-terrain p { margin: 0; color: var(--text-muted); font-size: 0.6875rem; line-height: 1.5; }
.scenario-area-terrain .scenario-area-terrain__error { color: var(--danger); }
@container (max-width: 390px) { .scenario-area-terrain { margin-inline: 16px; } }
</style>
