import { coreEventPopupRegions } from "./core-regions";
import { EventPopupRegionRegistry } from "./registry";

export const eventPopupRegionRegistry = new EventPopupRegionRegistry(
  coreEventPopupRegions,
  "module:events"
);

export * from "./contracts";
export * from "./core-regions";
export * from "./model";
export * from "./registry";
