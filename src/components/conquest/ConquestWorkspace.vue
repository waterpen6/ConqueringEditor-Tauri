<script setup lang="ts">
import ScenarioCatalogWorkspace from "../scenario/ScenarioCatalogWorkspace.vue";
</script>

<template>
  <section class="conquest-workspace">
    <ScenarioCatalogWorkspace mode="conquest" streamlined />
  </section>
</template>

<style scoped>
.conquest-workspace {
  width: 100%;
  height: 100%;
  min-width: 0;
  min-height: 0;
  overflow-x: hidden;
  overflow-y: auto;
  scrollbar-gutter: stable;
}
</style>
