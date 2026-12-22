import { Clock3 } from "@lucide/vue";
import { autoSaveShellContributions } from "../../autosave";
import { autoSaveLocaleMessages } from "../../i18n/bundles/autosave";
import {
  EDITOR_MODULE_API_VERSION,
  type EditorModuleContribution
} from "../contracts";

export const autoSaveModule: EditorModuleContribution = {
  apiVersion: EDITOR_MODULE_API_VERSION,
  id: "autosave",
  label: "自动保存",
  labelKey: "autosave.module.label",
  description: "按工程 revision 建立统一空闲保存点",
  descriptionKey: "autosave.module.description",
  order: -90,
  icon: Clock3,
  navigation: false,
  localeMessages: autoSaveLocaleMessages,
  shellContributions: autoSaveShellContributions,
  capabilities: ["workspace.autosave"],
  requires: ["shell.contributions.v1"]
};
