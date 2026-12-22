import { readonly, shallowRef, type DeepReadonly, type Ref } from "vue";
import {
  runtimeErrorMessage,
  type ExtensionRuntimeDiagnostics
} from "../extension-diagnostics";
import type {
  EditorExtensionPackage,
  EditorModuleBackgroundTaskDrain,
  EditorModuleBackgroundTaskSnapshot,
  EditorModuleBeforePublish,
  EditorModuleContribution,
  EditorModuleRegistry,
  ExtensionPackageId,
  ModuleId
} from "../modules";
import {
  freezeWorkspaceLeaveGuardModuleSnapshots,
  sameWorkspaceLeaveGuardSnapshots,
  type WorkspaceLeaveGuardEvaluation,
  type WorkspaceLeaveGuardModuleSnapshot,
  type WorkspaceLeaveGuardRegistry
} from "../workspace-leave-guards";
import type {
  ExtensionLifecycleMutationKind,
  ExtensionLifecycleMutationResult,
  PendingExtensionLifecycleMutation
} from "./contracts";

export const EXTENSION_LIFECYCLE_OWNER_ID = "core:extension-lifecycle";
const EXTENSION_TASK_DRAIN_TIMEOUT_MS = 5_000;

export interface ExtensionLifecycleCoordinatorDependencies {
  readonly modules: EditorModuleRegistry;
  readonly leaveGuards: WorkspaceLeaveGuardRegistry;
  readonly diagnostics: ExtensionRuntimeDiagnostics;
}

interface MutationSpecification {
  readonly kind: ExtensionLifecycleMutationKind;
  readonly targetId: string;
  readonly targetLabel: string;
  readonly targetLabelKey?: string;
  readonly affectedModuleIds: readonly ModuleId[];
  readonly diagnosticOwnerId: string;
  isCurrent(): boolean;
  execute(beforePublish: EditorModuleBeforePublish): boolean;
}

interface ActiveMutation {
  readonly specification: MutationSpecification;
  readonly resolve: (result: ExtensionLifecycleMutationResult) => void;
}

class MutationStaleError extends Error {
  constructor() {
    super("目标模块或扩展包已经变化。");
  }
}

class MutationGuardsChangedError extends Error {
  constructor() {
    super("局部草稿门禁在发布前已经变化。");
  }
}

class MutationTasksChangedError extends Error {
  constructor() {
    super("后台任务在发布前已经变化。");
  }
}

class MutationTaskDrainError extends Error {
  constructor(message: string, options?: ErrorOptions) {
    super(message, options);
  }
}

class MutationGuardReleaseError extends Error {
  constructor(readonly errors: readonly string[]) {
    super(errors[0] ?? "局部草稿未能安全释放。");
  }
}

export class ExtensionLifecycleCoordinator {
  readonly pending: DeepReadonly<Ref<PendingExtensionLifecycleMutation | null>>;
  readonly applying: DeepReadonly<Ref<boolean>>;

  private readonly pendingState = shallowRef<PendingExtensionLifecycleMutation | null>(null);
  private readonly applyingState = shallowRef(false);
  private active: ActiveMutation | null = null;
  private sequence = 0;

  constructor(private readonly dependencies: ExtensionLifecycleCoordinatorDependencies) {
    this.pending = readonly(this.pendingState);
    this.applying = readonly(this.applyingState);
  }

  registerModule(
    contribution: EditorModuleContribution
  ): Promise<ExtensionLifecycleMutationResult> {
    return this.register(
      `module:${contribution.id}`,
      contribution.id,
      () => this.dependencies.modules.register(contribution)
    );
  }

  registerPackage(
    contribution: EditorExtensionPackage
  ): Promise<ExtensionLifecycleMutationResult> {
    return this.register(
      `extension:${contribution.id}`,
      contribution.id,
      () => this.dependencies.modules.registerPackage(contribution)
    );
  }

  requestReplaceModule(
    contribution: EditorModuleContribution
  ): Promise<ExtensionLifecycleMutationResult> {
    const packageId = this.packageContainingModule(contribution.id);
    if (packageId) {
      return this.failedRequest(
        `模块 ${contribution.id} 属于扩展包 ${packageId}，必须替换整个扩展包。`
      );
    }
    const generation = this.dependencies.modules.getGeneration(contribution.id);
    const current = this.dependencies.modules.get(contribution.id);
    return this.request({
      kind: "replace-module",
      targetId: contribution.id,
      targetLabel: current?.label ?? contribution.label,
      targetLabelKey: current?.labelKey ?? contribution.labelKey,
      affectedModuleIds: current ? Object.freeze([contribution.id]) : Object.freeze([]),
      diagnosticOwnerId: `module:${contribution.id}`,
      isCurrent: () => this.dependencies.modules.getGeneration(contribution.id) === generation,
      execute: (beforePublish) => {
        this.dependencies.modules.replace(contribution, beforePublish);
        return true;
      }
    });
  }

