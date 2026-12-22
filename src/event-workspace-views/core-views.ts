import {
  EVENT_WORKSPACE_VIEW_API_VERSION,
  type EventWorkspaceViewContribution
} from "./contracts";

export const coreEventWorkspaceViews: readonly EventWorkspaceViewContribution[] = [
  {
    apiVersion: EVENT_WORKSPACE_VIEW_API_VERSION,
    id: "workflow",
    label: "工作流图",
    labelKey: "events.view.workflow.label",
    description: "以可缩放图形查看事件依赖与校验状态",
    descriptionKey: "events.view.workflow.description",
    order: 100,
    component: () =>
      import("../components/events/EventWorkflowView.vue").then((loaded) => loaded.default)
  }
];
