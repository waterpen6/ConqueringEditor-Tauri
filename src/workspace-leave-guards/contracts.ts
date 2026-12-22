export const WORKSPACE_LEAVE_GUARD_API_VERSION = 1 as const;

export type WorkspaceLeaveGuardId = string;

export interface WorkspaceLeaveGuardContribution {
  readonly apiVersion: typeof WORKSPACE_LEAVE_GUARD_API_VERSION;
  readonly id: WorkspaceLeaveGuardId;
  readonly moduleId: string;
  readonly label: string;
  readonly labelKey?: string;
  readonly description: string;
  readonly descriptionKey?: string;
  readonly savePriority?: number;
  isBlocking(): boolean;
   
  canSave?(): boolean;
   
  isSaving?(): boolean;
   
  readonly saveWhileEditing?: boolean;
   
  save?(): Promise<boolean | void>;
  discard(): void;
}

export interface WorkspaceLeaveGuardRegistration {
  readonly id: WorkspaceLeaveGuardId;
  dispose(): boolean;
}

export interface WorkspaceLeaveGuardEvaluation {
  readonly contribution: WorkspaceLeaveGuardContribution;
  readonly ownerId: string;
  readonly registrationToken: symbol;
  readonly evaluationError?: string;
}

export interface WorkspaceLeaveGuardSnapshot {
  readonly id: WorkspaceLeaveGuardId;
  readonly ownerId: string;
  readonly registrationToken: symbol;
  readonly label: string;
  readonly labelKey?: string;
  readonly description: string;
  readonly descriptionKey?: string;
  readonly error?: string;
}

export interface WorkspaceLeaveGuardModuleSnapshot extends WorkspaceLeaveGuardSnapshot {
  readonly moduleId: string;
}

export interface WorkspaceLeaveGuardDiscardIssue {
  readonly contributionId: WorkspaceLeaveGuardId;
  readonly ownerId: string;
  readonly message: string;
}
