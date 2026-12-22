<script setup lang="ts">
import { Image as ImageIcon, ImagePlus } from "@lucide/vue";
import { computed, ref, watch } from "vue";
import { commandErrorMessage } from "../../i18n/command-error";
import { selectAssetSource } from "../../services/asset-source-picker";
import { selectExportFile } from "../../services/native-dialog";
import { exportManagedImagePreview } from "../../services/tauri-client";
import { useLocaleStore } from "../../stores/locale";
import { useWorkspaceStore } from "../../stores/workspace";
import type { CountryVisualImagePreviewPayload } from "../../types/contracts";
import CanvasAssetContextMenu from "../common/CanvasAssetContextMenu.vue";
import ManagedImagePreviewSource from "../common/ManagedImagePreviewSource.vue";
import ConfirmDialog from "../ui/ConfirmDialog.vue";

const props = withDefaults(defineProps<{
  descriptorFile: string;
  spriteName: string;
  templateSpriteName?: string;
  title: string;
  actionLabel: string;
  pickerTitle: string;
  disabled?: boolean;
  showCopy?: boolean;
  compact?: boolean;
  showExport?: boolean;
   
  centerReferenceX?: boolean;
   
  allowResize?: boolean;
  bindSprite?: (spriteName: string) => Promise<boolean>;
}>(), {
  centerReferenceX: false,
  allowResize: false,
  templateSpriteName: undefined,
  disabled: false,
  showCopy: true,
  compact: false
});

const workspace = useWorkspaceStore();
const emit = defineEmits<{ replaced: [spriteName: string] }>();
const locale = useLocaleStore();
const atlas = computed(() => workspace.countryVisuals?.atlases.find(
  (candidate) => candidate.descriptorFile === props.descriptorFile
) ?? null);
const target = computed(() => atlas.value?.sprites.find(
  (sprite) => sprite.name === props.spriteName
) ?? null);
const template = computed(() => props.templateSpriteName
  ? atlas.value?.sprites.find((sprite) => sprite.name === props.templateSpriteName) ?? null
  : null
);
const previewSprite = computed(() => target.value ?? template.value);
const previewRequest = computed<CountryVisualImagePreviewPayload | null>(() => {
  const sprite = previewSprite.value;
  if (!sprite || !workspace.summary) return null;
  return {
    resourceId: "project-country-visuals",
    selector: {
      descriptorFile: props.descriptorFile,
      spriteName: sprite.name
    }
  };
});
const busy = computed(() => workspace.busyAction === "put-country-visual-sprite");
const exporting = ref(false);
const replacing = ref(false);
const resizing = ref(false);
const interactionBusy = computed(() => busy.value || exporting.value || replacing.value || resizing.value);
const MAX_SPRITE_DIMENSION = 8192;
const sizeWidth = ref(0);
const sizeHeight = ref(0);
const keepAspect = ref(true);
const sizeError = ref("");

watch(
  () => [props.descriptorFile, props.spriteName, previewSprite.value?.name,
    previewSprite.value?.width, previewSprite.value?.height] as const,
  () => resetSizeInputs(),
  { immediate: true }
);
const sizeValid = computed(() => [sizeWidth.value, sizeHeight.value].every(
  (value) => Number.isInteger(value) && value >= 1 && value <= MAX_SPRITE_DIMENSION
));
const sizeChanged = computed(() => Boolean(previewSprite.value)
  && (sizeWidth.value !== previewSprite.value!.width || sizeHeight.value !== previewSprite.value!.height));

function resetSizeInputs(): void {
  sizeWidth.value = previewSprite.value?.width ?? 0;
  sizeHeight.value = previewSprite.value?.height ?? 0;
  sizeError.value = "";
}

