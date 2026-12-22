<script setup lang="ts">
import { Flag, ImagePlus } from "@lucide/vue";
import { computed } from "vue";
import { selectAssetSource } from "../../services/asset-source-picker";
import { useLocaleStore } from "../../stores/locale";
import { useWorkspaceStore } from "../../stores/workspace";
import type { CountryVisualImagePreviewPayload } from "../../types/contracts";
import { useCountryFlagVisual } from "../../composables/use-country-flag-visual";
import ManagedImagePreviewSource from "../common/ManagedImagePreviewSource.vue";

const props = withDefaults(defineProps<{
  countryId: string;
  resourceName?: string;
  title: string;
  actionLabel: string;
  pickerTitle: string;
  disabled?: boolean;
  compact?: boolean;
}>(), {
  disabled: false,
  compact: false
});

const workspace = useWorkspaceStore();
const locale = useLocaleStore();
const { resourceKey, target } = useCountryFlagVisual(() => props.countryId, () => props.resourceName);
const previewRequest = computed<CountryVisualImagePreviewPayload | null>(() => {
  if (!workspace.summary || !target.value) return null;
  return {
    resourceId: "project-country-visuals",
    selector: {
      descriptorFile: target.value.atlas.descriptorFile,
      spriteName: target.value.sprite.name
    }
  };
});
const busy = computed(() => workspace.busyAction === "put-country-flag-visual");
const unavailable = computed(
  () => !workspace.countryVisualEditSupported || !target.value
);
const localizedError = computed(() => workspace.countryVisualEditMessage
  ? locale.localizeMessage(workspace.countryVisualEditMessage)
  : ""
);

async function replaceFlag(): Promise<void> {
  if (props.disabled || busy.value || unavailable.value) return;
  const key = resourceKey.value;
  const sourcePath = await selectAssetSource({
    title: props.pickerTitle,
    filterName: "PNG、JPEG 或 WebP 图片",
    extensions: ["png", "jpg", "jpeg", "webp"],
    libraryKinds: ["image"],
    importKind: "image"
  });
  if (!sourcePath) return;
  await workspace.putCountryFlagVisual(key, sourcePath);
}
</script>

<template>
  <section
    class="country-flag-visual-editor"
    :class="{ 'is-compact': compact }"
    :aria-busy="busy"
  >
    <button
      class="country-flag-preview"
      type="button"
      :disabled="disabled || busy || unavailable"
      :aria-label="actionLabel"
      @click="replaceFlag"
    >
      <ManagedImagePreviewSource
        v-if="previewRequest"
        :request="previewRequest"
        :revision="workspace.summary?.revision"
        :alt="`${title} · ${countryId}`"
        loading-label="正在读取旗帜"
        unavailable-label="没有可预览的旗帜"
        error-label="旗帜预览失败"
        :interactive="false"
        compact
      />
      <Flag v-else :size="30" aria-hidden="true" />
      <span class="country-flag-replace-hint">
        <ImagePlus :size="18" aria-hidden="true" />
        <span v-if="!compact">{{ actionLabel }}</span>
      </span>
    </button>
    <div v-if="!compact" class="country-flag-copy">
      <strong>{{ title }}</strong>
      <span>点击旗帜即可从资源库或本地图片替换</span>
    </div>
    <p v-if="localizedError" class="country-flag-error" role="alert">{{ localizedError }}</p>
  </section>
</template>

<style scoped>
.country-flag-visual-editor {
  display: grid;
  grid-template-columns: minmax(180px, 240px) minmax(0, 1fr);
  align-items: center;
  gap: 16px;
  padding: 16px 0;
}

.country-flag-preview {
  position: relative;
  display: grid;
  width: 100%;
  min-height: 132px;
  aspect-ratio: 16 / 10;
  place-items: center;
  overflow: hidden;
  border: 0;
  border-radius: 8px;
  background: var(--surface-inset);
  color: var(--text-muted);
}

.country-flag-preview:not(:disabled) {
  cursor: pointer;
}

.country-flag-replace-hint {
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
  transform: translateY(4px);
  transition: opacity 180ms ease, transform 180ms ease;
}

.country-flag-preview:hover .country-flag-replace-hint,
.country-flag-preview:focus-visible .country-flag-replace-hint {
  opacity: 1;
  transform: translateY(0);
}

.country-flag-preview :deep(.managed-image-preview) {
  width: 100%;
  height: 100%;
  min-height: 0;
  aspect-ratio: auto;
  border: 0;
  border-radius: inherit;
  background: transparent;
}

.country-flag-visual-editor.is-compact {
  display: block;
  width: 52px;
  padding: 0;
}

.country-flag-visual-editor.is-compact .country-flag-preview {
  width: 52px;
  min-height: 36px;
  aspect-ratio: 13 / 9;
}

.country-flag-visual-editor.is-compact .country-flag-replace-hint {
  inset: 0;
  justify-content: center;
  min-height: 0;
  padding: 0;
  border-radius: inherit;
}

.country-flag-visual-editor.is-compact .country-flag-error {
  display: none;
}

.country-flag-copy {
  display: grid;
  min-width: 0;
  gap: 4px;
}

.country-flag-copy span {
  overflow-wrap: anywhere;
}

.country-flag-copy span {
  color: var(--text-secondary);
}

.country-flag-error {
  grid-column: 1 / -1;
  margin: 0;
  color: var(--danger);
}

@media (max-width: 760px) {
  .country-flag-visual-editor {
    grid-template-columns: minmax(0, 1fr);
  }

  .country-flag-preview {
    max-width: 260px;
  }

  .country-flag-error {
    grid-column: 1 / -1;
    width: 100%;
  }
}
</style>
