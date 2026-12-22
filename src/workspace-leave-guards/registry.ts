import { computed, nextTick, readonly, shallowRef, watch, type DeepReadonly, type Ref } from "vue";
import {
  WORKSPACE_LEAVE_GUARD_API_VERSION,
  type WorkspaceLeaveGuardContribution,
  type WorkspaceLeaveGuardDiscardIssue,
  type WorkspaceLeaveGuardEvaluation,
  type WorkspaceLeaveGuardId,
  type WorkspaceLeaveGuardRegistration
} from "./contracts";

interface RegistryEntry {
  readonly contribution: WorkspaceLeaveGuardContribution;
  readonly ownerId: string;
  readonly token: symbol;
}

const ID_PATTERN = /^[a-z][a-z0-9-]*(?:\.[a-z][a-z0-9-]*)+$/;
const MODULE_ID_PATTERN = /^[a-z][a-z0-9]*(?:-[a-z0-9]+)*$/;
const OWNER_ID_PATTERN = /^[a-z][a-z0-9]*(?::[a-z][a-z0-9-]*)*$/;
const MESSAGE_KEY_PATTERN = /^[a-z][a-z0-9-]*(?:\.[a-z0-9-]+)+$/;
const MAX_TEXT_LENGTH = 512;
const MAX_ERROR_LENGTH = 2_048;

export class WorkspaceLeaveGuardRegistry {
  readonly revision: DeepReadonly<Ref<number>>;

  private readonly entries = new Map<WorkspaceLeaveGuardId, RegistryEntry>();
  private readonly revisionState = shallowRef(0);
  
  readonly blockingDrafts = computed(() => {
    void this.revisionState.value;
    return this.listAllBlocking();
  });
  private readonly savesInFlight = new Map<symbol, Promise<unknown>>();

  constructor() {
    this.revision = readonly(this.revisionState);
  }

  register(
    contribution: WorkspaceLeaveGuardContribution,
    ownerId = "extension"
  ): WorkspaceLeaveGuardRegistration {
    return this.write(contribution, ownerId, false);
  }

  replace(
    contribution: WorkspaceLeaveGuardContribution,
    ownerId = "extension"
  ): WorkspaceLeaveGuardRegistration {
    return this.write(contribution, ownerId, true);
  }

  unregisterOwner(ownerId: string): boolean {
    assertOwner(ownerId);
    let changed = false;
    for (const [id, entry] of this.entries) {
      if (entry.ownerId !== ownerId) continue;
      this.entries.delete(id);
      changed = true;
    }
    if (changed) this.bumpRevision();
    return changed;
  }

  listBlocking(moduleId: string): readonly WorkspaceLeaveGuardEvaluation[] {
    assertModuleId(moduleId);
    return this.evaluateBlocking(moduleId);
  }

  listAllBlocking(): readonly WorkspaceLeaveGuardEvaluation[] {
    return this.evaluateBlocking();
  }

  async waitForPendingSaves(isCurrent: () => boolean, options: { requireSuccess?: boolean } = {}): Promise<void> {
    while (isCurrent()) {
      const pending = [...this.savesInFlight.entries()];
      if (!pending.length) {
        const saving = [...this.entries.values()].filter(entry => entry.contribution.isSaving?.());
        if (!saving.length) return;
        await new Promise<void>(resolve => {
          const stop = watch(() => {
            this.revisionState.value;
            return !isCurrent() || saving.every(entry => this.entries.get(entry.contribution.id)?.token !== entry.token
              || !entry.contribution.isSaving?.());
          }, complete => { if (complete) { stop(); resolve(); } });
        });
        continue;
      }
      const results = await Promise.allSettled(pending.map(([, saving]) => saving));
      await nextTick();
      if (!isCurrent()) return;
      
      if (options.requireSuccess === false) continue;
      for (const [index, result] of results.entries()) {
        if (result.status === "rejected") throw result.reason;
        if (result.value === false) {
          const entry = [...this.entries.values()].find(item => item.token === pending[index]![0]);
          throw new Error(`未能保存：${entry?.contribution.label ?? "工作区草稿"}。修改已保留。`);
        }
      }
    }
  }

