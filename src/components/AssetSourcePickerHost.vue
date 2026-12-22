<script setup lang="ts">
import {
  FilePlus2,
  Image as ImageIcon,
  Library,
  Music2,
  Search,
  Volume2,
  X
} from "@lucide/vue";
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { useDialogFocus } from "../composables/use-dialog-focus";
import { useExclusiveBodyDialog } from "../composables/use-exclusive-body-dialog";
import {
  assetSourcePickerController
} from "../services/asset-source-picker";
import { selectLocalFile } from "../services/native-dialog";
import {
  isTauriRuntime,
  queryAssetLibraryItem,
  resolveAssetLibraryItemSource
} from "../services/tauri-client";
import { useLocaleStore } from "../stores/locale";
import { useGlobalAssetLibraryStore } from "../stores/global-asset-library";
import type { CanonicalAssetLibraryItem } from "../types/contracts";
import ManagedImagePreview from "./common/ManagedImagePreview.vue";
import ManagedImagePreviewSource from "./common/ManagedImagePreviewSource.vue";

type PreviewStatus = "idle" | "loading" | "ready" | "error" | "unavailable";

const library = useGlobalAssetLibraryStore();
void library.load();
const locale = useLocaleStore();
const nativeRuntime = isTauriRuntime();
const pending = computed(() => assetSourcePickerController.pending.value);
const request = computed(() => pending.value?.request ?? null);
const backdropRef = ref<HTMLDialogElement | null>(null);
const dialogRef = ref<HTMLElement | null>(null);
const searchInputRef = ref<HTMLInputElement | null>(null);
const searchQuery = ref("");
const selectedAssetId = ref<string | null>(null);
const localError = ref("");
const resolving = ref(false);
const previewStatus = ref<PreviewStatus>("idle");
const previewUrl = ref<string | null>(null);
const managedPreviewStatus = computed(() =>
  previewStatus.value === "idle" ? "unavailable" : previewStatus.value
);
let previewSequence = 0;

const { trapFocus } = useDialogFocus(dialogRef, () => searchInputRef.value);
useExclusiveBodyDialog(backdropRef);

onMounted(() => {
  if (backdropRef.value && !backdropRef.value.open) backdropRef.value.showModal();
});

const acceptedExtensions = computed(() => new Set(request.value?.extensions ?? []));
const items = computed(() => {
  const activeRequest = request.value;
  if (!activeRequest) return [];
  const query = searchQuery.value.trim().toLocaleLowerCase();
  return [...(library.project?.items ?? [])]
    .filter((item) => activeRequest.libraryKinds.includes(item.kind))
    .filter((item) => acceptedExtensions.value.has(fileExtension(item.path)))
    .filter((item) => !query
      || item.name.toLocaleLowerCase().includes(query)
      || item.mimeType.toLocaleLowerCase().includes(query))
    .sort((left, right) => left.name.localeCompare(right.name, locale.locale));
});
const selectedAsset = computed(() => items.value.find(
  (item) => item.id === selectedAssetId.value
) ?? null);
const groupName = computed(() => selectedAsset.value
  ? assetGroupName(selectedAsset.value)
  : locale.t("asset-library.group.ungrouped")
);
const busy = computed(() => resolving.value || library.loading);
const errorMessage = computed(() => localError.value || (
  library.errorMessage
    ? locale.localizeMessage(library.errorMessage)
    : ""
));

function assetGroupName(item: CanonicalAssetLibraryItem): string {
  const groupId = item.groupId;
  if (!groupId) return locale.t("asset-library.group.ungrouped");
  return library.project?.groups.find((group) => group.id === groupId)?.name
    ?? locale.t("asset-library.group.ungrouped");
}

watch(items, (next) => {
  if (selectedAssetId.value && next.some((item) => item.id === selectedAssetId.value)) return;
  selectedAssetId.value = next[0]?.id ?? null;
}, { immediate: true });

