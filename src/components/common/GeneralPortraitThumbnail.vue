<script setup lang="ts">
import { computed } from "vue";
import { useLocaleStore } from "../../stores/locale";
import { useWorkspaceStore } from "../../stores/workspace";
import type { GeneralPortraitImagePreviewPayload } from "../../types/contracts";
import ManagedImageThumbnail from "./ManagedImageThumbnail.vue";

const props = defineProps<{
  name: string;
  alt?: string;
}>();

const workspace = useWorkspaceStore();
const locale = useLocaleStore();
const portrait = computed(() => workspace.generalPortraits?.portraits.find(
  (candidate) => candidate.name === props.name
) ?? null);
const request = computed<GeneralPortraitImagePreviewPayload | null>(() =>
  portrait.value?.resolvedFileName
    ? {
        resourceId: "project-general-portraits",
        selector: { name: props.name }
      }
    : null
);
const altText = computed(() => props.alt ?? locale.t(
  "general-portraits.preview.alt",
  { name: props.name },
  `${props.name} 的立绘`
));
</script>

<template>
  <ManagedImageThumbnail
    class="managed-image-thumbnail--portrait"
    :request="request"
    :revision="workspace.summary?.revision"
    :alt="altText"
    :loading-label="locale.t('general-portraits.preview.loading')"
    :unavailable-label="locale.t('general-portraits.preview.unavailable')"
    :error-label="locale.t('general-portraits.preview.failed')"
  />
</template>
