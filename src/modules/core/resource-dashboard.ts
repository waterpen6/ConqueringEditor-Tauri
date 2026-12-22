import { ChartNoAxesCombined } from "@lucide/vue";
import { resourceDashboardLocaleMessages } from "../../i18n/bundles/resource-dashboard";
import {
  EDITOR_MODULE_API_VERSION,
  type EditorModuleContribution
} from "../contracts";

export const resourceDashboardModule: EditorModuleContribution = {
  apiVersion: EDITOR_MODULE_API_VERSION,
  id: "resource-dashboard",
  label: "态势",
  labelKey: "module.resource-dashboard.label",
  description: "剧本开局资源与阵营实力对比",
  descriptionKey: "module.resource-dashboard.description",
  order: 46,
  icon: ChartNoAxesCombined,
  navigation: false,
  localeMessages: resourceDashboardLocaleMessages,
  capabilities: ["workspace.resource-dashboard"]
};