function updateSize(field: "width" | "height", event: Event): void {
  const value = Math.round((event.target as HTMLInputElement).valueAsNumber);
  if (!Number.isFinite(value)) return;
  sizeError.value = "";
  const sprite = previewSprite.value;
  if (field === "width") {
    sizeWidth.value = value;
    if (keepAspect.value && sprite && sprite.width > 0) {
      sizeHeight.value = Math.max(1, Math.round(value * sprite.height / sprite.width));
    }
  } else {
    sizeHeight.value = value;
    if (keepAspect.value && sprite && sprite.height > 0) {
      sizeWidth.value = Math.max(1, Math.round(value * sprite.width / sprite.height));
    }
  }
}

async function applySize(): Promise<void> {
  const sprite = previewSprite.value;
  const descriptorFile = props.descriptorFile;
  const spriteName = props.spriteName;
  const templateSpriteName = target.value ? undefined : template.value?.name;
  const session = workspace.projectSessionGeneration;
  const bindSprite = props.bindSprite;
  const width = sizeWidth.value, height = sizeHeight.value;
  if (props.disabled || interactionBusy.value || unavailable.value || !sprite || !sizeChanged.value) return;
  if (!sizeValid.value) {
    sizeError.value = `宽高必须是 1 到 ${MAX_SPRITE_DIMENSION} 之间的整数。`;
    return;
  }
  sizeError.value = "";
  exportNotice.value = null;
  resizing.value = true;
  try {
    const resized = await workspace.putCountryVisualSprite({
      descriptorFile,
      spriteName,
      ...(templateSpriteName ? { templateSpriteName } : {}),
      sourceKind: "currentSprite",
      width,
      height
    });
    if (!resized || session !== workspace.projectSessionGeneration) return;
    if (bindSprite && !await bindSprite(spriteName)) {
      exportNotice.value = { state: "error", text: workspace.errorMessage || "尺寸已保存，但兵种绑定未完成，请重试。" };
      return;
    }
    emit("replaced", spriteName);
  } finally { resizing.value = false; }
}
const replaceConfirmationOpen = ref(false);
const contextMenu = ref<{ x: number; y: number } | null>(null);
const exportNotice = ref<{ state: "success" | "error"; text: string } | null>(null);
const unavailable = computed(
  () => !workspace.countryVisualEditSupported || !atlas.value || !previewSprite.value
);
const localizedError = computed(() => workspace.countryVisualEditMessage
  ? locale.localizeMessage(workspace.countryVisualEditMessage)
  : ""
);
const replacementDescription = computed(() => locale.t(
  "armies.visual.replace-confirm-description",
  {
    width: previewSprite.value?.width ?? 0,
    height: previewSprite.value?.height ?? 0
  }
));

function requestReplacement(): void {
  contextMenu.value = null;
  exportNotice.value = null;
  if (props.disabled || interactionBusy.value || unavailable.value) return;
  replaceConfirmationOpen.value = true;
}

async function replaceSprite(): Promise<void> {
  const sprite = previewSprite.value;
  const descriptorFile = props.descriptorFile;
  const spriteName = props.spriteName;
  const templateSpriteName = target.value ? undefined : template.value?.name;
  const session = workspace.projectSessionGeneration;
  const bindSprite = props.bindSprite;
  replaceConfirmationOpen.value = false;
  if (props.disabled || interactionBusy.value || unavailable.value || !sprite) return;
  replacing.value = true;
  try {
  const sourcePath = await selectAssetSource({
    title: props.pickerTitle,
    filterName: "PNG、JPEG 或 WebP 图片",
    extensions: ["png", "jpg", "jpeg", "webp"],
    libraryKinds: ["image"],
    importKind: "image"
  });
  if (!sourcePath || session !== workspace.projectSessionGeneration
    || props.spriteName !== spriteName || props.descriptorFile !== descriptorFile || props.disabled) return;
  const replaced = await workspace.putCountryVisualSprite({
    descriptorFile,
    spriteName,
    ...(templateSpriteName ? { templateSpriteName } : {}),
    sourcePath,
    width: sprite.width,
    height: sprite.height,
    referenceX: sprite.referenceX,
    referenceY: sprite.referenceY,
    ...(props.centerReferenceX ? { referenceAlignment: "visibleCenterX" as const } : {})
  });
  if (replaced && session === workspace.projectSessionGeneration) {
    if (bindSprite && !await bindSprite(spriteName)) {
      exportNotice.value = { state: "error", text: workspace.errorMessage || "图片已保存，但兵种绑定未完成，请重试。" };
      return;
    }
    emit("replaced", spriteName);
  }
  } finally { replacing.value = false; }
}

