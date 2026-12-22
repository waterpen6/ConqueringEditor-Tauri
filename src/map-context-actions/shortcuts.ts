import {
  EDITOR_COMMAND_API_VERSION,
  editorCommandRegistry,
  type EditorCommandContribution
} from "../commands";
import type {
  MapContextActionContribution,
  MapContextActionChoiceId,
  MapContextActionId,
  ResolvedMapContextAction
} from "./contracts";

export const MAP_CONTEXT_SHORTCUT_CONTEXT = "map:context-menu";
const OWNER_ID = "core:map-context-shortcuts";
const COMMAND_ORDER = 30_000;

export interface MapContextShortcutTarget {
  canInvoke(actionId: MapContextActionId, choiceId?: MapContextActionChoiceId): boolean;
  invoke(actionId: MapContextActionId, choiceId?: MapContextActionChoiceId): void;
}

let activeTarget: MapContextShortcutTarget | null = null;

export function syncMapContextShortcutCommands(
  actions: readonly ResolvedMapContextAction[]
): void {
  const commands: EditorCommandContribution[] = [];
  for (const action of actions) {
    const actionId = action.contribution.id;
    action.choices.forEach((choice, index) => {
      commands.push(commandContribution({
        id: `map-context.choice.${commandToken(actionId)}.${commandToken(choice.id)}`,
        label: `${action.label} / ${choice.label}`,
        description: [action.description, choice.description].filter(Boolean).join(" / "),
        keywords: [action.description, choice.description ?? "", "地图右键菜单", "二级菜单"],
        icon: action.contribution.icon,
        order: COMMAND_ORDER + action.contribution.order * 1000 + index + 1,
        actionId,
        choiceId: choice.id
      }));
    });
  }
  editorCommandRegistry.replaceOwner(OWNER_ID, commands);
}

export function mapContextActionShortcutCommand(
  contribution: MapContextActionContribution
): EditorCommandContribution {
  return commandContribution({
    id: `map-context.action.${commandToken(contribution.id)}`,
    label: contribution.label,
    labelKey: contribution.labelKey,
    description: contribution.description,
    descriptionKey: contribution.descriptionKey,
    keywords: [
      contribution.description,
      contribution.descriptionKey ?? "",
      contribution.id,
      contribution.group,
      "地图右键菜单",
      "一级菜单",
      "上下文菜单",
      "快捷键",
      "map context menu",
      "context action",
      "shortcut"
    ],
    icon: contribution.icon,
    order: COMMAND_ORDER + contribution.order * 1000,
    actionId: contribution.id
  });
}

export function activateMapContextShortcutTarget(
  target: MapContextShortcutTarget
): () => void {
  activeTarget = target;
  return () => {
    if (activeTarget === target) activeTarget = null;
  };
}

export function isMapContextShortcutContextActive(): boolean {
  return activeTarget !== null;
}

interface CommandOptions {
  id: string;
  label: string;
  labelKey?: string;
  description?: string;
  descriptionKey?: string;
  keywords: readonly string[];
  icon?: MapContextActionContribution["icon"];
  order: number;
  actionId: MapContextActionId;
  choiceId?: MapContextActionChoiceId;
}

function commandContribution(options: CommandOptions): EditorCommandContribution {
  return {
    apiVersion: EDITOR_COMMAND_API_VERSION,
    id: options.id,
    label: options.label,
    labelKey: options.labelKey,
    description: options.description,
    descriptionKey: options.descriptionKey,
    keywords: options.keywords.filter(Boolean),
    icon: options.icon,
    order: options.order,
    defaultBindings: [],
    bindingContext: MAP_CONTEXT_SHORTCUT_CONTEXT,
    allowInEditable: false,
    isVisible: () => activeTarget !== null,
    isEnabled: () => activeTarget?.canInvoke(options.actionId, options.choiceId) === true,
    run: () => activeTarget?.invoke(options.actionId, options.choiceId)
  };
}

function commandToken(value: string): string {
  const normalized = value
    .toLocaleLowerCase("en-US")
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "")
    .slice(0, 40);
  const base = /^[a-z]/.test(normalized) ? normalized : `item-${normalized || "value"}`;
  return `${base}-${fnv1a(value)}`;
}

function fnv1a(value: string): string {
  let hash = 0x811c9dc5;
  for (let index = 0; index < value.length; index += 1) {
    hash ^= value.charCodeAt(index);
    hash = Math.imul(hash, 0x01000193);
  }
  return (hash >>> 0).toString(36);
}
