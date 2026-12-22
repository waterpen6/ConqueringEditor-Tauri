<script setup lang="ts">
import ManagedImageThumbnail from "./ManagedImageThumbnail.vue";
import type { ManagedImagePreviewPayload } from "../../types/contracts";

withDefaults(defineProps<{
  request: ManagedImagePreviewPayload<object> | null;
  revision?: number;
  alt: string;
  eager?: boolean;
  interactive?: boolean;
  replaceable?: boolean;
  replaceBusy?: boolean;
  replaceLabel?: string;
}>(), {
  interactive: true,
  replaceable: false,
  replaceBusy: false,
  replaceLabel: ""
});

const emit = defineEmits<{
  replace: [];
}>();
</script>

<template>
  <ManagedImageThumbnail
    class="managed-image-thumbnail--scenario"
    :request="request"
    :revision="revision"
    :alt="alt"
    loading-label="正在读取剧本缩略图"
    unavailable-label="没有可预览的剧本图片"
    error-label="剧本缩略图读取失败"
    :eager="eager"
    :interactive="interactive"
    :replaceable="replaceable"
    :replace-busy="replaceBusy"
    :replace-label="replaceLabel"
    @replace="emit('replace')"
  />
</template>
