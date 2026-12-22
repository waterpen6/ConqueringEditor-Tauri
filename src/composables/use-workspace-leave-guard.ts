import { onScopeDispose } from "vue";
import {
  WORKSPACE_LEAVE_GUARD_API_VERSION,
  workspaceLeaveGuardRegistry,
  type WorkspaceLeaveGuardContribution
} from "../workspace-leave-guards";

export type WorkspaceLeaveGuardInput = Omit<
  WorkspaceLeaveGuardContribution,
  "apiVersion"
>;

export function useWorkspaceLeaveGuard(
  contribution: WorkspaceLeaveGuardInput,
  ownerId = `module:${contribution.moduleId}`
): void {
  const registration = workspaceLeaveGuardRegistry.replace({
    ...contribution,
    apiVersion: WORKSPACE_LEAVE_GUARD_API_VERSION
  }, ownerId);
  onScopeDispose(() => registration.dispose());
}
