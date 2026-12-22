import { coreEventAssetSlots } from "./core-slots";
import { EventAssetSlotRegistry } from "./registry";

export const eventAssetSlotRegistry = new EventAssetSlotRegistry(
  coreEventAssetSlots,
  "module:events"
);

export * from "./contracts";
export * from "./core-slots";
export * from "./paths";
export * from "./registry";
