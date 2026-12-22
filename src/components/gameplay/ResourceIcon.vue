<script setup lang="ts">
import { Diamond } from "@lucide/vue";
import ManagedImagePreviewSource from "../common/ManagedImagePreviewSource.vue";
defineProps<{ icon: string; name: string; revision?: number }>();
</script>
<template>
  <span class="resource-icon">
    <ManagedImagePreviewSource v-if="icon" :request="{ resourceId: 'project-gameplay-rules', selector: { icon } }" :revision="revision" :alt="name" loading-label="加载图标" unavailable-label="图标不可用" error-label="图标读取失败" :interactive="false" compact />
    <Diamond v-else :size="22" role="img" :aria-label="`${name}默认图标`" />
  </span>
</template>
<style scoped>.resource-icon { display:inline-flex;width:32px;height:32px;align-items:center;justify-content:center;flex:none;color:var(--accent); }.resource-icon :deep(.managed-image-preview){width:100%;height:100%;min-width:0;min-height:0;}.resource-icon :deep(img){max-width:100%;max-height:100%;object-fit:contain;}</style>
