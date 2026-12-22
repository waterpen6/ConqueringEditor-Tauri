<script setup lang="ts">
import { computed, ref } from "vue";
import { X } from "@lucide/vue";
import { useWorkspaceStore } from "../../stores/workspace";
import { areaPassageNeighbors } from "../../features/maps/area-passage";
import { resolveMapCapability } from "../../stores/workspace/shared";
import type { AreaPassageMode, ImportedMapSummary } from "../../types/contracts";
import ScenarioAreaPassageSection from "../scenario/ScenarioAreaPassageSection.vue";

const props = defineProps<{ importId: string; map: ImportedMapSummary; areaId: number; previewError?: string }>();
const emit = defineEmits<{ close: []; preview: [areaId: number | null] }>();
const workspace = useWorkspaceStore();
const error = ref("");
const artifact = computed(() => workspace.projectArtifactsById[props.importId] ?? workspace.importedArtifact);
const map = computed(() => artifact.value?.maps.find(map => map.mapId === props.map.mapId) ?? props.map);
const neighbors = computed(() => areaPassageNeighbors(map.value, props.areaId));
const areaIds = computed(() => Object.keys(map.value.adjacency ?? {}).map(Number));
const capability = computed(() => artifact.value ? resolveMapCapability(artifact.value, map.value, "topology-physical-edit") : null);
const disabled = computed(() => capability.value?.status !== "supported" || Boolean(workspace.busyAction));
async function save(operation: () => Promise<boolean>): Promise<void> {
  const session = workspace.projectSessionGeneration;
  error.value = "";
  try {
    const saved = await operation();
    if (!saved && session === workspace.projectSessionGeneration) error.value = workspace.topologyEditError || workspace.areaEditError || "地块链接保存失败。";
  } catch (cause) {
    if (session === workspace.projectSessionGeneration) error.value = cause instanceof Error ? cause.message : "地块链接保存失败。";
  }
}
function link(to: number, mode: AreaPassageMode | null): void {
  if (disabled.value) return;
  void save(() => workspace.setAreaLink(props.importId, map.value.mapId, props.areaId, to, mode));
}
function cost(from: number, to: number, value: number | null): void {
  if (disabled.value) return;
  void save(() => workspace.updateSelectedArea({ entryCost: { fromAreaId: from, cost: value } },
    { importId: props.importId, mapId: map.value.mapId, areaId: to }));
}
</script>

<template>
  <aside class="map-area-links-panel glass-panel" aria-label="地图地块链接">
    <button type="button" class="icon-button map-area-links-panel__close" aria-label="关闭地块链接" @click="emit('close')"><X :size="19" /></button>
    <div class="map-area-links-panel__scroll">
      <h2>地块 #{{ areaId }}</h2>
      <ScenarioAreaPassageSection :area-id="areaId" :area-ids="areaIds" :neighbors="neighbors" :disabled="disabled" :link-disabled="disabled"
        :visible="true" :show-overlay-control="false" :reason="capability?.status !== 'supported' ? capability?.message ?? '当前地图不支持链接编辑' : ''"
        :error="error || previewError || ''" @link="link" @change="link" @cost="cost" @preview="emit('preview', $event)" />
    </div>
  </aside>
</template>

<style scoped>
.map-area-links-panel { position: absolute; z-index: 18; top: 70px; right: 18px; width: min(360px, calc(100% - 36px)); max-height: calc(100% - 88px); display: flex; min-height: 0; border: 1px solid var(--border-subtle); border-radius: var(--radius-panel); }
.map-area-links-panel__scroll { overflow: auto; min-height: 0; width: 100%; padding-block: 18px; }
.map-area-links-panel h2 { margin: 0 66px 16px 22px; font-size: 1rem; color: var(--text-primary); }
.map-area-links-panel__close { position: absolute; right: 10px; top: 8px; z-index: 2; width: 40px; height: 40px; background: var(--surface-solid); }
</style>
