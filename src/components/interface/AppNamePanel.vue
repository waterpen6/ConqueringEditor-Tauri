<script setup lang="ts">
import { AlertTriangle, Languages, Pencil, X } from "@lucide/vue";
import { computed, nextTick, ref, watch } from "vue";
import { useWorkspaceLeaveGuard } from "../../composables/use-workspace-leave-guard";
import { useLocaleStore } from "../../stores/locale";
import { useWorkspaceStore } from "../../stores/workspace";
import type { AppNameLocale } from "../../types/contracts";
const controlCharacters = /[\u0000-\u001f\u007f]/u;
const workspace = useWorkspaceStore();
const locale = useLocaleStore();
const draft = ref("");
const editing = ref(false);
const input = ref<HTMLInputElement | null>(null);
const names = computed(() => workspace.appNames);
const replaceBusy = computed(() => workspace.busyAction === "replace-app-names");
const anyBusy = computed(() => Boolean(workspace.busyAction));
const normalizedDraft = computed(() => draft.value.trim());
const characterCount = computed(() => Array.from(normalizedDraft.value).length);
const validationKey = computed(() => {
  if (!normalizedDraft.value) return "interface.workspace.names.error.required";
  if (characterCount.value > 128) return "interface.workspace.names.error.too-long";
  if (controlCharacters.test(normalizedDraft.value)) {
    return "interface.workspace.names.error.control-character";
  }
  return "";
});
const needsSynchronization = computed(() => {
  const project = names.value;
  if (!project?.complete || validationKey.value) return false;
  return project.localizations.some((entry) => entry.value !== normalizedDraft.value);
});
const draftChanged = computed(() => draft.value !== sourceName());
useWorkspaceLeaveGuard({
  id: "interface.app-name-draft",
  moduleId: "interface",
  label: "Application name draft",
  labelKey: "interface.workspace.names.unsaved.title",
  description: "The application name has not been synchronized to the controlled working copy.",
  descriptionKey: "interface.workspace.names.unsaved.description",
  isBlocking: () => draftChanged.value,
  save: synchronize,
  saveWhileEditing: true,
  canSave: () => !validationKey.value && canSynchronize.value,
  discard: resetDraft
});
const canSynchronize = computed(
  () =>
    workspace.appNameEditSupported &&
    !anyBusy.value &&
    needsSynchronization.value
);
watch(
  [names, () => locale.locale],
  (next, previous) => {
    if (!editing.value || next[1] !== previous?.[1]) resetDraft();
  },
  { immediate: true }
);

function sourceName(): string {
  const project = names.value;
  const source = project?.localizations.find((entry) => entry.locale === preferredAppNameLocale())
    ?? project?.localizations.find((entry) => entry.locale === "default")
    ?? project?.localizations[0];
  return source?.value ?? "";
}

function preferredAppNameLocale(): AppNameLocale {
  switch (locale.locale.toLocaleLowerCase()) {
    case "zh-cn": return "zhCn";
    case "zh-tw": return "zhTw";
    case "ja":
    case "ja-jp": return "ja";
    case "ko":
    case "ko-kr": return "ko";
    case "ru":
    case "ru-ru": return "ru";
    default: return "default";
  }
}

function resetDraft(): void {
  draft.value = sourceName();
  editing.value = false;
}

async function beginEditing(): Promise<void> {
  if (!workspace.appNameEditSupported || anyBusy.value) return;
  editing.value = true;
  await nextTick();
  input.value?.focus();
  input.value?.select();
}

function requestSynchronization(): void {
  if (!canSynchronize.value) return;
  void synchronize();
}

async function synchronize(): Promise<boolean> {
  if (!canSynchronize.value) return false;
  return workspace.replaceAppNames(normalizedDraft.value);
}

</script>

<template>
  <section v-if="names" class="interface-resource-pane interface-name-pane" :aria-busy="replaceBusy">
    <header class="interface-pane-header is-compact">
      <span class="interface-pane-icon" aria-hidden="true"><Languages :size="20" /></span>
      <h2>{{ locale.t("interface.workspace.names.title") }}</h2>
    </header>

    <div class="interface-name-body">
      <button
        v-if="!editing"
        class="interface-app-name-display"
        type="button"
        :disabled="!workspace.appNameEditSupported || anyBusy"
        :title="locale.t('interface.workspace.names.edit')"
        @click="beginEditing"
      >
        <span>{{ sourceName() || locale.t("interface.workspace.names.incomplete") }}</span>
        <Pencil :size="16" aria-hidden="true" />
      </button>
      <form v-else class="interface-app-name-editor" @submit.prevent="requestSynchronization">
        <input
          id="interface-app-name"
          ref="input"
          v-model="draft"
          type="text"
          autocomplete="off"
          maxlength="128"
          :disabled="!workspace.appNameEditSupported || (anyBusy && !replaceBusy)"
          :aria-invalid="Boolean(validationKey)"
          :aria-label="locale.t('interface.workspace.names.title')"
          @keydown.esc.prevent="resetDraft"
        />
        <button class="icon-button" type="button" :disabled="anyBusy" :aria-label="locale.t('interface.workspace.names.cancel')" :title="locale.t('interface.workspace.names.cancel')" @click="resetDraft">
          <X :size="17" aria-hidden="true" />
        </button>
      </form>
      <p v-if="validationKey" id="interface-app-name-warning" class="interface-field-error" role="alert">
        <AlertTriangle :size="15" aria-hidden="true" />{{ locale.t(validationKey) }}
      </p>
      <p v-else-if="!names.complete" id="interface-app-name-warning" class="interface-field-warning" role="status">
        <AlertTriangle :size="15" aria-hidden="true" />{{ locale.t("interface.workspace.names.incomplete") }}
      </p>
    </div>
  </section>
</template>
