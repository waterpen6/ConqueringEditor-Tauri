<script setup lang="ts">
import { Image as ImageIcon } from "@lucide/vue";
import { computed, ref } from "vue";
import { cardVisualPreviewKey, resolveCardVisualPreview } from "../../features/cards/visual-preview";
import { entryValue } from "../../features/string-tables/model";
import { commandErrorMessage } from "../../i18n/command-error";
import { selectAssetSource } from "../../services/asset-source-picker";
import { selectExportFile } from "../../services/native-dialog";
import { exportManagedImagePreview } from "../../services/tauri-client";
import { beginOptimisticImageReplacement } from "../../services/optimistic-image-preview";
import { previewSessionIdentity } from "../../services/preview-revisions";
import { useLocaleStore } from "../../stores/locale";
import { useWorkspaceStore } from "../../stores/workspace";
import type {
  CanonicalCardDefinition,
  CardDefinitionIdentity
} from "../../types/contracts";
import CanvasAssetContextMenu from "../common/CanvasAssetContextMenu.vue";
import ManagedImagePreviewSource from "../common/ManagedImagePreviewSource.vue";

const props = withDefaults(defineProps<{
  identity: CardDefinitionIdentity;
  definition: CanonicalCardDefinition;
  disabled?: boolean;
}>(), {
  disabled: false
});

const workspace = useWorkspaceStore();
const locale = useLocaleStore();
const atlas = computed(() => workspace.countryVisuals?.atlases.find(
  (candidate) => candidate.descriptorFile === "cardtex_hd.xml"
) ?? null);
const visual = computed(() => resolveCardVisualPreview(props.definition, atlas.value));
const templateSprite = computed(() => visual.value.templateSprite);
const previewSprite = computed(() => visual.value.previewSprite);
const previewRequest = computed(() => visual.value.request);
const busy = computed(() => workspace.busyAction === "put-card-definition-visual");
const exporting = ref(false);
const replacementMode = ref<"complete" | "artwork">("complete");
const replacing = ref(new Set<string>());
const optimisticKey = computed(() => cardVisualPreviewKey(props.identity));
const interactionBusy = computed(() => busy.value || exporting.value || replacing.value.has(optimisticKey.value));
const contextMenu = ref<{ x: number; y: number } | null>(null);
const exportNotice = ref<{ state: "success" | "error"; text: string } | null>(null);
const unavailable = computed(() => !workspace.cardVisualEditSupported || !atlas.value
  || (replacementMode.value === "complete"
    ? !atlas.value.sprites.some((sprite) => sprite.name === "card_common.png")
    : !templateSprite.value));
const localizedError = computed(() => workspace.cardDefinitionEditMessage
  ? locale.localizeMessage(workspace.cardDefinitionEditMessage)
  : "");
const displayTitle = computed(() => {
  return entryValue(workspace.stringTables, "cn", "desktop", props.definition.title)
    || entryValue(workspace.stringTables, "cn", "desktop", props.definition.name)
    || chineseLiteral(props.definition.title)
    || chineseLiteral(props.definition.name)
    || props.definition.title.trim()
    || props.definition.name.trim()
    || "未命名卡片";
});

function chineseLiteral(value: string): string {
  return /[\u3400-\u9fff]/u.test(value) ? value : "";
}

async function replaceVisual(): Promise<void> {
  contextMenu.value = null;
  if (props.disabled || interactionBusy.value || unavailable.value) return;
  const identity = { ...props.identity };
  const session = previewSessionIdentity();
  const completeCard = replacementMode.value === "complete";
  const key = cardVisualPreviewKey(identity);
  const sourcePath = await selectAssetSource({
    title: locale.t("cards.visual.picker-title"),
    filterName: locale.t("cards.visual.filter"),
    extensions: ["png", "jpg", "jpeg", "webp"],
    libraryKinds: ["image"],
    importKind: "image",
    ...(previewRequest.value ? {
      comparison: {
        request: previewRequest.value,
        revision: workspace.summary?.revision,
        label: "当前卡片"
      }
    } : {})
  });
  if (!sourcePath || previewSessionIdentity() !== session) return;
  exportNotice.value = null;
  const preview = completeCard ? beginOptimisticImageReplacement({
    type: "putCardVisual", importId: "project-country-definitions",
    cardIdentity: identity, sourcePath, completeCard
  }, key) : null;
  replacing.value.add(key);
  try {
    const saved = await workspace.putCardVisual(identity, sourcePath, completeCard);
    if (saved && workspace.summary && previewSessionIdentity() === session) {
      preview?.commit(workspace.summary.revision);
    } else {
      preview?.rollback();
    }
  } catch (error) {
    preview?.rollback();
    exportNotice.value = { state: "error", text: locale.localizeMessage(commandErrorMessage(error)) };
  } finally {
    replacing.value.delete(key);
  }
}

function openContextMenu(event: MouseEvent): void {
  if (props.disabled || interactionBusy.value || unavailable.value || !previewRequest.value) return;
  contextMenu.value = { x: event.clientX, y: event.clientY };
}

