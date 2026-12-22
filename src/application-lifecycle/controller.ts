import { readonly, shallowRef, type DeepReadonly, type Ref } from "vue";
import {
  runtimeErrorMessage,
  type ExtensionRuntimeDiagnostics
} from "../extension-diagnostics";
import {
  freezeWorkspaceLeaveGuardModuleSnapshots,
  sameWorkspaceLeaveGuardSnapshots,
  type WorkspaceLeaveGuardEvaluation,
  type WorkspaceLeaveGuardRegistry
} from "../workspace-leave-guards";
import type {
  ApplicationCloseRequestEvent,
  ApplicationSaveBeforeCloseResult,
  ApplicationWindowLifecycleRuntime,
  ApplicationWindowLifecycleUnlisten,
  PendingApplicationClose
} from "./contracts";

export const APPLICATION_LIFECYCLE_OWNER_ID = "core:application-lifecycle";
export const APPLICATION_WINDOW_CLOSE_CONTRIBUTION_ID = "application-window-close";

export interface ApplicationCloseControllerDependencies {
  readonly runtime: ApplicationWindowLifecycleRuntime;
  readonly leaveGuards: WorkspaceLeaveGuardRegistry;
  readonly diagnostics: ExtensionRuntimeDiagnostics;
}

export class ApplicationCloseController {
  readonly pending: DeepReadonly<Ref<PendingApplicationClose | null>>;
  readonly closing: DeepReadonly<Ref<boolean>>;
  readonly saving: DeepReadonly<Ref<boolean>>;
  readonly discarding: DeepReadonly<Ref<boolean>>;
  readonly listenerError: DeepReadonly<Ref<string | null>>;

  private readonly pendingState = shallowRef<PendingApplicationClose | null>(null);
  private readonly closingState = shallowRef(false);
  private readonly listenerErrorState = shallowRef<string | null>(null);
  private unlisten: ApplicationWindowLifecycleUnlisten | null = null;
  private startPromise: Promise<boolean> | null = null;
  private listenerGeneration = 0;
  private readonly closeSequence = shallowRef(0);
  private wantsListener = false;
  private backgroundWorkProvider: (() => boolean) | null = null;
  private saveBeforeClose: ((isCurrent: () => boolean) => Promise<ApplicationSaveBeforeCloseResult>) | null = null;
  private pendingSaveProvider: (() => boolean) | null = null;
  private readonly savingBeforeClose = shallowRef(false);
  private readonly discardingBeforeClose = shallowRef(false);
  private waitBeforeDiscard: ((isCurrent: () => boolean) => Promise<boolean>) | null = null;

  constructor(private readonly dependencies: ApplicationCloseControllerDependencies) {
    this.pending = readonly(this.pendingState);
    this.closing = readonly(this.closingState);
    this.saving = readonly(this.savingBeforeClose);
    this.discarding = readonly(this.discardingBeforeClose);
    this.listenerError = readonly(this.listenerErrorState);
  }

  start(): Promise<boolean> {
    this.wantsListener = true;
    if (this.unlisten) return Promise.resolve(true);
    if (this.startPromise) return this.startPromise;

    let available: boolean;
    try {
      available = this.dependencies.runtime.isAvailable();
    } catch (error) {
      const message = runtimeErrorMessage(error, "无法检查原生窗口关闭能力。");
      this.listenerErrorState.value = message;
      this.reportFailure(APPLICATION_WINDOW_CLOSE_CONTRIBUTION_ID, message);
      return Promise.resolve(false);
    }
    if (!available) {
      this.listenerErrorState.value = null;
      return Promise.resolve(false);
    }

    const generation = ++this.listenerGeneration;
    let attempt: Promise<boolean>;
    attempt = Promise.resolve()
      .then(() => this.dependencies.runtime.listenCloseRequested((event) => {
        if (!this.wantsListener || generation !== this.listenerGeneration) return;
        this.handleCloseRequested(event);
      }))
      .then((unlisten) => {
        if (!this.wantsListener || generation !== this.listenerGeneration) {
          this.releaseListener(unlisten);
          return false;
        }
        this.unlisten = unlisten;
        this.listenerErrorState.value = null;
        return true;
      })
      .catch((error: unknown) => {
        if (this.wantsListener && generation === this.listenerGeneration) {
          const message = runtimeErrorMessage(error, "无法注册原生窗口关闭监听器。");
          this.listenerErrorState.value = message;
          this.reportFailure(APPLICATION_WINDOW_CLOSE_CONTRIBUTION_ID, message);
        }
        return false;
      })
      .finally(() => {
        if (this.startPromise === attempt) this.startPromise = null;
      });
    this.startPromise = attempt;
    return attempt;
  }

