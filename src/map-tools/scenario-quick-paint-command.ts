import { Paintbrush } from "@lucide/vue";
import type { EditorModuleCommand } from "../modules/contracts";

interface ScenarioQuickPaintCommandHost {
  canActivate(): boolean;
  activate(): boolean;
}

interface RegisteredHost {
  readonly token: symbol;
  readonly host: ScenarioQuickPaintCommandHost;
}

const hosts = new Map<string, RegisteredHost>();

export function scenarioQuickPaintCommand(moduleId: string): EditorModuleCommand {
  return {
    id: `${moduleId}.quick-paint`,
    label: "快速填色当前场景",
    labelKey: `command.module.${moduleId}-quick-paint`,
    keywords: ["快速填色", "笔刷", "地图", "国家", "quick paint", "brush"],
    icon: Paintbrush,
    order: 12,
    defaultBindings: ["B"],
    bindingContext: `module:${moduleId}`,
    isVisible: (runtime) => runtime.activeModuleId === moduleId,
    isEnabled: (runtime) =>
      runtime.activeModuleId === moduleId
      && (hosts.get(moduleId)?.host.canActivate() ?? false),
    run: () => {
      hosts.get(moduleId)?.host.activate();
    }
  };
}

export function registerScenarioQuickPaintCommandHost(
  moduleId: string,
  host: ScenarioQuickPaintCommandHost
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
