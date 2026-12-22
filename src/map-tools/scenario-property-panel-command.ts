import { PanelLeftOpen, PanelRightOpen } from "@lucide/vue";
import type { Component } from "vue";
import type { EditorModuleCommand } from "../modules/contracts";

export type ScenarioPropertyPanelKind = "area" | "country";

interface ScenarioPropertyPanelCommandHost {
  canToggle(kind: ScenarioPropertyPanelKind): boolean;
  toggle(kind: ScenarioPropertyPanelKind): boolean;
}

interface RegisteredHost {
  readonly token: symbol;
  readonly host: ScenarioPropertyPanelCommandHost;
}

const hosts = new Map<string, RegisteredHost>();

export function scenarioPropertyPanelCommands(
  moduleId: string
): readonly EditorModuleCommand[] {
  return [
    propertyPanelCommand(moduleId, "area", "折叠或展开地块属性", PanelRightOpen, 15),
    propertyPanelCommand(moduleId, "country", "折叠或展开国家属性", PanelLeftOpen, 16)
  ];
}

export function registerScenarioPropertyPanelCommandHost(
  moduleId: string,
  host: ScenarioPropertyPanelCommandHost
): { dispose(): boolean } {
  const token = Symbol(moduleId);
  hosts.set(moduleId, { token, host });
  return {
    dispose: () => {
      const current = hosts.get(moduleId);
      if (!current || current.token !== token) return false;
      hosts.delete(moduleId);
      return true;
    }
  };
}

function propertyPanelCommand(
  moduleId: string,
  kind: ScenarioPropertyPanelKind,
  label: string,
  icon: Component,
  order: number
): EditorModuleCommand {
  const subject = kind === "area" ? "地块" : "国家";
  return {
    id: `${moduleId}.toggle-${kind}-properties`,
    label,
    labelKey: `command.module.${moduleId}-toggle-${kind}-properties`,
    keywords: [
      `${subject}属性`,
      `${subject}详情`,
      `${subject}面板`,
      "检查器",
      "折叠",
      "展开",
      "切换",
      "快捷键",
      `${kind} properties`,
      "toggle panel"
    ],
    icon,
    order,
    bindingContext: `module:${moduleId}`,
    isVisible: (runtime) => runtime.activeModuleId === moduleId,
    isEnabled: (runtime) =>
      runtime.activeModuleId === moduleId
      && (hosts.get(moduleId)?.host.canToggle(kind) ?? false),
    run: () => {
      hosts.get(moduleId)?.host.toggle(kind);
    }
  };
}
