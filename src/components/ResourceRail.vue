<script setup lang="ts">
import { computed } from "vue";
import type { EditorModuleContribution } from "../modules";
import { useLocaleStore } from "../stores/locale";
import { useShellStore } from "../stores/shell";
import ShellRegionResizer from "./ShellRegionResizer.vue";

const shell = useShellStore();
const locale = useLocaleStore();
const primaryWorkspaceOrder = new Map([
  ["map", 0],
  ["campaign", 1],
  ["conquest", 2]
]);
const visibleModules = computed(() => shell.modules
  .map((item, index) => ({ item, index }))
  .sort((left, right) => {
    const leftPriority = primaryWorkspaceOrder.get(left.item.id);
    const rightPriority = primaryWorkspaceOrder.get(right.item.id);
    if (leftPriority !== undefined || rightPriority !== undefined) {
      return (leftPriority ?? primaryWorkspaceOrder.size)
        - (rightPriority ?? primaryWorkspaceOrder.size);
    }
    return left.index - right.index;
  })
  .map(({ item }) => item));

function moduleLabel(module: EditorModuleContribution): string {
  return module.labelKey ? locale.t(module.labelKey, {}, module.label) : module.label;
}

function isModuleActive(module: EditorModuleContribution): boolean {
  return shell.activeModuleId === module.id;
}

function activateModule(module: EditorModuleContribution): void {
  shell.activateModule(module.id);
}
</script>

<template>
  <nav
    id="resource-navigation"
    class="resource-rail glass-panel"
    :class="{ 'is-collapsed': !shell.navigationIsDrawer && shell.navigationCollapsed }"
    :aria-label="locale.t('navigation.label')"
    :inert="shell.navigationIsDrawer && !shell.navigationOpen"
    :aria-hidden="shell.navigationIsDrawer && !shell.navigationOpen ? 'true' : undefined"
  >
    <div class="resource-rail-scroll">
      <div
        v-for="item in visibleModules"
        :key="item.id"
        class="rail-module-entry"
        :class="{ 'is-active': isModuleActive(item) }"
      >
        <button
          class="rail-item"
          :class="{ 'rail-item--active': isModuleActive(item) }"
          type="button"
          :aria-current="isModuleActive(item) ? 'page' : undefined"
          :aria-label="moduleLabel(item)"
          :title="shell.navigationCollapsed && !shell.navigationIsDrawer ? moduleLabel(item) : undefined"
          @click="activateModule(item)"
        >
          <component :is="item.icon" :size="19" aria-hidden="true" />
          <span>
            <strong>{{ moduleLabel(item) }}</strong>
          </span>
        </button>
      </div>
    </div>
    <ShellRegionResizer
      v-if="!shell.navigationIsDrawer && !shell.navigationCollapsed"
      region="navigation"
      label="调整左侧导航宽度"
    />
  </nav>
</template>
