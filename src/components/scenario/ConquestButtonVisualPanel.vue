<script setup lang="ts">
import { Image as ImageIcon, Upload } from "@lucide/vue";
import { computed, ref } from "vue";
import { selectAssetSource } from "../../services/asset-source-picker";
import { useLocaleStore } from "../../stores/locale";
import { useWorkspaceStore } from "../../stores/workspace";
import type {
  CampaignCardAtlasImagePreviewPayload,
  CanonicalConquestListEntry
} from "../../types/contracts";
import ManagedImagePreviewSource from "../common/ManagedImagePreviewSource.vue";

const workspace = useWorkspaceStore();
const locale = useLocaleStore();
const localError = ref("");
const entries = computed(() => workspace.conquestList?.entries ?? []);
const anyBusy = computed(() => Boolean(workspace.busyAction));

function previewRequest(entry: CanonicalConquestListEntry): CampaignCardAtlasImagePreviewPayload {
  return {
    resourceId: "project-campaign-card-atlases",
    selector: { conquestIndex: entry.displayIndex }
  };
}

function editable(entry: CanonicalConquestListEntry): boolean {
  return workspace.canEditConquestButtonVisual(entry.displayIndex);
}

async function replace(entry: CanonicalConquestListEntry): Promise<void> {
  if (anyBusy.value || !editable(entry)) return;
  localError.value = "";
  try {
    const sourcePath = await selectAssetSource({
      title: locale.t("conquest.scenario.visual.picker-title", { index: entry.displayIndex }),
      filterName: locale.t("conquest.scenario.visual.filter"),
      extensions: ["png", "jpg", "jpeg", "webp"],
      libraryKinds: ["image"],
      importKind: "image"
    });
    if (!sourcePath) return;
    if (!await workspace.putConquestButtonVisual(entry.displayIndex, sourcePath)) {
      localError.value = workspace.interfaceEditMessage
        ? locale.localizeMessage(workspace.interfaceEditMessage)
        : locale.t("conquest.scenario.visual.error.write");
    }
  } catch (error) {
    localError.value = error instanceof Error
      ? error.message
      : locale.t("conquest.scenario.visual.error.write");
  }
}
</script>

<template>
  <section v-if="entries.length" class="conquest-visual-panel" :aria-busy="anyBusy">
    <header class="conquest-visual-heading">
      <div>
        <strong>{{ locale.t('conquest.scenario.visual.title') }}</strong>
        <span>{{ locale.t('conquest.scenario.visual.count', { count: entries.length }) }}</span>
      </div>
      <code>button_conquestN.png</code>
    </header>
    <div class="conquest-visual-grid">
      <article v-for="entry in entries" :key="entry.displayIndex" class="conquest-visual-item">
        <div class="conquest-visual-preview">
          <ManagedImagePreviewSource
            v-if="editable(entry)"
            :request="previewRequest(entry)"
            :revision="workspace.summary?.revision"
            :alt="locale.t('conquest.scenario.visual.preview-alt', { index: entry.displayIndex })"
            :loading-label="locale.t('conquest.scenario.visual.loading')"
            :unavailable-label="locale.t('conquest.scenario.visual.missing')"
            :error-label="locale.t('conquest.scenario.visual.missing')"
            :replaceable="editable(entry)"
            :replace-busy="anyBusy"
            :replace-label="locale.t('conquest.scenario.visual.replace')"
            compact
            @replace="replace(entry)"
          />
          <ImageIcon v-else :size="30" aria-hidden="true" />
        </div>
        <div class="conquest-visual-meta">
          <strong>{{ locale.t('conquest.scenario.visual.item', { index: entry.displayIndex }) }}</strong>
          <span>{{ entry.name }}</span>
        </div>
        <button
          class="button button--quiet conquest-visual-action"
          type="button"
          :disabled="anyBusy || !editable(entry)"
          :aria-label="locale.t('conquest.scenario.visual.replace-aria', { index: entry.displayIndex })"
          @click="replace(entry)"
        >
          <Upload :size="17" aria-hidden="true" />
          {{ locale.t('conquest.scenario.visual.replace') }}
        </button>
      </article>
    </div>
    <p v-if="localError" class="conquest-visual-error" role="alert">{{ localError }}</p>
  </section>
</template>

<style scoped>
.conquest-visual-panel {
  container-type: inline-size;
  display: grid;
  gap: 14px;
  padding: 4px 0;
}

.conquest-visual-heading,
.conquest-visual-heading > div {
  display: flex;
  align-items: center;
  gap: 10px;
}

.conquest-visual-heading {
  justify-content: space-between;
  min-width: 0;
}

.conquest-visual-heading span,
.conquest-visual-heading code,
.conquest-visual-meta span {
  color: var(--text-muted);
}

.conquest-visual-heading code {
  overflow-wrap: anywhere;
}

.conquest-visual-grid {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(280px, 1fr));
  gap: 12px;
}

.conquest-visual-item {
  display: grid;
  grid-template-columns: minmax(118px, 160px) minmax(0, 1fr);
  align-items: center;
  gap: 12px;
  min-width: 0;
  padding: 10px;
  border: 1px solid var(--border-subtle);
  border-radius: 8px;
  background: var(--surface-raised);
}

.conquest-visual-preview {
  display: grid;
  width: 100%;
  aspect-ratio: 320 / 109;
  place-items: center;
  overflow: hidden;
  border: 1px solid var(--border-subtle);
  border-radius: 8px;
  background: var(--surface-inset);
  color: var(--text-muted);
}

.conquest-visual-preview :deep(.managed-image-preview) {
  width: 100%;
  height: 100%;
  min-height: 0;
  aspect-ratio: auto;
  border: 0;
  border-radius: inherit;
  background: transparent;
}

.conquest-visual-meta {
  display: grid;
  min-width: 0;
  gap: 4px;
}

.conquest-visual-meta span {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.conquest-visual-action {
  grid-column: 2;
  min-height: 44px;
  justify-self: start;
}

.conquest-visual-error {
  margin: 0;
  color: var(--danger);
}

@container (max-width: 680px) {
  .conquest-visual-panel {
    padding-inline: 0;
  }

  .conquest-visual-heading {
    align-items: flex-start;
    flex-direction: column;
  }

  .conquest-visual-grid {
    grid-template-columns: 1fr;
  }

  .conquest-visual-item {
    grid-template-columns: 112px minmax(0, 1fr);
  }

  .conquest-visual-action {
    grid-column: 1 / -1;
    width: 100%;
  }
}
</style>
