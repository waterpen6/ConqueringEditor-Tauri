export * from "./contracts";
export * from "./coordinator";

import { extensionRuntimeDiagnostics } from "../extension-diagnostics";
import { editorModuleRegistry } from "../modules";
import { workspaceLeaveGuardRegistry } from "../workspace-leave-guards";
import { ExtensionLifecycleCoordinator } from "./coordinator";

export const extensionLifecycleCoordinator = new ExtensionLifecycleCoordinator({
  modules: editorModuleRegistry,
  leaveGuards: workspaceLeaveGuardRegistry,
  diagnostics: extensionRuntimeDiagnostics
});
