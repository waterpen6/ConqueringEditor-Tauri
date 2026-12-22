import type { WorkspaceLeaveGuardModuleSnapshot } from "../workspace-leave-guards";

export interface ApplicationCloseRequestEvent {
  preventDefault(): void;
}

export type ApplicationWindowLifecycleUnlisten = () => void;

export interface ApplicationWindowLifecycleRuntime {
  isAvailable(): boolean;
  listenCloseRequested(
    handler: (event: ApplicationCloseRequestEvent) => void
  ): Promise<ApplicationWindowLifecycleUnlisten>;
  minimizeWindow(): Promise<void>;
  destroyWindow(): Promise<void>;
}

export type ApplicationCloseGuardSnapshot = WorkspaceLeaveGuardModuleSnapshot;

export type ApplicationSaveBeforeCloseResult = boolean | { readonly historyWarning: string };

export type ApplicationCloseFailure = "discard" | "destroy" | "history" | "save";

export interface PendingApplicationClose {
  readonly sequence: number;
  readonly guards: readonly ApplicationCloseGuardSnapshot[];
  readonly errors: readonly string[];
  readonly failure: ApplicationCloseFailure | null;
  readonly changedSincePrompt: boolean;
  readonly saveBeforeClose?: boolean;
}
