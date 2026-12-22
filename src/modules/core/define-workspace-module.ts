import type { InputBinding } from "../../commands";
import {
  EDITOR_MODULE_API_VERSION,
  type EditorModuleCommand,
  type EditorModuleContribution
} from "../contracts";

interface OpenCommandOptions {
  readonly defaultBindings?: readonly InputBinding[];
  readonly allowInEditable?: boolean;
}

type CoreWorkspaceModuleDefinition<TId extends string> = Omit<
  EditorModuleContribution,
  "apiVersion" | "id" | "commands"
> & {
  readonly id: TId;
  readonly commands?: readonly EditorModuleCommand[];
  readonly openCommand?: OpenCommandOptions;
};

export function defineCoreWorkspaceModule<const TId extends string>(
  definition: CoreWorkspaceModuleDefinition<TId>
): EditorModuleContribution & { readonly id: TId } {
  const { commands = [], openCommand, ...module } = definition;
  return {
    apiVersion: EDITOR_MODULE_API_VERSION,
    ...module,
    commands: [createActivationCommand(module, openCommand), ...commands]
  };
}

function createActivationCommand(
  module: Pick<
    EditorModuleContribution,
    "id" | "label" | "labelKey" | "description" | "descriptionKey" | "icon"
  >,
  options?: OpenCommandOptions
): EditorModuleCommand {
  return {
    id: `${module.id}.open`,
    label: `打开${module.label}工作区`,
    labelKey: `command.module.${module.id}-open`,
    description: module.description,
    descriptionKey: module.descriptionKey,
    keywords: [
      module.label,
      module.description,
      module.id,
      "模块",
      "页面",
      "工作区",
      "打开",
      "导航",
      "快捷键",
      "page",
      "workspace",
      "open",
      "navigation",
      "shortcut"
    ],
    icon: module.icon,
    defaultBindings: options?.defaultBindings,
    allowInEditable: options?.allowInEditable,
    run: ({ activateModule }) => {
      activateModule(module.id);
    }
  };
}
