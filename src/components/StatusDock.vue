<script setup lang="ts">
import { computed } from "vue";
import {
  shellContributionRegistry,
  type StatusItemContribution
} from "../shell-contributions";
import { useLocaleStore } from "../stores/locale";
import ShellSurfaceHost from "./ShellSurfaceHost.vue";
import ShellRegionResizer from "./ShellRegionResizer.vue";

const locale = useLocaleStore();

const statusItems = computed(() => {
  void shellContributionRegistry.revision.value;
  void locale.registryRevision;
  return shellContributionRegistry.listStatusItems();
});
const leadingItems = computed(() =>
  statusItems.value.filter((item) => item.placement === "leading")
);
const trailingItems = computed(() =>
  statusItems.value.filter((item) => item.placement === "trailing")
);

function itemLabel(item: StatusItemContribution): string {
  return item.labelKey ? locale.t(item.labelKey, {}, item.label) : item.label;
}
</script>

<template>
  <footer class="status-dock glass-panel" :aria-label="locale.t('status.label')">
    <ShellSurfaceHost
      v-for="item in leadingItems"
      :key="`${item.id}:${shellContributionRegistry.revision.value}`"
      compact
      :loader="item.component"
      :label="itemLabel(item)"
      :component-props="item.componentProps"
    />
    <span class="status-dock-spacer" />
    <ShellSurfaceHost
      v-for="item in trailingItems"
      :key="`${item.id}:${shellContributionRegistry.revision.value}`"
      compact
      :loader="item.component"
      :label="itemLabel(item)"
      :component-props="item.componentProps"
    />
    <ShellRegionResizer region="status" label="调整底部状态栏高度" />
  </footer>
</template>