  stop(): void {
    this.nextCloseSequence();
    this.savingBeforeClose.value = false;
    this.discardingBeforeClose.value = false;
    this.wantsListener = false;
    this.listenerGeneration += 1;
    this.startPromise = null;
    const unlisten = this.unlisten;
    this.unlisten = null;
    if (unlisten) this.releaseListener(unlisten);
    this.pendingState.value = null;
    this.closingState.value = false;
  }

  cancel(): void {
    if (this.closingState.value) return;
    this.nextCloseSequence();
    this.savingBeforeClose.value = false;
    this.discardingBeforeClose.value = false;
    this.pendingState.value = null;
  }

  setBackgroundWorkProvider(provider: (() => boolean) | null): void {
    this.backgroundWorkProvider = provider;
  }

  setSaveBeforeClose(provider: ((isCurrent: () => boolean) => Promise<ApplicationSaveBeforeCloseResult>) | null): void {
    this.saveBeforeClose = provider;
  }

  setPendingSaveProvider(provider: (() => boolean) | null): void {
    this.pendingSaveProvider = provider;
  }

  setWaitBeforeDiscard(provider: ((isCurrent: () => boolean) => Promise<boolean>) | null): void {
    this.waitBeforeDiscard = provider;
  }

  private async saveAndClose(acknowledgedWarning?: string): Promise<boolean> {
    if (this.savingBeforeClose.value || this.discardingBeforeClose.value || !this.saveBeforeClose) return false;
    const generation = this.listenerGeneration;
    const sequence = this.nextCloseSequence();
    const isCurrent = () => this.wantsListener && generation === this.listenerGeneration && sequence === this.closeSequence.value;
    this.savingBeforeClose.value = true;
    this.listenerErrorState.value = null;
    this.pendingState.value = freezePendingApplicationClose(sequence, [], [], null, false, true);
    let saved = false;
    try {
      const result = await this.saveBeforeClose(isCurrent);
      if (!isCurrent()) return false;
      if (!result) {
        this.showSaveFailure(sequence, "自动保存未完成，窗口和修改已保留。请查看保存状态或检查未完成的编辑后重试。");
        return false;
      }
      if (this.hasActiveBackgroundWork()) {
        this.pendingState.value = null;
        await this.dependencies.runtime.minimizeWindow();
        return false;
      }
      const blockers = this.dependencies.leaveGuards.listAllBlocking();
      if (blockers.length) {
        this.showSaveFailure(sequence, "保存期间出现了新的本地草稿，窗口和修改已保留，请重试保存。");
        return false;
      }
      if (typeof result === "object" && result.historyWarning !== acknowledgedWarning) {
        this.pendingState.value = freezePendingApplicationClose(sequence, [], [result.historyWarning], "history", acknowledgedWarning !== undefined);
        return false;
      }
      this.listenerErrorState.value = null;
      this.closingState.value = true;
      saved = true;
      await this.dependencies.runtime.destroyWindow();
      return true;
    } catch (error) {
      if (!isCurrent()) return false;
      this.closingState.value = false;
      if (saved) {
        this.pendingState.value = freezePendingApplicationClose(sequence, [],
          [runtimeErrorMessage(error, "内容已保存，但窗口未能关闭。")], 'destroy', false, true);
      } else {
        this.showSaveFailure(sequence, runtimeErrorMessage(error, "自动保存失败，编辑内容已保留。"));
      }
      return false;
    } finally {
      if (sequence === this.closeSequence.value) this.savingBeforeClose.value = false;
    }
  }

