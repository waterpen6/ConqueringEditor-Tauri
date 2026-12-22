import { Map } from "@lucide/vue";
import { mapLocaleMessages } from "../../i18n/bundles/map";
import { mapWorkspaceCommands } from "../../features/map-navigation/commands";
import { coreMapContextActions } from "../../map-context-actions/core-actions";
import { coreMapTools } from "../../map-tools/core-tools";
import {
  scenarioPropertyPanelCommands,
  scenarioQuickPaintCommand
} from "../../map-tools";
import {
  mapDisplayExporter,
  mapObjectScaleExporter
} from "../../managed-resource-exporters";
import { defineCoreWorkspaceModule } from "./define-workspace-module";

export const mapModule = defineCoreWorkspaceModule({
  id: "map",
  label: "地图",
  labelKey: "module.map.label",
  description: "剧本编排与地图数据",
  descriptionKey: "module.map.description",
  order: 10,
  icon: Map,
  defaultWorkspace: true,
  workspace: () =>
    import("../../components/map/MapWorkspace.vue").then((loaded) => loaded.default),
  localeMessages: mapLocaleMessages,
  commands: [
    scenarioQuickPaintCommand("map"),
    ...scenarioPropertyPanelCommands("map"),
    ...mapWorkspaceCommands()
  ],
  managedResourceExporters: [mapDisplayExporter, mapObjectScaleExporter],
  mapTools: coreMapTools,
  mapContextActions: coreMapContextActions,
  capabilities: [
    "workspace.map",
    "managed-resource-exporters.map-display-v1",
    "managed-resource-exporters.map-object-scale-v1"
  ]
});
