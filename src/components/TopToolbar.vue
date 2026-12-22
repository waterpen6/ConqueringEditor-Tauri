<script setup lang="ts">
import { Download, FolderSync, House, Languages, Menu, Map as MapIcon } from "@lucide/vue";
import { selectExportFile } from "../services/native-dialog";
import { computed, ref } from "vue";
import { editorCommandRegistry, editorKeybindingRegistry } from "../commands";
import { useEditorCommandRuntime } from "../composables/use-editor-command-runtime";
import { useInputBindingLabel } from "../composables/use-input-binding-label";
import {
  shellContributionRegistry,
  type ToolbarActionContribution,
  type ToolbarPlacement
} from "../shell-contributions";
import { useKeybindingStore } from "../stores/keybindings";
import { useLocaleStore } from "../stores/locale";
import { useProjectNavigationStore } from "../stores/project-navigation";
import { useShellStore } from "../stores/shell";
import { useWorkspaceStore } from "../stores/workspace";
import IconButton from "./ui/IconButton.vue";
import ShellRegionResizer from "./ShellRegionResizer.vue";
import BuildStartDialog from "./BuildStartDialog.vue";
import WorkspaceSaveStatus from "./WorkspaceSaveStatus.vue";
import { useAutoSaveStore } from "../stores/autosave";

interface ToolbarGroup {
  id: string;
  actions: readonly ToolbarActionContribution[];
}

const workspace = useWorkspaceStore();
const autosave = useAutoSaveStore();
autosave.initialize();
const shell = useShellStore();
const locale = useLocaleStore();
const projectNavigation = useProjectNavigationStore();
const keybindings = useKeybindingStore();
const bindingLabel = useInputBindingLabel();
const runtime = useEditorCommandRuntime();
const buildStartDialogOpen = ref(false);
const choosingProjectExport = ref(false);
const buildStartDisabled = computed(() =>
  Boolean(workspace.busyAction) || workspace.backgroundOperationActive || workspace.projectExportActive || workspace.buildPreparationActive
);

const visibleActions = computed(() => {
  void shellContributionRegistry.revision.value;
  void editorCommandRegistry.revision.value;
  void keybindings.registryRevision;
  void locale.registryRevision;
  return shellContributionRegistry.listToolbarActions().filter((action) => {
    const command = editorCommandRegistry.get(action.commandId);
    return Boolean(command && (command.isVisible?.(runtime) ?? true));
  });
});

const leadingGroups = computed(() => groupsFor("leading"));
const trailingGroups = computed(() => groupsFor("trailing"));
const alternateLocale = computed(() => {
  void locale.registryRevision;
  const packs = locale.availableLocales;
  return packs.find((pack) => pack.locale !== locale.locale) ?? packs[0];
});
const localeToggleLabel = computed(() => {
  const target = alternateLocale.value;
  return target
    ? `${locale.t("settings.language")}: ${target.label}`
    : locale.t("settings.language");
});
const localeToggleText = computed(() =>
  alternateLocale.value?.locale === "zh-CN" ? "中" : "EN"
);

function groupsFor(placement: ToolbarPlacement): readonly ToolbarGroup[] {
  const groups = new Map<string, ToolbarActionContribution[]>();
  for (const action of visibleActions.value) {
    if (action.placement !== placement) continue;
    const group = groups.get(action.group) ?? [];
    group.push(action);
    groups.set(action.group, group);
  }
  return [...groups].map(([id, actions]) => ({ id, actions }));
}

function toggleLocale(): void {
  const target = alternateLocale.value;
  if (target) locale.setLocale(target.locale);
}

function localizedLabel(action: ToolbarActionContribution): string {
  const busy = action.busy && isBusy(action);
  if (busy) {
    return action.busy?.labelKey
      ? locale.t(action.busy.labelKey, {}, action.busy.label)
      : (action.busy?.label ?? action.label);
  }
  return action.labelKey ? locale.t(action.labelKey, {}, action.label) : action.label;
}

function accessibleLabel(action: ToolbarActionContribution): string {
  const label = localizedLabel(action);
  const binding = editorKeybindingRegistry.get(action.commandId)?.effectiveBindings[0];
  return binding && !isBusy(action) ? `${label} ${bindingLabel(binding)}` : label;
}