function openContextMenu(event: MouseEvent): void {
  if (props.disabled || interactionBusy.value || unavailable.value || !previewRequest.value) return;
  contextMenu.value = { x: event.clientX, y: event.clientY };
}

function exportFileName(): string {
  const safeName = props.spriteName
    .replace(/[<>:"/\\|?*\u0000-\u001f]/gu, "_")
    .replace(/[. ]+$/u, "")
    .trim();
  return `${safeName.replace(/\.png$/iu, "") || "army-sprite"}.png`;
}

async function saveSpriteAs(): Promise<void> {
  const request = previewRequest.value;
  const revision = workspace.summary?.revision;
  contextMenu.value = null;
  if (props.disabled || interactionBusy.value || !request || revision === undefined) return;

  exportNotice.value = null;
  try {
    const targetPath = await selectExportFile(
      locale.t("armies.visual.save-as-picker", { name: props.spriteName }),
      exportFileName(),
      [{ name: locale.t("armies.visual.png-filter"), extensions: ["png"] }]
    );
    if (!targetPath) return;
    exporting.value = true;
    const result = await exportManagedImagePreview(revision, {
      ...request,
      targetPath
    });
    exportNotice.value = {
      state: "success",
      text: locale.t("armies.visual.save-as-success", {
        path: result.value.artifactPath
      })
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
  <section
    class="country-visual-sprite-editor"
    :class="{
      'is-preview-only': !showCopy,
      'is-compact': compact
    }"
    :aria-busy="interactionBusy"
  >
    <button
      class="country-visual-sprite-preview"
      type="button"
      :disabled="disabled || interactionBusy || unavailable"
      :aria-label="actionLabel"
      @click="requestReplacement"
      @contextmenu.prevent.stop="openContextMenu"
    >
      <ManagedImagePreviewSource
        v-if="previewRequest"
        :request="previewRequest"
        :revision="workspace.summary?.revision"
        :alt="`${title}预览`"
        loading-label="正在读取图片"
        unavailable-label="没有可预览的图片"
        error-label="图片预览失败"
        :interactive="false"
        compact
      />
      <ImageIcon v-else :size="30" aria-hidden="true" />
      <span class="country-visual-sprite-hint"><ImagePlus :size="18" aria-hidden="true" />{{ actionLabel }}</span>
    </button>
    <button v-if="showExport" class="button button--quiet" type="button" :disabled="disabled || interactionBusy || !previewRequest" @click="saveSpriteAs">导出当前兵模 PNG</button>
    <form
      v-if="allowResize && previewSprite"
      class="country-visual-sprite-size"
      aria-label="兵模显示尺寸"
      @submit.prevent="applySize"
    >
      <div class="country-visual-sprite-size-head">
        <strong>显示尺寸</strong>
        <small>当前 {{ previewSprite.width }} × {{ previewSprite.height }} 像素</small>
      </div>
      <div class="country-visual-sprite-size-fields">
        <label>
          <span>宽</span>
          <input
            type="number" inputmode="numeric" min="1" :max="MAX_SPRITE_DIMENSION" step="1"
            :value="sizeWidth" :disabled="disabled || interactionBusy || unavailable"
            aria-label="兵模宽度（像素）" @input="updateSize('width', $event)"
          />
        </label>
        <span aria-hidden="true">×</span>
        <label>
          <span>高</span>
          <input
            type="number" inputmode="numeric" min="1" :max="MAX_SPRITE_DIMENSION" step="1"
            :value="sizeHeight" :disabled="disabled || interactionBusy || unavailable"
            aria-label="兵模高度（像素）" @input="updateSize('height', $event)"
          />
        </label>
      </div>
      <label class="country-visual-sprite-size-lock">
        <input v-model="keepAspect" type="checkbox" :disabled="disabled || interactionBusy || unavailable" />
        <span>锁定宽高比</span>
      </label>
      <div class="country-visual-sprite-size-actions">
        <button
          class="button button--primary" type="submit"
          :disabled="disabled || interactionBusy || unavailable || !sizeChanged || !sizeValid"
        >{{ resizing ? "正在调整…" : "应用尺寸" }}</button>
        <button
          class="button button--quiet" type="button"
          :disabled="disabled || interactionBusy || !sizeChanged" @click="resetSizeInputs"
        >还原</button>
      </div>
      <small class="country-visual-sprite-size-hint">按当前兵模图片缩放到输入的像素尺寸，锚点同步按比例调整；如需最清晰效果，调整后可重新导入原图。</small>
      <p v-if="sizeError" class="country-visual-sprite-error" role="alert">{{ sizeError }}</p>
    </form>
    <div v-if="showCopy" class="country-visual-sprite-copy">
      <strong>{{ title }}</strong>
      <span>完整预览当前兵模，点击图片即可替换</span>
    </div>
    <p v-if="localizedError" class="country-visual-sprite-error" role="alert">
      {{ localizedError }}
    </p>
    <p
      v-if="exportNotice"
      class="country-visual-sprite-notice"
      :class="{ 'is-error': exportNotice.state === 'error' }"
      :role="exportNotice.state === 'error' ? 'alert' : 'status'"
    >
      {{ exportNotice.text }}
    </p>
    <CanvasAssetContextMenu
      v-if="contextMenu"
      :x="contextMenu.x"
      :y="contextMenu.y"
      :title="`${title} · ${spriteName}`"
      :replace-label="actionLabel"
      :save-as-label="locale.t('armies.visual.save-as')"
      :busy="interactionBusy"
      @replace="requestReplacement"
      @save-as="saveSpriteAs"
      @close="contextMenu = null"
    />
    <ConfirmDialog
      v-if="replaceConfirmationOpen"
      :title="locale.t('armies.visual.replace-confirm-title')"
      :description="replacementDescription"
      :confirm-label="locale.t('armies.visual.replace-confirm-action')"
      :danger="false"
      @confirm="replaceSprite"
      @close="replaceConfirmationOpen = false"
    />
  </section>
</template>

<style scoped>
.country-visual-sprite-editor {
  display: grid;
  grid-template-columns: minmax(180px, 260px) minmax(0, 1fr);
  align-items: center;
  gap: 16px;
  padding: 16px 0;
}

.country-visual-sprite-editor.is-preview-only {
  grid-template-columns: minmax(180px, 260px);
  align-items: start;
  padding: 0;
}

.country-visual-sprite-editor.is-preview-only .country-visual-sprite-preview {
  width: 100%;
}

.country-visual-sprite-editor.is-compact,
.country-visual-sprite-editor.is-preview-only.is-compact {
  grid-template-columns: minmax(0, 1fr);
  width: 100%;
}

.country-visual-sprite-editor.is-compact .country-visual-sprite-preview {
  width: 100%;
  height: 132px;
  min-height: 132px;
  aspect-ratio: auto;
}

.country-visual-sprite-editor.is-compact .country-visual-sprite-hint {
  right: 6px;
  bottom: 6px;
  min-height: 32px;
  padding-inline: 8px;
  font-size: 0.6875rem;
}

.country-visual-sprite-preview {
  position: relative;
  display: grid;
  width: min(100%, 240px);
  height: 240px;
  min-height: 240px;
  aspect-ratio: 1 / 1;
  place-items: center;
  overflow: hidden;
  border: 0;
  border-radius: 8px;
  background:
    linear-gradient(45deg, color-mix(in srgb, var(--text-primary) 5%, transparent) 25%, transparent 25%) 0 0 / 16px 16px,
    linear-gradient(-45deg, color-mix(in srgb, var(--text-primary) 5%, transparent) 25%, transparent 25%) 0 8px / 16px 16px,
    var(--surface-inset);
  color: var(--text-muted);
}

.country-visual-sprite-hint {
  position: absolute;
  right: 10px;
  bottom: 10px;
  display: inline-flex;
  align-items: center;
  gap: 6px;
  min-height: 36px;
  padding: 0 10px;
  border-radius: 7px;
  color: var(--canvas-text);
  background: color-mix(in srgb, var(--canvas-surface) 72%, transparent);
  backdrop-filter: blur(12px);
  opacity: 0;
  transition: opacity 160ms ease;
}

.country-visual-sprite-preview:hover .country-visual-sprite-hint,
.country-visual-sprite-preview:focus-visible .country-visual-sprite-hint {
  opacity: 1;
}

.country-visual-sprite-preview :deep(.managed-image-preview) {
  width: 100%;
  height: 100%;
  min-height: 0;
  aspect-ratio: auto;
  border: 0;
  border-radius: inherit;
  background: transparent;
}

.country-visual-sprite-preview :deep(img) {
  width: 100%;
  height: 100%;
  padding: 8px;
  object-fit: contain;
}

.country-visual-sprite-size {
  display: grid;
  gap: 8px;
  min-width: 0;
  margin: 0;
}

.country-visual-sprite-size-head {
  display: flex;
  flex-wrap: wrap;
  align-items: baseline;
  justify-content: space-between;
  gap: 4px 8px;
}

.country-visual-sprite-size-head small,
.country-visual-sprite-size-hint {
  color: var(--text-muted);
  font-size: 0.75rem;
  line-height: 1.5;
}

.country-visual-sprite-size-fields {
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto minmax(0, 1fr);
  align-items: end;
  gap: 6px;
  color: var(--text-secondary);
}

.country-visual-sprite-size-fields label {
  display: grid;
  gap: 4px;
  min-width: 0;
  font-size: 0.75rem;
}

.country-visual-sprite-size-fields input {
  width: 100%;
  min-width: 0;
  min-height: 32px;
  box-sizing: border-box;
}

.country-visual-sprite-size-fields > span {
  padding-bottom: 7px;
}

.country-visual-sprite-size-lock {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  color: var(--text-secondary);
  font-size: 0.8125rem;
}

.country-visual-sprite-size-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
}

.country-visual-sprite-copy {
  display: grid;
  min-width: 0;
  gap: 4px;
}

.country-visual-sprite-copy strong,
.country-visual-sprite-copy span,
.country-visual-sprite-copy small {
  overflow-wrap: anywhere;
}

.country-visual-sprite-copy span {
  color: var(--text-secondary);
}

.country-visual-sprite-copy small {
  color: var(--text-muted);
}

.country-visual-sprite-error {
  grid-column: 1 / -1;
  margin: 0;
  color: var(--danger);
}

.country-visual-sprite-notice {
  grid-column: 1 / -1;
  margin: 0;
  color: var(--success);
  font-size: 0.75rem;
  line-height: 1.5;
  overflow-wrap: anywhere;
}

.country-visual-sprite-notice.is-error {
  color: var(--danger);
}

@media (max-width: 760px) {
  .country-visual-sprite-editor {
    grid-template-columns: minmax(0, 1fr);
  }

  .country-visual-sprite-preview {
    max-width: 240px;
  }

  .country-visual-sprite-error {
    grid-column: 1 / -1;
  }
}
</style>
