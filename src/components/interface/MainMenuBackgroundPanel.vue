<script setup lang="ts">
import { Check, Image, RefreshCw, Save } from "@lucide/vue";
import { computed } from "vue";
import { selectMainMenuBackgroundFile } from "../../services/native-dialog";
import { useLocaleStore } from "../../stores/locale";
import { useWorkspaceStore } from "../../stores/workspace";
import type {
  MainMenuBackgroundImagePreviewPayload,
  MainMenuBackgroundSlot
} from "../../types/contracts";
import ManagedImagePreviewSource from "../common/ManagedImagePreviewSource.vue";
import {
  MAIN_MENU_BACKGROUNDS_IMPORT_ID,
  errorText,
  projectStatusKey
} from "./resource-presenters";

const emit = defineEmits<{ error: [message: string] }>();

const backgroundSlots = [
  { id: "standard", width: 960, height: 640, path: "mainbg@2x.webp", labelKey: "interface.workspace.background.slot.standard" },
  { id: "wide", width: 1136, height: 640, path: "mainbg-568h@2x.webp", labelKey: "interface.workspace.background.slot.wide" },
  { id: "ultraWide", width: 1280, height: 640, path: "mainbg-640h@2x.webp", labelKey: "interface.workspace.background.slot.ultra-wide" },
  { id: "tablet", width: 1024, height: 768, path: "mainbg_iPad.webp", labelKey: "interface.workspace.background.slot.tablet" }
] as const;

const workspace = useWorkspaceStore();
const locale = useLocaleStore();
const backgrounds = computed(() => workspace.mainMenuBackgrounds);
const replaceBusy = computed(() => workspace.busyAction === "replace-main-menu-backgrounds");
const saveBusy = computed(() => workspace.busyAction === "save-main-menu-backgrounds");
const anyBusy = computed(() => Boolean(workspace.busyAction));
const dirty = computed(
  () => workspace.summary?.dirtyImportIds.includes(MAIN_MENU_BACKGROUNDS_IMPORT_ID) ?? false
);
const previewRevision = computed(() => workspace.summary?.revision);
const previewRequests = computed(() => {
  const requests = {} as Record<
    MainMenuBackgroundSlot,
    MainMenuBackgroundImagePreviewPayload | null
  >;
  for (const slot of backgroundSlots) {
    requests[slot.id] = backgroundFor(slot.id)
      ? {
          resourceId: MAIN_MENU_BACKGROUNDS_IMPORT_ID,
          selector: { slot: slot.id }
        }
      : null;
  }
  return requests;
});

function backgroundFor(slot: MainMenuBackgroundSlot) {
  return backgrounds.value?.backgrounds.find((background) => background.slot === slot) ?? null;
}

async function chooseBackground(): Promise<void> {
  if (anyBusy.value || !workspace.mainMenuBackgroundEditSupported) return;
  emit("error", "");
  try {
    const sourcePath = await selectMainMenuBackgroundFile();
    if (sourcePath) await workspace.replaceMainMenuBackgrounds(sourcePath);
  } catch (error) {
    emit("error", errorText(error));
  }
}

async function save(): Promise<void> {
  if (!dirty.value || anyBusy.value) return;
  await workspace.saveManagedResource(MAIN_MENU_BACKGROUNDS_IMPORT_ID);
}
</script>

<template>
  <section v-if="backgrounds" class="interface-resource-pane interface-background-pane" :aria-busy="replaceBusy || saveBusy">
    <header class="interface-pane-header">
      <span class="interface-pane-icon" aria-hidden="true"><Image :size="20" /></span>
      <div>
        <h2>{{ locale.t("interface.workspace.background.title") }}</h2>
        <p>{{ locale.t("interface.workspace.background.description") }}</p>
      </div>
      <span class="interface-state-badge" :class="{ 'is-complete': backgrounds.complete, 'is-partial': backgrounds.initialized && !backgrounds.complete }">
        <Check v-if="backgrounds.complete" :size="14" aria-hidden="true" />
        {{ locale.t(projectStatusKey(backgrounds)) }}
      </span>
    </header>

    <ul class="interface-slot-list interface-background-list">
      <li v-for="slot in backgroundSlots" :key="slot.id">
        <div class="interface-background-preview" :style="{ aspectRatio: `${slot.width} / ${slot.height}` }">
          <ManagedImagePreviewSource
            :request="previewRequests[slot.id]"
            :revision="previewRevision"
            :alt="locale.t('interface.workspace.background.preview.alt', { slot: locale.t(slot.labelKey) })"
            :loading-label="locale.t('interface.workspace.background.preview.loading')"
            :unavailable-label="locale.t('interface.workspace.background.preview.unavailable')"
            :error-label="locale.t('interface.workspace.background.preview.failed')"
            compact
          />
        </div>
        <div class="interface-slot-copy">
          <strong>{{ locale.t(slot.labelKey) }}</strong>
          <span>{{ slot.width }} × {{ slot.height }}</span>
        </div>
        <div v-if="backgroundFor(slot.id)" class="interface-slot-state is-present">
          <Check :size="15" aria-hidden="true" />
          <span>{{ locale.t("interface.workspace.slot.present") }}</span>
        </div>
        <span v-else class="interface-slot-state is-missing">{{ locale.t("interface.workspace.slot.missing") }}</span>
      </li>
    </ul>

    <footer class="interface-pane-actions">
      <button class="button button--quiet" type="button" :disabled="anyBusy || !workspace.mainMenuBackgroundEditSupported" :aria-busy="replaceBusy" @click="chooseBackground">
        <RefreshCw v-if="backgrounds.initialized" :size="17" aria-hidden="true" />
        <Image v-else :size="17" aria-hidden="true" />
        {{ locale.t(replaceBusy ? "interface.workspace.background.running" : backgrounds.initialized ? "interface.workspace.background.replace" : "interface.workspace.background.choose") }}
      </button>
    </footer>
  </section>
</template>
