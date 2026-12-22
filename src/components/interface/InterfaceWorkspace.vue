<script setup lang="ts">
import { AlertTriangle } from "@lucide/vue";
import { computed, nextTick, ref, watch } from "vue";
import { useModuleNavigation } from "../../composables/use-module-navigation";
import {
  CARD_UI_INTERFACE_VIEW_ID,
  createInterfaceViewNavigationTarget,
  interfacePanelRegistry,
  interfaceViewIdFromNavigationTarget,
  INTERFACE_MAIN_MENU_VIEW_ID,
  MAIN_HUD_INTERFACE_VIEW_ID,
  ROUND_START_UI_INTERFACE_VIEW_ID,
  PAUSE_POPUP_INTERFACE_VIEW_ID,
  SAVE_SCREEN_INTERFACE_VIEW_ID,
  COMMANDER_SCREEN_INTERFACE_VIEW_ID,
  OPTIONS_SCREEN_INTERFACE_VIEW_ID,
  COUNTRY_SELECT_INTERFACE_VIEW_ID,
  FLOATING_OVERLAY_INTERFACE_VIEW_ID,
  LOADING_SCREEN_INTERFACE_VIEW_ID,
  VICTORY_RESULT_INTERFACE_VIEW_ID,
  CAMPAIGN_VICTORY_CONDITIONS_INTERFACE_VIEW_ID
} from "../../interface-panels";
import { useLocaleStore } from "../../stores/locale";
import { useShellStore } from "../../stores/shell";
import { useWorkspaceStore } from "../../stores/workspace";
import InterfacePanelHost from "./InterfacePanelHost.vue";
import InterfaceGamePreview from "./InterfaceGamePreview.vue";

const workspace = useWorkspaceStore();
const locale = useLocaleStore();
const shell = useShellStore();
const dialogError = ref("");
const activeViewId = ref(INTERFACE_MAIN_MENU_VIEW_ID);
const pendingFocusViewId = ref<string | null>(null);
const EDITOR_PANEL_IDS = new Set([
  "interface.conquest-victory-conditions",
  CARD_UI_INTERFACE_VIEW_ID,
  MAIN_HUD_INTERFACE_VIEW_ID,
  ROUND_START_UI_INTERFACE_VIEW_ID,
  PAUSE_POPUP_INTERFACE_VIEW_ID,
  SAVE_SCREEN_INTERFACE_VIEW_ID,
  COMMANDER_SCREEN_INTERFACE_VIEW_ID,
  OPTIONS_SCREEN_INTERFACE_VIEW_ID,
  COUNTRY_SELECT_INTERFACE_VIEW_ID,
  FLOATING_OVERLAY_INTERFACE_VIEW_ID,
  LOADING_SCREEN_INTERFACE_VIEW_ID,
  VICTORY_RESULT_INTERFACE_VIEW_ID,
  CAMPAIGN_VICTORY_CONDITIONS_INTERFACE_VIEW_ID
]);
const anyBusy = computed(() => Boolean(workspace.busyAction));
const panels = computed(() => {
  void interfacePanelRegistry.revision.value;
  return interfacePanelRegistry.list();
});
const supportPanels = computed(() =>
  panels.value.filter((panel) => panel.navigation !== false)
);
const activeSupportPanel = computed(() =>
  supportPanels.value.find((panel) => panel.id === activeViewId.value) ?? null
);
const viewIds = computed(() => [
  INTERFACE_MAIN_MENU_VIEW_ID,
  ...supportPanels.value.map((panel) => panel.id)
]);
const localizedError = computed(() => {
  if (dialogError.value) return dialogError.value;
  return workspace.interfaceEditMessage
    ? locale.localizeMessage(workspace.interfaceEditMessage)
    : "";
});

watch(
  () => supportPanels.value.map((panel) => panel.id).join("|"),
  () => {
    if (!viewIds.value.includes(activeViewId.value)) {
      activeViewId.value = INTERFACE_MAIN_MENU_VIEW_ID;
    }
  },
  { immediate: true }
);

useModuleNavigation("interface", async (target, context) => {
  const viewId = interfaceViewIdFromNavigationTarget(target);
  if (!viewId || !viewIds.value.includes(viewId) || !context.isCurrent()) return;
  activeViewId.value = viewId;
  await nextTick();
  if (!context.isCurrent() || pendingFocusViewId.value !== viewId) return;
  document.getElementById(`interface-view-tab-${viewId}`)?.focus();
  pendingFocusViewId.value = null;
});

