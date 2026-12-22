<script setup lang="ts">
import { computed } from 'vue';
import { useWorkspaceStore } from '../../stores/workspace';
import { useManagedImagePreview } from '../../composables/use-managed-image-preview';
import { useLazyThumbnail } from '../../composables/use-lazy-thumbnail';
import type { ResourceBuildingDefinition } from '../../types/gameplay-rules';
import defaultFrame from '../../assets/resource-card-development.png';
import defaultArtwork from '../../assets/resource-building-default.png';
const props = defineProps<{ building: ResourceBuildingDefinition }>();
const workspace = useWorkspaceStore();
const { host, active } = useLazyThumbnail();
const atlas = computed(() => workspace.countryVisuals?.atlases.find(a => a.descriptorFile === 'cardtex_hd.xml'));
const common = computed(() => atlas.value?.sprites.find(s => s.name === 'card_common.png'));
const frame = computed(() => atlas.value?.sprites.find(s => s.name === 'card_template_development.png'));
const artworkName = computed(() => props.building.cardImage || props.building.levels[0]?.icon || props.building.icon
  || workspace.gameplayRules?.resources?.find(r => r.id === props.building.resource)?.icon || '');
const commonPreview = useManagedImagePreview(() => active.value && common.value
  ? { resourceId: 'project-country-visuals', selector: { descriptorFile: 'cardtex_hd.xml', spriteName: common.value.name } } : null,
  () => workspace.summary?.revision);
const framePreview = useManagedImagePreview(() => active.value && frame.value
  ? { resourceId: 'project-country-visuals', selector: { descriptorFile: 'cardtex_hd.xml', spriteName: frame.value.name } } : null,
  () => workspace.summary?.revision);
const artworkPreview = useManagedImagePreview(() => active.value && artworkName.value
  ? { resourceId: 'project-gameplay-rules', selector: { icon: artworkName.value } } : null,
  () => workspace.summary?.revision);
const frameUrl = computed(() => frame.value ? framePreview.url.value : defaultFrame);
const artworkUrl = computed(() => artworkName.value ? artworkPreview.url.value : defaultArtwork);
const error = computed(() => commonPreview.error.value || framePreview.error.value || artworkPreview.error.value);
const ready = computed(() => commonPreview.url.value && frameUrl.value && artworkUrl.value);
const layout = computed(() => {
  const base = common.value;
  
  const x = (base?.referenceX ?? 6) - (frame.value?.referenceX ?? 0);
  const y = 14 + (base?.referenceY ?? 12) - (frame.value?.referenceY ?? 0);
  const faceWidth = frame.value?.width ?? 202, faceHeight = frame.value?.height ?? 234;
  const left = Math.min(0, x), top = Math.min(0, y);
  const width = Math.max(base?.width ?? 221, x + faceWidth) - left;
  const height = Math.max(base?.height ?? 324, y + faceHeight) - top;
  return { x, y, width, height, viewBox: `${left} ${top} ${width} ${height}`, sx: faceWidth / 202, sy: faceHeight / 234 };
});
const titleSize = computed(() => Math.min(18, 180 / Math.max(1, Array.from(props.building.name)
  .reduce((sum, char) => sum + (/^[\x00-\x7f]$/.test(char) ? .66 : 1), 0))));
</script>
<template>
  <span ref="host" class="resource-building-card managed-image-thumbnail--card" :title="error ? String(error) : building.name">
    <svg v-if="ready" :viewBox="layout.viewBox" :style="{aspectRatio:`${layout.width}/${layout.height}`}" role="img" :aria-label="`${building.name}卡牌`">
      <image :href="commonPreview.url.value!" x="0" y="0" :width="common?.width ?? 221" :height="common?.height ?? 324"/>
      <g :transform="`translate(${layout.x} ${layout.y}) scale(${layout.sx} ${layout.sy})`">
        <image :href="frameUrl!" width="202" height="234"/>
        <image :href="artworkUrl!" x="14" y="28" width="174" height="192" preserveAspectRatio="xMidYMid meet"/>
        <text x="101" y="12" text-anchor="middle" dominant-baseline="central" :font-size="titleSize" class="resource-card-title">{{building.name}}</text>
      </g>
    </svg>
    <span v-else class="resource-card-state" :role="error ? 'alert' : 'status'">{{error ? '卡片读取失败' : common ? '加载卡片' : '等待卡牌素材'}}</span>
  </span>
</template>
<style scoped>
.resource-building-card{display:grid;place-items:center;min-width:0;min-height:0;overflow:hidden;}
.resource-building-card>svg{display:block;width:100%;height:100%;max-width:100%;max-height:100%;overflow:hidden;}
.resource-card-title{font-family:Georgia,'Noto Serif SC','SimSun',serif;font-weight:800;fill:#f8e2a6;stroke:#593716;stroke-width:1.8;stroke-linejoin:round;paint-order:stroke fill;}
.resource-card-state{padding:6px;text-align:center;font-size:11px;color:var(--text-muted);}
</style>
