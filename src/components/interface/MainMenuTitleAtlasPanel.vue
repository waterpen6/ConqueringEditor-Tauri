<script setup lang="ts">
import { AlertTriangle, Check, Image, RefreshCw, Save, Type } from "@lucide/vue";
import { computed, ref, watch } from "vue";
import { selectMainMenuTitleFile } from "../../services/native-dialog";
import { useLocaleStore } from "../../stores/locale";
import { useWorkspaceStore } from "../../stores/workspace";
import type {
  MainMenuTitleAtlasImagePreviewPayload,
  MainMenuTitleAtlasLocale
} from "../../types/contracts";
import ManagedImagePreviewSource from "../common/ManagedImagePreviewSource.vue";
import {
  MAIN_MENU_TITLE_ATLASES_IMPORT_ID,
  errorText,
  projectStatusKey
} from "./resource-presenters";

const emit = defineEmits<{ error: [message: string] }>();
const atlasSlots: readonly { id: MainMenuTitleAtlasLocale; labelKey: string }[] = [
  { id: "zhCn", labelKey: "interface.workspace.titles.locale.zh-cn" },
  { id: "default", labelKey: "interface.workspace.titles.locale.default" }
];
const workspace = useWorkspaceStore();
const locale = useLocaleStore();
const overwriteConfirmed = ref(false);
const titles = computed(() => workspace.mainMenuTitleAtlases);
const replaceBusy = computed(() => workspace.busyAction === "replace-main-menu-title-atlases");
const saveBusy = computed(() => workspace.busyAction === "save-main-menu-title-atlases");
const anyBusy = computed(() => Boolean(workspace.busyAction));
const dirty = computed(
  () => workspace.summary?.dirtyImportIds.includes(MAIN_MENU_TITLE_ATLASES_IMPORT_ID) ?? false
);
const previewRevision = computed(() => workspace.summary?.revision);
const previewRequests = computed(() => {
  const requests = {} as Record<
    MainMenuTitleAtlasLocale,
    MainMenuTitleAtlasImagePreviewPayload | null
  >;
  for (const slot of atlasSlots) {
    requests[slot.id] = atlasFor(slot.id)
      ? {
          resourceId: MAIN_MENU_TITLE_ATLASES_IMPORT_ID,
          selector: { locale: slot.id }
        }
      : null;
  }
  return requests;
});
const confirmationRequired = computed(
  () => titles.value?.complete === true && titles.value.synchronized === false
);
const repairBlocked = computed(
  () => titles.value?.initialized === true
    && titles.value.missingPaths.some((path) => path.toLowerCase().endsWith(".xml"))
);
const canReplace = computed(
  () =>
    workspace.mainMenuTitleAtlasEditSupported
    && !anyBusy.value
    && !repairBlocked.value
    && (!confirmationRequired.value || overwriteConfirmed.value)
);
const statusKey = computed(() => {
  const project = titles.value;
  if (!project?.complete) return projectStatusKey(project ?? { initialized: false, complete: false });
  return project.synchronized
    ? "interface.workspace.titles.status.synchronized"
    : "interface.workspace.titles.status.localized";
});

watch(titles, () => {
  overwriteConfirmed.value = false;
});

function atlasFor(target: MainMenuTitleAtlasLocale) {
  return titles.value?.atlases.find((atlas) => atlas.locale === target) ?? null;
}

async function chooseTitle(): Promise<void> {
  if (!canReplace.value) return;
  emit("error", "");
  try {
    const sourcePath = await selectMainMenuTitleFile();
    if (sourcePath && await workspace.replaceMainMenuTitleAtlases(sourcePath)) {
      overwriteConfirmed.value = false;
    }
  } catch (error) {
    emit("error", errorText(error));
  }
}

async function save(): Promise<void> {
  if (!dirty.value || anyBusy.value) return;
  await workspace.saveManagedResource(MAIN_MENU_TITLE_ATLASES_IMPORT_ID);
}
</script>

<template>
  <section v-if="titles" class="interface-resource-pane interface-title-pane" :aria-busy="replaceBusy || saveBusy">
    <header class="interface-pane-header">
      <span class="interface-pane-icon" aria-hidden="true"><Type :size="20" /></span>
      <div>
        <h2>{{ locale.t("interface.workspace.titles.title") }}</h2>
        <p>{{ locale.t("interface.workspace.titles.description") }}</p>
      </div>
      <span class="interface-state-badge" :class="{ 'is-complete': titles.complete, 'is-partial': titles.initialized && !titles.complete }">
        <Check v-if="titles.complete" :size="14" aria-hidden="true" />{{ locale.t(statusKey) }}
      </span>
    </header>

    <div class="interface-title-body">
      <ul class="interface-slot-list interface-title-list" :aria-label="locale.t('interface.workspace.titles.inventory')">
        <li v-for="slot in atlasSlots" :key="slot.id">
          <div class="interface-title-preview">
            <ManagedImagePreviewSource
              :request="previewRequests[slot.id]"
              :revision="previewRevision"
              :alt="locale.t('interface.workspace.titles.preview.alt', { locale: locale.t(slot.labelKey) })"
              :loading-label="locale.t('interface.workspace.titles.preview.loading')"
              :unavailable-label="locale.t('interface.workspace.titles.preview.unavailable')"
              :error-label="locale.t('interface.workspace.titles.preview.failed')"
              compact
            />
          </div>
          <div class="interface-slot-copy">
            <strong>{{ locale.t(slot.labelKey) }}</strong>
            <span>989 × 204</span>
          </div>
          <div v-if="atlasFor(slot.id)" class="interface-title-files">
            <span><Check :size="14" aria-hidden="true" />{{ locale.t("interface.workspace.slot.present") }}</span>
          </div>
          <span v-else class="interface-slot-state is-missing">{{ locale.t("interface.workspace.slot.missing") }}</span>
        </li>
      </ul>

      <p v-if="repairBlocked" class="interface-field-warning" role="alert">
        <AlertTriangle :size="15" aria-hidden="true" />{{ locale.t("interface.workspace.titles.repair-blocked") }}
      </p>
      <label v-if="confirmationRequired" class="interface-overwrite-confirmation">
        <input v-model="overwriteConfirmed" type="checkbox" :disabled="anyBusy" />
        <span>{{ locale.t("interface.workspace.titles.confirm-overwrite") }}</span>
      </label>
    </div>

    <p v-if="confirmationRequired" class="interface-safety-note">{{ locale.t("interface.workspace.titles.overwrite-warning") }}</p>
    <footer class="interface-pane-actions">
      <button class="button button--quiet" type="button" :disabled="!canReplace" :aria-busy="replaceBusy" @click="chooseTitle">
        <RefreshCw v-if="titles.initialized" :size="17" aria-hidden="true" />
        <Image v-else :size="17" aria-hidden="true" />
        {{ locale.t(replaceBusy ? "interface.workspace.titles.running" : titles.initialized ? "interface.workspace.titles.replace" : "interface.workspace.titles.choose") }}
      </button>
    </footer>
  </section>
</template>
