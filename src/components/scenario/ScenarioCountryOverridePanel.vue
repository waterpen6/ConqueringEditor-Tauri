<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from "vue";
import { ChevronDown, RotateCcw, SlidersHorizontal } from "@lucide/vue";
import {
  countryFieldRegistry,
  type CountryFieldContribution,
  type CountryFieldGroup
} from "../../country-fields";
import {
  COUNTRY_FIELD_GROUPS,
  countryDisplayName,
  countryFingerprint,
  validateCountryValues
} from "../../features/countries/model";
import {
  changedCountryFields,
  COUNTRY_APPEARANCE_FIELDS,
  sameCountryAppearance,
  countryOverrideFields,
  countryProfile,
  resolveCountryProfileProject,
  withScenarioCountryOverride
} from "../../features/country-profiles/model";
import { useWorkspaceLeaveGuard } from "../../composables/use-workspace-leave-guard";
import { useLocaleStore } from "../../stores/locale";
import { useWorkspaceStore } from "../../stores/workspace";
import { syncCountryAppearance } from "../../services/country-appearance";
import type {
  CanonicalScenario,
  CanonicalScenarioCountry,
  ImportPreview
} from "../../types/contracts";
import CountryFieldControl from "../countries/CountryFieldControl.vue";
import CountryFlagThumbnail from "../common/CountryFlagThumbnail.vue";
import CountryAppearanceControl from "../countries/CountryAppearanceControl.vue";
import CommanderPickerGrid from "../countries/CommanderPickerGrid.vue";
import GeneralPortraitThumbnail from "../common/GeneralPortraitThumbnail.vue";
import { entryValue } from "../../features/string-tables/model";
import ScenarioDiplomacyQuickPanel from "./ScenarioDiplomacyQuickPanel.vue";
import ScenarioCountryResources from '../gameplay/ScenarioCountryResources.vue';
import { isFactionAlliance } from '../../features/countries/alliance';

const props = defineProps<{
  countryId: string;
  disabled: boolean;
  hostModuleId: string;
  scenarioImportId?: string;
}>();

const workspace = useWorkspaceStore();
const locale = useLocaleStore();
const draft = ref<CanonicalScenarioCountry | null>(null);
const baseline = ref("");
const saved = ref(false);
const autosaving = ref(false);
const autosavePending = ref(false);
const compositionActive = ref(false);
const lastFailedFingerprint = ref("");
const commanderPickerOpen = ref(false);
let autosaveTimer: ReturnType<typeof setTimeout> | null = null;
let saveSequence = 0;
let pendingSaves = 0;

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
const campaignReadinessIssue = computed(() => {
  const current = scenario.value;
  if (!current || current.mode !== 'battle') return '';
  const players = current.countries.map(item => item.id === props.countryId && draft.value ? draft.value : item)
    .filter(item => item.ai === '0' && isFactionAlliance(item.alliance));
  if (!players.length) return '该战役还没有玩家国家。请将至少一个非中立国家的「控制方」设为「玩家控制」，否则无法进入游戏。';
  const playerIds = new Set(players.map(item => item.id));
  if (!Object.values(current.areas).some(area => playerIds.has(area.countryId))) {
    return '该战役的玩家国家还没有所属地块。请在地图上设置地块归属后再构建。';
  }
  return '';
});
const fields = computed(() => {
  void countryFieldRegistry.revision.value;
  return countryFieldRegistry.list();
});
const visualFieldIds = new Set(["commander", "alliance", "red", "green", "blue", "alpha"]);
const fieldsByGroup = computed(() => {
  const result = {} as Record<CountryFieldGroup, readonly CountryFieldContribution[]>;
  for (const group of COUNTRY_FIELD_GROUPS) {
    result[group] = fields.value.filter(
      (field) => field.group === group && !visualFieldIds.has(field.id)
    );
  }
  return result;
});
const profileProject = computed(() => resolveCountryProfileProject(
  workspace.countryProfiles,
  workspace.importedScenarioArtifacts.filter(
    (entry): entry is ImportPreview & { scenario: CanonicalScenario } => Boolean(entry.scenario)
  )
));
const profileDisplayName = computed(() => {
  const profile = countryProfile(profileProject.value, props.countryId);
  return profile?.displayName ?? "";
});
const overrideFields = computed(() => {
  const currentScenario = scenario.value;
  if (!currentScenario) return [];
  return countryOverrideFields(profileProject.value, currentScenario.fileName, props.countryId);
});
const dirty = computed(() =>
  draft.value !== null && countryFingerprint(draft.value) !== baseline.value
);
useWorkspaceLeaveGuard({
  id: `${props.hostModuleId}.scenario-country-override`,
  moduleId: props.hostModuleId,
  label: "Scenario country override",
  labelKey: "countries.workspace.unsaved.title",
  description: "当前剧本国家专属属性尚未保存。",
  descriptionKey: "countries.workspace.unsaved.description",
  isBlocking: () => dirty.value,
  isSaving: () => autosaving.value,
  save: saveCountryOverride,
  saveWhileEditing: true,
  canSave: () => !props.disabled && !externalSaveBusy.value
    && !compositionActive.value && Object.keys(validationErrors.value).length === 0,
  discard: resetDraft
});
const externalSaveBusy = computed(() =>
  workspace.busyAction === "put-scenario-country"
  || workspace.busyAction === "replace-country-profiles"
);
const saveBusy = computed(() => autosaving.value || externalSaveBusy.value);
const controlsDisabled = computed(() =>
  (props.disabled || externalSaveBusy.value) && !autosaving.value
);
const validationErrors = computed(() => {
  const errors: Record<string, string> = {};
  for (const issue of validateCountryValues(draft.value, fields.value)) {
    const field = issue.contribution;
    const label = field.labelKey ? locale.t(field.labelKey, {}, field.label) : field.label;
    if (issue.code === "range") {
      errors[field.id] = locale.t("countries.workspace.validation.range", {
        label,
        min: field.min ?? "-∞",
        max: field.max ?? "∞"
      });
    } else if (issue.code === "bytes") {
      errors[field.id] = locale.t("countries.workspace.validation.bytes", {
        label,
        max: field.maxBytes ?? 0
      });
    } else {
      errors[field.id] = locale.t(`countries.workspace.validation.${issue.code}`, { label });
    }
  }
  return errors;
});
const commanderOptions = computed(() => (workspace.commanderDefinitions?.commanders ?? []).map(
  (commander) => ({
    name: commander.name,
    label: entryValue(workspace.stringTables, "cn", "desktop", commander.name) || commander.name,
    detail: "指挥官"
  })
));
const autosaveStatus = computed(() => {
  if (Object.keys(validationErrors.value).length > 0) return "请先修正标出的内容";
  if (lastFailedFingerprint.value) return "自动保存失败，修改后将重试";
  return "";
});

