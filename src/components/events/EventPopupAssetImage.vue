<script setup lang="ts">
import { computed } from "vue";
import {
  useEventAssetPreview,
  type EventAssetPreviewRequest
} from "../../composables/use-event-asset-preview";
import type { EventAssetSummary } from "../../types/contracts";

const props = defineProps<{
  path: string;
  assets: readonly EventAssetSummary[];
  importId?: string;
  revision?: number;
  alt?: string;
}>();

const asset = computed(() => {
  const path = normalize(props.path);
  if (!path) return null;
  return props.assets.find((candidate) =>
    candidate.kind === "popup-image" && normalize(candidate.relativePath) === path
  ) ?? null;
});
const request = computed<EventAssetPreviewRequest | null>(() => {
  if (!props.importId || !asset.value) return null;
  return {
    payload: { importId: props.importId, relativePath: asset.value.relativePath },
    kind: asset.value.kind
  };
});
const { url } = useEventAssetPreview(request, () => props.revision);

function normalize(value: string): string {
  return value.replace(/\\/gu, "/").toLocaleLowerCase("en-US");
}
</script>

<template>
  <img v-if="url" class="event-popup-asset-image" :src="url" :alt="alt ?? ''" draggable="false" />
</template>