watch(
  [() => selectedAsset.value?.id, () => selectedAsset.value?.sha256],
  async ([id], previous) => {
    const item = selectedAsset.value;
    const revision = library.revision;
    const sequence = ++previewSequence;
    if (!item || id !== previous?.[0]) {
      replacePreviewUrl(null);
      previewStatus.value = item ? "loading" : "idle";
    }
    if (!item) return;
    if (!nativeRuntime || revision === undefined) {
      previewStatus.value = "unavailable";
      return;
    }
    try {
      const response = await queryAssetLibraryItem(
        revision,
        { importId: "global-asset-library", assetId: item.id },
        item
      );
      const url = URL.createObjectURL(new Blob([response.buffer], { type: response.mimeType }));
      if (sequence !== previewSequence) {
        URL.revokeObjectURL(url);
        return;
      }
      replacePreviewUrl(url);
      previewStatus.value = "ready";
    } catch {
      if (sequence === previewSequence) previewStatus.value = "error";
    }
  },
  { immediate: true }
);

onBeforeUnmount(() => {
  previewSequence += 1;
  replacePreviewUrl(null);
  if (backdropRef.value?.open) backdropRef.value.close();
});

function replacePreviewUrl(next: string | null): void {
  if (previewUrl.value) URL.revokeObjectURL(previewUrl.value);
  previewUrl.value = next;
}

function fileExtension(path: string): string {
  const separator = path.lastIndexOf(".");
  return separator >= 0 ? path.slice(separator + 1).toLocaleLowerCase() : "";
}

function selectAsset(item: CanonicalAssetLibraryItem): void {
  selectedAssetId.value = item.id;
  localError.value = "";
}

function canPersistExtension(extension: string): boolean {
  if (request.value?.importKind === "image") {
    return ["png", "jpg", "jpeg", "webp"].includes(extension);
  }
  return ["mp3", "wav"].includes(extension);
}

async function chooseLocal(): Promise<void> {
  const activeRequest = request.value;
  if (!activeRequest || busy.value || !nativeRuntime) return;
  resolving.value = true;
  localError.value = "";
  try {
    const sourcePath = await selectLocalFile(activeRequest.title, [{
      name: activeRequest.filterName,
      extensions: [...activeRequest.extensions]
    }]);
    if (!sourcePath) return;
    const extension = fileExtension(sourcePath);
    if (activeRequest.persistLocal === false || !canPersistExtension(extension)) {
      assetSourcePickerController.select(sourcePath);
      return;
    }

    if (!await library.load()) return;
    const priorIds = new Set(library.project?.items.map((item) => item.id) ?? []);
    if (!await library.mutate({
      type: "importFiles",
      sourcePaths: [sourcePath],
      kind: activeRequest.importKind,
      groupId: null
    })) return;
    const imported = library.project?.items.find((item) => !priorIds.has(item.id));
    if (!imported) {
      localError.value = locale.t("asset-library.picker.error.import-result");
      return;
    }
    selectedAssetId.value = imported.id;
  } catch (error) {
    localError.value = error instanceof Error ? error.message : String(error);
  } finally {
    resolving.value = false;
  }
}

async function chooseLibraryItem(item = selectedAsset.value): Promise<void> {
  const revision = library.revision;
  if (!item || revision === undefined || busy.value || !nativeRuntime) return;
  resolving.value = true;
  localError.value = "";
  try {
    const sourcePath = await resolveAssetLibraryItemSource(revision, {
      importId: "global-asset-library",
      assetId: item.id
    });
    assetSourcePickerController.select(sourcePath);
  } catch (error) {
    localError.value = error instanceof Error ? error.message : String(error);
  } finally {
    resolving.value = false;
  }
}

function cancel(): void {
  if (!busy.value) assetSourcePickerController.cancel();
}
</script>

