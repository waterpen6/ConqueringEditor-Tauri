<script setup lang="ts">
import {
  AlertTriangle,
  Check,
  Medal,
  RotateCcw,
  Shield
} from "@lucide/vue";
import { computed, onBeforeUnmount, ref, shallowRef, watch } from "vue";
import { useWorkspaceLeaveGuard } from "../../composables/use-workspace-leave-guard";
import DiscardChangesDialog from "../ui/DiscardChangesDialog.vue";
import {
  COMMANDER_RANK_FIELDS,
  MEDAL_FIELD_DEFINITIONS,
  MEDAL_IDS,
  cloneMedalRules,
  medalLabelKey,
  medalRulesEqual,
  readMedalField,
  updateCommanderRankField,
  updateMedalField,
  validateMedalRulesDraft,
  type CommanderRankFieldKey,
  type MedalFieldKey,
  type MedalId,
  type MedalLevel,
  type RuleFieldDefinition
} from "../../features/medals/model";
import { useLocaleStore } from "../../stores/locale";
import { useWorkspaceStore } from "../../stores/workspace";
import type {
  CanonicalCommanderRankRule,
  CanonicalMedal,
  CanonicalMedalRules
} from "../../types/contracts";
import CountryVisualSpriteEditor from "../country-visuals/CountryVisualSpriteEditor.vue";

type RulesView = "medals" | "ranks";
const AUTO_SAVE_DELAY_MS = 600;
const MEDAL_VISUAL_DESCRIPTOR = "ui2_hd.xml";
const medalVisualLevels = [0, 1, 2, 3] as const;
const medalVisualPrefixes: Readonly<Record<MedalId, string>> = {
  infantry: "soldiers",
  airForce: "airforce",
  artillery: "cannon",
  armour: "panzer",
  navy: "navy",
  commerce: "honor"
};

const workspace = useWorkspaceStore();
const locale = useLocaleStore();
const activeView = ref<RulesView>("medals");
const draft = shallowRef<CanonicalMedalRules | null>(null);
const invalidNumberFields = ref(new Set<string>());
const resetDialogOpen = ref(false);
const operationStatusKey = ref<string | null>(null);
let autoSaveTimer: ReturnType<typeof setTimeout> | null = null;
let autoSaveRevision = 0;
let autoSaveInFlight = false;
let autoSaveSnapshot: CanonicalMedalRules | null = null;

const project = computed(() => workspace.medalRules);
const medals = computed<readonly CanonicalMedal[]>(() => {
  if (!draft.value) return [];
  return MEDAL_IDS.flatMap((id) => {
    const medal = draft.value?.medals.find((candidate) => candidate.id === id);
    return medal ? [medal] : [];
  });
});
const issues = computed(() => [
  ...(draft.value ? validateMedalRulesDraft(draft.value) : []),
  ...Array.from(invalidNumberFields.value, path => ({
    path, code: "type" as const, messageKey: "medals.validation.integer"
  }))
]);
const localDirty = computed(() =>
  invalidNumberFields.value.size > 0 || !medalRulesEqual(draft.value, project.value?.rules ?? null)
);
useWorkspaceLeaveGuard({
  id: "medals.rules-draft",
  moduleId: "medals",
  label: "Medal and rank rule draft",
  labelKey: "medals.workspace.unsaved.title",
  description: "Rule changes have not been written to the controlled working copy.",
  descriptionKey: "medals.workspace.unsaved.description",
  isBlocking: () => localDirty.value,
  save: async () => { clearScheduledAutoSave(); await autoSaveDraft(autoSaveRevision); },
  discard: discardDraft
});
const busy = computed(() => workspace.busyAction?.includes("medal-rules") ?? false);
const localizedError = computed(() =>
  workspace.medalRulesEditMessage
    ? locale.localizeMessage(workspace.medalRulesEditMessage)
    : ""
);
watch(
  project,
  (value) => {
    clearScheduledAutoSave();
    if (
      autoSaveInFlight
      && draft.value
      && autoSaveSnapshot
      && (invalidNumberFields.value.size > 0 || !medalRulesEqual(draft.value, autoSaveSnapshot))
    ) return;
    invalidNumberFields.value.clear();
    draft.value = value ? cloneMedalRules(value.rules) : null;
  },
  { immediate: true, flush: "sync" }
);

function medalFields(id: MedalId): readonly RuleFieldDefinition<MedalFieldKey>[] {
  return MEDAL_FIELD_DEFINITIONS[id];
}

function medalLevels(medal: CanonicalMedal): readonly MedalLevel[] {
  return medal.levels;
}

function medalSpriteName(medalId: MedalId, level: number): string {
  return `medal_${medalVisualPrefixes[medalId]}_${level}.png`;
}