  async confirm(): Promise<boolean> {
    const pending = this.pendingState.value;
    if (!pending || this.closingState.value || this.savingBeforeClose.value || this.discardingBeforeClose.value) return false;
    if (pending.failure === "history") return this.saveAndClose(pending.errors[0]);
    if (this.saveBeforeClose) return this.saveAndClose();
    return this.discard();
  }

  async discard(): Promise<boolean> {
    const pending = this.pendingState.value;
    if (!pending || this.closingState.value || this.savingBeforeClose.value || this.discardingBeforeClose.value) return false;
    const generation = this.listenerGeneration;
    const sequence = this.nextCloseSequence();
    const isCurrent = () => this.wantsListener && generation === this.listenerGeneration && sequence === this.closeSequence.value;
    this.discardingBeforeClose.value = true;
    this.listenerErrorState.value = null;
    try {
      
      await this.dependencies.leaveGuards.waitForPendingSaves(isCurrent, { requireSuccess: false });
      if (!isCurrent()) return false;
      if (this.waitBeforeDiscard && !await this.waitBeforeDiscard(isCurrent)) {
        if (isCurrent()) this.pendingState.value = freezePendingApplicationClose(sequence,
          this.dependencies.leaveGuards.listAllBlocking(), [], null, true, Boolean(this.saveBeforeClose));
        return false;
      }
      if (!isCurrent()) return false;
      return await this.discardCurrent(pending);
    } catch (error) {
      if (!isCurrent()) return false;
      const message = runtimeErrorMessage(error, "当前操作未能安全结束，窗口和修改已保留。");
      this.reportFailure(APPLICATION_WINDOW_CLOSE_CONTRIBUTION_ID, message);
      this.pendingState.value = freezePendingApplicationClose(sequence,
        this.dependencies.leaveGuards.listAllBlocking(), [message], "discard", false, Boolean(this.saveBeforeClose));
      return false;
    } finally {
      if (sequence === this.closeSequence.value) this.discardingBeforeClose.value = false;
    }
  }

  private async discardCurrent(pending: PendingApplicationClose): Promise<boolean> {
    if (this.hasActiveBackgroundWork()) {
      this.pendingState.value = null;
      try {
        await this.dependencies.runtime.minimizeWindow();
        return true;
      } catch (error) {
        const message = runtimeErrorMessage(error, "原生窗口未能最小化。");
        this.reportFailure(APPLICATION_WINDOW_CLOSE_CONTRIBUTION_ID, message);
        this.pendingState.value = freezePendingApplicationClose(
          pending.sequence,
          this.dependencies.leaveGuards.listAllBlocking(),
          [message],
          "destroy",
          false,
          Boolean(this.saveBeforeClose)
        );
        return false;
      }
    }

    const current = this.dependencies.leaveGuards.listAllBlocking();
    if (!sameWorkspaceLeaveGuardSnapshots(pending.guards, current)) {
      this.pendingState.value = freezePendingApplicationClose(
        pending.sequence,
        current,
        [],
        null,
        true,
        Boolean(this.saveBeforeClose)
      );
      return false;
    }

    const issues = this.dependencies.leaveGuards.discardAllBlocking();
    for (const issue of issues) {
      this.dependencies.diagnostics.report({
        ownerId: issue.ownerId,
        contributionId: issue.contributionId,
        phase: "application-close",
        reason: "failure",
        message: issue.message
      });
    }
    const remaining = this.dependencies.leaveGuards.listAllBlocking();
    if (issues.length || remaining.length) {
      this.pendingState.value = freezePendingApplicationClose(
        pending.sequence,
        remaining,
        issues.map((issue) => issue.message),
        "discard",
        false,
        Boolean(this.saveBeforeClose)
      );
      return false;
    }

    this.closingState.value = true;
    try {
      await this.dependencies.runtime.destroyWindow();
      return true;
    } catch (error) {
      const message = runtimeErrorMessage(error, "原生窗口未能关闭。");
      this.reportFailure(APPLICATION_WINDOW_CLOSE_CONTRIBUTION_ID, message);
      this.closingState.value = false;
      this.pendingState.value = freezePendingApplicationClose(
        pending.sequence,
        this.dependencies.leaveGuards.listAllBlocking(),
        [message],
        "destroy",
        false,
        Boolean(this.saveBeforeClose)
      );
      return false;
    }
  }

