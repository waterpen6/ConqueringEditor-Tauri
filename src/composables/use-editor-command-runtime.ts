import type { EditorCommandRuntime } from "../commands";
import { useShellStore } from "../stores/shell";
import { useWorkspaceStore } from "../stores/workspace";

export function useEditorCommandRuntime(): EditorCommandRuntime {
  const shell = useShellStore();
  const workspace = useWorkspaceStore();

  return {
    get activeModuleId() {
      return shell.activeModuleId;
    },
    get commandPaletteOpen() {
      return shell.commandPaletteOpen;
    },
    get globalSearchOpen() {
      return shell.globalSearchOpen;
    },
    get mapResourceDialogMode() {
      return workspace.mapResourceDialogMode;
    },
    get startupNoticeOpen() {
      return shell.startupNoticeOpen;
    },
    get helpOpen() {
      return shell.helpOpen;
    },
    get transientPanelsOpen() {
      return shell.navigationOpen || shell.inspectorOpen || shell.globalSearchOpen || shell.helpOpen;
    },
    get workspaceBusy() {
      return Boolean(workspace.busyAction);
    },
    get backgroundOperationActive() {
      return workspace.backgroundOperationActive;
    },
    get canUndo() {
      return Boolean(workspace.summary?.canUndo);
    },
    get canRedo() {
      return Boolean(workspace.summary?.canRedo);
    },
    get hasInspector() {
      return shell.hasInspector;
    },
    activateModule: (moduleId) => shell.activateModule(moduleId),
    navigateToModule: (moduleId, target) => shell.navigateToModule(moduleId, target),
    openCommandPalette: () => shell.openCommandPalette(),
    closeCommandPalette: () => shell.closeCommandPalette(),
    openGlobalSearch: () => shell.openGlobalSearch(),
    closeGlobalSearch: () => shell.closeGlobalSearch(),
    closeTransientPanels: () => shell.closeTransientPanels(),
    save: () => workspace.save(),
    undo: () => workspace.undo(),
    redo: () => workspace.redo(),
    validate: () => workspace.validate(),
    openMapResourceDialog: (mode) => workspace.openMapResourceDialog(mode),
    closeMapResourceDialog: () => workspace.closeMapResourceDialog(),
    acceptStartupNotice: () => shell.acceptStartupNotice(),
    openHelp: () => {
      if (
        workspace.mapResourceDialogMode
        && (workspace.busyAction || workspace.backgroundOperationActive)
      ) return;
      workspace.closeMapResourceDialog();
      shell.openHelp();
    },
    closeHelp: () => shell.closeHelp(),
    buildRemakeDebugApk: () => workspace.buildRemakeDebugApk(),
    toggleTheme: () => shell.toggleTheme(),
    toggleTransparency: () => shell.toggleTransparency(),
    adjustFontScale: (direction) => shell.adjustFontScale(direction),
    resetFontScale: () => shell.resetFontScale(),
    toggleNavigation: () => shell.toggleNavigation(),
    toggleInspector: () => shell.toggleInspector(),
    toggleToolbar: () => shell.toggleToolbar(),
    toggleStatusDock: () => shell.toggleStatusDock()
  };
}
