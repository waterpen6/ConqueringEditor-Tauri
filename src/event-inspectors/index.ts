import { coreEventInspectorSections } from "./core-sections";
import { EventInspectorSectionRegistry } from "./registry";

export const eventInspectorSectionRegistry = new EventInspectorSectionRegistry(
  coreEventInspectorSections,
  "module:events"
);

export * from "./context";
export * from "./contracts";
export * from "./core-sections";
export * from "./registry";
