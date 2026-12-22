import { CircleUserRound } from "@lucide/vue";
import { generalPortraitsLocaleMessages } from "../../i18n/bundles/general-portraits";
import { commanderDefinitionsLocaleMessages } from "../../i18n/bundles/commander-definitions";
import { commanderDefinitionsExporter, generalPortraitsExporter } from "../../managed-resource-exporters";
import { commanderEntitySearchProvider, portraitEntitySearchProvider } from "../../search-providers";
import { defineCoreWorkspaceModule } from "./define-workspace-module";

export const generalPortraitsModule = defineCoreWorkspaceModule({
  id: "general-portraits",
  label: "将领",
  labelKey: "module.general-portraits.label",
  description: "立绘、军衔与勋章等级",
  descriptionKey: "module.general-portraits.description",
  order: 72,
  icon: CircleUserRound,
  workspace: () =>
    import("../../components/generals/GeneralsWorkspace.vue").then(
      (loaded) => loaded.default
    ),
  localeMessages: [...generalPortraitsLocaleMessages, ...commanderDefinitionsLocaleMessages],
  managedResourceExporters: [generalPortraitsExporter, commanderDefinitionsExporter],
  searchProviders: [portraitEntitySearchProvider, commanderEntitySearchProvider],
  capabilities: [
    "workspace.general-portraits",
    "workspace.commander-definitions",
    "managed-resource-exporters.general-portraits-v1",
    "search.general-portraits.v1",
    "managed-resource-exporters.commander-definitions-v1",
    "search.commander-definitions.v1"
  ]
});