function medalFieldValue(level: MedalLevel, field: MedalFieldKey): number | boolean {
  return readMedalField(level, field);
}

function rankFieldValue(
  rank: CanonicalCommanderRankRule,
  field: CommanderRankFieldKey
): number {
  return rank[field];
}

function fieldIssue(path: string): boolean {
  return issues.value.some((issue) => issue.path === path);
}

function numberInputValue(path: string, value: number | boolean): number | boolean | "" {
  return invalidNumberFields.value.has(path) ? "" : value;
}

function acceptNumberInput(path: string, value: number): boolean {
  if (Number.isFinite(value)) {
    invalidNumberFields.value.delete(path);
    return true;
  }
  
  invalidNumberFields.value.add(path);
  operationStatusKey.value = null;
  scheduleAutoSave();
  return false;
}

function updateInitialMedals(event: Event): void {
  if (!draft.value) return;
  const value = (event.currentTarget as HTMLInputElement).valueAsNumber;
  if (!acceptNumberInput("initialMedals", value)) return;
  draft.value = { ...draft.value, initialMedals: value };
  operationStatusKey.value = null;
  scheduleAutoSave();
}

function updateMedalLevel(
  medalId: MedalId,
  level: number,
  field: RuleFieldDefinition<MedalFieldKey>,
  event: Event
): void {
  if (!draft.value) return;
  const input = event.currentTarget as HTMLInputElement;
  const value = field.kind === "boolean" ? input.checked : input.valueAsNumber;
  if (typeof value === "number" && !acceptNumberInput(`medals.${medalId}.${level}.${field.key}`, value)) return;
  draft.value = updateMedalField(draft.value, medalId, level, field, value);
  operationStatusKey.value = null;
  scheduleAutoSave();
}

function updateRank(
  level: number,
  field: RuleFieldDefinition<CommanderRankFieldKey>,
  event: Event
): void {
  if (!draft.value) return;
  const value = (event.currentTarget as HTMLInputElement).valueAsNumber;
  if (!acceptNumberInput(`commanderRanks.${level}.${field.key}`, value)) return;
  draft.value = updateCommanderRankField(draft.value, level, field, value);
  operationStatusKey.value = null;
  scheduleAutoSave();
}

function discardDraft(): void {
  if (!project.value) return;
  cancelAutoSave();
  invalidNumberFields.value.clear();
  draft.value = cloneMedalRules(project.value.rules);
  operationStatusKey.value = null;
}

function clearScheduledAutoSave(): void {
  if (autoSaveTimer === null) return;
  clearTimeout(autoSaveTimer);
  autoSaveTimer = null;
}

function cancelAutoSave(): void {
  clearScheduledAutoSave();
  autoSaveRevision += 1;
}

function scheduleAutoSave(): void {
  clearScheduledAutoSave();
  const revision = ++autoSaveRevision;
  if (
    !draft.value
    || !localDirty.value
    || issues.value.length > 0
    || busy.value
    || !workspace.medalRulesEditSupported
  ) return;
  autoSaveTimer = setTimeout(() => {
    autoSaveTimer = null;
    void autoSaveDraft(revision);
  }, AUTO_SAVE_DELAY_MS);
}

async function autoSaveDraft(revision: number): Promise<void> {
  if (
    revision !== autoSaveRevision
    || !draft.value
    || !localDirty.value
    || issues.value.length > 0
    || busy.value
    || !workspace.medalRulesEditSupported
  ) return;
  const snapshot = cloneMedalRules(draft.value);
  operationStatusKey.value = "medals.workspace.status.saving";
  autoSaveInFlight = true;
  autoSaveSnapshot = snapshot;
  let saved = false;
  try {
    saved = await workspace.replaceMedalRules(snapshot);
  } finally {
    autoSaveInFlight = false;
    autoSaveSnapshot = null;
  }
  if (revision !== autoSaveRevision) {
    scheduleAutoSave();
    return;
  }
  operationStatusKey.value = saved
    ? "medals.workspace.status.applied"
    : null;
}

onBeforeUnmount(() => {
  clearScheduledAutoSave();
});

async function restoreDefaults(): Promise<void> {
  resetDialogOpen.value = false;
  if (busy.value) return;
  cancelAutoSave();
  if (await workspace.resetMedalRules()) {
    operationStatusKey.value = "medals.workspace.status.reset";
  }
}
</script>

