<script setup lang="ts">
import MainHudInspector from "../main-hud/MainHudInspector.vue";
import RoundStartUiWorkspace from "../main-hud/RoundStartUiWorkspace.vue";
</script>

<template>
  <div class="interface-embedded-editor interface-embedded-editor--main-hud">
    <RoundStartUiWorkspace host-module-id="interface" />
    <MainHudInspector round-popup />
  </div>
</template>