function isBusy(action: ToolbarActionContribution): boolean {
  if (!action.busy) return false;
  if (action.busy.source === "background") {
    return isBuildAction(action)
      ? workspace.buildOperationActive
      : workspace.backgroundOperationActive;
  }
  return action.busy.action
    ? workspace.busyAction === action.busy.action
    : Boolean(workspace.busyAction);
}

function isEnabled(action: ToolbarActionContribution): boolean {
  if (isBuildAction(action) && workspace.buildOperationActive) return true;
  const command = editorCommandRegistry.get(action.commandId);
  return Boolean(command && (command.isEnabled?.(runtime) ?? true));
}

function isBuildAction(action: ToolbarActionContribution): boolean {
  return action.commandId === "global.build-remake";
}

function actionClass(action: ToolbarActionContribution): readonly string[] {
  return [
    "toolbar-contribution-action",
    `toolbar-contribution-action--${action.presentation}`,
    action.presentation === "icon" ? "icon-button" : "button",
    action.presentation === "quiet" ? "button--quiet toolbar-action" : "",
    action.presentation === "primary" ? "button--primary toolbar-action" : ""
  ];
}

async function execute(action: ToolbarActionContribution): Promise<void> {
  try {
    if (isBuildAction(action)) {
      if (workspace.buildOperationActive) workspace.showBuildDialog();
      else buildStartDialogOpen.value = true;
      return;
    }
    await editorCommandRegistry.execute(action.commandId, runtime);
  } catch (error) {
    workspace.errorMessage = error instanceof Error ? error.message : String(error);
  }
}

function closeBuildStartDialog(): void {
  buildStartDialogOpen.value = false;
}

async function exportGameProject(): Promise<void> {
  const project = workspace.summary;
  if (!project || choosingProjectExport.value || buildStartDisabled.value) return;
  const session = workspace.projectSessionGeneration;
  choosingProjectExport.value = true;
  try {
    const name = project.rootPath.replace(/\\/g, "/").replace(/\/+$/, "").split("/").at(-1) || "game-project";
    const path = await selectExportFile("导出当前游戏工程", `${name}-工程-${Date.now()}.zip`, [
      { name: "游戏工程压缩包", extensions: ["zip"] }
    ]);
    if (path && session === workspace.projectSessionGeneration) await workspace.exportCurrentGameProject(path);
  } catch (error) {
    workspace.errorMessage = error instanceof Error ? error.message : String(error);
  } finally {
    choosingProjectExport.value = false;
  }
}

async function startBuild(): Promise<void> {
  if (buildStartDisabled.value) return;
  buildStartDialogOpen.value = false;
  try {
    await editorCommandRegistry.execute("global.build-remake", runtime);
  } catch (error) {
    workspace.errorMessage = error instanceof Error ? error.message : String(error);
  }
}
</script>

