<script setup lang="ts">
import { PanelBottomOpen, PanelLeftOpen, PanelRightClose, PanelRightOpen, PanelTopOpen, RefreshCw, X } from "@lucide/vue";
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import {
  bindingFromKeyboardEvent,
  bindingFromWheelEvent,
  editorCommandRegistry,
  editorKeybindingRegistry,
  type InputBinding
} from "./commands";
import { applicationCloseController } from "./application-lifecycle";
import ApplicationCloseDialog from "./components/ApplicationCloseDialog.vue";
import AppTitlebar from "./components/AppTitlebar.vue";
import AppLauncher from "./components/AppLauncher.vue";
import AssetSourcePickerHost from "./components/AssetSourcePickerHost.vue";
import BackgroundServiceHost from "./components/BackgroundServiceHost.vue";
import ExtensionLifecycleDialog from "./components/ExtensionLifecycleDialog.vue";
import GlobalButtonTooltip from "./components/GlobalButtonTooltip.vue";
import GlobalLoadingOverlay from "./components/GlobalLoadingOverlay.vue";
import GlobalOverlayHost from "./components/GlobalOverlayHost.vue";
import MapEditorHandoffDialog from "./components/MapEditorHandoffDialog.vue";
import ModuleHost from "./components/ModuleHost.vue";
import ModuleInspectorHost from "./components/ModuleInspectorHost.vue";
import ModuleLeaveDialog from "./components/ModuleLeaveDialog.vue";
import ProjectNavigationDialog from "./components/ProjectNavigationDialog.vue";
import ResourceRail from "./components/ResourceRail.vue";
import StatusDock from "./components/StatusDock.vue";
import ShellRegionResizer from "./components/ShellRegionResizer.vue";
import TopToolbar from "./components/TopToolbar.vue";
import ConfirmDialog from "./components/ui/ConfirmDialog.vue";
import { useEditorCommandRuntime } from "./composables/use-editor-command-runtime";
import { useInputBindingLabel } from "./composables/use-input-binding-label";
import { useProjectMapChangeMonitor } from "./composables/use-project-map-change-monitor";
import { extensionLifecycleCoordinator } from "./extension-lifecycle";
import {
  isMapContextShortcutContextActive,
  MAP_CONTEXT_SHORTCUT_CONTEXT
} from "./map-context-actions/shortcuts";
import { assetSourcePickerController } from "./services/asset-source-picker";
import { shouldBlockWorkspaceInteraction } from "./services/loading-policy";
import { flushMapEdits } from "./features/maps/map-edit-queue";
import { isTauriRuntime } from "./services/tauri-client";
import { useSimulationStore } from "./simulation/store";
import { useKeybindingStore } from "./stores/keybindings";
import { useLoadingOverlayStore } from "./stores/loading-overlay";
import { useLocaleStore } from "./stores/locale";
import { useMapEditorHandoffStore } from "./stores/map-editor-handoff";
import { useProjectNavigationStore } from "./stores/project-navigation";
import { useBuildEnvironmentStore } from "./stores/build-environment";
import { useShellStore } from "./stores/shell";
import { useWorkspaceStore } from "./stores/workspace";
import { useGlobalAssetLibraryStore } from "./stores/global-asset-library";
import { useWorkspaceAutosave } from "./composables/use-workspace-autosave";
import { useWorkspaceSaveState } from "./composables/use-workspace-save-state";
import { useImagePreviewPreloading } from "./composables/use-image-preview-preloading";
import { workspaceLeaveGuardRegistry } from "./workspace-leave-guards";
import { runMapLoadBenchmark } from "./services/map-load-benchmark";