watch(
  () => [props.countryId, country.value, scenario.value?.fileName] as const,
  ([, current], previous) => {
    if (!current) {
      clearAutosaveTimer();
      draft.value = null;
      baseline.value = "";
      saved.value = false;
      lastFailedFingerprint.value = "";
      return;
    }
    const countryChanged = previous !== undefined && previous[0] !== props.countryId;
    if (dirty.value && !countryChanged) return;
    clearAutosaveTimer();
    draft.value = { ...current };
    baseline.value = countryFingerprint(current);
    saved.value = false;
    lastFailedFingerprint.value = "";
  },
  { immediate: true }
);

watch(
  [
    () => draft.value ? countryFingerprint(draft.value) : "",
    () => Object.keys(validationErrors.value).length,
    () => props.disabled,
    externalSaveBusy
  ],
  scheduleAutosave,
  { flush: "post" }
);

onBeforeUnmount(clearAutosaveTimer);

function updateField(contribution: CountryFieldContribution, value: string): void {
  const current = draft.value;
  if (!current || contribution.readOnly) return;
  const normalized = contribution.normalize?.(value, current) ?? value;
  draft.value = { ...current, [contribution.field]: normalized,
    ...(contribution.field === "ai" ? { controlMode: "fixed" } : {}) };
  saved.value = false;
}

function updateColor(value: string): void {
  const match = /^#([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i.exec(value);
  if (!match || !draft.value) return;
  draft.value = {
    ...draft.value,
    red: String(Number.parseInt(match[1]!, 16)),
    green: String(Number.parseInt(match[2]!, 16)),
    blue: String(Number.parseInt(match[3]!, 16))
  };
  saved.value = false;
}

function updateAlpha(value: string): void {
  if (!draft.value) return;
  draft.value = { ...draft.value, alpha: value };
  saved.value = false;
}

function updateAlliance(value: string): void {
  const contribution = fields.value.find((field) => field.id === "alliance");
  if (contribution) updateField(contribution, value);
}

function selectCommander(value: string): void {
  const contribution = fields.value.find((field) => field.id === "commander");
  if (contribution) updateField(contribution, value);
  commanderPickerOpen.value = false;
}

function commanderDisplayName(name: string): string {
  if (!name) return "未指定";
  return entryValue(workspace.stringTables, "cn", "desktop", name) || name;
}

function resetDraft(): void {
  if (!country.value) return;
  clearAutosaveTimer();
  draft.value = { ...country.value };
  baseline.value = countryFingerprint(country.value);
  saved.value = false;
  lastFailedFingerprint.value = "";
}

function clearAutosaveTimer(): void {
  if (autosaveTimer === null) return;
  clearTimeout(autosaveTimer);
  autosaveTimer = null;
  autosavePending.value = false;
}

