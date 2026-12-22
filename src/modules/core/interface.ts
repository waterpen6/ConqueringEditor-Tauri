import { PanelTop } from "@lucide/vue";
import { interfaceLocaleMessages } from "../../i18n/bundles/interface";
import {
  coreInterfacePanels,
  createInterfaceViewNavigationTarget,
  INTERFACE_MAIN_MENU_VIEW_ID
} from "../../interface-panels";
import {
  appBuildIdentityExporter,
  appIconsExporter,
  appNamesExporter,
  battleMusicExporter,
  soundEffectsExporter,
  campaignCardAtlasesExporter,
  mainMenuBackgroundsExporter,
  mainMenuTitleAtlasesExporter
} from "../../managed-resource-exporters";
import { defineCoreWorkspaceModule } from "./define-workspace-module";

export const interfaceModule = defineCoreWorkspaceModule({
  id: "interface",
  label: "界面",
  labelKey: "module.interface.label",
  description: "主菜单背景、音乐与应用外观",
  descriptionKey: "module.interface.description",
  order: 80,
  icon: PanelTop,
  workspace: () =>
    import("../../components/interface/InterfaceWorkspace.vue").then((loaded) => loaded.default),
  localeMessages: interfaceLocaleMessages,
  commands: [
    {
      id: "interface.navigation.main-menu-preview",
      label: "主菜单预览",
      labelKey: "interface.workspace.game-preview.tab",
      keywords: [
        "界面",
        "主菜单",
        "游戏预览",
        "二级菜单",
        "页签",
        "打开",
        "导航",
        "快捷键",
        "interface",
        "main menu",
        "preview",
        "tab",
        "navigation",
        "shortcut"
      ],
      icon: PanelTop,
      run: ({ navigateToModule }) => {
        navigateToModule("interface", createInterfaceViewNavigationTarget(INTERFACE_MAIN_MENU_VIEW_ID));
      }
    }
  ],
  managedResourceExporters: [
    mainMenuBackgroundsExporter,
    mainMenuTitleAtlasesExporter,
    campaignCardAtlasesExporter,
    battleMusicExporter,
    soundEffectsExporter,
    appIconsExporter,
    appNamesExporter,
    appBuildIdentityExporter
  ],
  interfacePanels: coreInterfacePanels,
  capabilities: [
    "workspace.interface",
    "managed-resource-exporters.main-menu-backgrounds-v1",
    "managed-resource-exporters.main-menu-title-atlases-v1",
    "managed-resource-exporters.campaign-card-atlases-v1",
    "managed-resource-exporters.battle-music-v2",
    "managed-resource-exporters.app-icons-v1",
    "managed-resource-exporters.app-names-v1",
    "managed-resource-exporters.app-build-identity-v1",
    "interface-panels.v1"
  ]
});
