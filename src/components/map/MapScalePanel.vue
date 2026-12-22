<script setup lang="ts">
import { SlidersHorizontal, X } from "@lucide/vue";
import { onMounted, ref } from "vue";
import { useLocaleStore } from "../../stores/locale";
import MapObjectScaleControl from "./MapObjectScaleControl.vue";
import MapResizeControl from "./MapResizeControl.vue";
import type { CanonicalMapObjectScaleProject, ImportedMapSummary } from "../../types/contracts";

defineProps<{ importId: string; map: ImportedMapSummary }>();

const emit = defineEmits<{
  close: [];
  "preview-object-scale": [configuration: CanonicalMapObjectScaleProject];
}>();
const locale = useLocaleStore();
const root = ref<HTMLElement | null>(null);

onMounted(() => root.value?.focus());
</script>

<template>
  <section
    id="map-scale-panel"
    ref="root"
    class="map-scale-panel glass-panel"
    role="dialog"
    tabindex="-1"
    :aria-label="locale.t('map.scale-panel.title')"
    @keydown.esc.stop="emit('close')"
  >
    <header class="map-scale-panel__header">
      <span class="map-scale-panel__title">
        <SlidersHorizontal :size="18" aria-hidden="true" />
        <span>
          <strong>{{ locale.t("map.scale-panel.title") }}</strong>
        </span>
      </span>
      <button
        type="button"
        :aria-label="locale.t('map.scale-panel.close')"
        :title="locale.t('map.scale-panel.close')"
        @click="emit('close')"
      >
        <X :size="17" aria-hidden="true" />
      </button>
    </header>
    <div class="map-scale-panel__body">
      <MapResizeControl :import-id="importId" :map="map" />
      <MapObjectScaleControl embedded @preview="emit('preview-object-scale', $event)" />
    </div>
  </section>
</template>
