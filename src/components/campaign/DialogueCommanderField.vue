<script setup lang="ts">
import {
  CircleUserRound,
  ImageOff,
  ShieldCheck,
  ShieldQuestion,
  UserPlus
} from "@lucide/vue";
import { computed } from "vue";
import {
  dialogueCommanderResolution,
  type DialogueCommanderCatalog
} from "../../features/scenario-dialogues/commander-catalog";
import {
  MAX_DIALOGUE_COMMANDER_BYTES,
  dialogueByteLength
} from "../../features/scenario-dialogues/model";
import { useLocaleStore } from "../../stores/locale";
import GeneralPortraitThumbnail from "../common/GeneralPortraitThumbnail.vue";
import VisualResourceSelect from "../ui/VisualResourceSelect.vue";

const props = defineProps<{
  modelValue: string;
  catalog: DialogueCommanderCatalog;
  revision?: number;
  disabled: boolean;
  canAdd: boolean;
  invalid: boolean;
  errorText?: string;
}>();
const emit = defineEmits<{
  "update:modelValue": [value: string];
  add: [];
}>();
const locale = useLocaleStore();

const selectedOption = computed(() => props.catalog.options.find(
  (option) => option.name === props.modelValue
) ?? null);
const commanderOptions = computed(() => {
  const options = props.catalog.options.map((option) => ({
    value: option.name,
    label: option.name,
    description: option.resolvedFileName ?? option.logicalFileName
  }));
  if (!props.modelValue || selectedOption.value) return options;
  return [{
    value: props.modelValue,
    label: props.modelValue,
    description: locale.t("campaign.dialogues.commander.status.unresolved")
  }, ...options];
});
const resolution = computed(() => dialogueCommanderResolution(props.catalog, props.modelValue));
const descriptionIds = computed(() => [
  "dialogue-commander-status",
  ...(props.invalid ? ["dialogue-commander-error"] : [])
].join(" "));
const statusKey = computed(() =>
  `campaign.dialogues.commander.status.${resolution.value}`
);
const statusIcon = computed(() => {
  switch (resolution.value) {
    case "resolved": return ShieldCheck;
    case "missing-asset": return ImageOff;
    case "unresolved": return ShieldQuestion;
    default: return CircleUserRound;
  }
});
const statusParams = computed(() => ({
  fileName: selectedOption.value?.resolvedFileName
    ?? selectedOption.value?.logicalFileName
    ?? props.modelValue,
  count: props.catalog.options.length
}));

function hasManagedPortrait(name: string): boolean {
  return props.catalog.options.some((option) => option.name === name);
}
</script>

<template>
  <div
    class="dialogue-field dialogue-commander-field is-wide"
    :class="{ 'has-error': invalid }"
  >
    <div class="dialogue-commander-input">
      <span>
        {{ locale.t("campaign.dialogues.field.commander") }}
        <small>{{ locale.t("campaign.dialogues.field.commander-bytes", {
          used: dialogueByteLength(modelValue),
          maximum: MAX_DIALOGUE_COMMANDER_BYTES
        }) }}</small>
      </span>
      <div class="dialogue-commander-control">
        <VisualResourceSelect
          :model-value="modelValue"
          :options="commanderOptions"
          :ariaLabel="locale.t('campaign.dialogues.field.commander')"
          :placeholder="locale.t('campaign.dialogues.commander.placeholder')"
          :disabled="disabled"
          :invalid="invalid"
          :described-by="descriptionIds"
          @update:model-value="emit('update:modelValue', $event)"
        >
          <template #visual="{ option }">
            <GeneralPortraitThumbnail
              v-if="option && hasManagedPortrait(option.value)"
              :name="option.value"
              :alt="locale.t('campaign.dialogues.commander.preview-alt', { name: option.label })"
            />
            <CircleUserRound v-else :size="18" aria-hidden="true" />
          </template>
        </VisualResourceSelect>
        <button
          class="icon-button"
          type="button"
          :disabled="disabled || !canAdd"
          aria-label="新增指挥官"
          title="新增指挥官"
          @click="emit('add')"
        >
          <UserPlus :size="17" aria-hidden="true" />
        </button>
      </div>
      <small
        id="dialogue-commander-status"
        class="dialogue-commander-status"
        :data-resolution="resolution"
      >
        <component :is="statusIcon" :size="14" aria-hidden="true" />
        <span>{{ locale.t(statusKey, statusParams) }}</span>
      </small>
      <small
        v-if="invalid"
        id="dialogue-commander-error"
        class="dialogue-field-error"
      >
        {{ errorText }}
      </small>
    </div>
  </div>
</template>
