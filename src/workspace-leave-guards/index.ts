export * from "./contracts";
export * from "./registry";
export * from "./snapshots";

import { WorkspaceLeaveGuardRegistry } from "./registry";

export const workspaceLeaveGuardRegistry = new WorkspaceLeaveGuardRegistry();
