<script setup lang="ts">
import { nextTick, onScopeDispose, ref, watch } from "vue";
import { useLazyThumbnail } from "../../composables/use-lazy-thumbnail";
import { useWorkspaceStore } from "../../stores/workspace";
import { previewSessionIdentity } from "../../services/preview-revisions";
import { queryMapVisualAsset, queryMapVisualManifest } from "../../services/tauri-client";
import ManagedImagePreview from "../common/ManagedImagePreview.vue";

const props = defineProps<{
  importId: string;
  mapId: number;
  revision?: number;
  alt: string;
}>();
const emit = defineEmits<{
  "preview-open": [];
  "preview-close": [];
}>();

const url = ref<string | null>(null);
const status = ref<"loading" | "ready" | "unavailable">("loading");
const { host, active } = useLazyThumbnail("240px");
const workspace = useWorkspaceStore();
let generation = 0;
let identity = "";

watch(
  () => [props.importId, props.mapId, props.revision !== undefined,
    workspace.mapVisualRevision(props.mapId), previewSessionIdentity(), active.value] as const,
  () => {
    if (active.value) {
      void loadPreview();
      return;
    }
    generation += 1;
    releaseUrl();
    status.value = "loading";
  },
  { immediate: true }
);

onScopeDispose(() => {
  generation += 1;
  releaseUrl();
});

async function loadPreview(): Promise<void> {
  const currentGeneration = ++generation;
  const requestedImportId = props.importId;
  const requestedMapId = props.mapId;
  const requestedRevision = props.revision;
  const nextIdentity = `${previewSessionIdentity()}:${requestedImportId}:${requestedMapId}`;
  if (nextIdentity !== identity) releaseUrl();
  identity = nextIdentity;
  if (!url.value) status.value = "loading";
  if (requestedRevision === undefined) {
    status.value = "unavailable";
    return;
  }
  try {
    const manifest = await queryMapVisualManifest(requestedRevision, {
      importId: requestedImportId,
      mapId: requestedMapId
    });
    if (currentGeneration !== generation) return;
    if (!manifest.backgroundTiles.length) throw new Error("地图没有背景切片");
    const canvas = document.createElement("canvas");
    canvas.width = 360;
    canvas.height = 200;
    const context = canvas.getContext("2d", { alpha: false });
    if (!context) throw new Error("无法创建地图缩略图画布");
    const scale = Math.min(canvas.width / manifest.width, canvas.height / manifest.height);
    const offsetX = (canvas.width - manifest.width * scale) / 2;
    const offsetY = (canvas.height - manifest.height * scale) / 2;
    context.fillStyle = "#17191d";
    context.fillRect(0, 0, canvas.width, canvas.height);
    const tilesByAssetKey = new Map<
      string,
      Array<(typeof manifest.backgroundTiles)[number]>
    >();
    for (const tile of manifest.backgroundTiles) {
      const tiles = tilesByAssetKey.get(tile.assetKey) ?? [];
      tiles.push(tile);
      tilesByAssetKey.set(tile.assetKey, tiles);
    }
    await mapWithConcurrency([...tilesByAssetKey.entries()], 2, async ([assetKey, tiles]) => {
      const buffer = await queryMapVisualAsset(requestedRevision, {
        importId: requestedImportId,
        mapId: requestedMapId,
        assetKey
      });
      if (currentGeneration !== generation) throw new Error("地图缩略图请求已失效");
      const sourceUrl = URL.createObjectURL(new Blob([buffer], { type: "image/webp" }));
      const image = new Image();
      image.decoding = "async";
      image.src = sourceUrl;
      try {
        await image.decode();
        if (currentGeneration !== generation) throw new Error("地图缩略图请求已失效");
        for (const tile of tiles) {
          context.drawImage(
            image,
            tile.textureX,
            tile.textureY,
            tile.width * (tile.assetKey.endsWith("@2x.webp") ? 2 : 1),
            tile.height * (tile.assetKey.endsWith("@2x.webp") ? 2 : 1),
            offsetX + tile.x * scale,
            offsetY + tile.y * scale,
            tile.width * scale + 0.5,
            tile.height * scale + 0.5
          );
        }
      } finally {
        image.onload = null;
        image.onerror = null;
        image.removeAttribute("src");
        URL.revokeObjectURL(sourceUrl);
      }
    });
    const blob = await canvasBlob(canvas);
    if (currentGeneration !== generation) return;
    const nextUrl = URL.createObjectURL(blob);
    if (currentGeneration !== generation) {
      URL.revokeObjectURL(nextUrl);
      return;
    }
    const oldUrl = url.value;
    url.value = nextUrl;
    status.value = "ready";
    if (oldUrl) void nextTick(() => URL.revokeObjectURL(oldUrl));
  } catch {
    if (currentGeneration === generation && !url.value) status.value = "unavailable";
  }
}

async function mapWithConcurrency<T, R>(
  values: readonly T[],
  concurrency: number,
  worker: (value: T) => Promise<R>
): Promise<R[]> {
  const results = new Array<R>(values.length);
  let nextIndex = 0;
  let failed = false;
  let failure: unknown;
  await Promise.all(Array.from(
    { length: Math.min(concurrency, values.length) },
    async () => {
      while (!failed && nextIndex < values.length) {
        const index = nextIndex;
        nextIndex += 1;
        try {
          results[index] = await worker(values[index]!);
        } catch (error) {
          failed = true;
          failure = error;
        }
      }
    }
  ));
  if (failed) throw failure;
  return results;
}

function canvasBlob(canvas: HTMLCanvasElement): Promise<Blob> {
  return new Promise((resolve, reject) => {
    canvas.toBlob((blob) => {
      if (blob) resolve(blob);
      else reject(new Error("地图缩略图编码失败"));
    }, "image/png");
  });
}

function releaseUrl(): void {
  if (url.value) URL.revokeObjectURL(url.value);
  url.value = null;
}

</script>

<template>
  <span ref="host" class="map-background-thumbnail" :data-status="status">
    <ManagedImagePreview
      :src="url"
      :status="status"
      :alt="alt"
      loading-label="正在读取地图封面"
      unavailable-label="没有可预览的地图封面"
      error-label="地图封面读取失败"
      compact
      @preview-open="emit('preview-open')"
      @preview-close="emit('preview-close')"
    />
  </span>
</template>

<style scoped>
.map-background-thumbnail {
  display: grid;
  place-items: center;
}

.map-background-thumbnail :deep(.managed-image-preview) {
  width: 100%;
  height: 100%;
  min-height: 0;
  aspect-ratio: auto;
  border: 0;
  border-radius: inherit;
}
</style>
