<script setup lang="ts">
import { AlertTriangle, Languages, Undo2 } from "@lucide/vue";
import { computed, ref, watch } from "vue";
import { useWorkspaceLeaveGuard } from "../../composables/use-workspace-leave-guard";
import type {
  BattleDialogueLocalizationResolution,
  BattleDialogueLocalizationValue
} from "../../features/scenario-dialogues/localization-catalog";
import { useLocaleStore } from "../../stores/locale";
import type { StringTableLocale, StringTableValuePatch } from "../../types/contracts";

const props = defineProps<{
  resolution: BattleDialogueLocalizationResolution;
  sourceResolution?: BattleDialogueLocalizationResolution | null;
  disabled: boolean;
  editable: boolean;
  busy: boolean;
  error?: string;
  hostModuleId?: string;
  persist: (patches: readonly StringTableValuePatch[]) => Promise<void>;
}>();

const emit = defineEmits<{
  apply: [patches: readonly StringTableValuePatch[]];
  draftChange: [patches: readonly StringTableValuePatch[]];
}>();

const locale = useLocaleStore();
const draftValue = ref("");
const draftKey = ref<string | null>(null);
const baselineSignature = ref("");
const conflict = ref(false);
const targetLocale = computed<StringTableLocale>(() =>
  locale.locale === "zh-CN" ? "cn" : "en"
);
const targetValues = computed(() => props.resolution.values.filter(
  (value) => value.locale === targetLocale.value
));
const baselineValue = computed(() => preferredValue(targetValues.value));
const availableTargets = computed(() => targetValues.value.filter(
  (value): value is BattleDialogueLocalizationValue & { fileName: string } =>
    typeof value.fileName === "string" && value.fileName.length > 0
));
const localDirty = computed(() =>
  draftKey.value === props.resolution.key
  && draftValue.value !== baselineValue.value
);
const dirtyPatches = computed<readonly StringTableValuePatch[]>(() => {
  const key = props.resolution.key;
  if (!key || !localDirty.value || conflict.value) return [];
  return availableTargets.value.flatMap((target) =>
    target.value === draftValue.value
      ? []
      : [{
          locale: target.locale,
          device: target.device,
          key,
          value: draftValue.value
        }]
  );
});
const locked = computed(() =>
  props.disabled
  || props.busy
  || !props.editable
  || !props.resolution.key
  || availableTargets.value.length === 0
);
const languageLabel = computed(() =>
  targetLocale.value === "cn" ? "简体中文" : "English"
);

useWorkspaceLeaveGuard({
  id: `${props.hostModuleId ?? "campaign"}.dialogue-localizations-draft`,
  moduleId: props.hostModuleId ?? "campaign",
  label: "Dialogue localization draft",
  labelKey: "campaign.dialogues.localization.unsaved.title",
  description: "The current-language dialogue content has not been written to string tables.",
  descriptionKey: "campaign.dialogues.localization.unsaved.description",
  isBlocking: () => localDirty.value,
  savePriority: -10,
  save: async () => {
    if (locked.value || conflict.value || !dirtyPatches.value.length) return false;
    await props.persist(dirtyPatches.value);
  },
  discard: resetDraft
});

watch(
  [() => props.resolution, targetLocale],
  ([resolution]) => {
    const signature = targetSignature(resolution.values, targetLocale.value);
    if (!localDirty.value) {
      resetDraft();
      return;
    }
    if (resolution.key !== draftKey.value || signature !== baselineSignature.value) {
      conflict.value = true;
    }
  },
  { immediate: true }
);

watch(
  dirtyPatches,
  (patches) => emit("draftChange", patches.map((patch) => ({ ...patch }))),
  { immediate: true }
);

function onInput(event: Event): void {
  if (locked.value) return;
  if (!draftKey.value) {
    draftKey.value = props.resolution.key;
    baselineSignature.value = targetSignature(
      props.resolution.values,
      targetLocale.value
    );
  }
  draftValue.value = (event.currentTarget as HTMLTextAreaElement).value;
  if (draftValue.value === baselineValue.value) {
    draftKey.value = null;
    baselineSignature.value = "";
    conflict.value = false;
  }
}

function resetDraft(): void {
  draftValue.value = baselineValue.value;
  draftKey.value = null;
  baselineSignature.value = "";
  conflict.value = false;
}

function preferredValue(values: readonly BattleDialogueLocalizationValue[]): string {
  return values.find((value) => value.device === "desktop")?.value
    ?? values.find((value) => value.value !== undefined)?.value
    ?? "";
}

function targetSignature(
  values: readonly BattleDialogueLocalizationValue[],
  language: StringTableLocale
): string {
  return JSON.stringify(values
    .filter((value) => value.locale === language)
    .map((value) => [value.device, value.fileName ?? "", value.value ?? null]));
}
</script>

<template>
  <div
    class="dialogue-field dialogue-content-field is-wide"
    :class="{ 'has-error': conflict || error }"
  >
    <label class="dialogue-content-label" for="dialogue-localized-content">
      <span>对话内容</span>
      <small><Languages :size="13" aria-hidden="true" />{{ languageLabel }}</small>
    </label>
    <textarea
      id="dialogue-localized-content"
      :value="draftValue"
      rows="6"
      placeholder="输入对话内容"
      :disabled="locked"
      :aria-invalid="conflict || Boolean(error)"
      @input="onInput"
    />
    <small v-if="conflict" class="dialogue-field-error" role="alert">
      <AlertTriangle :size="13" aria-hidden="true" />字符串表已变化，请放弃当前内容后重新编辑。
    </small>
    <small v-else-if="error" class="dialogue-field-error" role="alert">{{ error }}</small>
    <small v-else-if="availableTargets.length === 0" class="dialogue-field-error">
      当前语言没有可写入的字符串表。
    </small>
    <button
      v-if="localDirty || conflict"
      class="button button--quiet dialogue-content-reset"
      type="button"
      :disabled="busy"
      @click.prevent="resetDraft"
    >
      <Undo2 :size="15" aria-hidden="true" />放弃内容修改
    </button>
  </div>
</template>
