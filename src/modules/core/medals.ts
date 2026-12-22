import { Medal } from "@lucide/vue";
import { medalsLocaleMessages } from "../../i18n/bundles/medals";
import { medalRulesExporter } from "../../managed-resource-exporters";
import { defineCoreWorkspaceModule } from "./define-workspace-module";

export const medalsModule = defineCoreWorkspaceModule({
  id: "medals",
  label: "勋章",
  labelKey: "module.medals.label",
  description: "勋章加成与军衔成长规则",
  descriptionKey: "module.medals.description",
  order: 72,
  icon: Medal,
  workspace: () =>
    import("../../components/medals/MedalRulesWorkspace.vue").then((loaded) => loaded.default),
  localeMessages: medalsLocaleMessages,
  managedResourceExporters: [medalRulesExporter],
  capabilities: [
    "workspace.medals",
    "managed-resource-exporters.medal-rules-v1"
  ]
});
