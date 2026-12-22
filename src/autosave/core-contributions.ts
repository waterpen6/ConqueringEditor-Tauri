import { Save } from "@lucide/vue";
import { SHELL_CONTRIBUTION_API_VERSION, type ShellContribution } from "../shell-contributions";

export const autoSaveShellContributions = Object.freeze([{
  apiVersion: SHELL_CONTRIBUTION_API_VERSION,
  id: "autosave.save",
  kind: "toolbar-action",
  commandId: "global.save",
  label: "保存",
  labelKey: "autosave.toolbar.save",
  order: 20,
  placement: "leading",
  group: "history",
  presentation: "quiet",
  showLabel: true,
  responsive: "compact-icon"
}, {
  apiVersion: SHELL_CONTRIBUTION_API_VERSION,
  id: "autosave.settings",
  kind: "settings-panel",
  label: "保存设置",
  labelKey: "autosave.settings.label",
  description: "手动保存、自动保存与保存状态",
  descriptionKey: "autosave.settings.description",
  order: 35,
  icon: Save,
  component: () => import("../components/autosave/AutoSaveSettingsPanel.vue").then(module => module.default)
}] as const satisfies readonly ShellContribution[]);
