<script setup lang="ts">
import { Check, Search, X } from "@lucide/vue";
import { computed, ref } from "vue";
import { armyDefinitionRows, isUtilityArmyType } from "../../features/armies/model";
import { countryDisplayName } from "../../features/countries/model";
import { useArmyDisplayNames } from "../../composables/use-army-display-names";
import { useWorkspaceStore } from "../../stores/workspace";
import ArmyDefinitionThumbnail from "../common/ArmyDefinitionThumbnail.vue";

const props = withDefaults(defineProps<{
  modelValue: string;
  countryId?: string;
  disabled?: boolean;
  title?: string;
  uniqueArmyTypes?: boolean;
  excludeUtilityArmyTypes?: boolean;
}>(), {
  countryId: "",
  disabled: false,
  title: "选择兵种",
  uniqueArmyTypes: false,
  excludeUtilityArmyTypes: false
});

const emit = defineEmits<{
  close: [];
  confirm: [value: string];
}>();

const workspace = useWorkspaceStore();
const { displayArmyName } = useArmyDisplayNames();
const search = ref("");
const rows = computed(() => {
  const values = [...armyDefinitionRows(workspace.armyDefinitions)]
    .filter((row) => !props.excludeUtilityArmyTypes || !isUtilityArmyType(row.identity.armyType))
    .sort((left, right) =>
      countryPriority(left.identity.countryId) - countryPriority(right.identity.countryId)
      || displayArmyName(left.definition).localeCompare(displayArmyName(right.definition), "zh-CN")
    );
  if (!props.uniqueArmyTypes) return values;
  const seen = new Set<string>();
  return values.filter((row) => {
    if (seen.has(row.identity.armyType)) return false;
    seen.add(row.identity.armyType);
    return true;
  });
});
const visibleRows = computed(() => {
  const query = search.value.trim().toLocaleLowerCase("zh-CN");
  if (!query) return rows.value;
  return rows.value.filter((row) => [
    displayArmyName(row.definition),
    row.identity.armyType,
    countryLabel(row.identity.countryId)
  ].some((value) => value.toLocaleLowerCase("zh-CN").includes(query)));
});

function countryPriority(countryId: string): number {
  if (countryId === props.countryId) return 0;
  if (countryId === "others") return 1;
  return 2;
}

function countryLabel(countryId: string): string {
  if (countryId === "others") return "通用";
  for (const artifact of workspace.importedScenarioArtifacts) {
    const country = artifact.scenario?.countries.find((candidate) => candidate.id === countryId);
    if (country) return countryDisplayName(country, "未命名国家");
  }
  return "其他国家";
}

function choose(value: string): void {
  if (props.disabled) return;
  emit("confirm", value);
}
</script>

<template>
  <Teleport to="body">
    <div class="army-picker-backdrop" @click.self="emit('close')">
      <section class="army-picker glass-modal" role="dialog" aria-modal="true" aria-labelledby="army-picker-title">
        <header>
          <div><p class="eyebrow">兵种</p><h2 id="army-picker-title">{{ title }}</h2></div>
          <button class="icon-button" type="button" aria-label="关闭" title="关闭" @click="emit('close')"><X :size="19" /></button>
        </header>
        <label class="army-picker-search"><Search :size="17" aria-hidden="true" /><span class="visually-hidden">搜索兵种</span><input v-model="search" type="search" placeholder="搜索兵种名称或代码" autofocus /></label>
        <div class="army-picker-grid" role="listbox" aria-label="兵种列表">
          <button
            v-for="row in visibleRows"
            :key="`${row.identity.countryId}:${row.identity.armyType}`"
            type="button"
            role="option"
            :aria-selected="modelValue === row.identity.armyType"
            :class="{ 'is-selected': modelValue === row.identity.armyType }"
            @click="choose(row.identity.armyType)"
          >
            <ArmyDefinitionThumbnail :country-id="row.identity.countryId" :definition="row.definition" />
            <span><strong>{{ displayArmyName(row.definition) }}</strong><small>{{ uniqueArmyTypes ? row.identity.armyType : countryLabel(row.identity.countryId) }}</small></span>
            <Check v-if="modelValue === row.identity.armyType" :size="17" aria-hidden="true" />
          </button>
        </div>
      </section>
    </div>
  </Teleport>
</template>

<style scoped>
.army-picker-backdrop { position: fixed; z-index: 90; inset: 0; display: grid; place-items: center; padding: 24px; background: color-mix(in srgb, var(--surface-page) 58%, transparent); }
.army-picker { width: min(880px, 100%); max-height: min(760px, calc(100vh - 48px)); display: grid; grid-template-rows: auto auto minmax(0, 1fr); gap: 14px; padding: 18px; border-radius: 8px; }
.army-picker > header { display: flex; align-items: center; justify-content: space-between; gap: 16px; }
.army-picker-search { min-height: 44px; display: flex; align-items: center; gap: 8px; padding: 0 12px; border: 1px solid var(--border-subtle); border-radius: var(--radius-control); background: var(--surface-raised); }
.army-picker-search input { min-width: 0; flex: 1; border: 0; outline: 0; background: transparent; }
.army-picker-grid { min-height: 0; overflow: auto; display: grid; grid-template-columns: repeat(auto-fill, minmax(210px, 1fr)); align-content: start; gap: 8px; }
.army-picker-grid > button { min-width: 0; min-height: 82px; display: grid; grid-template-columns: 68px minmax(0, 1fr) auto; align-items: center; gap: 10px; padding: 8px; border: 1px solid var(--border-subtle); border-radius: 7px; background: var(--surface-raised); color: var(--text-primary); text-align: left; }
.army-picker-grid > button:hover, .army-picker-grid > button.is-selected { border-color: var(--accent); background: var(--accent-soft); }
.army-picker-grid .managed-image-thumbnail { width: 68px; height: 64px; border-radius: 5px; }
.army-picker-grid > button > span { min-width: 0; display: grid; gap: 3px; }
.army-picker-grid strong, .army-picker-grid small { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.army-picker-grid small { color: var(--text-muted); font-size: 0.7rem; }
</style>
