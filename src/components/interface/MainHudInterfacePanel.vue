<script setup lang="ts">
import MainHudInspector from "../main-hud/MainHudInspector.vue";
import MainHudWorkspace from "../main-hud/MainHudWorkspace.vue";
</script>

<template>
  <div class="interface-embedded-editor interface-embedded-editor--main-hud">
    <MainHudWorkspace host-module-id="interface" />
    <MainHudInspector />
  </div>
</template>
