export * from "./contracts";
export * from "./controller";
export * from "./runtime";

import { extensionRuntimeDiagnostics } from "../extension-diagnostics";
import { workspaceLeaveGuardRegistry } from "../workspace-leave-guards";
import { ApplicationCloseController } from "./controller";
import { tauriApplicationWindowLifecycleRuntime } from "./runtime";

export const applicationCloseController = new ApplicationCloseController({
  runtime: tauriApplicationWindowLifecycleRuntime,
  leaveGuards: workspaceLeaveGuardRegistry,
  diagnostics: extensionRuntimeDiagnostics
});
