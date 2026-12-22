import {
  Focus,
  GitFork,
  MousePointer2,
  Paintbrush,
  Repeat2,
  ScanSearch
} from "@lucide/vue";
import type { MapToolId, MapToolSurfaceKind } from "../map-tools/contracts";
import {
  MAP_CONTEXT_ACTION_API_VERSION,
  type MapContextActionChoice,
  type MapContextActionContext,
  type MapContextActionContribution
} from "./contracts";

interface ToolActionOptions {
  readonly id: string;
  readonly toolId: MapToolId;
  readonly label: string;
  readonly description: string;
  readonly order: number;
  readonly icon: MapContextActionContribution["icon"];
  readonly group?: string;
  readonly surfaceKinds?: readonly MapToolSurfaceKind[];
  readonly areaRequired?: boolean;
  readonly selectCurrentArea?: boolean;
  readonly seedArea?: boolean;
  readonly revealAreaDetails?: boolean;
}

interface TopologyChoiceDefinition {
  readonly id: "connect" | "disconnect" | "block" | "restore";
  readonly toolId: MapToolId;
  readonly label: string;
  readonly description: string;
}

const topologyChoiceDefinitions: readonly TopologyChoiceDefinition[] = [
  {
    id: "connect",
    toolId: "connect",
    label: "建立物理连接",
    description: "把当前地块设为第一个端点"
  },
  {
    id: "disconnect",
    toolId: "disconnect",
    label: "断开物理连接",
    description: "从当前地块开始删除邻接"
  },
  {
    id: "block",
    toolId: "block",
    label: "阻断通行",
    description: "保留邻接但禁止双方通行"
  },
  {
    id: "restore",
    toolId: "restore",
    label: "恢复通行",
    description: "恢复既有邻接的双方通行"
  }
];

function toolAction(options: ToolActionOptions): MapContextActionContribution {
  const areaRequired = options.areaRequired ?? true;
  const surfaceKinds = options.surfaceKinds ?? ["map"];
  return {
    apiVersion: MAP_CONTEXT_ACTION_API_VERSION,
    id: options.id,
    label: options.label,
    labelKey: `map.context.${options.id}.label`,
    description: options.description,
    descriptionKey: `map.context.${options.id}.description`,
    order: options.order,
    group: options.group ?? "drawing-mode",
    icon: options.icon,
    focusTarget: options.revealAreaDetails ? "area-details" : "canvas",
    visible: (context) =>
      surfaceKinds.includes(context.surface.kind)
      && (!areaRequired || context.area !== null),
    disabled: (context) =>
      (areaRequired && context.area === null)
      || (context.getToolState(options.toolId)?.disabled ?? true),
    disabledReason: (context) =>
      context.getToolState(options.toolId)?.disabledReason
      ?? context.translate(
        "map.context.tool-unavailable",
        {},
        "当前地图工具不可用"
      ),
    execute: async (context) => {
      if (context.signal.aborted) return;
      if ((areaRequired || options.selectCurrentArea) && context.area) {
        context.selectArea(context.area);
      }
      if (!context.activateTool(options.toolId, true) || context.signal.aborted) return;
      if (options.seedArea) await context.activateArea(context.area);
      if (options.revealAreaDetails && !context.signal.aborted) {
        context.revealAreaDetails?.();
      }
    }
  };
}

function topologyChoices(context: MapContextActionContext): readonly MapContextActionChoice[] {
  return topologyChoiceDefinitions.map((choice) => {
    const state = context.getToolState(choice.toolId);
    return {
      id: choice.id,
      label: context.translate(
        `map.context.topology-mode.choice.${choice.id}.label`,
        {},
        choice.label
      ),
      description: context.translate(
        `map.context.topology-mode.choice.${choice.id}.description`,
        {},
        choice.description
      ),
      selected: state?.active ?? false,
      disabled: state?.disabled ?? true,
      disabledReason: state?.disabledReason
        || context.translate("map.context.tool-unavailable", {}, "当前地图工具不可用")
    };
  });
}

const selectModeAction = toolAction({
  id: "select-mode",
  toolId: "select",
  label: "点选查看",
  description: "切换为地块点选、查看与地图平移模式",
  order: 0,
  icon: MousePointer2,
  surfaceKinds: ["map", "scenario"],
  areaRequired: false,
  selectCurrentArea: true
});

const mapRulesAction = toolAction({
  id: "map-rules-mode",
  toolId: "rules",
  label: "地图规则",
  description: "配置地图横向循环等运行规则",
  order: 10,
  icon: Repeat2,
  areaRequired: false
});

const paintAreaAction = toolAction({
  id: "paint-area",
  toolId: "paint",
  label: "栅格归属绘制",
  description: "将当前地块设为归属目标并进入连续绘制模式",
  order: 20,
  icon: Paintbrush
});

const topologyModeAction: MapContextActionContribution = {
  apiVersion: MAP_CONTEXT_ACTION_API_VERSION,
  id: "topology-mode",
  label: "连接关系",
  labelKey: "map.context.topology-mode.label",
  description: "建立、断开、阻断或恢复地块连接",
  descriptionKey: "map.context.topology-mode.description",
  order: 50,
  group: "drawing-mode",
  icon: GitFork,
  visible: (context) => context.area !== null,
  disabled: (context) => topologyChoices(context).every((choice) => choice.disabled),
  disabledReason: (context) => context.translate(
    "map.context.topology-mode.unavailable",
    {},
    "当前工程不支持连接关系编辑"
  ),
  choices: topologyChoices,
  execute: async (context, choiceId) => {
    if (!context.area || context.signal.aborted || !choiceId) return;
    const choice = topologyChoiceDefinitions.find((entry) => entry.id === choiceId);
    if (!choice) throw new Error("连接关系操作已失效，请重新打开快捷菜单。");
    context.selectArea(context.area);
    if (!context.activateTool(choice.toolId, true) || context.signal.aborted) return;
    await context.activateArea(context.area);
  }
};

const inspectAreaAction: MapContextActionContribution = {
  apiVersion: MAP_CONTEXT_ACTION_API_VERSION,
  id: "inspect-area",
  label: "地块全属性",
  labelKey: "map.context.inspect-area.label",
  description: "在右侧检查器中查看并编辑当前地块",
  descriptionKey: "map.context.inspect-area.description",
  order: 100,
  group: "current-area",
  icon: ScanSearch,
  focusTarget: "area-details",
  visible: (context) => context.surface.kind === "map" && context.area !== null,
  execute: (context) => {
    if (!context.area || context.signal.aborted) return;
    context.selectArea(context.area);
    context.revealAreaDetails?.();
  }
};

const fitViewAction: MapContextActionContribution = {
  apiVersion: MAP_CONTEXT_ACTION_API_VERSION,
  id: "fit-view",
  label: "适配窗口",
  labelKey: "map.context.fit-view.label",
  description: "缩放并居中以显示整张地图",
  descriptionKey: "map.context.fit-view.description",
  order: 200,
  group: "view",
  icon: Focus,
  execute: (context) => context.fitToView()
};

export const coreMapContextActions: readonly MapContextActionContribution[] = [
  selectModeAction,
  mapRulesAction,
  paintAreaAction,
  topologyModeAction,
  inspectAreaAction,
  fitViewAction
];
