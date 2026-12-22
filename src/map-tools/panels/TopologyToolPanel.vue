<script setup lang="ts">
import { AlertTriangle, Route, X } from "@lucide/vue";
import type { MapToolTranslate } from "../contracts";
import type { TopologyToolController } from "../controllers/topology";

defineProps<{
  controller: TopologyToolController;
  translate: MapToolTranslate;
}>();

defineEmits<{
  close: [];
}>();
</script>

<template>
  <aside
    v-if="controller.feedback.value"
    class="map-tool-feedback glass-map-tool"
    :class="{ 'is-error': controller.error.value }"
    :role="controller.error.value ? 'alert' : 'status'"
    aria-live="polite"
  >
    <AlertTriangle v-if="controller.error.value" :size="17" aria-hidden="true" />
    <Route v-else :size="17" aria-hidden="true" />
    <span>{{ controller.feedback.value }}</span>
    <button
      class="icon-button"
      type="button"
      :disabled="controller.busy.value"
      :aria-label="translate('map.panel.topology.exit', {}, '退出邻接工具')"
      :title="translate('map.panel.topology.exit', {}, '退出邻接工具')"
      @click="$emit('close')"
    >
      <X :size="17" />
    </button>
  </aside>
</template>
