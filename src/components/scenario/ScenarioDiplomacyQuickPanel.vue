<script setup lang="ts">
import { Check, ChevronDown, Handshake, Minus, Swords } from "@lucide/vue";
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import {
  createDiplomacyDraft,
  normalizeDiplomacyAlliance,
  effectiveRelationState as relationState,
  serializeDiplomacyDraft,
  withDiplomacyRelation,
  type DiplomacyCellState
} from "../../features/scenario-diplomacy/model";
import { SCENARIO_FACTION_CODES, countryDisplayName } from "../../features/countries/model";
import { allianceDisplayLabel, isCustomAlliance, isNumericAlliance } from "../../features/countries/alliance";
import { scenarioArmyBaseHex } from "../../rendering/scenario-visuals";
import { useWorkspaceStore } from "../../stores/workspace";
import type { CanonicalScenarioCountry, DiplomacyRelationState } from "../../types/contracts";

const props = defineProps<{
  countryId: string;
  alliance: string;
  disabled: boolean;
  scenarioImportId?: string;
}>();

const emit = defineEmits<{
  alliance: [value: string];
}>();

const workspace = useWorkspaceStore();
const pickerRoot = ref<HTMLElement | null>(null);
const pickerOpen = ref(false);
const artifact = computed(() => props.scenarioImportId
  ? workspace.importedScenarioArtifacts.find(
      (candidate) => candidate.importId === props.scenarioImportId
    ) ?? null
  : workspace.importedScenarioArtifact
);
const scenario = computed(() => artifact.value?.scenario ?? null);
const country = computed(() => scenario.value?.countries.find(
  (candidate) => candidate.id === props.countryId
) ?? null);
const countryNames = computed<Readonly<Record<string, string>>>(() =>
  Object.fromEntries(
    (workspace.countryProfiles?.profiles ?? []).map((profile) => [
      profile.country.id,
      profile.displayName
    ])
  )
);
const selectedAlliance = computed(() => canonicalAlliance(props.alliance));
const persistedAlliance = computed(() => canonicalAlliance(country.value?.alliance ?? "n"));
const currentAlliance = computed(() =>
  selectedAlliance.value === "n" ? "" : normalizeDiplomacyAlliance(selectedAlliance.value)
);
const alliancePending = computed(() => selectedAlliance.value !== persistedAlliance.value);
const diplomacyDraft = computed(() => createDiplomacyDraft(scenario.value?.diplomacy));
const busy = computed(() => Boolean(workspace.busyAction));
const allianceOptions = computed(() => [...new Set([
  "n", ...SCENARIO_FACTION_CODES,
  ...(scenario.value?.countries.map((country) => country.alliance)
    .filter(code => isCustomAlliance(code) || isNumericAlliance(code))
    .map(canonicalAlliance) ?? [])
])]);
const membersByAlliance = computed(() => {
  const groups = new Map<string, CanonicalScenarioCountry[]>();
  for (const candidate of scenario.value?.countries ?? []) {
    const code = candidate.id === props.countryId
      ? selectedAlliance.value
      : canonicalAlliance(candidate.alliance);
    const members = groups.get(code) ?? [];
    members.push(candidate);
    groups.set(code, members);
  }
  return groups;
});
const allianceGroups = computed(() => [...membersByAlliance.value.entries()]
  .filter(([code, members]) =>
    code !== "n"
    && code !== selectedAlliance.value
    && members.length > 0
  )
  .sort(([left], [right]) => factionOrder(left) - factionOrder(right))
  .map(([code, members]) => ({ code, members }))
);

onMounted(() => document.addEventListener("pointerdown", closePickerFromOutside));
onBeforeUnmount(() => document.removeEventListener("pointerdown", closePickerFromOutside));

function canonicalAlliance(value: string): string {
  if (value === "n") return "n";
  return normalizeDiplomacyAlliance(value) || value.toLocaleLowerCase("en-US");
}

function factionOrder(code: string): number {
  const index = SCENARIO_FACTION_CODES.findIndex((candidate) => candidate === code);
  return index < 0 ? Number.MAX_SAFE_INTEGER : index;
}

function factionLabel(code: string): string {
  if (isCustomAlliance(code) || isNumericAlliance(code)) return allianceDisplayLabel(code);
  if (code === "n") return "中立";
  const index = SCENARIO_FACTION_CODES.findIndex((candidate) => candidate === code);
  return index < 0 ? `阵营 ${code.toUpperCase()}` : `阵营 ${index + 1}`;
}

function factionColor(code: string): string {
  return `#${scenarioArmyBaseHex({ alliance: code }).toString(16).padStart(6, "0")}`;
}