function exportFileName(): string {
  const safeTitle = displayTitle.value
    .replace(/[<>:"/\\|?*\u0000-\u001f]/gu, "_")
    .replace(/[. ]+$/u, "")
    .trim();
  return `${safeTitle || "card"}.png`;
}

async function saveVisualAs(): Promise<void> {
  const request = previewRequest.value;
  const revision = workspace.summary?.revision;
  contextMenu.value = null;
  if (props.disabled || interactionBusy.value || !request || revision === undefined) return;

  exportNotice.value = null;
  try {
    const targetPath = await selectExportFile(
      locale.t("cards.visual.save-as-picker", { name: displayTitle.value }),
      exportFileName(),
      [{ name: locale.t("cards.visual.png-filter"), extensions: ["png"] }]
    );
    if (!targetPath) return;
    exporting.value = true;
    const result = await exportManagedImagePreview(revision, {
      ...request,
      targetPath
    });
    exportNotice.value = {
      state: "success",
      text: locale.t("cards.visual.save-as-success", { path: result.value.artifactPath })
    };
  } catch (error) {
    exportNotice.value = {
      state: "error",
      text: locale.localizeMessage(commandErrorMessage(error))
    };
  } finally {
    exporting.value = false;
  }
}
</script>

<template>
  <section class="card-visual-editor" :aria-busy="interactionBusy">
    <button
      class="card-visual-preview"
      type="button"
      :disabled="disabled || interactionBusy || unavailable"
      aria-label="替换卡片图片"
      @click="replaceVisual"
      @contextmenu.prevent.stop="openContextMenu"
    >
      <ManagedImagePreviewSource
        v-if="previewRequest"
        :request="previewRequest"
        :optimistic-key="optimisticKey"
        :revision="workspace.summary?.revision"
        :alt="locale.t('cards.visual.preview-alt', { name: displayTitle })"
        :loading-label="locale.t('cards.visual.loading')"
        :unavailable-label="locale.t('cards.visual.unavailable')"
        :error-label="locale.t('cards.visual.preview-error')"
        :interactive="false"
      />
      <ImageIcon v-else :size="34" aria-hidden="true" />
      <span class="card-visual-hover">点击替换</span>
    </button>
    <div class="card-visual-copy">
      <strong>{{ locale.t('cards.visual.title') }}</strong>
      <small>{{ visual.currentSprite ? '正在使用游戏内卡面效果'
        : previewSprite ? '原卡面未提供，显示工程备用卡面' : locale.t('cards.visual.unavailable') }}</small>
      <label class="card-visual-replacement-mode">
        <span>替换方式</span>
        <select v-model="replacementMode" :disabled="interactionBusy" aria-label="卡面替换方式">
          <option value="complete">完整卡面</option>
          <option value="artwork">内部插图</option>
        </select>
      </label>
    </div>
    <p v-if="localizedError" class="card-visual-error" role="alert">{{ localizedError }}</p>
    <p
      v-if="exportNotice"
      class="card-visual-notice"
      :class="{ 'is-error': exportNotice.state === 'error' }"
      :role="exportNotice.state === 'error' ? 'alert' : 'status'"
    >
      {{ exportNotice.text }}
    </p>
    <CanvasAssetContextMenu
      v-if="contextMenu"
      :x="contextMenu.x"
      :y="contextMenu.y"
      :title="displayTitle"
      :replace-label="locale.t('cards.visual.replace')"
      :save-as-label="locale.t('cards.visual.save-as')"
      :busy="interactionBusy"
      @replace="replaceVisual"
      @save-as="saveVisualAs"
      @close="contextMenu = null"
    />
  </section>
</template>

<style scoped>
.card-visual-editor {
  width: 100%;
  max-width: 240px;
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  align-content: start;
  gap: 8px;
}

.card-visual-preview {
  display: grid;
  position: relative;
  width: 100%;
  aspect-ratio: 221 / 324;
  place-items: center;
  overflow: hidden;
  border: 1px solid var(--border-subtle);
  border-radius: 10px;
  background:
    linear-gradient(45deg, color-mix(in srgb, var(--text-primary) 5%, transparent) 25%, transparent 25%) 0 0 / 16px 16px,
    linear-gradient(-45deg, color-mix(in srgb, var(--text-primary) 5%, transparent) 25%, transparent 25%) 0 8px / 16px 16px,
    var(--surface-inset);
  padding: 0;
  color: var(--text-muted);
  cursor: pointer;
}

.card-visual-preview :deep(.managed-image-preview) {
  width: 100%;
  height: 100%;
  min-height: 0;
  aspect-ratio: auto;
  border: 0;
  border-radius: inherit;
  background: transparent;
}

.card-visual-hover {
  position: absolute;
  right: 10px;
  bottom: 10px;
  min-height: 30px;
  display: flex;
  align-items: center;
  padding: 0 10px;
  border-radius: 7px;
  color: var(--canvas-text);
  background: color-mix(in srgb, var(--canvas-surface) 76%, transparent);
  font-size: 0.72rem;
  opacity: 0;
  transition: opacity 180ms ease;
}

.card-visual-preview:hover .card-visual-hover,
.card-visual-preview:focus-visible .card-visual-hover {
  opacity: 1;
}

.card-visual-copy {
  display: grid;
  min-width: 0;
  gap: 5px;
}

.card-visual-copy small {
  overflow-wrap: anywhere;
}

.card-visual-copy small {
  color: var(--text-muted);
}

.card-visual-replacement-mode {
  display: grid;
  grid-template-columns: auto minmax(0, 1fr);
  align-items: center;
  gap: 8px;
  font-size: 0.75rem;
}

.card-visual-replacement-mode select {
  min-width: 0;
  width: 100%;
}

.card-visual-error {
  grid-column: 1 / -1;
  margin: 0;
  color: var(--danger);
}

.card-visual-notice {
  grid-column: 1 / -1;
  margin: 0;
  color: var(--success);
  font-size: 0.75rem;
  overflow-wrap: anywhere;
}

.card-visual-notice.is-error {
  color: var(--danger);
}

@media (max-width: 540px) {
  .card-visual-editor {
    max-width: 190px;
  }
}
</style>
