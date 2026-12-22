<script setup lang="ts">
import { MousePointer2 } from "@lucide/vue";
import { useLocaleStore } from "../../stores/locale";
import { useWorkspaceStore } from "../../stores/workspace";

const locale = useLocaleStore();
const workspace = useWorkspaceStore();
</script>

<template>
  <span class="status-item status-item--selection">
    <MousePointer2 :size="15" aria-hidden="true" />
    {{ workspace.selectedMapArea ? `#${workspace.selectedMapArea.id} ${workspace.selectedMapArea.name}` : locale.t("status.no-selection") }}
  </span>
</template>
