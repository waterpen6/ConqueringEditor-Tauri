import { Handshake } from "@lucide/vue";
import { diplomacyLocaleMessages } from "../../i18n/bundles/diplomacy";
import { defineCoreWorkspaceModule } from "./define-workspace-module";

export const diplomacyModule = defineCoreWorkspaceModule({
  id: "diplomacy",
  label: "外交",
  labelKey: "module.diplomacy.label",
  description: "阵营关系、盟友攻击与背叛策略",
  descriptionKey: "module.diplomacy.description",
  order: 45,
  icon: Handshake,
  workspace: () =>
    import("../../components/diplomacy/DiplomacyWorkspace.vue").then(
      (loaded) => loaded.default
    ),
  localeMessages: diplomacyLocaleMessages,
  capabilities: ["workspace.diplomacy"]
});
