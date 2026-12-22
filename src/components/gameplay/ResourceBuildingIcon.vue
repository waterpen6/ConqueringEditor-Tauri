<script setup lang="ts">
import { computed, ref, watch, type CSSProperties } from 'vue';
import type { ResourceBuildingDefinition, ResourceDefinition } from '../../types/gameplay-rules';
import { useManagedImagePreview } from '../../composables/use-managed-image-preview';
import { imageContentBounds } from '../../rendering/image-content-bounds';
import defaultIcon from '../../assets/resource-building-default.png';
import { resourceBuildingIcon } from '../../features/gameplay/building-level';
const props = defineProps<{ building: ResourceBuildingDefinition; resources?: readonly ResourceDefinition[]; revision?: number; level?: number }>();
const icon = computed(() => resourceBuildingIcon(props.building, props.resources, props.level));
const { url, error } = useManagedImagePreview(() => icon.value ? { resourceId: 'project-gameplay-rules', selector: { icon: icon.value } } : null, () => props.revision);
const source = computed(() => icon.value ? url.value : defaultIcon);
const crop = ref<CSSProperties>({});
watch(source, () => { crop.value = {}; });
function loaded(event: Event) {
  const image = event.target as HTMLImageElement, bounds = imageContentBounds(image);
  crop.value = { width: `${image.naturalWidth / bounds.width * 100}%`, height: `${image.naturalHeight / bounds.height * 100}%`,
    left: `${-bounds.x / bounds.width * 100}%`, top: `${-bounds.y / bounds.height * 100}%` };
}
</script>
<template>
  <span class="resource-building-icon" :class="{'has-level':level && level > 0}">
    <span class="resource-building-icon__art"><img v-if="source" :src="source" :alt="building.name" :style="level && level > 0 ? crop : {}" @load="loaded"/><span v-else :title="error ? String(error) : '正在载入建筑图标'">{{error ? '!' : '…'}}</span></span>
  </span>
</template>
<style scoped>.resource-building-icon{width:40px;height:48px;display:grid;place-items:center;flex:none;min-width:0;}.resource-building-icon__art{position:relative;overflow:hidden;width:100%;height:100%;min-height:0;}.resource-building-icon img{position:absolute;left:0;top:0;width:100%;height:100%;max-width:none;object-fit:contain;}.resource-building-icon.has-level img{object-fit:fill;}</style>
