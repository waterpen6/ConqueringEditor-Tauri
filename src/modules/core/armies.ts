import { Bot } from "@lucide/vue";
import { coreArmyFields } from "../../army-fields";
import { armiesLocaleMessages } from "../../i18n/bundles/armies";
import { armyEntitySearchProvider } from "../../search-providers";
import { defineCoreWorkspaceModule } from "./define-workspace-module";

export const armiesModule = defineCoreWorkspaceModule({
  id: "armies",
  label: "兵种",
  labelKey: "module.armies.label",
  description: "定义、图片与数值",
  descriptionKey: "module.armies.description",
  order: 60,
  icon: Bot,
  workspace: () =>
    import("../../components/armies/ArmyWorkspace.vue").then((loaded) => loaded.default),
  localeMessages: armiesLocaleMessages,
  armyFields: coreArmyFields,
  searchProviders: [armyEntitySearchProvider],
  capabilities: ["workspace.armies", "army-fields.v1", "search.army-definitions.v1"]
});