  private readonly handleCloseRequested = (event: ApplicationCloseRequestEvent): void => {
    if (this.closingState.value) return;
    if (this.savingBeforeClose.value || this.discardingBeforeClose.value) { event.preventDefault(); return; }
    if (this.hasActiveBackgroundWork()) {
      event.preventDefault();
      this.pendingState.value = null;
      void this.dependencies.runtime.minimizeWindow().catch((error: unknown) => {
        const message = runtimeErrorMessage(error, "原生窗口未能最小化。");
        this.listenerErrorState.value = message;
        this.reportFailure(APPLICATION_WINDOW_CLOSE_CONTRIBUTION_ID, message);
      });
      return;
    }
    if (this.saveBeforeClose) {
      event.preventDefault();
      if (this.pendingState.value) return;
      const blockers = this.dependencies.leaveGuards.listAllBlocking();
      if (blockers.length || this.pendingSaveProvider?.()) {
        this.pendingState.value = freezePendingApplicationClose(this.nextCloseSequence(), blockers, [], null, false, true);
        return;
      }
      void this.saveAndClose();
      return;
    }
    const blockers = this.dependencies.leaveGuards.listAllBlocking();
    if (!blockers.length) {
      this.pendingState.value = null;
      return;
    }

    event.preventDefault();
    const pending = this.pendingState.value;
    if (pending && sameWorkspaceLeaveGuardSnapshots(pending.guards, blockers)) return;
    const sequence = pending?.sequence ?? this.nextCloseSequence();
    this.pendingState.value = freezePendingApplicationClose(
      sequence,
      blockers,
      [],
      null,
      Boolean(pending)
    );
  };

  private nextCloseSequence(): number {
    this.closeSequence.value = this.closeSequence.value >= Number.MAX_SAFE_INTEGER
      ? 1
      : this.closeSequence.value + 1;
    return this.closeSequence.value;
  }

  private showSaveFailure(sequence: number, message: string): void {
    this.pendingState.value = freezePendingApplicationClose(
      sequence, this.dependencies.leaveGuards.listAllBlocking(), [message], "save", false, true
    );
  }

  private hasActiveBackgroundWork(): boolean {
    try {
      return this.backgroundWorkProvider?.() ?? false;
    } catch (error) {
      const message = runtimeErrorMessage(error, "无法检查后台任务状态。");
      this.listenerErrorState.value = message;
      this.reportFailure(APPLICATION_WINDOW_CLOSE_CONTRIBUTION_ID, message);
      return true;
    }
  }

  private releaseListener(unlisten: ApplicationWindowLifecycleUnlisten): void {
    try {
      unlisten();
    } catch (error) {
      const message = runtimeErrorMessage(error, "无法释放原生窗口关闭监听器。");
      this.reportFailure(APPLICATION_WINDOW_CLOSE_CONTRIBUTION_ID, message);
    }
  }

  private reportFailure(contributionId: string, message: string): void {
    this.dependencies.diagnostics.report({
      ownerId: APPLICATION_LIFECYCLE_OWNER_ID,
      contributionId,
      phase: "application-close",
      reason: "failure",
      message
    });
  }
}

function freezePendingApplicationClose(
  sequence: number,
  evaluations: readonly WorkspaceLeaveGuardEvaluation[],
  errors: readonly string[],
  failure: PendingApplicationClose["failure"],
  changedSincePrompt: boolean,
  saveBeforeClose = false
): PendingApplicationClose {
  return Object.freeze({
    sequence,
    guards: freezeWorkspaceLeaveGuardModuleSnapshots(evaluations),
    errors: Object.freeze([...errors]),
    failure,
    changedSincePrompt,
    saveBeforeClose
  });
}
