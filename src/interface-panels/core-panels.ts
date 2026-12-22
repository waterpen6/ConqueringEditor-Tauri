import type { InterfacePanelContribution } from "./contracts";
import { CAMPAIGN_VICTORY_CONDITIONS_INTERFACE_VIEW_ID } from "./view-navigation";

export const coreInterfacePanels = Object.freeze([
  {
    apiVersion: 1,
    id: "interface.main-menu-backgrounds",
    label: "主菜单背景",
    labelKey: "interface.workspace.background.title",
    description: "管理四档固定尺寸主菜单背景",
    descriptionKey: "interface.workspace.background.description",
    order: 10,
    navigation: false,
    component: () =>
      import("../components/interface/MainMenuBackgroundPanel.vue").then(
        (loaded) => loaded.default
      ),
    resourceKinds: ["main-menu-backgrounds"],
    formats: ["main-menu-backgrounds-v1"]
  },
  {
    apiVersion: 1,
    id: "interface.main-menu-title-atlases",
    label: "主菜单标题图集",
    labelKey: "interface.workspace.titles.title",
    description: "管理默认与简体中文标题图集",
    descriptionKey: "interface.workspace.titles.description",
    order: 20,
    navigation: false,
    component: () =>
      import("../components/interface/MainMenuTitleAtlasPanel.vue").then(
        (loaded) => loaded.default
      ),
    resourceKinds: ["main-menu-title-atlases"],
    formats: ["main-menu-title-atlases-v1"]
  },
  {
    apiVersion: 1,
    id: "interface.campaign-card-atlases",
    label: "四大战役成品卡",
    labelKey: "interface.workspace.campaign-cards.title",
    description: "管理四大战役共享 Atlas 中的成品卡",
    descriptionKey: "interface.workspace.campaign-cards.description",
    order: 30,
    navigation: false,
    component: () =>
      import("../components/interface/CampaignCardAtlasPanel.vue").then(
        (loaded) => loaded.default
      ),
    resourceKinds: ["campaign-card-atlases"],
    formats: ["campaign-card-atlases-v1"]
  },
  {
    apiVersion: 1,
    id: "interface.battle-music",
    label: "全局背景音乐",
    labelKey: "interface.workspace.music.title",
    description: "管理四个可独立启停的全局音乐槽位",
    descriptionKey: "interface.workspace.music.description",
    order: 50,
    component: () =>
      import("../components/interface/BattleMusicPanel.vue").then(
        (loaded) => loaded.default
      ),
    resourceKinds: ["battle-music", "sound-effects"],
    formats: ["battle-music-v2", "sound-effects-v1"]
  },
  {
    apiVersion: 1,
    id: CAMPAIGN_VICTORY_CONDITIONS_INTERFACE_VIEW_ID,
    label: "战役胜利条件",
    labelKey: "interface.workspace.campaign-victory.tab",
    description: "配置战役页面第一弹窗中的初始与重大胜利回合数",
    descriptionKey: "interface.workspace.campaign-victory.description",
    order: 45,
    component: () =>
      import("../components/interface/CampaignVictoryConditionsInterfacePanel.vue").then(
        (loaded) => loaded.default
      ),
    resourceKinds: ["battle-presentation"],
    formats: ["battle-presentation-v1"]
  },
  {
    apiVersion: 1,
    id: "interface.conquest-victory-conditions",
    label: "征服胜利条件",
    description: "按征服剧本编辑胜利规则、显示文字及布局",
    order: 46,
    component: () => import("../components/interface/ConquestVictoryConditionsInterfacePanel.vue").then(loaded => loaded.default),
    resourceKinds: ["battle-presentation"],
    formats: ["battle-presentation-v1"]
  },
  {
    apiVersion: 1,
    id: "interface.app-information",
    label: "应用信息",
    labelKey: "interface.workspace.app-information.title",
    description: "管理应用图标、应用名称与发布信息",
    descriptionKey: "interface.workspace.app-information.description",
    order: 60,
    component: () =>
      import("../components/interface/AppInformationPanel.vue").then(
        (loaded) => loaded.default
      ),
    resourceKinds: ["app-icons", "app-names", "app-build-identity"],
    formats: ["app-icons-v1", "app-names-v1", "app-build-identity-v1"]
  }
]) satisfies readonly InterfacePanelContribution[];