<template>
  <header class="top-toolbar glass-panel" :aria-label="locale.t('toolbar.label')">
    <IconButton
      class="toolbar-navigation-toggle"
      tooltip-disabled
      :label="shell.navigationExpanded
        ? (shell.navigationIsDrawer ? locale.t('navigation.close') : locale.t('navigation.collapse'))
        : locale.t('app.navigation.open')"
      :aria-expanded="shell.navigationExpanded"
      aria-controls="resource-navigation"
      @click="shell.toggleNavigation"
    >
      <Menu :size="18" aria-hidden="true" />
    </IconButton>

    <div
      v-for="group in leadingGroups"
      :key="`leading:${group.id}`"
      :class="['toolbar-group', 'toolbar-contribution-group', `toolbar-group--${group.id}`]"
      :data-toolbar-group="group.id"
    >
      <button
        v-for="action in group.actions"
        :key="action.id"
        type="button"
        :class="actionClass(action)"
        :data-responsive="action.responsive"
        :data-shell-contribution="action.id"
        :disabled="!isEnabled(action)"
        :aria-busy="isBusy(action)"
        :aria-label="accessibleLabel(action)"
        :title="accessibleLabel(action)"
        @click="execute(action)"
      >
        <span
          v-if="isBuildAction(action) && workspace.buildOperationActive"
          class="button-busy-indicator"
          aria-hidden="true"
        />
        <component v-else :is="editorCommandRegistry.get(action.commandId)?.icon" :size="18" aria-hidden="true" />
        <span v-if="action.showLabel">{{ localizedLabel(action) }}</span>
      </button>
    </div>

    <div id="top-toolbar-context-slot" class="toolbar-spacer toolbar-context-slot" />
    <button class="button button--quiet toolbar-action toolbar-contribution-action" data-responsive="compact-icon" type="button"
      aria-label="导出当前游戏工程" title="导出当前游戏工程，可在其它电脑解压后继续编辑"
      :disabled="!workspace.summary || workspace.connectionMode !== 'tauri' || choosingProjectExport || buildStartDisabled"
      @click="exportGameProject">
      <Download :size="18" aria-hidden="true" /><span>导出工程</span>
    </button>
    <button class="button button--quiet toolbar-action toolbar-contribution-action" data-responsive="compact-icon" type="button" aria-label="地图管理" title="地图管理" :disabled="!workspace.summary || buildStartDisabled" @click="workspace.openMapResourceDialog('manage')">
      <MapIcon :size="18" aria-hidden="true" /><span>地图管理</span>
    </button>

    <div class="toolbar-group toolbar-group--status">
      <select class="save-mode-select" :value="autosave.enabled ? 'auto' : 'manual'"
        :aria-label="locale.t('autosave.mode.label')"
        @change="autosave.setEnabled(($event.target as HTMLSelectElement).value === 'auto')">
        <option value="manual">{{ locale.t('autosave.mode.manual') }}</option>
        <option value="auto">{{ locale.t('autosave.mode.auto') }}</option>
      </select>
      <WorkspaceSaveStatus />
      <span v-if="workspace.connectionMode !== 'tauri'" class="runtime-badge">{{ locale.t("toolbar.preview") }}</span>
    </div>

    <div
      v-for="group in trailingGroups"
      :key="`trailing:${group.id}`"
      :class="['toolbar-group', 'toolbar-contribution-group', `toolbar-group--${group.id}`]"
      :data-toolbar-group="group.id"
    >
      <template v-for="action in group.actions" :key="action.id">
        <button
          type="button"
          :class="actionClass(action)"
          :data-responsive="action.responsive"
          :data-shell-contribution="action.id"
          :disabled="!isEnabled(action)"
          :aria-busy="isBusy(action)"
          :aria-label="accessibleLabel(action)"
          :title="accessibleLabel(action)"
          @click="execute(action)"
        >
          <span
            v-if="isBuildAction(action) && workspace.buildOperationActive"
            class="button-busy-indicator"
            aria-hidden="true"
          />
          <component v-else :is="editorCommandRegistry.get(action.commandId)?.icon" :size="18" aria-hidden="true" />
          <span v-if="action.showLabel">{{ localizedLabel(action) }}</span>
        </button>
        <button
          v-if="action.commandId === 'global.theme'"
          class="button button--quiet toolbar-language-button"
          type="button"
          :aria-label="localeToggleLabel"
          :title="localeToggleLabel"
          @click="toggleLocale"
        >
          <Languages :size="17" aria-hidden="true" />
          <span>{{ localeToggleText }}</span>
        </button>
      </template>
    </div>

    <div class="toolbar-group toolbar-group--project-navigation">
      <IconButton
        class="toolbar-project-navigation-action"
        :label="locale.t('core-shell.toolbar.switch-project')"
        :disabled="!projectNavigation.canSwitchProject"
        @click="projectNavigation.chooseProject"
      >
        <FolderSync :size="18" aria-hidden="true" />
      </IconButton>
      <IconButton
        class="toolbar-project-navigation-action toolbar-project-navigation-action--home"
        :label="locale.t('core-shell.toolbar.home')"
        :disabled="!projectNavigation.canReturnToLauncher"
        @click="projectNavigation.returnToLauncher"
      >
        <House :size="18" aria-hidden="true" />
      </IconButton>
    </div>

    <ShellRegionResizer region="toolbar" label="调整顶部工具栏高度" />
  </header>
  <BuildStartDialog
    v-if="buildStartDialogOpen"
    :disabled="buildStartDisabled"
    @close="closeBuildStartDialog"
    @start="startBuild"
  />
</template>

<style scoped>
.save-mode-select { max-width: 8rem; min-height: 32px; padding: 4px 8px; font: inherit; }
</style>
