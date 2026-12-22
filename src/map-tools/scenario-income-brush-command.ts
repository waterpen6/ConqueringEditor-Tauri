import { CircleDollarSign, Factory } from "@lucide/vue";
import type { Component } from "vue";
import type { EditorModuleCommand } from "../modules/contracts";
import type { ScenarioIncomeBrushValueKind } from "./controllers/scenario-income-brush";

interface ScenarioIncomeBrushCommandHost {
  canEnterValueMode(): boolean;
  enterValueMode(kind: ScenarioIncomeBrushValueKind): boolean;
}

interface RegisteredHost {
  readonly token: symbol;
  readonly host: ScenarioIncomeBrushCommandHost;
}

const hosts = new Map<string, RegisteredHost>();

export function scenarioIncomeBrushModeCommandId(
  moduleId: string,
  kind: ScenarioIncomeBrushValueKind
): string {
  return `${moduleId}.income-brush-${kind}`;
}

export function scenarioIncomeBrushCommands(
  moduleId: string
): readonly EditorModuleCommand[] {
  return [
    valueModeCommand(moduleId, "tax", "进入金钱设置", "M", CircleDollarSign, 13),
    valueModeCommand(moduleId, "industry", "进入工业设置", "F", Factory, 14)
  ];
}

export function registerScenarioIncomeBrushCommandHost(
  moduleId: string,
  host: ScenarioIncomeBrushCommandHost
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

function valueModeCommand(
  moduleId: string,
  kind: ScenarioIncomeBrushValueKind,
  label: string,
  defaultBinding: string,
  icon: Component,
  order: number
): EditorModuleCommand {
  return {
    id: scenarioIncomeBrushModeCommandId(moduleId, kind),
    label,
    keywords: ["地图", "税收", "收入", kind === "tax" ? "金钱" : "工业", "快捷键"],
    icon,
    order,
    defaultBindings: [defaultBinding],
    bindingContext: `module:${moduleId}`,
    isVisible: (runtime) => runtime.activeModuleId === moduleId,
    isEnabled: (runtime) =>
      runtime.activeModuleId === moduleId
      && (hosts.get(moduleId)?.host.canEnterValueMode() ?? false),
    run: () => {
      hosts.get(moduleId)?.host.enterValueMode(kind);
    }
  };
}
