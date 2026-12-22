import { coreEventNodes } from "./core-nodes";
import { EventNodeRegistry } from "./registry";

export const eventNodeRegistry = new EventNodeRegistry(coreEventNodes, "module:events");

export * from "./contracts";
export * from "./core-nodes";
export * from "./keys";
export * from "./model";
export * from "./registry";
