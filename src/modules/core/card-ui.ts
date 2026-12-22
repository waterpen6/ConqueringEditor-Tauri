import { PanelsTopLeft } from "@lucide/vue";
import { cardUiLocaleMessages } from "../../i18n/bundles/card-ui";
import {
  CARD_UI_INTERFACE_VIEW_ID,
  createInterfaceViewNavigationTarget,
  INTERFACE_PANEL_API_VERSION
} from "../../interface-panels";
import { cardUiExporter } from "../../managed-resource-exporters";
import {
  EDITOR_MODULE_API_VERSION,
  type EditorModuleContribution
} from "../contracts";

export const cardUiModule: EditorModuleContribution = {
  apiVersion: EDITOR_MODULE_API_VERSION,
  id: "card-ui",
  label: "卡片界面",
  labelKey: "module.card-ui.label",
  description: "卡片界面布局与图片",
  descriptionKey: "module.card-ui.description",
  order: 75,
  icon: PanelsTopLeft,
  navigation: false,
  workspace: () =>
    import("../../components/card-ui/CardUiWorkspace.vue").then((loaded) => loaded.default),
  inspector: () =>
    import("../../components/card-ui/CardUiInspector.vue").then((loaded) => loaded.default),
  commands: [
    {
      id: "card-ui.open",
      label: "打开卡片界面工作区",
      labelKey: "command.module.card-ui-open",
      keywords: [
        "卡片界面",
        "界面",
        "卡片",
        "工作区",
        "页面",
        "打开",
        "导航",
        "快捷键",
        "page",
        "open",
        "navigation",
        "shortcut"
      ],
      icon: PanelsTopLeft,
      run: ({ navigateToModule }) => {
        navigateToModule("interface", createInterfaceViewNavigationTarget(CARD_UI_INTERFACE_VIEW_ID));
      }
    }
  ],
  localeMessages: cardUiLocaleMessages,
  managedResourceExporters: [cardUiExporter],
  interfacePanels: [
    {
      apiVersion: INTERFACE_PANEL_API_VERSION,
      id: CARD_UI_INTERFACE_VIEW_ID,
      label: "卡片界面",
      labelKey: "module.card-ui.label",
      description: "卡片界面布局、素材与游戏画面预览",
      descriptionKey: "module.card-ui.description",
      order: 20,
      component: () =>
        import("../../components/interface/CardUiInterfacePanel.vue").then(
          (loaded) => loaded.default
        ),
      resourceKinds: ["card-ui"],
      formats: ["card-ui-v1"]
    }
  ],
  capabilities: [
    "workspace.card-ui",
    "managed-resource-exporters.card-ui-v1",
    "interface-panels.card-ui-v1"
  ]
};
