import {
  EVENT_INSPECTOR_SECTION_API_VERSION,
  type EventInspectorSectionContribution
} from "./contracts";

export const coreEventInspectorSections: readonly EventInspectorSectionContribution[] = [
  {
    apiVersion: EVENT_INSPECTOR_SECTION_API_VERSION,
    id: "trigger-rules",
    label: "触发时机",
    labelKey: "events.inspector.trigger-rules.label",
    description: "配置事件触发时机与游戏信号",
    descriptionKey: "events.inspector.trigger-rules.description",
    order: 100,
    component: () =>
      import("../components/events/EventTriggerInspectorSection.vue").then(
        (loaded) => loaded.default
      ),
    capability: "scenario-event-trigger-edit"
  }
];