const workspace = useWorkspaceStore();
const globalLibrary = useGlobalAssetLibraryStore();
void globalLibrary.load();
useWorkspaceAutosave();
const saveState = useWorkspaceSaveState();
useImagePreviewPreloading();
const shell = useShellStore();
const locale = useLocaleStore();
const mapEditorHandoff = useMapEditorHandoffStore();
const projectNavigation = useProjectNavigationStore();
const keybindings = useKeybindingStore();
const runtime = useEditorCommandRuntime();
const bindingLabel = useInputBindingLabel();
const simulation = useSimulationStore();
const buildEnvironment = useBuildEnvironmentStore();
const loadingOverlay = useLoadingOverlayStore();
const {
  conflictOpen: externalMapConflictOpen,
  attentionMessage: externalMapAttentionMessage,
  requestConflictReview: reviewExternalMapChange,
  conflictBusy: externalMapConflictBusy,
  reloadActive: externalMapReloadActive,
  conflictDescription: externalMapConflictDescription,
  dismissConflict: dismissExternalMapConflict,
  confirmConflictReload: confirmExternalMapReload
} = useProjectMapChangeMonitor();
const applicationBooting = ref(true);
const nativeWindowAvailable = isTauriRuntime();
const pendingApplicationClose = applicationCloseController.pending;
const applicationCloseListenerError = applicationCloseController.listenerError;
const pendingExtensionLifecycle = extensionLifecycleCoordinator.pending;
const pendingAssetSource = assetSourcePickerController.pending;
let lastWheelDispatchAt = Number.NEGATIVE_INFINITY;
shell.initializeAppearance();
const globalLoadingActive = computed(() =>
  applicationBooting.value
  || (buildEnvironment.status === "checking" && !buildEnvironment.restoring)
  || shouldBlockWorkspaceInteraction(
    workspace.busyAction,
    workspace.backgroundOperationActive
      ? workspace.backgroundOperation?.operationId
      : null
  )
  || Boolean(loadingOverlay.activeTask)
  || loadingOverlay.presentationActive
);
const localizedGlobalError = computed(() => {
  if (mapEditorHandoff.ingressError) return mapEditorHandoff.ingressError;
  if (applicationCloseListenerError.value) {
    return locale.t("application.close.listener-failed", {
      message: applicationCloseListenerError.value
    });
  }
  return workspace.globalErrorMessage
    ? locale.localizeMessage(workspace.globalErrorMessage)
    : workspace.errorMessage;
});
const visibleGlobalError = ref("");
const GLOBAL_ERROR_VISIBLE_MS = 4_500;
let globalErrorTimer: ReturnType<typeof setTimeout> | null = null;

watch(
  localizedGlobalError,
  (message) => {
    if (globalErrorTimer) clearTimeout(globalErrorTimer);
    globalErrorTimer = null;
    visibleGlobalError.value = message || "";
    if (!message) return;
    globalErrorTimer = setTimeout(() => {
      visibleGlobalError.value = "";
      globalErrorTimer = null;
      if (workspace.globalErrorMessage && localizedGlobalError.value === message) {
        workspace.errorMessage = "";
      }
    }, GLOBAL_ERROR_VISIBLE_MS);
  },
  { immediate: true }
);

watch(
  [
    () => workspace.ready,
    () => workspace.activeWriteAction,
    () => workspace.backgroundOperationActive,
    () => externalMapReloadActive.value,
    () => shell.activeModuleId
  ],
  ([ready, busyAction, backgroundOperationActive, mapReloadActive, moduleId]) => {
    workspace.activateCachedModuleResources(moduleId);
    if (!ready || busyAction || backgroundOperationActive || mapReloadActive) return;
    void workspace.ensureModuleResources(moduleId);
  },
  { immediate: true }
);

function onShellRegionsKeydown(event: KeyboardEvent): void {
  if (event.key !== "F11" && event.code !== "F11") return;
  if (isEditableTarget(event.target) || keybindings.inputCaptureActive) return;
  event.preventDefault();
  if (event.repeat) return;
  shell.toggleAllRegions();
}

function onKeydown(event: KeyboardEvent): void {
  if (
    shell.startupNoticeOpen ||
    globalLoadingActive.value ||
    shell.pendingModuleTransition ||
    projectNavigation.pending ||
    pendingApplicationClose.value ||
    pendingExtensionLifecycle.value ||
    event.repeat ||
    event.defaultPrevented ||
    keybindings.inputCaptureActive ||
    isShortcutSearchTarget(event.target)
  ) return;
  const binding = bindingFromKeyboardEvent(event);
  if (binding) dispatchBinding(binding, event, isEditableTarget(event.target));
}

function onWheel(event: WheelEvent): void {
  if (event.target instanceof Element && event.target.closest("[data-wheel-interaction]")) return;
  if (
    shell.startupNoticeOpen
    || globalLoadingActive.value
    || shell.pendingModuleTransition
    || projectNavigation.pending
    || pendingApplicationClose.value
    || pendingExtensionLifecycle.value
    || event.defaultPrevented
    || keybindings.inputCaptureActive
    || isShortcutSearchTarget(event.target)
  ) return;
  const binding = bindingFromWheelEvent(event);
  if (!binding) return;
  const now = performance.now();
  const throttled = now - lastWheelDispatchAt < 90;
  if (!throttled) lastWheelDispatchAt = now;
  dispatchBinding(binding, event, isEditableTarget(event.target), throttled);
}

