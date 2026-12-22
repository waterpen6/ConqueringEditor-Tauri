import type { WorkspaceLeaveGuardModuleSnapshot } from "../workspace-leave-guards";
import type { EditorModuleBackgroundTaskSnapshot } from "../modules";

export type ExtensionLifecycleMutationKind =
  | "replace-module"
  | "unregister-module"
  | "replace-package"
  | "unregister-package";

export type ExtensionLifecycleMutationFailure =
  | "guards"
  | "tasks"
  | "mutation"
  | "stale";

export interface PendingExtensionLifecycleMutation {
  readonly sequence: number;
  readonly kind: ExtensionLifecycleMutationKind;
  readonly targetId: string;
  readonly targetLabel: string;
  readonly targetLabelKey?: string;
  readonly affectedModuleIds: readonly string[];
  readonly guards: readonly WorkspaceLeaveGuardModuleSnapshot[];
  readonly tasks: readonly EditorModuleBackgroundTaskSnapshot[];
  readonly errors: readonly string[];
  readonly failure: ExtensionLifecycleMutationFailure | null;
  readonly changedSincePrompt: boolean;
}

export type ExtensionLifecycleMutationStatus =
  | "applied"
  | "canceled"
  | "failed"
  | "stale"
  | "busy";

export interface ExtensionLifecycleMutationResult {
  readonly status: ExtensionLifecycleMutationStatus;
  readonly changed: boolean;
  readonly message?: string;
}
