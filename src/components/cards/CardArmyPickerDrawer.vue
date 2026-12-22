<script setup lang="ts">
import { Check, Link2, Search, X } from "@lucide/vue";
import { computed, ref } from "vue";
import { useDialogFocus } from "../../composables/use-dialog-focus";
import { armyDefinitionRows, sameRuntimeArmyType } from "../../features/armies/model";
import { countryDisplayName, countryRuntimeResourceKey } from "../../features/countries/model";
import { useArmyDisplayNames } from "../../composables/use-army-display-names";
import { validCardRelatedArmyId } from "../../features/cards/model";
import { useWorkspaceStore } from "../../stores/workspace";
import ArmyDefinitionThumbnail from "../common/ArmyDefinitionThumbnail.vue";

const props = defineProps<{
  modelValue: string;
  countryId: string;
  disabled: boolean;
}>();
const emit = defineEmits<{ close: []; confirm: [value: string] }>();
const workspace = useWorkspaceStore();
const { displayArmyName } = useArmyDisplayNames();
const dialogRef = ref<HTMLElement | null>(null);
const searchRef = ref<HTMLInputElement | null>(null);
const query = ref("");
const selected = ref(props.modelValue);
const { trapFocus } = useDialogFocus(dialogRef, () => searchRef.value);

const rows = computed(() => [...armyDefinitionRows(workspace.armyDefinitions)].sort((left, right) =>
  countryPriority(left.identity.countryId) - countryPriority(right.identity.countryId)
  || left.definition.armyType.localeCompare(right.definition.armyType, "zh-CN", {
    numeric: true,
    sensitivity: "base"
  })
  || left.identity.countryId.localeCompare(right.identity.countryId, "zh-CN")
));
const visibleRows = computed(() => {
  const normalized = query.value.trim().toLocaleLowerCase("zh-CN");
  if (!normalized) return rows.value;
  return rows.value.filter((row) => [
    displayArmyName(row.definition),
    row.definition.armyType,
    countryLabel(row.identity.countryId),
    bindingValue(row.definition.armyType)
  ].some((value) => value.toLocaleLowerCase("zh-CN").includes(normalized)));
});

function bindingValue(armyType: string): string {
  const value = armyType.trim();
  return validCardRelatedArmyId(value) ? value : "";
}

function countryPriority(countryId: string): number {
  if (countryId === props.countryId) return 0;
  if (countryId === "others") return 1;
  return 2;
}

function countryLabel(countryId: string): string {
  if (countryId === "others") return "通用";
  for (const artifact of workspace.importedScenarioArtifacts) {
    const country = artifact.scenario?.countries.find((candidate) =>
      candidate.id === countryId || countryRuntimeResourceKey(candidate) === countryId
    );
    if (country) return countryDisplayName(country, countryId);
  }
  return countryId;
}

function choose(armyType: string): void {
  const value = bindingValue(armyType);
  if (value && !props.disabled) {
    selected.value = value;
    confirm();
  }
}

function isSelected(armyType: string): boolean {
  const value = bindingValue(armyType);
  return Boolean(value) && sameRuntimeArmyType(selected.value, value, workspace.armyDefinitions?.runtimeProfile);
}

function confirm(): void {
  if (props.disabled) return;
  emit("confirm", selected.value);
}
</script>

<template>
  <Teleport to="body">
    <div class="card-dialog-backdrop card-army-picker-backdrop" @click.self="emit('close')">
      <section ref="dialogRef" class="card-army-picker glass-modal" role="dialog" aria-modal="true" aria-labelledby="card-army-picker-title" tabindex="-1" @keydown="trapFocus" @keydown.esc="emit('close')">
        <header class="card-dialog-header">
          <div>
            <p class="eyebrow">关联兵种</p>
            <h2 id="card-army-picker-title">选择卡片对应的兵模</h2>
          </div>
          <button class="icon-button" type="button" aria-label="关闭" @click="emit('close')"><X :size="19" aria-hidden="true" /></button>
        </header>

        <label class="card-army-picker-search">
          <Search :size="17" aria-hidden="true" />
          <span class="visually-hidden">搜索兵种</span>
          <input ref="searchRef" v-model="query" type="search" placeholder="搜索兵种或国家" />
        </label>

        <div class="card-army-picker-grid" role="listbox" aria-label="兵种缩略图">
          <button class="card-army-picker-item card-army-picker-empty" :class="{ 'is-selected': selected === '' }" type="button" role="option" :aria-selected="selected === ''" :disabled="disabled" @click="selected = ''; confirm()">
            <span class="card-army-picker-unlink"><Link2 :size="24" aria-hidden="true" /></span>
            <span><strong>按卡片编号自动关联</strong><small>未单独指定时使用卡片自身编号</small></span>
            <Check v-if="selected === ''" :size="18" aria-hidden="true" />
          </button>
          <button v-for="row in visibleRows" :key="`${row.identity.countryId}:${row.identity.armyType}`" class="card-army-picker-item" :class="{ 'is-selected': isSelected(row.definition.armyType), 'is-unavailable': !bindingValue(row.definition.armyType) }" type="button" role="option" :aria-selected="isSelected(row.definition.armyType)" :aria-disabled="!bindingValue(row.definition.armyType)" :disabled="!bindingValue(row.definition.armyType)" @click="choose(row.definition.armyType)">
            <ArmyDefinitionThumbnail :country-id="row.identity.countryId" :definition="row.definition" />
            <span><strong>{{ displayArmyName(row.definition) }}</strong><small>{{ row.definition.armyType }} · {{ countryLabel(row.identity.countryId) }}</small></span>
            <Check v-if="isSelected(row.definition.armyType)" :size="18" aria-hidden="true" />
          </button>
        </div>

        <footer class="card-dialog-footer">
          <button class="button button--quiet" type="button" @click="emit('close')">取消</button>
        </footer>
      </section>
    </div>
  </Teleport>
</template>