function countryName(entry: CanonicalScenarioCountry): string {
  return countryDisplayName(entry, entry.id, countryNames.value[entry.id] ?? "");
}

function memberNames(code: string): string[] {
  return [...new Set((membersByAlliance.value.get(code) ?? []).map(countryName))];
}

function memberSummary(code: string): string {
  const names = memberNames(code);
  if (!names.length) return "尚无国家";
  const visible = names.slice(0, 3).join("、");
  return names.length > 3 ? `${visible} 等 ${names.length} 个国家` : visible;
}

function relationLabel(state: DiplomacyCellState): string {
  if (state === "war") return "战争";
  if (state === "alliance") return "盟友";
  if (state === "peace") return "和平";
  return "未设定";
}

function selectAlliance(value: string): void {
  pickerOpen.value = false;
  if (props.disabled || busy.value || value === selectedAlliance.value) return;
  emit("alliance", value);
}

function closePickerFromOutside(event: PointerEvent): void {
  if (!pickerOpen.value || pickerRoot.value?.contains(event.target as Node)) return;
  pickerOpen.value = false;
}

async function changeRelation(targetAlliance: string, state: DiplomacyRelationState): Promise<void> {
  const sourceAlliance = currentAlliance.value;
  if (
    !sourceAlliance
    || sourceAlliance === targetAlliance
    || alliancePending.value
    || busy.value
    || props.disabled
  ) return;
  const next = withDiplomacyRelation(
    { ...diplomacyDraft.value, configured: true, enabled: true },
    sourceAlliance,
    targetAlliance,
    state
  );
  await workspace.replaceScenarioDiplomacy(
    serializeDiplomacyDraft(next),
    artifact.value?.importId
  );
}
</script>

<template>
  <section v-if="country" class="scenario-diplomacy-quick" aria-label="阵营与外交关系">
    <div ref="pickerRoot" class="scenario-faction-picker">
      <span class="scenario-faction-picker__label">所属阵营</span>
      <button
        class="scenario-faction-trigger"
        type="button"
        aria-haspopup="listbox"
        :aria-expanded="pickerOpen"
        :disabled="disabled || busy || !workspace.countryAllianceEditSupported"
        @click="pickerOpen = !pickerOpen"
        @keydown.esc.stop="pickerOpen = false"
      >
        <i :style="{ background: factionColor(selectedAlliance) }" aria-hidden="true" />
        <span>
          <strong>{{ factionLabel(selectedAlliance) }}</strong>
          <small>{{ memberSummary(selectedAlliance) }}</small>
        </span>
        <ChevronDown :size="17" aria-hidden="true" />
      </button>
      <div
        v-if="pickerOpen"
        class="scenario-faction-options"
        role="listbox"
        aria-label="选择所属阵营"
      >
        <button
          v-for="option in allianceOptions"
          :key="option"
          type="button"
          role="option"
          :aria-selected="selectedAlliance === option"
          :class="{ 'is-selected': selectedAlliance === option }"
          @click="selectAlliance(option)"
        >
          <i :style="{ background: factionColor(option) }" aria-hidden="true" />
          <span>
            <strong>{{ factionLabel(option) }}</strong>
            <small>{{ memberSummary(option) }}</small>
          </span>
          <Check v-if="selectedAlliance === option" :size="16" aria-hidden="true" />
        </button>
      </div>
    </div>

    <div v-if="currentAlliance" class="scenario-diplomacy-relations">
      <article v-for="group in allianceGroups" :key="group.code">
        <i :style="{ background: factionColor(group.code) }" aria-hidden="true" />
        <span>
          <strong>{{ factionLabel(group.code) }}</strong>
          <small>
            {{ memberSummary(group.code) }} ·
            {{ relationLabel(relationState(diplomacyDraft, currentAlliance, group.code)) }}
          </small>
        </span>
        <div role="group" :aria-label="`调整与${factionLabel(group.code)}的关系`">
          <button
            type="button"
            :class="{ 'is-active': relationState(diplomacyDraft, currentAlliance, group.code) === 'alliance' }"
            :disabled="disabled || busy || alliancePending"
            title="设为盟友"
            aria-label="设为盟友"
            @click="changeRelation(group.code, 'alliance')"
          ><Handshake :size="15" aria-hidden="true" /></button>
          <button
            type="button"
            :class="{ 'is-active': relationState(diplomacyDraft, currentAlliance, group.code) === 'peace' }"
            :disabled="disabled || busy || alliancePending"
            title="设为和平"
            aria-label="设为和平"
            @click="changeRelation(group.code, 'peace')"
          ><Minus :size="15" aria-hidden="true" /></button>
          <button
            type="button"
            :class="{ 'is-active': relationState(diplomacyDraft, currentAlliance, group.code) === 'war' }"
            :disabled="disabled || busy || alliancePending"
            title="设为战争"
            aria-label="设为战争"
            @click="changeRelation(group.code, 'war')"
          ><Swords :size="15" aria-hidden="true" /></button>
        </div>
      </article>
    </div>
    <p v-else>该国家当前为中立状态。</p>
  </section>
