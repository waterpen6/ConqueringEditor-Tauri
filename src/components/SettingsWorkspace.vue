<script setup lang="ts">
import { computed, nextTick, ref, watch } from "vue";
import { useModuleNavigation } from "../composables/use-module-navigation";
import ShellSurfaceHost from "./ShellSurfaceHost.vue";
import {
  createSettingsPanelNavigationTarget,
  settingsPanelIdFromNavigationTarget,
  shellContributionRegistry,
  type SettingsPanelContribution
} from "../shell-contributions";
import { useLocaleStore } from "../stores/locale";
import { useShellStore } from "../stores/shell";

const locale = useLocaleStore();
const shell = useShellStore();
const activePanelId = ref("");
const pendingFocusPanelId = ref<string | null>(null);

const panels = computed(() => {
  void shellContributionRegistry.revision.value;
  void locale.registryRevision;
  return shellContributionRegistry.listSettingsPanels();
});

const activePanel = computed(
  () => panels.value.find((panel) => panel.id === activePanelId.value) ?? panels.value[0] ?? null
);

watch(
  panels,
  (nextPanels) => {
    if (nextPanels.some((panel) => panel.id === activePanelId.value)) return;
    activePanelId.value = nextPanels[0]?.id ?? "";
  },
  { immediate: true }
);

useModuleNavigation("settings", async (target, context) => {
  const panelId = settingsPanelIdFromNavigationTarget(target);
  if (!panelId || !panels.value.some((panel) => panel.id === panelId) || !context.isCurrent()) {
    return;
  }
  activePanelId.value = panelId;
  await nextTick();
  if (!context.isCurrent() || pendingFocusPanelId.value !== panelId) return;
  document.getElementById(elementId("settings-tab", panelId))?.focus();
  pendingFocusPanelId.value = null;
});

function requestPanel(panelId: string, focusTab = false): void {
  if (!panels.value.some((panel) => panel.id === panelId)) return;
  if (activePanelId.value === panelId) {
    if (focusTab) {
      void nextTick(() => {
        document.getElementById(elementId("settings-tab", panelId))?.focus();
      });
    }
    return;
  }
  pendingFocusPanelId.value = focusTab ? panelId : null;
  if (!shell.navigateToModule("settings", createSettingsPanelNavigationTarget(panelId))) {
    pendingFocusPanelId.value = null;
  }
}

function onTabKeydown(event: KeyboardEvent, index: number): void {
  const ids = panels.value.map((panel) => panel.id);
  if (!ids.length) return;
  let nextIndex = index;
  if (event.key === "ArrowUp" || event.key === "ArrowLeft") {
    nextIndex = (index - 1 + ids.length) % ids.length;
  } else if (event.key === "ArrowDown" || event.key === "ArrowRight") {
    nextIndex = (index + 1) % ids.length;
  } else if (event.key === "Home") {
    nextIndex = 0;
  } else if (event.key === "End") {
    nextIndex = ids.length - 1;
  } else {
    return;
  }
  const nextId = ids[nextIndex];
  if (!nextId) return;
  event.preventDefault();
  requestPanel(nextId, true);
}

function panelLabel(panel: SettingsPanelContribution): string {
  return panel.labelKey ? locale.t(panel.labelKey, {}, panel.label) : panel.label;
}

function panelDescription(panel: SettingsPanelContribution): string {
  return panel.descriptionKey
    ? locale.t(panel.descriptionKey, {}, panel.description)
    : panel.description;
}

function elementId(prefix: string, panelId: string): string {
  return `${prefix}-${panelId.replaceAll(".", "-")}`;
}
</script>

<template>
  <section
    class="settings-workspace solid-surface"
    aria-labelledby="settings-title"
  >
    <header class="settings-header">
      <div>
        <p class="eyebrow">{{ locale.t("app.product.short-name") }}</p>
        <h1 id="settings-title">{{ locale.t("settings.title") }}</h1>
        <p>{{ locale.t("settings.subtitle") }}</p>
      </div>
    </header>

    <div v-if="panels.length > 0" class="settings-layout">
      <nav class="settings-tabs" role="tablist" :aria-label="locale.t('settings.title')">
        <button
          v-for="(panel, index) in panels"
          :id="elementId('settings-tab', panel.id)"
          :key="panel.id"
          type="button"
          role="tab"
          :aria-selected="activePanel?.id === panel.id"
          :aria-controls="elementId('settings-panel', panel.id)"
          :tabindex="activePanel?.id === panel.id ? 0 : -1"
          :title="panelDescription(panel)"
          :class="{ 'is-active': activePanel?.id === panel.id }"
          @click="requestPanel(panel.id)"
          @keydown="onTabKeydown($event, index)"
        >
          <component :is="panel.icon" :size="18" aria-hidden="true" />
          <span>{{ panelLabel(panel) }}</span>
        </button>
      </nav>

      <div
        v-if="activePanel"
        :id="elementId('settings-panel', activePanel.id)"
        class="settings-panel"
        :class="{
          'settings-panel--logs': activePanel.id.endsWith('.logs')
        }"
        role="tabpanel"
        :aria-labelledby="elementId('settings-tab', activePanel.id)"
        tabindex="0"
      >
        <ShellSurfaceHost
          :key="String(shellContributionRegistry.revision.value)"
          :loader="activePanel.component"
          :label="panelLabel(activePanel)"
          :component-props="activePanel.componentProps"
        />
      </div>
    </div>

    <div v-else class="empty-state settings-empty-state" role="status">
      {{ locale.t("settings.empty") }}
    </div>
  </section>
</template>