  async saveBlocking(options: { background?: boolean; editing?: boolean; isCurrent?: () => boolean } = {},
    initial = this.listAllBlocking()): Promise<boolean> {
    const byModule = new Map<string, WorkspaceLeaveGuardEvaluation[]>();
    for (const blocker of initial) {
      const group = byModule.get(blocker.contribution.moduleId) ?? [];
      group.push(blocker);
      byModule.set(blocker.contribution.moduleId, group);
    }
    
    
    const results = await Promise.allSettled([...byModule.values()].map(async blockers => {
      for (const blocker of blockers) {
        if (options.isCurrent?.() === false) return false;
        const current = this.entries.get(blocker.contribution.id);
        if (!current || current.token !== blocker.registrationToken) {
          if (options.background) return false;
          if (!current) continue;
          return false;
        }
        if (blocker.evaluationError) {
          throw new Error("编辑状态已变化或无法读取，已停止自动保存和后续操作。");
        }
        if (!current.contribution.isBlocking()) continue;
        if (options.background && (!current.contribution.save
          || current.contribution.canSave?.() === false
          || (options.editing && !current.contribution.saveWhileEditing))) continue;
        if (!current.contribution.save) {
          throw new Error(`无法自动保存：${current.contribution.label}。该编辑尚未提供保存操作，后续操作已停止。`);
        }
        let saving = this.savesInFlight.get(current.token);
        if (!saving || (current.contribution.saveWhileEditing && current.contribution.canSave?.() !== false)) {
          saving = Promise.resolve(current.contribution.save());
          this.savesInFlight.set(current.token, saving);
        }
        let result: unknown;
        try { result = await saving; }
        finally { if (this.savesInFlight.get(current.token) === saving) this.savesInFlight.delete(current.token); }
        await nextTick();
        if (options.isCurrent?.() === false) return false;
        const latest = this.entries.get(blocker.contribution.id);
        if (latest && latest.token !== current.token) return false;
        const stillBlocking = latest?.contribution.isBlocking();
        if (result === false || (stillBlocking && result !== true)) {
          throw new Error(`未能保存：${current.contribution.label}。后续操作已停止。`);
        }
        
        
        if (stillBlocking && !options.background) return false;
      }
      return true;
    }));
    const failed = results.find(result => result.status === "rejected");
    if (failed?.status === "rejected") throw failed.reason;
    return options.isCurrent?.() !== false && this.listAllBlocking().length === 0;
  }

  private evaluateBlocking(moduleId?: string): readonly WorkspaceLeaveGuardEvaluation[] {
    const blockers: WorkspaceLeaveGuardEvaluation[] = [];
    for (const entry of this.entries.values()) {
      if (moduleId && entry.contribution.moduleId !== moduleId) continue;
      try {
        if (!entry.contribution.isBlocking()) continue;
        blockers.push({
          contribution: entry.contribution,
          ownerId: entry.ownerId,
          registrationToken: entry.token
        });
      } catch (error) {
        blockers.push({
          contribution: entry.contribution,
          ownerId: entry.ownerId,
          registrationToken: entry.token,
          evaluationError: errorMessage(error, "工作区离开门禁检查失败。")
        });
      }
    }
    return blockers.sort((left, right) =>
      (left.contribution.savePriority ?? 0) - (right.contribution.savePriority ?? 0)
        || left.contribution.moduleId.localeCompare(right.contribution.moduleId)
        || left.contribution.label.localeCompare(right.contribution.label)
        || left.contribution.id.localeCompare(right.contribution.id)
    );
  }

  discardBlocking(
    moduleId: string,
    contributionIds?: readonly WorkspaceLeaveGuardId[]
  ): readonly WorkspaceLeaveGuardDiscardIssue[] {
    const selectedIds = contributionIds ? new Set(contributionIds) : null;
    const blockers = this.listBlocking(moduleId).filter(
      (blocker) => !selectedIds || selectedIds.has(blocker.contribution.id)
    );
    const issues: WorkspaceLeaveGuardDiscardIssue[] = [];
    for (const blocker of blockers) {
      const current = this.entries.get(blocker.contribution.id);
      if (
        !current
        || current.token !== blocker.registrationToken
        || current.ownerId !== blocker.ownerId
        || current.contribution.moduleId !== moduleId
      ) {
        issues.push({
          contributionId: blocker.contribution.id,
          ownerId: blocker.ownerId,
          message: "工作区离开门禁在确认期间已被替换或卸载，请重新确认当前草稿。"
        });
        continue;
      }
      try {
        current.contribution.discard();
      } catch (error) {
        issues.push({
          contributionId: blocker.contribution.id,
          ownerId: blocker.ownerId,
          message: errorMessage(error, "工作区离开门禁无法丢弃本地草稿。")
        });
      }
    }
    return issues;
  }

  discardAllBlocking(): readonly WorkspaceLeaveGuardDiscardIssue[] {
    const moduleIds = [...new Set(
      this.listAllBlocking().map((blocker) => blocker.contribution.moduleId)
    )];
    return moduleIds.flatMap((moduleId) => this.discardBlocking(moduleId));
  }

