<script setup lang="ts">
import { AppWindow, ImagePlus } from "@lucide/vue";
import { computed } from "vue";
import { selectAppIconFile } from "../../services/native-dialog";
import { useLocaleStore } from "../../stores/locale";
import { useWorkspaceStore } from "../../stores/workspace";
import type { AppIconImagePreviewPayload } from "../../types/contracts";
import ManagedImagePreviewSource from "../common/ManagedImagePreviewSource.vue";
import {
  APP_ICONS_IMPORT_ID,
  errorText
} from "./resource-presenters";

const emit = defineEmits<{ error: [message: string] }>();
const workspace = useWorkspaceStore();
const locale = useLocaleStore();
const icons = computed(() => workspace.appIcons);
const replaceBusy = computed(() => workspace.busyAction === "replace-app-icons");
const anyBusy = computed(() => Boolean(workspace.busyAction));
const previewRevision = computed(() => workspace.summary?.revision);
const currentIcon = computed(() =>
  icons.value?.icons.find((icon) => icon.density === "xxxhdpi" && icon.shape === "standard")
  ?? icons.value?.icons.find((icon) => icon.shape === "standard")
  ?? icons.value?.icons[0]
  ?? null
);
const previewRequest = computed<AppIconImagePreviewPayload | null>(() => currentIcon.value
  ? {
      resourceId: APP_ICONS_IMPORT_ID,
      selector: {
        density: currentIcon.value.density,
        shape: currentIcon.value.shape
      }
    }
  : null
);

async function chooseIcon(): Promise<void> {
  if (anyBusy.value || !workspace.appIconEditSupported) return;
  emit("error", "");
  try {
    const sourcePath = await selectAppIconFile();
    if (sourcePath) await workspace.replaceAppIcons(sourcePath);
  } catch (error) {
    emit("error", errorText(error));
  }
}

</script>

<template>
  <section v-if="icons" class="interface-resource-pane interface-icon-pane" :aria-busy="replaceBusy">
    <header class="interface-pane-header is-compact">
      <span class="interface-pane-icon" aria-hidden="true"><AppWindow :size="20" /></span>
      <h2>{{ locale.t("interface.workspace.icons.title") }}</h2>
    </header>

    <div class="interface-current-icon">
      <div class="interface-current-icon-preview">
        <ManagedImagePreviewSource
          :request="previewRequest"
          :revision="previewRevision"
          :alt="locale.t('interface.workspace.icons.current')"
          :loading-label="locale.t('interface.workspace.icons.preview.loading')"
          :unavailable-label="locale.t('interface.workspace.icons.preview.unavailable')"
          :error-label="locale.t('interface.workspace.icons.preview.failed')"
          :replaceable="workspace.appIconEditSupported && !anyBusy"
          :replace-busy="anyBusy"
          :replace-label="locale.t('interface.workspace.icons.replace')"
          compact
          @replace="chooseIcon"
        />
      </div>
      <button class="button button--quiet" type="button" :disabled="anyBusy || !workspace.appIconEditSupported" :aria-busy="replaceBusy" @click="chooseIcon">
        <ImagePlus :size="17" aria-hidden="true" />
        {{ locale.t(replaceBusy ? "interface.workspace.icons.running" : "interface.workspace.icons.replace") }}
      </button>
    </div>
  </section>
</template>