function onContextMenu(event: MouseEvent): void {
  event.preventDefault();
}

function dispatchBinding(
  binding: InputBinding,
  event: KeyboardEvent | WheelEvent,
  editableTarget: boolean,
  suppressExecution = false
): void {
  const activeContexts = ["global", `module:${shell.activeModuleId}`];
  if (isMapContextShortcutContextActive()) {
    activeContexts.push(MAP_CONTEXT_SHORTCUT_CONTEXT);
  }
  const resolution = editorKeybindingRegistry.resolve(binding, {
    editableTarget,
    activeContexts
  });
  if (!resolution.commandId && !resolution.conflict) return;
  if (resolution.commandId && !resolution.conflict) {
    try {
      const command = editorCommandRegistry.get(resolution.commandId);
      if (!command || command.isVisible?.(runtime) === false || command.isEnabled?.(runtime) === false) return;
    } catch (error) {
      workspace.errorMessage = error instanceof Error ? error.message : String(error);
      return;
    }
  }
  event.preventDefault();
  if (resolution.conflict) {
    workspace.errorMessage = locale.t("input.runtime-conflict", {
      binding: bindingLabel(binding)
    });
    return;
  }
  if (suppressExecution || !resolution.commandId) return;
  void editorCommandRegistry.execute(resolution.commandId, runtime).catch((error) => {
    workspace.errorMessage = error instanceof Error ? error.message : String(error);
  });
}

onMounted(() => {
  locale.initializeLocale();
  keybindings.initializeKeybindings();
  shell.initializeResponsiveLayout();
  applicationCloseController.setBackgroundWorkProvider(() => simulation.running);
  applicationCloseController.setPendingSaveProvider(() => saveState.pending.value || Boolean(saveState.error.value)
    || workspace.backgroundOperationActive || workspace.buildPreparationActive);
  applicationCloseController.setWaitBeforeDiscard(async (requestIsCurrent) => {
    const session = workspace.projectSessionGeneration;
    const isCurrent = () => requestIsCurrent() && session === workspace.projectSessionGeneration;
    const ready = () => !isCurrent() || (!globalLibrary.saving && !workspace.checkpointSaving && !workspace.writeInProgress
      && !workspace.backgroundOperationActive && !workspace.buildPreparationActive);
    if (!ready()) await new Promise<void>(resolve => {
      const stop = watch(ready, value => { if (value) { stop(); resolve(); } });
    });
    return isCurrent();
  });
  applicationCloseController.setSaveBeforeClose(async (requestIsCurrent) => {
    if (!await globalLibrary.flush()) throw new Error(globalLibrary.errorMessage?.message || "共享素材库保存未完成，原内容已保留");
    if (!requestIsCurrent()) return false;
    const saveWorkspace = async (): Promise<boolean> => {
    if (!workspace.summary) return true;
    const session = workspace.projectSessionGeneration;
    const isCurrent = () => requestIsCurrent() && session === workspace.projectSessionGeneration;
    const ready = () => !isCurrent() || (!workspace.writeInProgress
      && !workspace.backgroundOperationActive && !workspace.buildPreparationActive);
    
    if (!ready()) await new Promise<void>(resolve => {
      const stop = watch(ready, value => { if (value) { stop(); resolve(); } });
    });
    if (!isCurrent()) return false;
    if (!await flushMapEdits(workspace) || session !== workspace.projectSessionGeneration) return false;
    await workspace.flushPendingWrites();
    if (!isCurrent()) return false;
    const previousReceipt = workspace.lastCheckpointReceipt;
    const closeSaveOptions = { background: true, requireComplete: true, allowIncompleteHistory: true } as const;
    if (await workspace.saveCheckpoint(closeSaveOptions)) {
      await workspace.flushPendingWrites();
      if (!isCurrent()) return false;
      if (!workspace.summary?.dirty && !workspace.writeInProgress) return true;
      return await workspace.saveCheckpoint(closeSaveOptions)
        && isCurrent()
        && !workspace.summary?.dirty && !workspace.writeInProgress;
    }
    const current = workspace.summary;
    if (!isCurrent()) return false;
    const receipt = workspace.lastCheckpointReceipt;
    if (current && !current.dirty && !workspace.busyAction && !workspace.backgroundOperationActive
      && !workspace.writeInProgress && workspaceLeaveGuardRegistry.listAllBlocking().length === 0
      && workspace.projectSessionGeneration === session && receipt && receipt !== previousReceipt
      && receipt.rootPath === current.rootPath && receipt.revision === current.revision
      && workspace.semanticHistoryIssue && workspace.checkpointError === workspace.semanticHistoryIssue.message) {
      
      
      return true;
    }
    if (workspace.checkpointError) throw new Error(workspace.checkpointError);
    return false;
    };
    const saved = await saveWorkspace();
    if (!await globalLibrary.flush()) throw new Error(globalLibrary.writeError?.message || "共享素材库保存未完成");
    return saved && requestIsCurrent();
  });
  void applicationCloseController.start();
  void mapEditorHandoff.initialize();
  void buildEnvironment.restore();
  applicationBooting.value = false;
  void runMapLoadBenchmark(workspace, shell);
  window.addEventListener("keydown", onShellRegionsKeydown, { capture: true });
  window.addEventListener("keydown", onKeydown);
  window.addEventListener("wheel", onWheel, { passive: false, capture: true });
  window.addEventListener("contextmenu", onContextMenu, { capture: true });
});