</template>

<style scoped>
.scenario-diplomacy-quick {
  position: relative;
  min-width: 0;
  display: grid;
  grid-column: 1 / -1;
  gap: 8px;
}

.scenario-faction-picker {
  position: relative;
  min-width: 0;
  display: grid;
  gap: 5px;
}

.scenario-faction-picker__label {
  color: var(--text-secondary);
  font-size: 0.72rem;
  font-weight: 700;
}

.scenario-faction-trigger,
.scenario-faction-options > button {
  min-width: 0;
  display: grid;
  grid-template-columns: 18px minmax(0, 1fr) auto;
  align-items: center;
  gap: 8px;
  text-align: left;
}

.scenario-faction-trigger {
  min-height: 48px;
  padding: 5px 9px;
  border: 1px solid var(--border-subtle);
  border-radius: 7px;
  color: var(--text-primary);
  background: var(--surface-solid);
}

.scenario-faction-trigger:hover:not(:disabled) {
  border-color: color-mix(in srgb, var(--accent) 42%, var(--border-subtle));
  background: var(--surface-hover);
}

.scenario-faction-trigger > i,
.scenario-faction-options > button > i,
.scenario-diplomacy-relations article > i {
  width: 16px;
  height: 16px;
  border: 1px solid rgb(255 255 255 / 34%);
  border-radius: 4px;
  box-shadow: inset 0 0 0 1px rgb(0 0 0 / 18%);
}

.scenario-faction-trigger > span,
.scenario-faction-options > button > span,
.scenario-diplomacy-relations article > span {
  min-width: 0;
  display: grid;
  gap: 2px;
}

.scenario-faction-trigger strong,
.scenario-faction-trigger small,
.scenario-faction-options strong,
.scenario-faction-options small,
.scenario-diplomacy-relations strong,
.scenario-diplomacy-relations small {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.scenario-faction-trigger strong,
.scenario-faction-options strong,
.scenario-diplomacy-relations strong {
  font-size: 0.73rem;
}

.scenario-faction-trigger small,
.scenario-faction-options small,
.scenario-diplomacy-relations small,
.scenario-diplomacy-quick > p {
  color: var(--text-muted);
  font-size: 0.63rem;
}

.scenario-faction-options {
  position: absolute;
  z-index: 40;
  top: calc(100% + 4px);
  right: 0;
  left: 0;
  max-height: 300px;
  display: grid;
  gap: 2px;
  overflow-y: auto;
  padding: 4px;
  border: 1px solid var(--border-subtle);
  border-radius: 7px;
  background: var(--surface-solid);
  box-shadow: var(--shadow-floating);
}

.scenario-faction-options > button {
  min-height: 44px;
  padding: 5px 7px;
  border: 0;
  border-radius: 5px;
  color: var(--text-primary);
  background: transparent;
}

.scenario-faction-options > button:hover,
.scenario-faction-options > button.is-selected {
  background: var(--surface-hover);
}

.scenario-diplomacy-relations {
  min-width: 0;
  display: grid;
  gap: 4px;
}

.scenario-diplomacy-relations article {
  min-width: 0;
  min-height: 44px;
  display: grid;
  grid-template-columns: 16px minmax(0, 1fr) auto;
  align-items: center;
  gap: 7px;
  padding: 4px 5px 4px 8px;
  border-radius: 6px;
  background: var(--surface-solid);
}

.scenario-diplomacy-relations article > div {
  display: flex;
  gap: 2px;
}

.scenario-diplomacy-relations article > div > button {
  width: 36px;
  height: 36px;
  display: grid;
  place-items: center;
  border: 0;
  border-radius: 5px;
  color: var(--text-muted);
  background: transparent;
}

.scenario-diplomacy-relations article > div > button:hover:not(:disabled),
.scenario-diplomacy-relations article > div > button.is-active {
  color: var(--text-primary);
  background: var(--surface-inset);
}

.scenario-diplomacy-relations article > div > button.is-active {
  box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--accent) 58%, var(--border-strong));
  color: var(--accent-strong);
  background: var(--accent-soft);
}

.scenario-diplomacy-quick > p {
  margin: 0;
  line-height: 1.45;
}
</style>
