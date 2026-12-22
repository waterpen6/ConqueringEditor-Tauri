import { LayoutDashboard, MessageSquareText, PanelsTopLeft } from "@lucide/vue";
import type { CampaignWorkspaceViewContribution } from "./contracts";

export const coreCampaignWorkspaceViews: readonly CampaignWorkspaceViewContribution[] = Object.freeze([
  {
    apiVersion: 1,
    id: "scenarios",
    label: "总览",
    labelKey: "campaign.workspace.view.formation",
    description: "管理战役剧本并从地图页进入场景地图编辑",
    descriptionKey: "campaign.workspace.view.formation-description",
    order: 10,
    icon: LayoutDashboard,
    component: () =>
      import("../components/scenario/ScenarioCatalogWorkspace.vue").then((loaded) => loaded.default),
    componentProps: { mode: "battle", streamlined: true },
    capability: "workspace.campaign.formation"
  },
  {
    apiVersion: 1,
    id: "dialogues",
    label: "对话",
    labelKey: "campaign.workspace.view.dialogues",
    description: "设置回合、指挥官、位置与对话内容",
    descriptionKey: "campaign.workspace.view.dialogues-description",
    order: 20,
    icon: MessageSquareText,
    component: () =>
      import("../components/campaign/DialogueWorkspace.vue").then((loaded) => loaded.default),
    capability: "workspace.campaign.dialogues"
  },
  {
    apiVersion: 1,
    id: "interface",
    label: "界面",
    labelKey: "campaign.workspace.view.interface",
    description: "替换大战役缩略图、小战役入口、标题与背景",
    descriptionKey: "campaign.workspace.view.interface-description",
    order: 30,
    icon: PanelsTopLeft,
    component: () =>
      import("../components/campaign/CampaignInterfaceWorkspace.vue").then(
        (loaded) => loaded.default
      ),
    capability: "workspace.campaign.presentation"
  }
]);
