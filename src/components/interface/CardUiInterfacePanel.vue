<script setup lang="ts">
import CardUiInspector from "../card-ui/CardUiInspector.vue";
import CardUiWorkspace from "../card-ui/CardUiWorkspace.vue";
</script>

<template>
  <div class="interface-embedded-editor interface-embedded-editor--card-ui">
    <CardUiWorkspace host-module-id="interface" />
    <CardUiInspector />
  </div>
</template>
