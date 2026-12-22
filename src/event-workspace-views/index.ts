import { coreEventWorkspaceViews } from "./core-views";
import { EventWorkspaceViewRegistry } from "./registry";

export const eventWorkspaceViewRegistry = new EventWorkspaceViewRegistry(
  coreEventWorkspaceViews,
  "module:events"
);

export * from "./context";
export * from "./contracts";
export * from "./core-views";
export * from "./registry";
export * from "./state";
export * from "./view-navigation";
