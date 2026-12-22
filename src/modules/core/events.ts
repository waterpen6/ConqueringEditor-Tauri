import { Layers3 } from "@lucide/vue";
import { coreEventAssetSlots } from "../../event-assets/core-slots";
import { coreEventInspectorSections } from "../../event-inspectors/core-sections";
import { coreEventWorkspaceViews } from "../../event-workspace-views/core-views";
import { createEventWorkspaceViewNavigationTarget } from "../../event-workspace-views/view-navigation";
import { coreEventNodes } from "../../event-nodes/core-nodes";
import { coreEventPopupRegions } from "../../event-popup/core-regions";
import { eventsLocaleMessages } from "../../i18n/bundles/events";
import { defineCoreWorkspaceModule } from "./define-workspace-module";

export const eventsModule = defineCoreWorkspaceModule({
  id: "events",
  label: "事件",
  labelKey: "module.events.label",
  description: "触发、条件、动作与媒体",
  descriptionKey: "module.events.description",
  order: 30,
  icon: Layers3,
  workspace: () =>
    import("../../components/events/EventWorkspace.vue").then((loaded) => loaded.default),
  localeMessages: eventsLocaleMessages,
  commands: [
    {
      id: "events.navigation.list",
      label: "事件列表",
      labelKey: "events.workspace.view-list",
      keywords: [
        "事件",
        "列表",
        "事件编排",
        "二级菜单",
        "页签",
        "打开",
        "导航",
        "快捷键",
        "event",
        "list",
        "tab",
        "navigation",
        "shortcut"
      ],
      icon: Layers3,
      run: ({ navigateToModule }) => {
        navigateToModule("events", createEventWorkspaceViewNavigationTarget("list"));
      }
    }
  ],
  eventNodes: coreEventNodes,
  eventAssetSlots: coreEventAssetSlots,
  eventPopupRegions: coreEventPopupRegions,
  eventInspectorSections: coreEventInspectorSections,
  eventWorkspaceViews: coreEventWorkspaceViews,
  capabilities: ["workspace.events"]
});
