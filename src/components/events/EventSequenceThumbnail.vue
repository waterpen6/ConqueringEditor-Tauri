<script setup lang="ts">
import { computed } from "vue";
import { useLazyThumbnail } from "../../composables/use-lazy-thumbnail";
import {
  useEventAssetPreview,
  type EventAssetPreviewRequest
} from "../../composables/use-event-asset-preview";
import type { EventAssetSummary } from "../../types/contracts";
import ManagedImagePreview from "../common/ManagedImagePreview.vue";

const props = defineProps<{
  asset: EventAssetSummary | null;
  importId?: string;
  revision?: number;
  alt: string;
}>();

const { host, active } = useLazyThumbnail("160px");
const request = computed<EventAssetPreviewRequest | null>(() => {
  const asset = props.asset;
  const importId = props.importId;
  if (!active.value || !importId || !asset) return null;
  return {
    payload: { importId, relativePath: asset.relativePath },
    kind: asset.kind
  };
});
const { url, status } = useEventAssetPreview(request, () => props.revision);
</script>

<template>
  <span ref="host" class="event-sequence-thumbnail">
    <ManagedImagePreview
      :src="url"
      :status="status"
      :alt="alt"
      loading-label="正在读取"
      unavailable-label="无预览"
      error-label="预览失败"
      compact
    />
  </span>
</template>
