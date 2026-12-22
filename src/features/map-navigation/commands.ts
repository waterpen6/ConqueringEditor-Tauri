import {
  BookOpenText,
  ChartNoAxesCombined,
  CircleDollarSign,
  Expand,
  ListTree,
  Maximize2,
  Pin,
  Shield,
  Swords,
  UsersRound
} from "@lucide/vue";
import type { Component } from "vue";
import type { EditorModuleCommand } from "../../modules/contracts";

export type MapWorkspaceCommandAction =
  | "select-battle"
  | "select-conquest"
  | "toggle-hierarchy"
  | "toggle-situation"
  | "toggle-tax-income"
  | "toggle-scale"
  | "situation-countries"
  | "situation-alliances"
  | "toggle-situation-pin"
  | "toggle-situation-expand";

export interface MapWorkspaceCommandHost {
  canRun(action: MapWorkspaceCommandAction): boolean;
  run(action: MapWorkspaceCommandAction): void;
}

interface RegisteredHost {
  readonly token: symbol;
  readonly host: MapWorkspaceCommandHost;
}

interface CommandDescriptor {
  readonly action: MapWorkspaceCommandAction;
  readonly label: string;
  readonly labelKey: string;
  readonly icon: Component;
  readonly order: number;
  readonly keywords: readonly string[];
}

const MODULE_ID = "map";
let activeHost: RegisteredHost | null = null;

const COMMANDS: readonly CommandDescriptor[] = [
  {
    action: "select-battle",
    label: "切换到战役地图",
    labelKey: "map.command.select-battle",
    icon: BookOpenText,
    order: 31,
    keywords: ["战役", "大战役", "模式", "二级菜单", "campaign", "battle", "mode"]
  },
  {
    action: "select-conquest",
    label: "切换到征服地图",
    labelKey: "map.command.select-conquest",
    icon: Swords,
    order: 32,
    keywords: ["征服", "模式", "二级菜单", "conquest", "mode"]
  },
  {
    action: "toggle-hierarchy",
    label: "折叠或展开地图层级栏",
    labelKey: "map.command.toggle-hierarchy",
    icon: ListTree,
    order: 33,
    keywords: ["地图层级", "链式菜单", "折叠", "展开", "hierarchy", "navigation"]
  },
  {
    action: "toggle-situation",
    label: "打开或关闭剧本态势",
    labelKey: "map.command.toggle-situation",
    icon: ChartNoAxesCombined,
    order: 34,
    keywords: ["态势", "统计", "国家", "阵营", "situation", "statistics"]
  },
  {
    action: "toggle-tax-income",
    label: "显示或隐藏地块税收",
    labelKey: "map.command.toggle-tax-income",
    icon: CircleDollarSign,
    order: 35,
    keywords: ["税收", "金钱", "工业", "地块收入", "tax", "income", "industry"]
  },
  {
    action: "toggle-scale",
    label: "打开或关闭地图大小设置",
    labelKey: "map.command.toggle-scale",
    icon: Maximize2,
    order: 36,
    keywords: ["地图大小", "对象倍率", "尺寸", "scale", "size"]
  },
  {
    action: "situation-countries",
    label: "态势按国家查看",
    labelKey: "map.command.situation-countries",
    icon: UsersRound,
    order: 37,
    keywords: ["态势", "国家", "二级菜单", "countries", "situation"]
  },
  {
    action: "situation-alliances",
    label: "态势按阵营查看",
    labelKey: "map.command.situation-alliances",
    icon: Shield,
    order: 38,
    keywords: ["态势", "阵营", "联盟", "二级菜单", "alliances", "situation"]
  },
  {
    action: "toggle-situation-pin",
    label: "固定或取消固定态势窗口",
    labelKey: "map.command.toggle-situation-pin",
    icon: Pin,
    order: 39,
    keywords: ["态势", "固定窗口", "取消固定", "pin", "situation"]
  },
  {
    action: "toggle-situation-expand",
    label: "展开或还原态势图表",
    labelKey: "map.command.toggle-situation-expand",
    icon: Expand,
    order: 40,
    keywords: ["态势", "图表", "全屏", "展开", "expand", "chart", "situation"]
  }
];

export function mapWorkspaceCommands(): readonly EditorModuleCommand[] {
  return COMMANDS.map((descriptor) => ({
    id: `${MODULE_ID}.${descriptor.action}`,
    label: descriptor.label,
    labelKey: descriptor.labelKey,
    keywords: [
      ...descriptor.keywords,
      "地图工作区",
      "二级菜单",
      "导航",
      "快捷键",
      "map workspace",
      "secondary menu",
      "navigation",
      "shortcut"
    ],
    icon: descriptor.icon,
    order: descriptor.order,
    defaultBindings: [],
    bindingContext: `module:${MODULE_ID}`,
    isVisible: (runtime) => runtime.activeModuleId === MODULE_ID,
    isEnabled: (runtime) =>
      runtime.activeModuleId === MODULE_ID
      && !runtime.workspaceBusy
      && (activeHost?.host.canRun(descriptor.action) ?? false),
    run: () => {
      activeHost?.host.run(descriptor.action);
    }
  }));
}

export function registerMapWorkspaceCommandHost(
  host: MapWorkspaceCommandHost
): { dispose(): boolean } {
  const token = Symbol(MODULE_ID);
  activeHost = { token, host };
  return {
    dispose: () => {
      if (!activeHost || activeHost.token !== token) return false;
      activeHost = null;
      return true;
    }
  };
}