  requestUnregisterModule(moduleId: ModuleId): Promise<ExtensionLifecycleMutationResult> {
    const current = this.dependencies.modules.get(moduleId);
    if (!current) return Promise.resolve(appliedResult(false));
    const packageId = this.packageContainingModule(moduleId);
    if (packageId) {
      return this.failedRequest(
        `模块 ${moduleId} 属于扩展包 ${packageId}，必须卸载整个扩展包。`
      );
    }
    const generation = this.dependencies.modules.getGeneration(moduleId);
    return this.request({
      kind: "unregister-module",
      targetId: moduleId,
      targetLabel: current.label,
      targetLabelKey: current.labelKey,
      affectedModuleIds: Object.freeze([moduleId]),
      diagnosticOwnerId: `module:${moduleId}`,
      isCurrent: () => this.dependencies.modules.getGeneration(moduleId) === generation,
      execute: (beforePublish) => this.dependencies.modules.unregister(moduleId, beforePublish)
    });
  }

  requestReplacePackage(
    contribution: EditorExtensionPackage
  ): Promise<ExtensionLifecycleMutationResult> {
    const current = this.dependencies.modules.getPackage(contribution.id);
    return this.request({
      kind: "replace-package",
      targetId: contribution.id,
      targetLabel: current?.label ?? contribution.label,
      affectedModuleIds: Object.freeze(current?.modules.map((module) => module.id) ?? []),
      diagnosticOwnerId: `extension:${contribution.id}`,
      isCurrent: () => this.dependencies.modules.getPackage(contribution.id) === current,
      execute: (beforePublish) => {
        this.dependencies.modules.replacePackage(contribution, beforePublish);
        return true;
      }
    });
  }

  requestUnregisterPackage(
    packageId: ExtensionPackageId
  ): Promise<ExtensionLifecycleMutationResult> {
    const current = this.dependencies.modules.getPackage(packageId);
    if (!current) return Promise.resolve(appliedResult(false));
    return this.request({
      kind: "unregister-package",
      targetId: packageId,
      targetLabel: current.label,
      affectedModuleIds: Object.freeze(current.modules.map((module) => module.id)),
      diagnosticOwnerId: `extension:${packageId}`,
      isCurrent: () => this.dependencies.modules.getPackage(packageId) === current,
      execute: (beforePublish) =>
        this.dependencies.modules.unregisterPackage(packageId, beforePublish)
    });
  }

  cancel(): void {
    if (!this.active || this.applyingState.value) return;
    const pending = this.pendingState.value;
    const result: ExtensionLifecycleMutationResult = pending?.failure === "stale"
      ? Object.freeze({ status: "stale", changed: false })
      : pending?.failure
        ? Object.freeze({
          status: "failed",
          changed: false,
          ...(pending.errors[0] ? { message: pending.errors[0] } : {})
        })
        : Object.freeze({ status: "canceled", changed: false });
    this.finish(result);
  }

  confirm(): void {
    const active = this.active;
    const pending = this.pendingState.value;
    if (!active || !pending || this.applyingState.value || pending.failure === "stale") return;

    if (!active.specification.isCurrent()) {
      this.pendingState.value = freezePendingMutation(
        active.specification,
        pending.sequence,
        this.blockersFor(active.specification.affectedModuleIds),
        this.tasksFor(active.specification.affectedModuleIds),
        [],
        "stale",
        false
      );
      this.reportFailure(active.specification, "目标模块或扩展包在确认期间已经变化。");
      return;
    }

    const blockers = this.blockersFor(active.specification.affectedModuleIds);
    const tasks = this.tasksFor(active.specification.affectedModuleIds);
    if (
      !sameWorkspaceLeaveGuardSnapshots(pending.guards, blockers)
      || !sameBackgroundTaskSnapshots(pending.tasks, tasks)
    ) {
      this.pendingState.value = freezePendingMutation(
        active.specification,
        pending.sequence,
        blockers,
        tasks,
        [],
        null,
        true
      );
      return;
    }

    if (tasks.length > 0) {
      this.applyingState.value = true;
      void this.confirmAfterTaskDrain(active, pending);
      return;
    }

    this.applyingState.value = true;
    try {
      const changed = active.specification.execute(() => {
        this.assertNoBackgroundTasks(active.specification);
        this.releaseGuards(active.specification, pending.guards);
      });
      this.finish(appliedResult(changed));
    } catch (error) {
      this.handleMutationFailure(active.specification, pending.sequence, error);
    } finally {
      this.applyingState.value = false;
    }
  }

