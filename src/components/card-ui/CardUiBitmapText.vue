<script setup lang="ts">
import GameBitmapText from "../common/GameBitmapText.vue";
import type { CardUiImagePreviewPayload } from "../../types/contracts";

withDefaults(defineProps<{
  text: string;
  fontSize: number;
  color: string;
  request: CardUiImagePreviewPayload | null;
  revision?: number;
}>(), {
  revision: undefined
});

</script>

<template>
  <GameBitmapText
    class="card-ui-bitmap-text"
    font="num3"
    :text="text"
    :font-size="fontSize"
    :color="color"
    :request="request"
    :revision="revision"
  />
</template>
