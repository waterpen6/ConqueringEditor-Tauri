import { Building2, CircleDollarSign, Paintbrush, Waves } from "@lucide/vue";
import { defineAsyncComponent } from "vue";
import { scenarioAreaBrushLocaleMessages } from "../i18n/bundles/scenario-area-brush";
import type { ScenarioMode } from "../types/contracts";
import { createScenarioAreaBrushToolController } from "./controllers/scenario-area-brush";
import { createScenarioIncomeBrushToolController } from "./controllers/scenario-income-brush";
import { createScenarioTerrainBrushToolController } from "./controllers/scenario-terrain-brush";
import { createScenarioStructureBrushToolController } from "./controllers/scenario-structure-brush";
import { MAP_TOOL_API_VERSION, type MapToolContribution } from "./contracts";

const ScenarioAreaBrushToolPanel = defineAsyncComponent(
  () => import("./panels/ScenarioAreaBrushToolPanel.vue")
);
const ScenarioIncomeBrushToolPanel = defineAsyncComponent(
  () => import("./panels/ScenarioIncomeBrushToolPanel.vue")
);
const ScenarioTerrainBrushToolPanel = defineAsyncComponent(
  () => import("./panels/ScenarioTerrainBrushToolPanel.vue")
);

export function scenarioStructureBrushTool(mode: ScenarioMode): MapToolContribution {
  const toolId = `structure-brush-${mode}`;
  return {
    apiVersion: MAP_TOOL_API_VERSION, id: toolId, label: "建筑与设施",
    description: "点击单个地块或使用圆形笔刷添加城市、工厂和军事设施，也可分类清除",
    order: 18, icon: Building2, surfaceKinds: ["scenario"], scenarioModes: [mode],
    capability: "scenario-object-edit",
    panel: defineAsyncComponent(() => import("./panels/ScenarioStructureBrushToolPanel.vue")),
    createController: context => createScenarioStructureBrushToolController(context, mode, toolId)
  };
}

export function scenarioTerrainBrushTool(mode: ScenarioMode): MapToolContribution {
  const toolId = `terrain-brush-${mode}`;
  return {
    apiVersion: MAP_TOOL_API_VERSION,
    id: toolId,
    label: "海陆快速修改",
    description: "按住左键涂抹，批量设置共享地图地块为陆地或海洋",
    order: 15,
    icon: Waves,
    surfaceKinds: ["scenario"],
    scenarioModes: [mode],
    panel: ScenarioTerrainBrushToolPanel,
    createController: context => createScenarioTerrainBrushToolController(context, mode, toolId)
  };
}

export function scenarioQuickPaintTool(mode: ScenarioMode): MapToolContribution {
  const toolId = `quick-paint-${mode}`;
  return {
    apiVersion: MAP_TOOL_API_VERSION,
    id: toolId,
    label: "快速填色",
    labelKey: `map.tool.${toolId}.label`,
    description: "连续设置场景地块的国家归属并自动启用地块",
    descriptionKey: `map.tool.${toolId}.description`,
    order: 10,
    icon: Paintbrush,
    surfaceKinds: ["scenario"],
    scenarioModes: [mode],
    capability: "scenario-area-brush-edit",
    panel: ScenarioAreaBrushToolPanel,
    localeMessages: scenarioAreaBrushLocaleMessages(mode, toolId),
    createController: (context) =>
      createScenarioAreaBrushToolController(context, mode, toolId)
  };
}

export function scenarioIncomeBrushTool(mode: ScenarioMode): MapToolContribution {
  const toolId = `income-brush-${mode}`;
  return {
    apiVersion: MAP_TOOL_API_VERSION,
    id: toolId,
    label: "税收设置",
    labelKey: `map.tool.${toolId}.label`,
    description: "使用 M/F 选择金钱或工业并逐地块写入默认值",
    descriptionKey: `map.tool.${toolId}.description`,
    order: 20,
    icon: CircleDollarSign,
    surfaceKinds: ["scenario"],
    scenarioModes: [mode],
    panel: ScenarioIncomeBrushToolPanel,
    createController: (context) =>
      createScenarioIncomeBrushToolController(context, mode, toolId)
  };
}
