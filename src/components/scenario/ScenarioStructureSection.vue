<script setup lang="ts">
import { computed } from "vue";
import { Building2, Landmark, Shield } from "@lucide/vue";
import {
  cloneScenarioAreaObjectState,
  maximumConstructionLevel,
  normalizeConstructionLevel
} from "../../features/scenario-objects/model";
import { useScenarioEditorContext } from "../../scenario-editors";
import type { AreaType, ConstructionKind, InstallationKind } from "../../types/contracts";
import SmartNumberControl from "../ui/SmartNumberControl.vue";
import { useWorkspaceStore } from '../../stores/workspace';

const context = useScenarioEditorContext();
const state = computed(() => context.state.value);
const disabled = computed(() => context.disabled.value);
const prefix = computed(() => `scenario.editor.${context.mode.value}.structure`);
const maximumLevel = computed(() => maximumConstructionLevel(state.value.construction.kind));
const workspace = useWorkspaceStore();
const rules = computed(() => workspace.gameplayRules?.scenarios?.find(s => s.file === context.scenario?.value?.fileName));
const resourceBuildings = computed(() => (workspace.gameplayRules?.buildings ?? []).filter(b => rules.value?.enabledResources?.includes(b.resource)));
const selectedBuilding = computed(() => resourceBuildings.value.find(b => b.id === state.value.resourceBuilding?.building));
const constructionValue = computed(() => selectedBuilding.value ? `resource:${selectedBuilding.value.id}` : state.value.construction.kind);
const resourceLevel = computed(() => state.value.resourceBuilding?.level ?? 0);
function terrainMatches(terrain: string): boolean { return terrain === 'any' || !context.terrain?.value || terrain === context.terrain.value; }
function setBuildingLevel(value: number) {
  const building = selectedBuilding.value;
  if (!building || disabled.value || !Number.isInteger(value) || value < 1 || value > building.levels.length) return;
  const next = cloneScenarioAreaObjectState(state.value);
  next.resourceBuilding = { building: building.id, level: value };
  context.updateState(next);
}

function t(key: string, fallback: string): string {
  return context.translate(`${prefix.value}.${key}`, {}, fallback);
}

function changeConstruction(event: Event): void {
  const value = (event.target as HTMLSelectElement).value;
  const next = cloneScenarioAreaObjectState(state.value);
  if (value.startsWith('resource:')) {
    const building = resourceBuildings.value.find(b => b.id === value.slice('resource:'.length));
    if (!building || !terrainMatches(building.terrain)) return;
    next.construction = { kind: 'none', level: 0 };
    next.resourceBuilding = { building: building.id, level: 1 };
    context.updateState(next);
    return;
  }
  next.resourceBuilding = { building: '', level: 0 };
  next.construction.kind = (event.target as HTMLSelectElement).value as ConstructionKind;
  normalizeConstructionLevel(next);
  context.updateState(next);
}

function changeConstructionLevel(value: string): void {
  if (!value.trim()) return;
  if (selectedBuilding.value) { setBuildingLevel(Number(value)); return; }
  const next = cloneScenarioAreaObjectState(state.value);
  next.construction.level = Number(value);
  context.updateState(next);
}

function changeAreaType(event: Event): void {
  context.updateAreaType((event.target as HTMLSelectElement).value as AreaType);
}

function changeInstallation(event: Event): void {
  const next = cloneScenarioAreaObjectState(state.value);
  next.installation = (event.target as HTMLSelectElement).value as InstallationKind;
  context.updateState(next);
}
</script>

<template>
  <section class="scenario-structure-section" :aria-label="t('label', '建筑与设施')">
    <div class="scenario-structure-fields">
      <label class="field">
        <span><Building2 :size="15" aria-hidden="true" />{{ t("field.construction", "建筑") }}</span>
        <select :value="constructionValue" :disabled="disabled" @change="changeConstruction">
          <option value="none">{{ t("construction.none", "无建筑") }}</option>
          <option value="city">{{ t("construction.city", "城市") }}</option>
          <option value="industry">{{ t("construction.industry", "工业") }}</option>
          <option v-for="building in resourceBuildings" :key="building.id" :value="`resource:${building.id}`" :disabled="!terrainMatches(building.terrain)">{{building.name}}{{!terrainMatches(building.terrain) ? '（地形不符）' : ''}}</option>
          <option value="airport">{{ t("construction.airport", "机场") }}</option>
        </select>
        <small>建筑与等级决定游戏中的建筑图标，独立于下方地块类型。</small>
      </label>
      <label class="field">
        <span>{{ t("field.level", "建筑等级") }}</span>
        <SmartNumberControl :model-value="selectedBuilding ? resourceLevel : state.construction.level" :min="!selectedBuilding && maximumLevel === 0 ? 0 : 1" :max="selectedBuilding?.levels.length ?? maximumLevel" :step="1" :disabled="disabled || (!selectedBuilding && maximumLevel === 0)" @update="changeConstructionLevel" />
      </label>
      <label class="field">
        <span><Landmark :size="15" aria-hidden="true" />{{ t("field.area-type", "地块类型") }}</span>
        <select :value="context.areaType.value" :disabled="context.areaTypeDisabled.value" @change="changeAreaType">
          <option value="normal">{{ t("area-type.normal", "普通地块") }}</option>
          <option value="normal city">{{ t("area-type.normal-city", "普通城市") }}</option>
          <option value="large city">{{ t("area-type.large-city", "大型城市") }}</option>
          <option value="capital">{{ t("area-type.capital", "首都") }}</option>
          <option value="port">{{ t("area-type.port", "港口") }}</option>
        </select>
      </label>
      <label class="field">
        <span><Shield :size="15" aria-hidden="true" />{{ t("field.installation", "设施") }}</span>
        <select :value="state.installation" :disabled="disabled" @change="changeInstallation">
          <option value="none">{{ t("installation.none", "无设施") }}</option>
          <option value="fort">{{ t("installation.fort", "要塞") }}</option>
          <option value="entrenchment">{{ t("installation.entrenchment", "战壕") }}</option>
          <option value="antiaircraft">{{ t("installation.antiaircraft", "防空") }}</option>
          <option value="radar">{{ t("installation.radar", "雷达") }}</option>
        </select>
      </label>
    </div>
  </section>
</template>