function scheduleAutosave(): void {
  clearAutosaveTimer();
  const fingerprint = draft.value ? countryFingerprint(draft.value) : "";
  if (lastFailedFingerprint.value && fingerprint !== lastFailedFingerprint.value) {
    lastFailedFingerprint.value = "";
  }
  if (
    !dirty.value
    || fingerprint === lastFailedFingerprint.value
    || Object.keys(validationErrors.value).length > 0
    || props.disabled
    || compositionActive.value
    || externalSaveBusy.value
  ) return;
  void saveCountryOverride();
}

function onCompositionStart(): void {
  compositionActive.value = true;
  clearAutosaveTimer();
}

function onCompositionEnd(): void {
  compositionActive.value = false;
  scheduleAutosave();
}

async function saveCountryOverride(): Promise<boolean> {
  const current = draft.value ? { ...draft.value } : null;
  const currentArtifact = artifact.value;
  if (
    !current
    || !country.value
    || current.id !== country.value.id
    || !currentArtifact?.scenario
    || !dirty.value
    || Object.keys(validationErrors.value).length > 0
    || props.disabled
    || externalSaveBusy.value
  ) return !dirty.value;

  clearAutosaveTimer();
  autosaving.value = true;
  pendingSaves += 1;
  const sequence = ++saveSequence;
  const epoch = workspace.displayHistoryEpoch;
  const previousBaseline = baseline.value;
  
  if (previousBaseline && current.alliance !== country.value.alliance
    && current.alliance === (JSON.parse(previousBaseline) as CanonicalScenarioCountry).alliance) {
    current.alliance = country.value.alliance;
    draft.value = { ...current };
  }
  const snapshotFingerprint = countryFingerprint(current);
  const originalCountry = { ...country.value };
  const projectBeforeWrite = profileProject.value;
  const profileBeforeWrite = countryProfile(projectBeforeWrite, current.id);
  const changedFieldsBeforeWrite = profileBeforeWrite
    ? changedCountryFields(profileBeforeWrite.country, current).filter(field => !COUNTRY_APPEARANCE_FIELDS.some(color => color === field)) : [];
  baseline.value = snapshotFingerprint;
  let completed = false;
  try {
    const written = workspace.putScenarioCountry(current.id, current, currentArtifact.importId);
    if (!await written) return false;
    if (epoch !== workspace.displayHistoryEpoch) { completed = true; return true; }
    if (sequence !== saveSequence) { completed = true; return true; }
    if (!sameCountryAppearance(current, originalCountry) && workspace.countryProfilesEditSupported) {
      if (!await syncCountryAppearance(workspace, current.id, current)) {
        lastFailedFingerprint.value = snapshotFingerprint;
        return false;
      }
    }
    if (profileBeforeWrite && workspace.countryProfilesEditSupported
      && (changedFieldsBeforeWrite.length > 0
        || countryOverrideFields(projectBeforeWrite, currentArtifact.scenario.fileName, current.id).length > 0)) {
      const synced = await workspace.replaceCountryProfiles(withScenarioCountryOverride(
        profileProject.value,
        currentArtifact.scenario.fileName,
        current.id,
        changedFieldsBeforeWrite
      ));
      if (!synced) {
        lastFailedFingerprint.value = snapshotFingerprint;
        return false;
      }
    }

    completed = true;
    if (sequence === saveSequence && epoch === workspace.displayHistoryEpoch && props.countryId === current.id
      && artifact.value?.importId === currentArtifact.importId) {
      lastFailedFingerprint.value = "";
      saved.value = true;
    }
    return true;
  } finally {
    pendingSaves -= 1;
    autosaving.value = pendingSaves > 0;
    if (!completed && sequence === saveSequence && epoch === workspace.displayHistoryEpoch && props.countryId === current.id
      && artifact.value?.importId === currentArtifact.importId) {
      baseline.value = previousBaseline;
      draft.value = current;
      lastFailedFingerprint.value = snapshotFingerprint;
    }
  }
}

function submit(): boolean {
  if (!dirty.value) return true;
  void saveCountryOverride();
  return !dirty.value;
}
defineExpose({ submit });

function groupLabel(group: CountryFieldGroup): string {
  return locale.t(`countries.workspace.group.${group}`, {}, group);
}
</script>

