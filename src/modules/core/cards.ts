import { CreditCard } from "@lucide/vue";
import { coreCardFields } from "../../card-fields";
import { cardsLocaleMessages } from "../../i18n/bundles/cards";
import { cardEntitySearchProvider } from "../../search-providers";
import { defineCoreWorkspaceModule } from "./define-workspace-module";

export const cardsModule = defineCoreWorkspaceModule({
  id: "cards",
  label: "卡片",
  labelKey: "module.cards.label",
  description: "卡片定义与国家可用性",
  descriptionKey: "module.cards.description",
  order: 70,
  icon: CreditCard,
  workspace: () =>
    import("../../components/cards/CardWorkspace.vue").then((loaded) => loaded.default),
  localeMessages: cardsLocaleMessages,
  cardFields: coreCardFields,
  searchProviders: [cardEntitySearchProvider],
  capabilities: ["workspace.cards", "card-fields.v1", "search.card-definitions.v1"]
});
