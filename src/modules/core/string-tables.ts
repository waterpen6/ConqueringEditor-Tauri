import { Languages } from "@lucide/vue";
import { stringTablesLocaleMessages } from "../../i18n/bundles/string-tables";
import { stringTablesExporter } from "../../managed-resource-exporters";
import { EDITOR_MODULE_API_VERSION, type EditorModuleContribution } from "../contracts";

export const stringTablesModule: EditorModuleContribution = {
  apiVersion: EDITOR_MODULE_API_VERSION,
  id: "string-tables",
  label: "本地化",
  description: "供业务页面读取的多语言文案资源",
  order: 74,
  icon: Languages,
  navigation: false,
  localeMessages: stringTablesLocaleMessages,
  managedResourceExporters: [stringTablesExporter],
  capabilities: [
    "managed-resource-exporters.string-tables-v1"
  ]
};
