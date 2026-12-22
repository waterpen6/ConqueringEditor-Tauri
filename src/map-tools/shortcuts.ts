import {
  EDITOR_COMMAND_API_VERSION,
  type EditorCommandContribution
} from "../commands/contracts";
import type { MapToolContribution, MapToolId } from "./contracts";

const MAP_TOOL_SHORTCUT_CONTEXT = "module:map";
const COMMAND_ORDER = 28_000;

export interface MapToolShortcutHost {
  canActivate(toolId: MapToolId): boolean;
  activate(toolId: MapToolId): boolean;
}

interface RegisteredHost {
  readonly token: symbol;
  readonly host: MapToolShortcutHost;
}

const registeredHosts: RegisteredHost[] = [];

export function mapToolShortcutCommand(
  contribution: MapToolContribution
): EditorCommandContribution {
  return {
    apiVersion: EDITOR_COMMAND_API_VERSION,
    id: `map-tool.activate.${contribution.id}`,
    label: contribution.label,
    labelKey: contribution.labelKey,
    description: contribution.description,
    descriptionKey: contribution.descriptionKey,
    keywords: [
      contribution.description,
      contribution.descriptionKey ?? "",
      contribution.id,
      ...(contribution.surfaceKinds ?? ["map"]),
      ...(contribution.scenarioModes ?? []),
      "地图工具",
      "工具栏",
      "二级菜单",
      "启用工具",
      "快捷键",
      "map tool",
      "toolbar",
      "secondary menu",
      "activate",
      "shortcut"
    ].filter(Boolean),
    icon: contribution.icon,
    order: COMMAND_ORDER + contribution.order,
    defaultBindings: [],
    bindingContext: MAP_TOOL_SHORTCUT_CONTEXT,
    allowInEditable: false,
    isVisible: (runtime) => runtime.activeModuleId === "map" && activeHost() !== null,
    isEnabled: (runtime) =>
      runtime.activeModuleId === "map"
      && !runtime.workspaceBusy
      && (activeHost()?.canActivate(contribution.id) ?? false),
    run: () => {
      activeHost()?.activate(contribution.id);
    }
  };
}

export function registerMapToolShortcutHost(
  host: MapToolShortcutHost
): { dispose(): boolean } {
  const entry: RegisteredHost = { token: Symbol("map-tool-shortcut-host"), host };
  registeredHosts.push(entry);
  return {
    dispose: () => {
      const index = registeredHosts.findIndex((candidate) => candidate.token === entry.token);
      if (index < 0) return false;
      registeredHosts.splice(index, 1);
      return true;
    }
  };
}

function activeHost(): MapToolShortcutHost | null {
  return registeredHosts.at(-1)?.host ?? null;
}