<template>
  <Teleport to="body">
    <dialog
      ref="backdropRef"
      class="asset-picker-backdrop"
      @cancel.prevent="cancel"
      @click.self="cancel"
    >
      <section
        ref="dialogRef"
        class="asset-picker-dialog glass-modal"
        role="dialog"
        aria-modal="true"
        aria-labelledby="asset-picker-title"
        :aria-busy="busy"
        tabindex="-1"
        @keydown.stop="trapFocus"
        @keydown.esc.prevent.stop="cancel"
      >
        <header class="asset-picker-header">
          <div>
            <p class="eyebrow">{{ locale.t("asset-library.picker.eyebrow") }}</p>
            <h2 id="asset-picker-title">{{ request?.title }}</h2>
          </div>
          <button class="icon-button" type="button" :disabled="busy" :title="locale.t('asset-library.picker.cancel')" :aria-label="locale.t('asset-library.picker.cancel')" @click="cancel"><X :size="19" aria-hidden="true" /></button>
        </header>

        <div class="asset-picker-toolbar">
          <label>
            <Search :size="17" aria-hidden="true" />
            <span class="visually-hidden">{{ locale.t("asset-library.picker.search") }}</span>
            <input ref="searchInputRef" v-model="searchQuery" type="search" :placeholder="locale.t('asset-library.picker.search-placeholder')" />
          </label>
          <button class="button button--primary" type="button" :disabled="busy || !nativeRuntime" @click="chooseLocal"><FilePlus2 :size="17" aria-hidden="true" />{{ locale.t("asset-library.picker.import-local") }}</button>
        </div>

        <div class="asset-picker-body">
          <div class="asset-picker-list" role="listbox" :aria-label="locale.t('asset-library.picker.library-list')">
            <p v-if="items.length === 0" class="asset-picker-empty"><Library :size="26" aria-hidden="true" />{{ locale.t("asset-library.picker.empty") }}</p>
            <button
              v-for="item in items"
              v-else
              :key="item.id"
              type="button"
              role="option"
              :aria-selected="selectedAssetId === item.id"
              :class="{ 'is-active': selectedAssetId === item.id }"
              @click="selectAsset(item)"
            >
              <span aria-hidden="true"><ImageIcon v-if="item.kind === 'image'" :size="18" /><Volume2 v-else-if="item.kind === 'sound'" :size="18" /><Music2 v-else :size="18" /></span>
              <span><strong>{{ item.name }}</strong><small>{{ assetGroupName(item) }}</small></span>
            </button>
          </div>

          <section class="asset-picker-preview" aria-live="polite">
            <template v-if="selectedAsset">
              <header><div><p class="eyebrow">{{ locale.t("asset-library.picker.preview") }}</p><h3>{{ selectedAsset.name }}</h3></div><small>{{ groupName }}</small></header>
              <div class="asset-picker-comparison" :class="{ 'has-comparison': request?.comparison && selectedAsset.kind === 'image' }">
                <div v-if="request?.comparison && selectedAsset.kind === 'image'" class="asset-picker-comparison-item">
                  <span>{{ request.comparison.label }}</span>
                  <div class="asset-picker-preview-stage">
                    <ManagedImagePreviewSource
                      :request="request.comparison.request"
                      :revision="request.comparison.revision"
                      alt="当前卡片效果"
                      loading-label="正在读取当前效果"
                      unavailable-label="当前效果不可用"
                      error-label="当前效果读取失败"
                    />
                  </div>
                </div>
                <div class="asset-picker-comparison-item">
                  <span v-if="request?.comparison && selectedAsset.kind === 'image'">新图片</span>
                  <div class="asset-picker-preview-stage">
                    <ManagedImagePreview
                      v-if="selectedAsset.kind === 'image'"
                      :src="previewUrl"
                      :status="managedPreviewStatus"
                      :alt="locale.t('asset-library.preview.image-alt', { name: selectedAsset.name })"
                      :loading-label="locale.t('asset-library.preview.loading')"
                      :unavailable-label="locale.t('asset-library.preview.unavailable')"
                      :error-label="locale.t('asset-library.preview.failed')"
                    />
                    <template v-else>
                      <span v-if="previewStatus === 'loading'">{{ locale.t("asset-library.preview.loading") }}</span>
                      <span v-else-if="previewStatus === 'error'">{{ locale.t("asset-library.preview.failed") }}</span>
                      <span v-else-if="previewStatus === 'unavailable'">{{ locale.t("asset-library.preview.unavailable") }}</span>
                      <audio v-else-if="previewStatus === 'ready' && previewUrl" :src="previewUrl" controls preload="metadata" />
                    </template>
                  </div>
                </div>
              </div>
            </template>
            <p v-else class="asset-picker-empty">{{ locale.t("asset-library.picker.no-selection") }}</p>
          </section>
        </div>

        <p v-if="errorMessage" class="asset-picker-error" role="alert">{{ errorMessage }}</p>
        <footer class="asset-picker-footer">
          <button class="button button--quiet" type="button" :disabled="busy" @click="cancel">{{ locale.t("asset-library.picker.cancel") }}</button>
          <button class="button button--primary" type="button" :disabled="!selectedAsset || busy || !nativeRuntime" @click="chooseLibraryItem()"><Library :size="17" aria-hidden="true" />{{ locale.t("asset-library.picker.use-selected") }}</button>
        </footer>
      </section>
    </dialog>
  </Teleport>
</template>
