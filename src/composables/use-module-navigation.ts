import { onScopeDispose, watch } from "vue";
import type { EditorModuleNavigationTarget } from "../commands/contracts";
import {
  extensionRuntimeDiagnostics,
  runtimeErrorMessage,
  runtimeErrorName
} from "../extension-diagnostics";
import { useShellStore } from "../stores/shell";
import { useWorkspaceStore } from "../stores/workspace";

export interface ModuleNavigationContext {
  readonly sequence: number;
  readonly signal: AbortSignal;
  isCurrent(): boolean;
}

export function useModuleNavigation(
  moduleId: string,
  handler: (
    target: EditorModuleNavigationTarget,
    context: ModuleNavigationContext
  ) => void | Promise<void>
): void {
  const shell = useShellStore();
  const workspace = useWorkspaceStore();
  let activeController: AbortController | null = null;
  watch(
    () => shell.moduleNavigationRequest,
    async (request) => {
      if (!request || request.moduleId !== moduleId) return;
      activeController?.abort();
      const controller = new AbortController();
      activeController = controller;
      const context = Object.freeze({
        sequence: request.sequence,
        signal: controller.signal,
        isCurrent: () => activeController === controller && !controller.signal.aborted
      });
      try {
        await handler(request.target, context);
      } catch (error) {
        if (context.isCurrent() && runtimeErrorName(error) !== "AbortError") {
          const message = runtimeErrorMessage(error, "Module navigation failed");
          extensionRuntimeDiagnostics.report({
            ownerId: `module:${moduleId}`,
            contributionId: moduleId,
            phase: "module-navigation",
            reason: "failure",
            message
          });
          workspace.errorMessage = message;
        }
      } finally {
        shell.consumeModuleNavigation(moduleId, request.sequence);
        if (activeController === controller) activeController = null;
      }
    },
    { immediate: true, flush: "post" }
  );
  onScopeDispose(() => {
    activeController?.abort();
    activeController = null;
  });
}
