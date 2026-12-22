<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { Search, Shield } from "@lucide/vue";
import { countryArmyRoster } from "../../features/armies/country-roster";
import { buildArmyDefinitionIndex, resolveIndexedArmyDefinition } from "../../features/armies/model";
import { useArmyDisplayNames } from "../../composables/use-army-display-names";
import { resolveArmyVisualTarget } from "../../features/country-visuals/model";
import { useWorkspaceStore } from "../../stores/workspace";
import type { CanonicalArmyDefinition } from "../../types/contracts";
import ArmyDefinitionThumbnail from "../common/ArmyDefinitionThumbnail.vue";
import CountryFlagThumbnail from "../common/CountryFlagThumbnail.vue";
import VisualResourceSelect from "../ui/VisualResourceSelect.vue";

const props = defineProps<{
  countries: readonly { value: string; label: string; description?: string }[];
  countryId: string;
  selectedType: string;
  busy: boolean;
}>();
const emit = defineEmits<{
  country: [value: string];
  edit: [countryId: string, definition: CanonicalArmyDefinition];
}>();
const workspace = useWorkspaceStore();
const { displayArmyName } = useArmyDisplayNames();
const search = ref("");
const showExclusive = ref(false);
const entries = computed(() => countryArmyRoster(workspace.armyDefinitions, props.countryId));
const atlas = computed(() => workspace.countryVisuals?.atlases.find(item => item.descriptorFile === "army_hd.xml"));
function modelExclusive(definition: CanonicalArmyDefinition): boolean {
  const target = resolveArmyVisualTarget(atlas.value, definition.armyType, props.countryId, definition.attributes.sprite);
  const sharedDefinition = resolveIndexedArmyDefinition(buildArmyDefinitionIndex(workspace.armyDefinitions), ["others"], definition.armyType);
  const shared = resolveArmyVisualTarget(atlas.value, definition.armyType, "others", sharedDefinition?.attributes.sprite);
  const name = target?.templateSpriteName ?? target?.spriteName;
  return Boolean(name && name !== (shared?.templateSpriteName ?? shared?.spriteName)
    && !name.endsWith("_others.png"));
}
const visible = computed(() => entries.value.filter(entry => {
  if (showExclusive.value && !entry.exclusive && !modelExclusive(entry.definition)) return false;
  const query = search.value.trim().toLowerCase();
  return !query || `${entry.definition.armyType} ${displayArmyName(entry.definition)}`.toLowerCase().includes(query);
}));
watch(() => props.countries, countries => {
  if (!countries.some(item => item.value === props.countryId)) emit("country", countries[0]?.value ?? "");
}, { immediate: true });
</script>

<template>
  <aside class="country-army-roster" aria-label="国家兵模">
    <div class="country-army-toolbar">
      <VisualResourceSelect :model-value="countryId" :options="countries" ariaLabel="选择国家" :disabled="busy" @update:model-value="emit('country', $event)">
        <template #visual="{ option, selected }"><CountryFlagThumbnail v-if="option" :country-id="option.value" :alt="`${option.label} 旗帜`" :eager="selected" /></template>
      </VisualResourceSelect>
      <p>查看该国全部兵种；没有专属配置时使用默认模型和属性。</p>
      <label class="workspace-search"><Search :size="16" aria-hidden="true" /><input v-model="search" type="search" placeholder="搜索兵种" aria-label="搜索国家兵种" /></label>
      <label class="country-army-filter"><input v-model="showExclusive" type="checkbox" />仅显示专属配置 <span>{{ visible.length }} / {{ entries.length }}</span></label>
    </div>
    <div class="country-army-grid">
      <button v-for="entry in visible" :key="entry.definition.armyType" type="button"
        class="country-army-card" :class="{ 'is-selected': selectedType === entry.definition.armyType }"
        :aria-pressed="selectedType === entry.definition.armyType" :disabled="busy"
        @click="emit('edit', countryId, entry.definition)">
        <ArmyDefinitionThumbnail :country-id="countryId" :definition="entry.definition" :eager="false" />
        <span class="country-army-info">
          <strong>{{ displayArmyName(entry.definition) }}</strong>
          <small>{{ entry.definition.armyType }}</small>
          <span class="country-army-badges"><span>{{ modelExclusive(entry.definition) ? '专属模型' : '默认模型' }}</span><span>{{ entry.exclusive ? '专属属性' : '默认属性' }}</span></span>
          <small>生命 {{ entry.definition.strength }} · 攻击 {{ entry.definition.minAttack }}–{{ entry.definition.maxAttack }} · 移动 {{ entry.definition.movement }}</small>
        </span>
      </button>
      <div v-if="!visible.length" class="country-army-empty"><Shield :size="28" aria-hidden="true" /><p>{{ countries.length ? '没有符合条件的兵种' : '请先添加国家' }}</p></div>
    </div>
  </aside>
</template>

<style scoped>
.country-army-roster { min-width: 0; min-height: 0; display: grid; grid-template-rows: auto minmax(0, 1fr); border-right: 1px solid var(--border-subtle); background: var(--surface-raised); }
.country-army-toolbar { display: grid; gap: 8px; padding: 10px; border-bottom: 1px solid var(--border-subtle); }
.country-army-toolbar p, .country-army-info small { color: var(--text-secondary); font-size: .75rem; line-height: 1.5; }
.country-army-filter { display: flex; align-items: center; gap: 8px; font-size: .75rem; }
.country-army-filter span { margin-left: auto; color: var(--text-muted); }
.country-army-grid { min-height: 0; overflow: auto; padding: 6px; display: grid; align-content: start; gap: 4px; }
.country-army-card { width: 100%; min-width: 0; display: grid; grid-template-columns: 48px minmax(0, 1fr); align-items: center; gap: 10px; padding: 8px; border: 1px solid var(--border-subtle); border-radius: 6px; background: var(--surface-solid); color: var(--text-primary); font: inherit; text-align: left; cursor: pointer; }
.country-army-card:focus-visible { outline: 2px solid var(--focus-ring); outline-offset: -2px; }
.country-army-card:disabled { cursor: default; }
.country-army-info strong { font-size: .875rem; }
.country-army-card.is-selected { border-color: var(--accent); background: var(--accent-soft); }
.country-army-info { min-width: 0; display: grid; gap: 1px; overflow-wrap: anywhere; }
.country-army-badges { display: flex; flex-wrap: wrap; gap: 5px; }
.country-army-badges span { font-size: .6875rem; padding: 2px 6px; border-radius: 4px; background: var(--surface-inset); color: var(--text-secondary); }
.country-army-empty { padding: 32px 16px; text-align: center; color: var(--text-muted); }
</style>
