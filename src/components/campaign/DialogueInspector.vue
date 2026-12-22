<script setup lang="ts">
import { ArrowDown, ArrowUp, Trash2 } from "@lucide/vue";
import { computed } from "vue";
import type { DialogueCommanderCatalog } from "../../features/scenario-dialogues/commander-catalog";
import type { BattleDialogueLocalizationResolution } from "../../features/scenario-dialogues/localization-catalog";
import {
  MAX_INLINE_DIALOGUE_BYTES,
  dialogueByteLength,
  type BattleDialogueDraft,
  type BattleDialogueDraftIssue
} from "../../features/scenario-dialogues/model";
import { useLocaleStore } from "../../stores/locale";
import type {
  CanonicalBattleDialogue,
  StringTableValuePatch
} from "../../types/contracts";
import DialogueCommanderField from "./DialogueCommanderField.vue";
import DialogueLocalizationEditor from "./DialogueLocalizationEditor.vue";

const props = defineProps<{
  draft: BattleDialogueDraft;
  position: number;
  count: number;
  issues: readonly BattleDialogueDraftIssue[];
  commanderCatalog: DialogueCommanderCatalog;
  localization: BattleDialogueLocalizationResolution;
  sourceLocalization?: BattleDialogueLocalizationResolution | null;
  identityInputVersion: number;
  revision?: number;
  disabled: boolean;
  editingSupported: boolean;
  canAddCommander: boolean;
  forceInlineText: boolean;
  localizationEditable: boolean;
  localizationBusy: boolean;
  localizationError?: string;
  hostModuleId?: string;
  persistLocalizations: (patches: readonly StringTableValuePatch[]) => Promise<void>;
}>();
const emit = defineEmits<{
  update: [patch: Partial<CanonicalBattleDialogue>];
  move: [offset: -1 | 1];
  remove: [];
  addCommander: [];
  applyLocalizations: [patches: readonly StringTableValuePatch[]];
  localizationDraftChange: [patches: readonly StringTableValuePatch[]];
}>();
const locale = useLocaleStore();
const locked = computed(() => props.disabled || !props.editingSupported);

function issueFor(
  field: "commander" | "text" | "index" | "atRound"
): BattleDialogueDraftIssue | undefined {
  return props.issues.find(
    (candidate) => candidate.path === `dialogues[${props.position}].${field}`
  );
}

function issueText(value: BattleDialogueDraftIssue | undefined): string {
  return value
    ? locale.t(value.messageKey, value.messageParams ?? {}, value.messageKey)
    : "";
}
</script>