  private async confirmAfterTaskDrain(
    active: ActiveMutation,
    pending: PendingExtensionLifecycleMutation
  ): Promise<void> {
    let drain: EditorModuleBackgroundTaskDrain | undefined;
    try {
      try {
        drain = await this.dependencies.modules.drainBackgroundTasks(
          active.specification.affectedModuleIds,
          pending.tasks,
          EXTENSION_TASK_DRAIN_TIMEOUT_MS
        );
      } catch (error) {
        throw new MutationTaskDrainError(
          runtimeErrorMessage(error, "后台任务未能安全退出。"),
          { cause: error }
        );
      }

      if (this.active !== active || !active.specification.isCurrent()) {
        throw new MutationStaleError();
      }
      const changed = active.specification.execute(() => {
        this.assertNoBackgroundTasks(active.specification);
        this.releaseGuards(active.specification, pending.guards);
      });
      drain.resume();
      drain = undefined;
      this.finish(appliedResult(changed));
    } catch (error) {
      this.handleMutationFailure(active.specification, pending.sequence, error);
    } finally {
      drain?.resume();
      this.applyingState.value = false;
    }
  }

  private request(
    specification: MutationSpecification
  ): Promise<ExtensionLifecycleMutationResult> {
    if (this.active) {
      return Promise.resolve(busyResult());
    }
    const blockers = this.blockersFor(specification.affectedModuleIds);
    const tasks = this.tasksFor(specification.affectedModuleIds);
    if (!blockers.length && !tasks.length) {
      try {
        const changed = specification.execute(() => {
          if (!specification.isCurrent()) throw new MutationStaleError();
          if (this.blockersFor(specification.affectedModuleIds).length) {
            throw new MutationGuardsChangedError();
          }
          this.assertNoBackgroundTasks(specification);
        });
        return Promise.resolve(appliedResult(changed));
      } catch (error) {
        const message = runtimeErrorMessage(error, "模块生命周期变更失败。");
        this.reportFailure(specification, message);
        const result: ExtensionLifecycleMutationResult = Object.freeze({
          status: error instanceof MutationStaleError ? "stale" : "failed",
          changed: false,
          message
        });
        return Promise.resolve(result);
      }
    }

    const sequence = this.nextSequence();
    return new Promise((resolve) => {
      this.active = { specification, resolve };
      this.pendingState.value = freezePendingMutation(
        specification,
        sequence,
        blockers,
        tasks,
        [],
        null,
        false
      );
    });
  }

  private register(
    ownerId: string,
    targetId: string,
    apply: () => unknown
  ): Promise<ExtensionLifecycleMutationResult> {
    if (this.active) {
      return Promise.resolve(busyResult());
    }
    try {
      apply();
      return Promise.resolve(appliedResult(true));
    } catch (error) {
      const message = runtimeErrorMessage(error, "模块或扩展包注册失败。");
      this.dependencies.diagnostics.report({
        ownerId,
        contributionId: `extension-lifecycle:${targetId}`,
        phase: "module-lifecycle-mutation",
        reason: "failure",
        message
      });
      const result: ExtensionLifecycleMutationResult = Object.freeze({
        status: "failed",
        changed: false,
        message
      });
      return Promise.resolve(result);
    }
  }

  private releaseGuards(
    specification: MutationSpecification,
    expected: readonly WorkspaceLeaveGuardModuleSnapshot[]
  ): void {
    if (!specification.isCurrent()) throw new MutationStaleError();
    const current = this.blockersFor(specification.affectedModuleIds);
    if (!sameWorkspaceLeaveGuardSnapshots(expected, current)) {
      throw new MutationGuardsChangedError();
    }

    const idsByModule = new Map<ModuleId, string[]>();
    for (const guard of expected) {
      const ids = idsByModule.get(guard.moduleId) ?? [];
      ids.push(guard.id);
      idsByModule.set(guard.moduleId, ids);
    }
    const errors: string[] = [];
    for (const [moduleId, contributionIds] of idsByModule) {
      const issues = this.dependencies.leaveGuards.discardBlocking(
        moduleId,
        contributionIds
      );
      for (const issue of issues) {
        errors.push(issue.message);
        this.dependencies.diagnostics.report({
          ownerId: issue.ownerId,
          contributionId: issue.contributionId,
          phase: "module-lifecycle-mutation",
          reason: "failure",
          message: issue.message
        });
      }
    }
    const remaining = this.blockersFor(specification.affectedModuleIds);
    if (remaining.length && errors.length === 0) {
      errors.push("局部草稿在丢弃回调完成后仍处于阻断状态。");
    }
    if (errors.length || remaining.length) throw new MutationGuardReleaseError(errors);
  }

