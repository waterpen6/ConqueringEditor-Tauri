import { LayoutDashboard } from "@lucide/vue";
import { mainHudLocaleMessages } from "../../i18n/bundles/main-hud";
import {
  BANK_SCREEN_INTERFACE_VIEW_ID,
  createInterfaceViewNavigationTarget,
  COMMANDER_SCREEN_INTERFACE_VIEW_ID,
  COUNTRY_SELECT_INTERFACE_VIEW_ID,
  FLOATING_OVERLAY_INTERFACE_VIEW_ID,
  INTERFACE_PANEL_API_VERSION,
  LOADING_SCREEN_INTERFACE_VIEW_ID,
  MAIN_HUD_INTERFACE_VIEW_ID,
  OPTIONS_SCREEN_INTERFACE_VIEW_ID,
  PAUSE_POPUP_INTERFACE_VIEW_ID,
  ROUND_START_UI_INTERFACE_VIEW_ID,
  SAVE_SCREEN_INTERFACE_VIEW_ID,
  VICTORY_RESULT_INTERFACE_VIEW_ID
} from "../../interface-panels";
import { mainHudExporter } from "../../managed-resource-exporters";
import {
  EDITOR_MODULE_API_VERSION,
  type EditorModuleContribution
} from "../contracts";

export const mainHudModule: EditorModuleContribution = {
  apiVersion: EDITOR_MODULE_API_VERSION,
  id: "main-hud",
  label: "战场界面",
  labelKey: "module.main-hud.label",
  description: "战场主界面布局与图片",
  descriptionKey: "module.main-hud.description",
  order: 78,
  icon: LayoutDashboard,
  navigation: false,
  workspace: () =>
    import("../../components/main-hud/MainHudWorkspace.vue").then((loaded) => loaded.default),
  inspector: () =>
    import("../../components/main-hud/MainHudInspector.vue").then((loaded) => loaded.default),
  commands: [
    {
      id: "main-hud.open",
      label: "打开战场界面工作区",
      labelKey: "command.module.main-hud-open",
      keywords: [
        "战场界面",
        "界面",
        "战场",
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
      icon: LayoutDashboard,
      run: ({ navigateToModule }) => {
        navigateToModule("interface", createInterfaceViewNavigationTarget(MAIN_HUD_INTERFACE_VIEW_ID));
      }
    }
  ],
  localeMessages: mainHudLocaleMessages,
  managedResourceExporters: [mainHudExporter],
  interfacePanels: [
    {
      apiVersion: INTERFACE_PANEL_API_VERSION,
      id: MAIN_HUD_INTERFACE_VIEW_ID,
      label: "战场界面",
      labelKey: "module.main-hud.label",
      description: "战场主界面布局、素材与游戏画面预览",
      descriptionKey: "module.main-hud.description",
      order: 30,
      component: () =>
        import("../../components/interface/MainHudInterfacePanel.vue").then(
          (loaded) => loaded.default
        ),
      resourceKinds: ["main-hud"],
      formats: ["main-hud-v1"]
    },
    {
      apiVersion: INTERFACE_PANEL_API_VERSION,
      id: ROUND_START_UI_INTERFACE_VIEW_ID,
      label: "回合弹窗",
      labelKey: "main-hud.round-popup.tab",
      description: "回合开始弹窗的真实素材、位置与尺寸",
      descriptionKey: "main-hud.round-popup.description",
      order: 40,
      component: () =>
        import("../../components/interface/RoundStartUiInterfacePanel.vue").then(
          (loaded) => loaded.default
        ),
      resourceKinds: ["main-hud"],
      formats: ["main-hud-v1"]
    },
    {
      apiVersion: INTERFACE_PANEL_API_VERSION,
      id: PAUSE_POPUP_INTERFACE_VIEW_ID,
      label: "暂停弹窗",
      labelKey: "main-hud.pause-popup.tab",
      description: "游戏内右上角暂停按钮弹窗",
      descriptionKey: "main-hud.pause-popup.description",
      order: 41,
      component: () => import("../../components/interface/PausePopupInterfacePanel.vue").then((loaded) => loaded.default),
      resourceKinds: ["main-hud"],
      formats: ["main-hud-v1"]
    },
    {
      apiVersion: INTERFACE_PANEL_API_VERSION,
      id: SAVE_SCREEN_INTERFACE_VIEW_ID,
      label: "存档界面",
      labelKey: "main-hud.save-screen.tab",
      description: "游戏保存与读取存档界面",
      descriptionKey: "main-hud.save-screen.description",
      order: 42,
      component: () => import("../../components/interface/SaveScreenInterfacePanel.vue").then((loaded) => loaded.default),
      resourceKinds: ["main-hud"],
      formats: ["main-hud-v1"]
    },
    {
      apiVersion: INTERFACE_PANEL_API_VERSION,
      id: COMMANDER_SCREEN_INTERFACE_VIEW_ID,
      label: "指挥官界面",
      labelKey: "main-hud.commander-screen.tab",
      description: "主菜单指挥官页面",
      descriptionKey: "main-hud.commander-screen.description",
      order: 43,
      component: () => import("../../components/interface/CommanderScreenInterfacePanel.vue").then((loaded) => loaded.default),
      resourceKinds: ["main-hud"],
      formats: ["main-hud-v1"]
    },
    {
      apiVersion: INTERFACE_PANEL_API_VERSION,
      id: OPTIONS_SCREEN_INTERFACE_VIEW_ID,
      label: "选项界面",
      labelKey: "main-hud.options-screen.tab",
      description: "主菜单与游戏内选项页面",
      descriptionKey: "main-hud.options-screen.description",
      order: 44,
      component: () => import("../../components/interface/OptionsScreenInterfacePanel.vue").then((loaded) => loaded.default),
      resourceKinds: ["main-hud"],
      formats: ["main-hud-v1"]
    },
    {
      apiVersion: INTERFACE_PANEL_API_VERSION,
      id: COUNTRY_SELECT_INTERFACE_VIEW_ID,
      label: "征服选国",
      labelKey: "main-hud.country-select.tab",
      description: "征服剧本进入后的国家选择页面",
      descriptionKey: "main-hud.country-select.description",
      order: 45,
      component: () => import("../../components/interface/CountrySelectInterfacePanel.vue").then((loaded) => loaded.default),
      resourceKinds: ["main-hud"],
      formats: ["main-hud-v1"]
    },
    {
      apiVersion: INTERFACE_PANEL_API_VERSION,
      id: FLOATING_OVERLAY_INTERFACE_VIEW_ID,
      label: "悬浮窗设置",
      labelKey: "main-hud.floating-overlay.tab",
      description: "配置游戏内悬浮窗显示的功能入口",
      descriptionKey: "main-hud.floating-overlay.description",
      order: 46,
      component: () =>
        import("../../components/interface/FloatingOverlaySettingsPanel.vue").then(
          (loaded) => loaded.default
        ),
      resourceKinds: ["main-hud"],
      formats: ["main-hud-v1"]
    },
    {
      apiVersion: INTERFACE_PANEL_API_VERSION,
      id: VICTORY_RESULT_INTERFACE_VIEW_ID,
      label: "胜利结算",
      labelKey: "main-hud.victory-result.tab",
      description: "战斗胜利后的原版结算页面",
      descriptionKey: "main-hud.victory-result.description",
      order: 47,
      component: () =>
        import("../../components/interface/VictoryResultInterfacePanel.vue").then(
          (loaded) => loaded.default
        ),
      resourceKinds: ["main-hud"],
      formats: ["main-hud-v1"]
    },
    {
      apiVersion: INTERFACE_PANEL_API_VERSION,
      id: LOADING_SCREEN_INTERFACE_VIEW_ID,
      label: "原生加载页",
      labelKey: "main-hud.loading-screen.tab",
      description: "游戏启动加载页的图片、布局与随机提示",
      descriptionKey: "main-hud.loading-screen.description",
      order: 48,
      component: () =>
        import("../../components/interface/LoadingScreenInterfacePanel.vue").then(
          (loaded) => loaded.default
        ),
      resourceKinds: ["main-hud"],
      formats: ["main-hud-v1"]
    },
    {
      apiVersion: INTERFACE_PANEL_API_VERSION,
      id: BANK_SCREEN_INTERFACE_VIEW_ID,
      label: "银行页面",
      labelKey: "main-hud.bank-screen.tab",
      description: "战役回合开始时打开的原生银行页面",
      descriptionKey: "main-hud.bank-screen.description",
      order: 49,
      component: () =>
        import("../../components/interface/BankScreenInterfacePanel.vue").then(
          (loaded) => loaded.default
        ),
      resourceKinds: ["main-hud"],
      formats: ["main-hud-v1"]
    }
  ],
  capabilities: [
    "workspace.main-hud",
    "workspace.round-start-ui",
    "workspace.interface-screen-designers",
    "managed-resource-exporters.main-hud-v1",
    "interface-panels.main-hud-v1"
  ]
};