function requestView(viewId: string, focusTab = false): void {
  if (!viewIds.value.includes(viewId)) return;
  if (activeViewId.value === viewId) {
    if (focusTab) void nextTick(() => {
      document.getElementById(`interface-view-tab-${viewId}`)?.focus();
    });
    return;
  }
  pendingFocusViewId.value = focusTab ? viewId : null;
  if (!shell.navigateToModule(
    "interface",
    createInterfaceViewNavigationTarget(viewId)
  )) {
    pendingFocusViewId.value = null;
  }
}

function isEditorPanel(panelId: string): boolean {
  return EDITOR_PANEL_IDS.has(panelId);
}

function onTabKeydown(event: KeyboardEvent, index: number): void {
  const ids = viewIds.value;
  if (!ids.length) return;
  let nextIndex = index;
  if (event.key === "ArrowLeft") nextIndex = (index - 1 + ids.length) % ids.length;
  else if (event.key === "ArrowRight") nextIndex = (index + 1) % ids.length;
  else if (event.key === "Home") nextIndex = 0;
  else if (event.key === "End") nextIndex = ids.length - 1;
  else return;
  const nextId = ids[nextIndex];
  if (!nextId) return;
  event.preventDefault();
  requestView(nextId, true);
}
</script>

<template>
  <section
    class="interface-workspace solid-surface"
    :class="{ 'has-embedded-editor': activeSupportPanel && isEditorPanel(activeSupportPanel.id) }"
    :aria-busy="anyBusy"
    :aria-label="locale.t('interface.workspace.title')"
  >
    <nav class="interface-workspace-tabs" role="tablist" aria-label="界面与应用资源">
      <button
        :id="`interface-view-tab-${INTERFACE_MAIN_MENU_VIEW_ID}`"
        type="button"
        role="tab"
        :aria-controls="`interface-view-panel-${INTERFACE_MAIN_MENU_VIEW_ID}`"
        :aria-selected="activeViewId === INTERFACE_MAIN_MENU_VIEW_ID"
        :tabindex="activeViewId === INTERFACE_MAIN_MENU_VIEW_ID ? 0 : -1"
        :class="{ 'is-active': activeViewId === INTERFACE_MAIN_MENU_VIEW_ID }"
        @click="requestView(INTERFACE_MAIN_MENU_VIEW_ID)"
        @keydown="onTabKeydown($event, 0)"
      >
        {{ locale.t("interface.workspace.game-preview.tab") }}
      </button>
      <button
        v-for="(panel, index) in supportPanels"
        :id="`interface-view-tab-${panel.id}`"
        :key="panel.id"
        type="button"
        role="tab"
        :aria-controls="`interface-view-panel-${panel.id}`"
        :aria-selected="activeViewId === panel.id"
        :tabindex="activeViewId === panel.id ? 0 : -1"
        :class="{ 'is-active': activeViewId === panel.id }"
        @click="requestView(panel.id)"
        @keydown="onTabKeydown($event, index + 1)"
      >
        {{ panel.labelKey ? locale.t(panel.labelKey) : panel.label }}
      </button>
    </nav>

    <div v-if="!panels.length" class="interface-empty-state">
      <AlertTriangle :size="32" aria-hidden="true" />
      <strong>{{ locale.t("interface.workspace.empty-title") }}</strong>
      <span>{{ locale.t("interface.workspace.empty-description") }}</span>
    </div>

    <InterfaceGamePreview
      v-if="activeViewId === INTERFACE_MAIN_MENU_VIEW_ID"
      :id="`interface-view-panel-${INTERFACE_MAIN_MENU_VIEW_ID}`"
      role="tabpanel"
      :aria-labelledby="`interface-view-tab-${INTERFACE_MAIN_MENU_VIEW_ID}`"
      @error="dialogError = $event"
    />

    <div
      v-else-if="activeSupportPanel"
      :id="`interface-view-panel-${activeSupportPanel.id}`"
      role="tabpanel"
      :aria-labelledby="`interface-view-tab-${activeSupportPanel.id}`"
      class="interface-view-panel"
      :class="{ 'interface-view-panel--editor': isEditorPanel(activeSupportPanel.id) }"
    >
      <InterfacePanelHost
        :panel-id="activeSupportPanel.id"
        @error="dialogError = $event"
      />
    </div>

    <p v-if="localizedError" class="interface-workspace-error" role="alert" aria-live="assertive">
      <AlertTriangle :size="17" aria-hidden="true" />{{ localizedError }}
    </p>
  </section>
</template>
