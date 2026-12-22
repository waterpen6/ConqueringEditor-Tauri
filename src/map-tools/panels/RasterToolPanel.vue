<script setup lang="ts">
import { Paintbrush, X } from "@lucide/vue";
import { RASTER_BRUSH_SIZES } from "../../features/map-raster/model";
import type { MapToolTranslate } from "../contracts";
import type { RasterToolController } from "../controllers/raster";

defineProps<{
  controller: RasterToolController;
  translate: MapToolTranslate;
}>();

defineEmits<{
  close: [];
}>();
</script>

<template>
  <aside
    class="map-raster-control glass-map-tool"
    :class="{ 'is-error': controller.error.value }"
    :role="controller.error.value ? 'alert' : 'status'"
    aria-live="polite"
  >
    <Paintbrush :size="18" aria-hidden="true" />
    <div class="map-raster-copy">
      <strong>{{ translate("map.panel.raster.title", {}, "栅格归属") }}</strong>
      <span>{{ controller.feedback.value }}</span>
    </div>
    <div
      class="map-brush-sizes"
      role="group"
      :aria-label="translate('map.panel.raster.brush-sizes', {}, '笔刷大小')"
    >
      <button
        v-for="size in RASTER_BRUSH_SIZES"
        :key="size"
        class="map-brush-size"
        :class="{ 'is-active': controller.brushSize.value === size }"
        type="button"
        :disabled="controller.busy.value"
        :aria-pressed="controller.brushSize.value === size"
        :aria-label="
          translate(
            'map.panel.raster.brush-aria',
            { size },
            `${size} 乘 ${size} 单元笔刷`
          )
        "
        @click="controller.brushSize.value = size"
      >
        {{ size }}×{{ size }}
      </button>
    </div>
    <button
      class="icon-button"
      type="button"
      :disabled="controller.busy.value"
      :aria-label="translate('map.panel.raster.exit', {}, '退出栅格工具')"
      :title="translate('map.panel.raster.exit', {}, '退出栅格工具')"
      @click="$emit('close')"
    >
      <X :size="17" />
    </button>
  </aside>
</template>