  private handleMutationFailure(
    specification: MutationSpecification,
    sequence: number,
    error: unknown
  ): void {
    const blockers = this.blockersFor(specification.affectedModuleIds);
    const tasks = this.tasksFor(specification.affectedModuleIds);
    if (error instanceof MutationGuardsChangedError || error instanceof MutationTasksChangedError) {
      this.pendingState.value = freezePendingMutation(
        specification,
        sequence,
        blockers,
        tasks,
        [],
        null,
        true
      );
      return;
    }
    if (error instanceof MutationStaleError) {
      this.pendingState.value = freezePendingMutation(
        specification,
        sequence,
        blockers,
        tasks,
        [],
        "stale",
        false
      );
      this.reportFailure(specification, "目标模块或扩展包在发布前已经变化。");
      return;
    }

    const errors = error instanceof MutationGuardReleaseError
      ? [...error.errors]
      : [runtimeErrorMessage(error, "模块生命周期变更失败。")];
    const failure = error instanceof MutationGuardReleaseError
      ? "guards"
      : error instanceof MutationTaskDrainError
        ? "tasks"
        : "mutation";
    this.pendingState.value = freezePendingMutation(
      specification,
      sequence,
      blockers,
      tasks,
      errors,
      failure,
      false
    );
    this.reportFailure(specification, errors[0] ?? "模块生命周期变更失败。");
  }

  private blockersFor(moduleIds: readonly ModuleId[]): readonly WorkspaceLeaveGuardEvaluation[] {
    if (!moduleIds.length) return Object.freeze([]);
    const selected = new Set(moduleIds);
    return Object.freeze(
      this.dependencies.leaveGuards
        .listAllBlocking()
        .filter((blocker) => selected.has(blocker.contribution.moduleId))
    );
  }

  private tasksFor(moduleIds: readonly ModuleId[]): readonly EditorModuleBackgroundTaskSnapshot[] {
    return this.dependencies.modules.listBackgroundTasks(moduleIds);
  }

  private assertNoBackgroundTasks(specification: MutationSpecification): void {
    if (this.tasksFor(specification.affectedModuleIds).length > 0) {
      throw new MutationTasksChangedError();
    }
  }

  private packageContainingModule(moduleId: ModuleId): ExtensionPackageId | null {
    return this.dependencies.modules
      .listPackages()
      .find((extensionPackage) =>
        extensionPackage.modules.some((module) => module.id === moduleId)
      )?.id ?? null;
  }

  private failedRequest(message: string): Promise<ExtensionLifecycleMutationResult> {
    const result: ExtensionLifecycleMutationResult = Object.freeze({
      status: "failed",
      changed: false,
      message
    });
    return Promise.resolve(result);
  }

  private reportFailure(specification: MutationSpecification, message: string): void {
    this.dependencies.diagnostics.report({
      ownerId: specification.diagnosticOwnerId,
      contributionId: `extension-lifecycle:${specification.targetId}`,
      phase: "module-lifecycle-mutation",
      reason: "failure",
      message
    });
  }

  private finish(result: ExtensionLifecycleMutationResult): void {
    const active = this.active;
    this.active = null;
    this.pendingState.value = null;
    active?.resolve(result);
  }

  private nextSequence(): number {
    this.sequence = this.sequence >= Number.MAX_SAFE_INTEGER ? 1 : this.sequence + 1;
    return this.sequence;
  }
}

function freezePendingMutation(
  specification: MutationSpecification,
  sequence: number,
  blockers: readonly WorkspaceLeaveGuardEvaluation[],
  tasks: readonly EditorModuleBackgroundTaskSnapshot[],
  errors: readonly string[],
  failure: PendingExtensionLifecycleMutation["failure"],
  changedSincePrompt: boolean
): PendingExtensionLifecycleMutation {
  return Object.freeze({
    sequence,
    kind: specification.kind,
    targetId: specification.targetId,
    targetLabel: specification.targetLabel,
    ...(specification.targetLabelKey
      ? { targetLabelKey: specification.targetLabelKey }
      : {}),
    affectedModuleIds: specification.affectedModuleIds,
    guards: freezeWorkspaceLeaveGuardModuleSnapshots(blockers),
    tasks: Object.freeze([...tasks]),
    errors: Object.freeze([...errors]),
    failure,
    changedSincePrompt
  });
}

function sameBackgroundTaskSnapshots(
  left: readonly EditorModuleBackgroundTaskSnapshot[],
  right: readonly EditorModuleBackgroundTaskSnapshot[]
): boolean {
  return left.length === right.length && left.every((task, index) => {
    const candidate = right[index];
    return candidate !== undefined
      && task.sequence === candidate.sequence
      && task.moduleId === candidate.moduleId
      && task.ownerId === candidate.ownerId
      && task.id === candidate.id;
  });
}

function appliedResult(changed: boolean): ExtensionLifecycleMutationResult {
  return Object.freeze({ status: "applied", changed });
}

function busyResult(): ExtensionLifecycleMutationResult {
  return Object.freeze({
    status: "busy",
    changed: false,
    message: "已有模块生命周期变更正在等待处理。"
  });
}
