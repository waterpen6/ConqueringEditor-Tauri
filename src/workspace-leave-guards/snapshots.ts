import type {
  WorkspaceLeaveGuardEvaluation,
  WorkspaceLeaveGuardModuleSnapshot,
  WorkspaceLeaveGuardSnapshot
} from "./contracts";

export function freezeWorkspaceLeaveGuardSnapshots(
  evaluations: readonly WorkspaceLeaveGuardEvaluation[]
): readonly WorkspaceLeaveGuardSnapshot[] {
  return Object.freeze(evaluations.map(({
    contribution,
    ownerId,
    registrationToken,
    evaluationError
  }) => Object.freeze({
    id: contribution.id,
    ownerId,
    registrationToken,
    label: contribution.label,
    ...(contribution.labelKey ? { labelKey: contribution.labelKey } : {}),
    description: contribution.description,
    ...(contribution.descriptionKey ? { descriptionKey: contribution.descriptionKey } : {}),
    ...(evaluationError ? { error: evaluationError } : {})
  })));
}

export function freezeWorkspaceLeaveGuardModuleSnapshots(
  evaluations: readonly WorkspaceLeaveGuardEvaluation[]
): readonly WorkspaceLeaveGuardModuleSnapshot[] {
  const snapshots = freezeWorkspaceLeaveGuardSnapshots(evaluations);
  return Object.freeze(snapshots.map((snapshot, index) => Object.freeze({
    ...snapshot,
    moduleId: evaluations[index]!.contribution.moduleId
  })));
}

export function sameWorkspaceLeaveGuardSnapshots(
  expected: readonly WorkspaceLeaveGuardSnapshot[],
  current: readonly WorkspaceLeaveGuardEvaluation[]
): boolean {
  if (expected.length !== current.length) return false;
  const expectedById = new Map(expected.map((guard) => [guard.id, guard]));
  return current.every(({ contribution, ownerId, registrationToken }) => {
    const guard = expectedById.get(contribution.id);
    return guard?.ownerId === ownerId && guard.registrationToken === registrationToken;
  });
}
