import {
  Combine,
  Link2,
  MousePointer2,
  Paintbrush,
  Repeat2,
  Split,
  Unlink2
} from "@lucide/vue";
import { defineAsyncComponent } from "vue";
import { coreMapToolLocaleMessages } from "../i18n/bundles/map-tools";
import { createRasterToolController } from "./controllers/raster";
import { createMapRulesToolController } from "./controllers/rules";
import { createSelectToolController } from "./controllers/select";
import { createTopologyToolController } from "./controllers/topology";
import { MAP_TOOL_API_VERSION, type MapToolContribution } from "./contracts";

const MapRulesToolPanel = defineAsyncComponent(() => import("./panels/MapRulesToolPanel.vue"));
const RasterToolPanel = defineAsyncComponent(() => import("./panels/RasterToolPanel.vue"));
const TopologyToolPanel = defineAsyncComponent(() => import("./panels/TopologyToolPanel.vue"));

export const CORE_MAP_TOOL_IDS = [
  "select",
  "rules",
  "connect",
  "disconnect",
  "block",
  "restore",
  "paint"
] as const;

export const coreMapTools: readonly MapToolContribution[] = [
  {
    apiVersion: MAP_TOOL_API_VERSION,
    id: "select",
    label: "点选",
    labelKey: "map.tool.select.label",
    description: "点选地块并平移地图",
    descriptionKey: "map.tool.select.description",
    order: 0,
    icon: MousePointer2,
    surfaceKinds: ["map", "scenario"],
    localeMessages: coreMapToolLocaleMessages.select,
    createController: createSelectToolController
  },
  {
    apiVersion: MAP_TOOL_API_VERSION,
    id: "rules",
    label: "规则",
    labelKey: "map.tool.rules.label",
    description: "配置地图横向循环等运行规则",
    descriptionKey: "map.tool.rules.description",
    order: 5,
    icon: Repeat2,
    surfaceKinds: ["map"],
    capability: "map-wrap-x",
    panel: MapRulesToolPanel,
    localeMessages: coreMapToolLocaleMessages.rules,
    createController: createMapRulesToolController
  },
  {
    apiVersion: MAP_TOOL_API_VERSION,
    id: "connect",
    label: "连接",
    labelKey: "map.tool.connect.label",
    description: "在两个地块之间建立双向物理邻接",
    descriptionKey: "map.tool.connect.description",
    order: 10,
    icon: Combine,
    surfaceKinds: ["map", "scenario"],
    capability: "topology-physical-edit",
    panel: TopologyToolPanel,
    localeMessages: coreMapToolLocaleMessages.connect,
    createController: (context) => createTopologyToolController(context, "connect")
  },
  {
    apiVersion: MAP_TOOL_API_VERSION,
    id: "disconnect",
    label: "断开",
    labelKey: "map.tool.disconnect.label",
    description: "删除两个地块之间的双向物理邻接",
    descriptionKey: "map.tool.disconnect.description",
    order: 20,
    icon: Split,
    surfaceKinds: ["map", "scenario"],
    capability: "topology-physical-edit",
    panel: TopologyToolPanel,
    localeMessages: coreMapToolLocaleMessages.disconnect,
    createController: (context) => createTopologyToolController(context, "disconnect")
  },
  {
    apiVersion: MAP_TOOL_API_VERSION,
    id: "block",
    label: "阻断",
    labelKey: "map.tool.block.label",
    description: "阻断两个既有物理邻接地块的通行",
    descriptionKey: "map.tool.block.description",
    order: 30,
    icon: Unlink2,
    surfaceKinds: ["map", "scenario"],
    capability: "topology-block-edit",
    panel: TopologyToolPanel,
    localeMessages: coreMapToolLocaleMessages.block,
    createController: (context) => createTopologyToolController(context, "block")
  },
  {
    apiVersion: MAP_TOOL_API_VERSION,
    id: "restore",
    label: "恢复",
    labelKey: "map.tool.restore.label",
    description: "恢复两个既有物理邻接地块的通行",
    descriptionKey: "map.tool.restore.description",
    order: 40,
    icon: Link2,
    surfaceKinds: ["map", "scenario"],
    capability: "topology-block-edit",
    panel: TopologyToolPanel,
    localeMessages: coreMapToolLocaleMessages.restore,
    createController: (context) => createTopologyToolController(context, "restore")
  },
  {
    apiVersion: MAP_TOOL_API_VERSION,
    id: "paint",
    label: "归属刷",
    labelKey: "map.tool.paint.label",
    description: "把保守栅格笔划归属到已选地块",
    descriptionKey: "map.tool.paint.description",
    order: 50,
    icon: Paintbrush,
    capability: "raster-cell-edit",
    panel: RasterToolPanel,
    localeMessages: coreMapToolLocaleMessages.paint,
    createController: createRasterToolController
  }
];
