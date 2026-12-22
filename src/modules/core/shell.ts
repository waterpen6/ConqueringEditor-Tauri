import { PanelTop } from "@lucide/vue";
import { coreArtifactImporters } from "../../artifact-importers";
import {
  coreShellContributions,
  coreShellLocaleMessages
} from "../../shell-contributions/core-contributions";
import { coreSearchProviders } from "../../search-providers/core-providers";
import { EDITOR_MODULE_API_VERSION, type EditorModuleContribution } from "../contracts";

export const coreShellModule: EditorModuleContribution = {
  apiVersion: EDITOR_MODULE_API_VERSION,
  id: "core-shell",
  label: "编辑器 Shell",
  description: "固定界面宿主、工具栏、状态坞与设置扩展点",
  order: -100,
  icon: PanelTop,
  navigation: false,
  localeMessages: coreShellLocaleMessages,
  shellContributions: coreShellContributions,
  artifactImporters: coreArtifactImporters,
  searchProviders: coreSearchProviders,
  capabilities: ["shell.contributions.v1", "search.providers.v1"]
};
