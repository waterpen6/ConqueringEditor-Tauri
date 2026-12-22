import { Settings2 } from "@lucide/vue";
import { defineCoreWorkspaceModule } from "./define-workspace-module";

export const settingsModule = defineCoreWorkspaceModule({
  id: "settings",
  label: "设置",
  labelKey: "module.settings.label",
  description: "语言、外观与输入绑定",
  descriptionKey: "module.settings.description",
  order: 100,
  icon: Settings2,
  workspace: () =>
    import("../../components/SettingsWorkspace.vue").then((loaded) => loaded.default),
  openCommand: {
    defaultBindings: ["Mod+Comma"],
    allowInEditable: true
  },
  capabilities: ["workspace.settings"],
  requires: ["shell.contributions.v1"]
});
