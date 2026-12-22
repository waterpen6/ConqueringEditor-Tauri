<script setup lang="ts">
import ModReleasePanel from "./ModReleasePanel.vue";
import AppIconPanel from "./AppIconPanel.vue";
import AppNamePanel from "./AppNamePanel.vue";

const emit = defineEmits<{ error: [message: string] }>();
</script>

<template>
  <div class="interface-app-information">
    <AppIconPanel @error="emit('error', $event)" />
    <AppNamePanel />
    <ModReleasePanel />
  </div>
</template>