  private write(
    source: WorkspaceLeaveGuardContribution,
    ownerId: string,
    replace: boolean
  ): WorkspaceLeaveGuardRegistration {
    assertOwner(ownerId);
    assertContribution(source);
    const existing = this.entries.get(source.id);
    if (existing && existing.ownerId !== ownerId) {
      throw new Error(
        `工作区离开门禁 ${source.id} 已由 ${existing.ownerId} 注册，${ownerId} 无权接管。`
      );
    }
    if (existing && !replace) {
      throw new Error(`工作区离开门禁 ${source.id} 已注册；热替换必须显式调用 replace。`);
    }
    const contribution = freezeContribution(source);
    const token = Symbol(contribution.id);
    this.entries.set(contribution.id, { contribution, ownerId, token });
    this.bumpRevision();
    return {
      id: contribution.id,
      dispose: () => {
        const current = this.entries.get(contribution.id);
        if (!current || current.token !== token) return false;
        this.entries.delete(contribution.id);
        this.bumpRevision();
        return true;
      }
    };
  }

  private bumpRevision(): void {
    this.revisionState.value += 1;
  }
}

function assertContribution(contribution: WorkspaceLeaveGuardContribution): void {
  if (contribution.apiVersion !== WORKSPACE_LEAVE_GUARD_API_VERSION) {
    throw new Error(
      `工作区离开门禁 ${contribution.id || "<empty>"} API 版本不受支持。`
    );
  }
  if (!ID_PATTERN.test(contribution.id)) {
    throw new Error(`工作区离开门禁 ID ${contribution.id || "<empty>"} 必须使用点分 kebab-case。`);
  }
  assertModuleId(contribution.moduleId);
  assertText(contribution.label, contribution.id, "标签");
  assertText(contribution.description, contribution.id, "说明");
  assertMessageKey(contribution.labelKey, contribution.id, "labelKey");
  assertMessageKey(contribution.descriptionKey, contribution.id, "descriptionKey");
  if (typeof contribution.isBlocking !== "function" || typeof contribution.discard !== "function") {
    throw new Error(`工作区离开门禁 ${contribution.id} 必须提供同步检查与丢弃回调。`);
  }
  if (contribution.save !== undefined && typeof contribution.save !== "function") {
    throw new Error(`工作区离开门禁 ${contribution.id} 的保存回调无效。`);
  }
  if (contribution.canSave !== undefined && typeof contribution.canSave !== "function") {
    throw new Error(`工作区离开门禁 ${contribution.id} 的保存就绪检查无效。`);
  }
  if (contribution.isSaving !== undefined && typeof contribution.isSaving !== "function") {
    throw new Error(`工作区离开门禁 ${contribution.id} 的保存状态检查无效。`);
  }
  if (contribution.saveWhileEditing !== undefined && typeof contribution.saveWhileEditing !== "boolean") {
    throw new Error(`工作区离开门禁 ${contribution.id} 的后台保存声明无效。`);
  }
}

function freezeContribution(
  source: WorkspaceLeaveGuardContribution
): WorkspaceLeaveGuardContribution {
  return Object.freeze({ ...source });
}

function assertModuleId(moduleId: string): void {
  if (!MODULE_ID_PATTERN.test(moduleId)) {
    throw new Error(`工作区离开门禁模块 ID ${moduleId || "<empty>"} 无效。`);
  }
}

function assertOwner(ownerId: string): void {
  if (!OWNER_ID_PATTERN.test(ownerId)) {
    throw new Error(`工作区离开门禁 owner ${ownerId || "<empty>"} 无效。`);
  }
}

function assertText(value: string, id: string, field: string): void {
  if (typeof value !== "string" || !value.trim() || value.length > MAX_TEXT_LENGTH) {
    throw new Error(`工作区离开门禁 ${id} 的${field}为空或过长。`);
  }
}

function assertMessageKey(value: string | undefined, id: string, field: string): void {
  if (value !== undefined && (typeof value !== "string" || !MESSAGE_KEY_PATTERN.test(value))) {
    throw new Error(`工作区离开门禁 ${id} 的 ${field} 无效。`);
  }
}

function errorMessage(error: unknown, fallback: string): string {
  try {
    const message = error && typeof error === "object"
      ? (error as { message?: unknown }).message
      : error;
    const rendered = typeof message === "string" ? message : String(message ?? "");
    return (rendered.trim() || fallback).slice(0, MAX_ERROR_LENGTH);
  } catch {
    return fallback;
  }
}