<template>
  <section v-if="country && draft" class="scenario-country-override" aria-label="剧本国家专属属性">
    <header class="scenario-country-override-header">
      <CountryFlagThumbnail :country-id="country.id" :resource-name="country.name" :alt="`${countryDisplayName(country, country.id, profileDisplayName)} 旗帜`" />
      <div>
        <strong>{{ countryDisplayName(country, country.id, profileDisplayName) }}</strong>
        <small>
          {{ overrideFields.length > 0 ? `已覆盖 ${overrideFields.length} 项通用资料` : "当前使用通用国家资料" }}
        </small>
      </div>
      <SlidersHorizontal :size="16" aria-hidden="true" />
    </header>

    <p v-if="campaignReadinessIssue" class="scenario-country-readiness" role="status">{{ campaignReadinessIssue }}</p>

    <form
      class="scenario-country-override-form"
      @submit.prevent
      @compositionstart.capture="onCompositionStart"
      @compositionend.capture="onCompositionEnd"
    >
      <fieldset v-for="group in COUNTRY_FIELD_GROUPS" :key="group" class="scenario-country-override-group">
        <legend>{{ groupLabel(group) }}</legend>
        <div class="country-field-grid">
          <label v-if="group === 'command'" class="country-visual-field">
            <span>指挥官</span>
            <button class="visual-select" type="button" :disabled="controlsDisabled" @click="commanderPickerOpen = true">
              <GeneralPortraitThumbnail v-if="draft.commander" :name="draft.commander" />
              <span v-else aria-hidden="true">无</span>
              <strong>{{ commanderDisplayName(draft.commander) }}</strong>
              <ChevronDown :size="17" aria-hidden="true" />
            </button>
          </label>
          <CountryAppearanceControl
            v-if="group === 'appearance'"
            :country="draft"
            :disabled="controlsDisabled"
            @color="updateColor"
            @alpha="updateAlpha"
          />
          <ScenarioDiplomacyQuickPanel
            v-if="group === 'diplomacy'"
            :country-id="country.id"
            :alliance="draft.alliance"
            :scenario-import-id="artifact?.importId"
            :disabled="controlsDisabled"
            @alliance="updateAlliance"
          />
          <CountryFieldControl
            v-for="field in fieldsByGroup[group]"
            :key="field.id"
            :contribution="field"
            :model-value="draft[field.field]"
            :control-mode="draft.controlMode"
            :disabled="controlsDisabled"
            :error="validationErrors[field.id]"
            @update="updateField(field, $event)"
          />
          <ScenarioCountryResources v-if="group==='economy'&&scenario" :scenario="scenario" :country-id="country.id" :module-id="hostModuleId" :disabled="controlsDisabled"/>
        </div>
      </fieldset>
      <footer class="scenario-country-override-footer">
        <span v-if="autosaveStatus" role="alert">{{ autosaveStatus }}</span>
        <button
          class="button button--quiet"
          type="button"
          :disabled="!dirty || saveBusy"
          @click="resetDraft"
        >
          <RotateCcw :size="15" aria-hidden="true" />重置
        </button>
      </footer>
    </form>
    <CommanderPickerGrid
      v-if="commanderPickerOpen"
      :model-value="draft.commander"
      :options="commanderOptions"
      :disabled="disabled || saveBusy"
      @close="commanderPickerOpen = false"
      @confirm="selectCommander"
    />
  </section>
</template>

<style scoped>
.scenario-country-override {
  min-width: 0;
  display: grid;
  gap: 10px;
  padding: 12px 14px;
  background: transparent;
}

.scenario-country-override-header {
  min-width: 0;
  display: grid;
  grid-template-columns: 48px minmax(0, 1fr) auto;
  align-items: center;
  gap: 9px;
  padding-right: 52px;
}

.scenario-country-readiness {
  margin: 10px 0;
  padding: 10px 12px;
  border: 1px solid color-mix(in srgb, var(--warning) 45%, var(--border-subtle));
  border-radius: var(--radius-control);
  color: var(--text-secondary);
  background: var(--surface-inset);
  font-size: 12px;
  line-height: 1.6;
  overflow-wrap: anywhere;
}
.scenario-country-override-header .managed-image-thumbnail {
  width: 48px;
  height: 34px;
  border-radius: 5px;
}

.scenario-country-override-header > div {
  min-width: 0;
  display: grid;
  gap: 2px;
}

.scenario-country-override-header strong,
.scenario-country-override-header small {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.scenario-country-override-header small {
  color: var(--text-muted);
  font-size: 0.66rem;
}

.scenario-country-override-form {
  display: grid;
  gap: 9px;
}

.scenario-country-override-group {
  min-width: 0;
  margin: 0;
  padding: 8px 9px 9px;
  border: 1px solid var(--border-subtle);
  border-radius: 7px;
}

.scenario-country-override-group legend {
  padding: 0 4px;
  color: var(--text-secondary);
  font-size: 0.68rem;
  font-weight: 700;
}

.scenario-country-override-footer {
  min-width: 0;
  display: grid;
  align-items: center;
  justify-items: center;
  gap: 6px;
  padding-top: 2px;
  color: var(--text-muted);
  font-size: 0.68rem;
}

.scenario-country-override-footer .button {
  min-height: 36px;
  min-width: 104px;
  padding-inline: 12px;
}
</style>
