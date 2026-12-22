<script setup lang="ts">
import { computed } from "vue";
import { useLocaleStore } from "../../stores/locale";
import type { CanonicalAssetLibraryItem } from "../../types/contracts";
import ManagedImageThumbnail from "../common/ManagedImageThumbnail.vue";

const props = defineProps<{
  item: CanonicalAssetLibraryItem;
  revision?: number;
}>();

const locale = useLocaleStore();
const request = computed(() => props.item.kind === "image"
  ? { resourceId: "global-asset-library", selector: { assetId: props.item.id, sha256: props.item.sha256 } }
  : null);
</script>

<template>
    <ManagedImageThumbnail
      class="managed-image-thumbnail--asset"
      :request="request"
      :revision="revision"
      :alt="locale.t('asset-library.preview.image-alt', { name: item.name })"
      :loading-label="locale.t('asset-library.preview.loading')"
      :unavailable-label="locale.t('asset-library.preview.unavailable')"
      :error-label="locale.t('asset-library.preview.failed')"
      :interactive="false"
    />
</template>