<template>
  <section
    class="medals-workspace solid-surface"
    :aria-busy="busy"
    :aria-label="locale.t('medals.workspace.title')"
  >
    <div v-if="!project || !draft" class="medals-empty-state">
      <AlertTriangle :size="32" aria-hidden="true" />
      <strong>{{ locale.t("medals.workspace.empty-title") }}</strong>
      <span>{{ locale.t("medals.workspace.empty-description") }}</span>
    </div>

    <template v-else>
      <div class="medals-command-surface">
        <label class="medals-initial-field" for="medals-initial-value">
          <span>{{ locale.t("medals.workspace.initial-medals") }}</span>
          <input
            id="medals-initial-value"
            type="number"
            min="0"
            max="999999"
            step="1"
            inputmode="numeric"
            :value="numberInputValue('initialMedals', draft.initialMedals)"
            :disabled="busy || !workspace.medalRulesEditSupported"
            :aria-invalid="fieldIssue('initialMedals')"
            @input="updateInitialMedals"
          />
        </label>
        <div class="medals-source-summary">
          <span>{{ locale.t("medals.workspace.source") }}</span>
          <code>{{ project.file?.path ?? locale.t("medals.workspace.source-default") }}</code>
        </div>
        <div
          class="medals-view-switch"
          role="tablist"
          :aria-label="locale.t('medals.workspace.views')"
        >
          <button
            type="button"
            role="tab"
            :aria-selected="activeView === 'medals'"
            aria-controls="medals-bonus-panel"
            :class="{ 'is-active': activeView === 'medals' }"
            @click="activeView = 'medals'"
          >
            <Medal :size="17" aria-hidden="true" />
            {{ locale.t("medals.workspace.view.medals") }}
          </button>
          <button
            type="button"
            role="tab"
            :aria-selected="activeView === 'ranks'"
            aria-controls="medals-rank-panel"
            :class="{ 'is-active': activeView === 'ranks' }"
            @click="activeView = 'ranks'"
          >
            <Shield :size="17" aria-hidden="true" />
            {{ locale.t("medals.workspace.view.ranks") }}
          </button>
        </div>
        <div
          v-if="localizedError || issues.length"
          class="medals-workspace-alert"
          role="alert"
        >
          <AlertTriangle :size="17" aria-hidden="true" />
          <span v-if="localizedError">{{ localizedError }}</span>
          <span v-else>
            {{ locale.t("medals.workspace.validation-summary", {
              count: issues.length,
              path: issues[0]?.path ?? "rules"
            }) }}
          </span>
        </div>
        <span class="visually-hidden" aria-live="polite">
          {{ operationStatusKey ? locale.t(operationStatusKey) : "" }}
        </span>
      </div>

      <div class="medals-editor-scroll">
        <section
          v-if="activeView === 'medals'"
          id="medals-bonus-panel"
          class="medals-rule-panel"
          role="tabpanel"
        >
          <section
            v-for="medal in medals"
            :key="medal.id"
            class="medals-rule-group"
            :aria-labelledby="`medal-group-${medal.id}`"
          >
            <header>
              <h2 :id="`medal-group-${medal.id}`">{{ locale.t(medalLabelKey(medal.id)) }}</h2>
              <code>{{ medal.id }}</code>
            </header>
            <div
              class="medals-visual-strip"
              :aria-label="locale.t('medals.workspace.visuals.group', {
                medal: locale.t(medalLabelKey(medal.id))
              })"
            >
              <div
                v-for="level in medalVisualLevels"
                :key="`${medal.id}-visual-${level}`"
                class="medals-visual-item"
              >
                <span>{{ locale.t("medals.workspace.level", { level }) }}</span>
                <CountryVisualSpriteEditor
                  :descriptor-file="MEDAL_VISUAL_DESCRIPTOR"
                  :sprite-name="medalSpriteName(medal.id, level)"
                  :title="`${locale.t(medalLabelKey(medal.id))} · ${locale.t('medals.workspace.level', { level })}`"
                  :action-label="locale.t('medals.workspace.visuals.replace')"
                  :picker-title="locale.t('medals.workspace.visuals.picker', {
                    medal: locale.t(medalLabelKey(medal.id)),
                    level
                  })"
                  :disabled="busy"
                  :show-copy="false"
                  compact
                />
              </div>
            </div>
            <div class="medals-table-scroll">
              <table
                class="medals-rule-table"
                :data-resizable-table="`medals.rules.${medal.id}`"
              >
                <thead>
                  <tr>
                    <th scope="col">{{ locale.t("medals.workspace.level", { level: "" }) }}</th>
                    <th
                      v-for="field in medalFields(medal.id)"
                      :key="field.key"
                      scope="col"
                    >
                      {{ locale.t(field.labelKey) }}
                    </th>
                  </tr>
                </thead>
                <tbody>
                  <tr v-for="level in medalLevels(medal)" :key="level.level">
                    <th scope="row">
                      {{ locale.t("medals.workspace.level", { level: level.level }) }}
                    </th>
                    <td
                      v-for="field in medalFields(medal.id)"
                      :key="field.key"
                      :data-label="locale.t(field.labelKey)"
                    >
                      <label
                        v-if="field.kind === 'boolean'"
                        class="medals-toggle-field"
                        :for="`medal-${medal.id}-${level.level}-${field.key}`"
                      >
                        <input
                          :id="`medal-${medal.id}-${level.level}-${field.key}`"
                          type="checkbox"
                          :checked="Boolean(medalFieldValue(level, field.key))"
                          :disabled="busy || !workspace.medalRulesEditSupported"
                          :aria-label="`${locale.t(medalLabelKey(medal.id))} ${locale.t('medals.workspace.level', { level: level.level })} ${locale.t(field.labelKey)}`"
                          @change="updateMedalLevel(medal.id, level.level, field, $event)"
                        />
                        <span aria-hidden="true"><Check :size="14" /></span>
                        <small>{{ locale.t(Boolean(medalFieldValue(level, field.key))
                          ? "medals.workspace.enabled"
                          : "medals.workspace.disabled") }}</small>
                      </label>
                      <label
                        v-else
                        class="medals-number-field"
                        :for="`medal-${medal.id}-${level.level}-${field.key}`"
                      >
                        <input
                          :id="`medal-${medal.id}-${level.level}-${field.key}`"
                          type="number"
                          :min="field.min"
                          :max="field.max"
                          step="1"
                          inputmode="numeric"
                          :value="numberInputValue(`medals.${medal.id}.${level.level}.${field.key}`, medalFieldValue(level, field.key))"
                          :disabled="busy || !workspace.medalRulesEditSupported"
                          :aria-label="`${locale.t(medalLabelKey(medal.id))} ${locale.t('medals.workspace.level', { level: level.level })} ${locale.t(field.labelKey)}`"
                          :aria-invalid="fieldIssue(`medals.${medal.id}.${level.level}.${field.key}`)"
                          @input="updateMedalLevel(medal.id, level.level, field, $event)"
                        />
                        <small v-if="field.suffixKey">{{ locale.t(field.suffixKey) }}</small>
                      </label>
                    </td>
                  </tr>
                </tbody>
              </table>
            </div>
          </section>
        </section>

        <section
          v-else
          id="medals-rank-panel"
          class="medals-rank-panel"
          role="tabpanel"
        >
          <div class="medals-table-scroll">
            <table class="medals-rank-table" data-resizable-table="medals.commander-ranks">
              <thead>
                <tr>
                  <th scope="col">{{ locale.t("medals.workspace.rank-level", { level: "" }) }}</th>
                  <th v-for="field in COMMANDER_RANK_FIELDS" :key="field.key" scope="col">
                    {{ locale.t(field.labelKey) }}
                  </th>
                </tr>
              </thead>
              <tbody>
                <tr v-for="rank in draft.commanderRanks" :key="rank.level">
                  <th scope="row">
                    {{ locale.t("medals.workspace.rank-level", { level: rank.level }) }}
                  </th>
                  <td
                    v-for="field in COMMANDER_RANK_FIELDS"
                    :key="field.key"
                    :data-label="locale.t(field.labelKey)"
                  >
                    <label
                      class="medals-number-field"
                      :for="`rank-${rank.level}-${field.key}`"
                    >
                      <input
                        :id="`rank-${rank.level}-${field.key}`"
                        type="number"
                        :min="field.min"
                        :max="field.max"
                        step="1"
                        inputmode="numeric"
                        :value="numberInputValue(`commanderRanks.${rank.level}.${field.key}`, rankFieldValue(rank, field.key))"
                        :disabled="busy || !workspace.medalRulesEditSupported"
                        :aria-label="`${locale.t('medals.workspace.rank-level', { level: rank.level })} ${locale.t(field.labelKey)}`"
                        :aria-invalid="fieldIssue(`commanderRanks.${rank.level}.${field.key}`)"
                        @input="updateRank(rank.level, field, $event)"
                      />
                      <small v-if="field.suffixKey">{{ locale.t(field.suffixKey) }}</small>
                    </label>
                  </td>
                </tr>
              </tbody>
            </table>
          </div>
        </section>
      </div>

      <button
        class="button button--danger medals-reset-action"
        type="button"
        :disabled="busy || !workspace.medalRulesEditSupported"
        @click="resetDialogOpen = true"
      >
        <RotateCcw :size="17" aria-hidden="true" />
        {{ locale.t("medals.workspace.action.defaults") }}
      </button>
    </template>

    <DiscardChangesDialog
      v-if="resetDialogOpen"
      :title="locale.t('medals.workspace.reset.title')"
      :description="locale.t('medals.workspace.reset.description')"
      :keep-label="locale.t('medals.workspace.reset.cancel')"
      :discard-label="locale.t('medals.workspace.reset.confirm')"
      @keep="resetDialogOpen = false"
      @discard="restoreDefaults"
    />
  </section>
</template>
