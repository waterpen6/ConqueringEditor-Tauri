<script setup lang="ts">
import { Crosshair } from "@lucide/vue";
import { computed } from "vue";
import { useWorkspaceStore } from "../../stores/workspace";

const workspace = useWorkspaceStore();
const pointerLabel = computed(() => {
  const point = workspace.viewportPointer;
  return point ? `X ${Math.round(point.x)} · Y ${Math.round(point.y)}` : "X — · Y —";
});
</script>

<template>
  <span class="status-item status-item--coordinates">
    <Crosshair :size="15" aria-hidden="true" />{{ pointerLabel }}
  </span>
</template>