<template>
  <section class="dialogue-editor" aria-labelledby="dialogue-inspector-title">
    <header class="dialogue-editor-header">
      <div>
        <p class="eyebrow">{{ locale.t("campaign.dialogues.editor.eyebrow", {
          position: position + 1
        }) }}</p>
        <h3 id="dialogue-inspector-title">{{ locale.t("campaign.dialogues.editor.title") }}</h3>
      </div>
      <div class="dialogue-order-actions">
        <button
          class="icon-button"
          type="button"
          :aria-label="locale.t('campaign.dialogues.action.move-up')"
          :title="locale.t('campaign.dialogues.action.move-up')"
          :disabled="disabled || position <= 0"
          @click="emit('move', -1)"
        >
          <ArrowUp :size="18" aria-hidden="true" />
        </button>
        <button
          class="icon-button"
          type="button"
          :aria-label="locale.t('campaign.dialogues.action.move-down')"
          :title="locale.t('campaign.dialogues.action.move-down')"
          :disabled="disabled || position < 0 || position >= count - 1"
          @click="emit('move', 1)"
        >
          <ArrowDown :size="18" aria-hidden="true" />
        </button>
        <button
          class="button button--danger"
          type="button"
          :disabled="locked"
          @click="emit('remove')"
        >
          <Trash2 :size="17" aria-hidden="true" />
          {{ locale.t("campaign.dialogues.action.remove") }}
        </button>
      </div>
    </header>

    <div class="dialogue-fields">
      <DialogueCommanderField
        :key="`commander-${identityInputVersion}`"
        :model-value="draft.commander"
        :catalog="commanderCatalog"
        :revision="revision"
        :disabled="locked"
        :can-add="canAddCommander"
        :invalid="Boolean(issueFor('commander'))"
        :error-text="issueText(issueFor('commander'))"
        @update:model-value="emit('update', { commander: $event })"
        @add="emit('addCommander')"
      />

      <label class="dialogue-field" :class="{ 'has-error': issueFor('index') }">
        <span>{{ forceInlineText ? '对话编号' : locale.t("campaign.dialogues.field.index") }}</span>
        <input
          :key="`index-${identityInputVersion}`"
          :value="draft.index"
          type="number"
          min="1"
          max="1000000"
          step="1"
          :disabled="locked"
          :aria-invalid="Boolean(issueFor('index'))"
          :aria-describedby="issueFor('index') ? 'dialogue-index-error' : undefined"
          @input="emit('update', { index: ($event.target as HTMLInputElement).valueAsNumber })"
        />
        <small v-if="issueFor('index')" id="dialogue-index-error" class="dialogue-field-error">
          {{ issueText(issueFor("index")) }}
        </small>
      </label>

      <label class="dialogue-field" :class="{ 'has-error': issueFor('atRound') }">
        <span>{{ locale.t("campaign.dialogues.field.at-round") }}</span>
        <input
          :value="draft.atRound"
          type="number"
          min="1"
          max="1000000"
          step="1"
          :disabled="locked"
          :aria-invalid="Boolean(issueFor('atRound'))"
          :aria-describedby="issueFor('atRound') ? 'dialogue-round-error' : undefined"
          @input="emit('update', { atRound: ($event.target as HTMLInputElement).valueAsNumber })"
        />
        <small v-if="issueFor('atRound')" id="dialogue-round-error" class="dialogue-field-error">
          {{ issueText(issueFor("atRound")) }}
        </small>
      </label>

      <fieldset class="dialogue-field dialogue-segmented">
        <legend>{{ locale.t("campaign.dialogues.field.side") }}</legend>
        <div>
          <button
            type="button"
            :class="{ 'is-active': draft.left }"
            :aria-pressed="draft.left"
            :disabled="locked"
            @click="emit('update', { left: true })"
          >
            {{ locale.t("campaign.dialogues.row.left") }}
          </button>
          <button
            type="button"
            :class="{ 'is-active': !draft.left }"
            :aria-pressed="!draft.left"
            :disabled="locked"
            @click="emit('update', { left: false })"
          >
            {{ locale.t("campaign.dialogues.row.right") }}
          </button>
        </div>
      </fieldset>

      <fieldset v-if="!forceInlineText" class="dialogue-field dialogue-segmented">
        <legend>{{ locale.t("campaign.dialogues.field.source") }}</legend>
        <div>
          <button
            type="button"
            :class="{ 'is-active': draft.text === null }"
            :aria-pressed="draft.text === null"
            :disabled="locked"
            @click="emit('update', { text: null })"
          >
            {{ locale.t("campaign.dialogues.source.fallback") }}
          </button>
          <button
            type="button"
            :class="{ 'is-active': draft.text !== null }"
            :aria-pressed="draft.text !== null"
            :disabled="locked"
            @click="emit('update', { text: draft.text ?? '' })"
          >
            {{ locale.t("campaign.dialogues.source.inline") }}
          </button>
        </div>
      </fieldset>

      <label
        v-if="draft.text !== null || forceInlineText"
        class="dialogue-field dialogue-content-field is-wide"
        :class="{ 'has-error': issueFor('text') }"
      >
        <span>
          对话内容
          <small>{{ locale.t("campaign.dialogues.field.text-bytes", {
            used: dialogueByteLength(draft.text ?? ''),
            maximum: MAX_INLINE_DIALOGUE_BYTES
          }) }}</small>
        </span>
        <textarea
          :value="draft.text ?? ''"
          rows="5"
          :placeholder="locale.t('campaign.dialogues.field.text-placeholder')"
          :disabled="locked"
          :aria-invalid="Boolean(issueFor('text'))"
          :aria-describedby="issueFor('text') ? 'dialogue-text-error' : undefined"
          @input="emit('update', { text: ($event.target as HTMLTextAreaElement).value })"
        />
        <small v-if="issueFor('text')" id="dialogue-text-error" class="dialogue-field-error">
          {{ issueText(issueFor("text")) }}
        </small>
      </label>

      <template v-else>
        <DialogueLocalizationEditor
          :resolution="localization"
          :source-resolution="sourceLocalization"
          :disabled="disabled"
          :editable="localizationEditable"
          :busy="localizationBusy"
          :error="localizationError"
          :host-module-id="hostModuleId"
          @apply="emit('applyLocalizations', $event)"
          :persist="persistLocalizations"
          @draft-change="emit('localizationDraftChange', $event)"
        />
        <small
          v-if="issueFor('text')"
          class="dialogue-field-error dialogue-localization-validation is-wide"
        >
          {{ issueText(issueFor("text")) }}
        </small>
      </template>
    </div>
  </section>
</template>
