<script setup lang="ts">
import { Boxes } from "@lucide/vue";
import { useLocaleStore } from "../../stores/locale";
import { useWorkspaceStore } from "../../stores/workspace";

const locale = useLocaleStore();
const workspace = useWorkspaceStore();
</script>

<template>
  <span class="status-item status-item--chunks">
    <Boxes :size="15" aria-hidden="true" />
    {{ locale.t("status.visible-chunks", { count: workspace.viewportChunkCount }) }}
  </span>
</template>