onBeforeUnmount(() => {
  if (globalErrorTimer) clearTimeout(globalErrorTimer);
  applicationCloseController.setBackgroundWorkProvider(null);
  applicationCloseController.setSaveBeforeClose(null);
  applicationCloseController.setWaitBeforeDiscard(null);
  applicationCloseController.setPendingSaveProvider(null);
  applicationCloseController.stop();
  mapEditorHandoff.dispose();
  shell.disposeResponsiveLayout();
  window.removeEventListener("keydown", onShellRegionsKeydown, { capture: true });
  window.removeEventListener("keydown", onKeydown);
  window.removeEventListener("wheel", onWheel, { capture: true });
  window.removeEventListener("contextmenu", onContextMenu, { capture: true });
});

function isEditableTarget(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  return Boolean(target.closest("input, textarea, select, [contenteditable='true']"));
}

function isShortcutSearchTarget(target: EventTarget | null): boolean {
  return target instanceof Element && Boolean(target.closest("[data-shortcut-search]"));
}
</script>

<template>
  <div class="app-frame" :class="{ 'is-native-window': nativeWindowAvailable }">
    <AppTitlebar v-if="nativeWindowAvailable" :show-brand="workspace.ready" />
    <div
      class="app-root"
      :style="shell.shellLayoutStyle"
    >
    <AppLauncher v-if="!workspace.ready && !applicationBooting" />

    <template v-else-if="workspace.ready">
      <TopToolbar
        v-if="shell.toolbarExpanded"
      />
      <div
        v-else
        class="shell-region-trigger shell-region-trigger--top shell-region-trigger--collapsed"
      >
        <button
          class="shell-edge-toggle shell-region-trigger-button glass-tool"
          type="button"
          data-tooltip-disabled="true"
          :aria-label="locale.t('app.toolbar.open')"
          @click="shell.toggleToolbar"
        >
          <PanelTopOpen :size="16" aria-hidden="true" />
        </button>
      </div>
      <div
        class="workbench-shell"
        :class="{
          'is-navigation-open': shell.navigationOpen,
          'is-inspector-open': shell.inspectorOpen,
          'has-navigation': shell.navigationInLayout,
          'has-inspector': shell.inspectorInLayout,
          'is-toolbar-collapsed': !shell.toolbarExpanded,
          'is-status-collapsed': !shell.statusDockExpanded
        }"
      >
        <ResourceRail v-if="shell.renderNavigation" />
        <main id="main-content" class="workspace-main" tabindex="-1">
          <ModuleHost :key="`${workspace.summary?.rootPath}:${workspace.projectSessionGeneration}`" />
          <div
            v-if="shell.navigationIsDrawer && !shell.navigationExpanded && !shell.toolbarExpanded"
            class="shell-region-trigger shell-region-trigger--left shell-region-trigger--collapsed"
          >
            <button
              class="shell-edge-toggle shell-region-trigger-button glass-tool"
              type="button"
              data-tooltip-disabled="true"
              :aria-label="locale.t('app.navigation.open')"
              @click="shell.toggleNavigation"
            >
              <PanelLeftOpen :size="16" aria-hidden="true" />
            </button>
          </div>
          <div
            v-if="shell.hasInspector && !shell.inspectorInLayout"
            class="shell-region-trigger shell-region-trigger--right shell-region-trigger--collapsed"
          >
            <button
              class="contextual-inspector-toggle shell-region-trigger-button glass-tool"
              type="button"
              data-tooltip-disabled="true"
              :aria-expanded="shell.inspectorOpen"
              aria-controls="module-inspector-layer"
              :aria-label="locale.t('app.inspector.open')"
              @click="shell.toggleInspector"
            >
              <PanelRightOpen :size="16" aria-hidden="true" />
            </button>
          </div>
        </main>

        <div
          v-if="shell.renderInspector"
          id="module-inspector-layer"
          class="module-inspector-layer"
          tabindex="-1"
          :inert="shell.inspectorIsDrawer && !shell.inspectorOpen"
          :aria-hidden="shell.inspectorIsDrawer && !shell.inspectorOpen ? 'true' : undefined"
        >
          <div class="shell-region-trigger shell-region-trigger--right">
            <button
              class="shell-panel-close shell-region-trigger-button"
              type="button"
              data-tooltip-disabled="true"
              :aria-label="locale.t('app.inspector.close')"
              @click="shell.toggleInspector"
            >
              <X v-if="shell.inspectorIsDrawer" :size="16" aria-hidden="true" />
              <PanelRightClose v-else :size="16" aria-hidden="true" />
            </button>
          </div>
          <ModuleInspectorHost
            v-if="!shell.inspectorIsDrawer || shell.inspectorOpen"
            :key="`${workspace.summary?.rootPath}:${workspace.projectSessionGeneration}`"
          />
          <ShellRegionResizer
            v-if="!shell.inspectorIsDrawer"
            region="inspector"
            label="调整右侧检查器宽度"
          />
        </div>

        <button
          v-if="shell.navigationOpen || shell.inspectorOpen"
          class="workbench-scrim"
          type="button"
          :aria-label="locale.t('app.panel.close')"
          @click="shell.closeTransientPanels"
        />
      </div>
      <StatusDock
        v-if="shell.statusDockExpanded"
      />
      <div
        v-else
        class="shell-region-trigger shell-region-trigger--bottom shell-region-trigger--collapsed"
      >
        <button
          class="shell-edge-toggle shell-region-trigger-button glass-tool"
          type="button"
          data-tooltip-disabled="true"
          :aria-label="locale.t('app.status.open')"
          @click="shell.toggleStatusDock"
        >
          <PanelBottomOpen :size="16" aria-hidden="true" />
        </button>
      </div>
      <BackgroundServiceHost />
    </template>

    <GlobalOverlayHost />
    <AssetSourcePickerHost v-if="pendingAssetSource" />
    <MapEditorHandoffDialog
      v-if="mapEditorHandoff.currentHandoff
        && !pendingAssetSource
        && !externalMapConflictOpen
        && !pendingApplicationClose
        && !pendingExtensionLifecycle
        && !projectNavigation.pending
        && !shell.pendingModuleTransition"
    />
    <ApplicationCloseDialog v-if="pendingApplicationClose" />
    <ExtensionLifecycleDialog v-else-if="pendingExtensionLifecycle" />
    <ProjectNavigationDialog v-else-if="projectNavigation.pending" />
    <ModuleLeaveDialog v-else-if="shell.pendingModuleTransition" />
    <ConfirmDialog
      v-else-if="externalMapConflictOpen && !pendingAssetSource"
      :title="locale.t('project.map-watch.conflict-title')"
      :description="externalMapConflictDescription"
      :confirm-label="locale.t('project.map-watch.reload-discard')"
      :cancel-label="locale.t('project.map-watch.keep-local')"
      :busy="externalMapConflictBusy"
      @close="dismissExternalMapConflict"
      @confirm="confirmExternalMapReload"
    />
    <GlobalLoadingOverlay :booting="applicationBooting" />
    <GlobalButtonTooltip />

    <p
      v-if="visibleGlobalError"
      class="global-error"
      role="alert"
      aria-atomic="true"
    >
      {{ visibleGlobalError }}
    </p>
    <p
      v-else-if="externalMapAttentionMessage && !externalMapConflictOpen"
      class="global-notice map-change-notice"
      role="status"
      aria-live="polite"
    >
      <span>{{ externalMapAttentionMessage }}</span>
      <button
        type="button"
        class="button button--quiet"
        :aria-label="locale.t('project.map-watch.review')"
        :disabled="Boolean(workspace.busyAction) || workspace.backgroundOperationActive"
        @click="reviewExternalMapChange"
      ><RefreshCw :size="16" aria-hidden="true" /></button>
    </p>
    </div>
  </div>
</template>

<style scoped>
.map-change-notice {
  display: flex;
  align-items: center;
  gap: 12px;
  max-width: min(460px, calc(100vw - 32px));
}
.map-change-notice > span { min-width: 0; overflow-wrap: anywhere; }
.map-change-notice > button { flex: 0 0 36px; width: 36px; height: 36px; padding: 0; }
</style>
