import { readonly, shallowRef, type DeepReadonly, type Ref } from "vue";
import {
  KEYBINDING_API_VERSION,
  type EditorCommandId,
  type InputBinding,
  type InputEventContext,
  type InputResolution,
  type KeybindingConflict,
  type KeybindingContribution,
  type KeybindingDescriptor,
  type KeybindingOverrideReplacementResult,
  type KeybindingRegistration,
  type KeybindingUpdateResult
} from "./contracts";
import { canonicalizeInputBinding } from "./input-binding";

interface KeybindingEntry {
  contribution: KeybindingContribution;
  token: symbol;
}

const OWNER_ID_PATTERN = /^[a-z][a-z0-9]*(?::[a-z][a-z0-9-]*)*$/;
const CONTEXT_PATTERN = /^[a-z][a-z0-9]*(?::[a-z][a-z0-9-]*)*$/;
const COMMAND_ID_PATTERN = /^[a-z][a-z0-9-]*(?:\.[a-z][a-z0-9-]*)+$/;
const MAX_IMPORTED_OVERRIDES = 2_000;

export class KeybindingRegistry {
  readonly revision: DeepReadonly<Ref<number>>;

  private readonly entries = new Map<EditorCommandId, KeybindingEntry>();
  private readonly overrides = new Map<EditorCommandId, InputBinding | null>();
  private readonly revisionState = shallowRef(0);

  constructor(initialBindings: readonly KeybindingContribution[] = []) {
    this.revision = readonly(this.revisionState);
    if (initialBindings.length > 0) this.replaceOwner("core", initialBindings);
  }

  register(contribution: KeybindingContribution): KeybindingRegistration {
    return this.write(contribution, false);
  }

  replace(contribution: KeybindingContribution): KeybindingRegistration {
    return this.write(contribution, true);
  }

  unregister(commandId: EditorCommandId): boolean {
    if (!this.entries.delete(commandId)) return false;
    this.bumpRevision();
    return true;
  }

  validateOwner(ownerId: string, contributions: readonly KeybindingContribution[]): void {
    this.prepareOwner(ownerId, contributions);
  }

  replaceOwner(ownerId: string, contributions: readonly KeybindingContribution[]): void {
    const prepared = this.prepareOwner(ownerId, contributions);
    for (const [commandId, entry] of this.entries) {
      if (entry.contribution.ownerId === ownerId) this.entries.delete(commandId);
    }
    for (const contribution of prepared) {
      this.entries.set(contribution.commandId, {
        contribution,
        token: Symbol(contribution.commandId)
      });
    }
    this.bumpRevision();
  }

  private prepareOwner(
    ownerId: string,
    contributions: readonly KeybindingContribution[]
  ): readonly KeybindingContribution[] {
    assertOwnerId(ownerId);
    const prepared = contributions.map((source) => this.prepare(source, ownerId));
    const commandIds = new Set<EditorCommandId>();
    for (const contribution of prepared) {
      if (commandIds.has(contribution.commandId)) {
        throw new Error(`输入绑定 owner ${ownerId} 重复声明命令 ${contribution.commandId}。`);
      }
      const existing = this.entries.get(contribution.commandId)?.contribution;
      if (existing && existing.ownerId !== ownerId) {
        throw new Error(`命令 ${contribution.commandId} 的输入绑定已由 ${existing.ownerId} 拥有。`);
      }
      commandIds.add(contribution.commandId);
    }
    return prepared;
  }

  unregisterOwner(ownerId: string): boolean {
    let changed = false;
    for (const [commandId, entry] of this.entries) {
      if (entry.contribution.ownerId !== ownerId) continue;
      this.entries.delete(commandId);
      changed = true;
    }
    if (changed) this.bumpRevision();
    return changed;
  }

  get(commandId: EditorCommandId): KeybindingDescriptor | undefined {
    const contribution = this.entries.get(commandId)?.contribution;
    return contribution ? this.describe(contribution) : undefined;
  }

  list(): readonly KeybindingDescriptor[] {
    return [...this.entries.values()]
      .map((entry) => this.describe(entry.contribution))
      .sort((left, right) => left.commandId.localeCompare(right.commandId));
  }

  setOverride(commandId: EditorCommandId, binding: InputBinding | null): KeybindingUpdateResult {
    const entry = this.entries.get(commandId)?.contribution;
    if (!entry) return { accepted: false, reason: `命令 ${commandId} 尚未注册。` };
    let canonical: InputBinding | null = null;
    if (binding !== null) {
      try {
        canonical = canonicalizeInputBinding(binding);
      } catch (error) {
        return { accepted: false, reason: error instanceof Error ? error.message : String(error) };
      }
      const conflictWith = this.commandIdsForOverlappingContexts(entry.context, canonical).filter(
        (candidate) => candidate !== commandId
      );
      if (conflictWith.length > 0) {
        return { accepted: false, binding: canonical, conflictWith };
      }
    }
    this.overrides.set(commandId, canonical);
    this.bumpRevision();
    return { accepted: true, binding: canonical ?? undefined };
  }

  resetOverride(commandId: EditorCommandId): boolean {
    if (!this.overrides.delete(commandId)) return false;
    this.bumpRevision();
    return true;
  }

  hasOverrides(): boolean {
    return this.overrides.size > 0;
  }

  resetAllOverrides(): boolean {
    if (this.overrides.size === 0) return false;
    this.overrides.clear();
    this.bumpRevision();
    return true;
  }

  hydrateOverrides(source: Readonly<Record<EditorCommandId, InputBinding | null>>): void {
    this.overrides.clear();
    for (const [commandId, binding] of Object.entries(source)) {
      if (binding === null) {
        this.overrides.set(commandId, null);
        continue;
      }
      try {
        this.overrides.set(commandId, canonicalizeInputBinding(binding));
      } catch {
        
      }
    }
    this.bumpRevision();
  }

  replaceOverrides(
    source: Readonly<Record<EditorCommandId, InputBinding | null>>
  ): KeybindingOverrideReplacementResult {
    const entries = Object.entries(source);
    if (entries.length > MAX_IMPORTED_OVERRIDES) {
      return {
        accepted: false,
        conflicts: [],
        importedOverrideCount: 0,
        unknownCommandIds: [],
        reason: `快捷键配置不能超过 ${MAX_IMPORTED_OVERRIDES} 项。`
      };
    }

    const prepared = new Map<EditorCommandId, InputBinding | null>();
    const unknownCommandIds: EditorCommandId[] = [];
    for (const [commandId, binding] of entries) {
      if (!COMMAND_ID_PATTERN.test(commandId)) {
        return {
          accepted: false,
          conflicts: [],
          importedOverrideCount: 0,
          unknownCommandIds: [],
          reason: `快捷键配置包含无效命令标识：${commandId || "<empty>"}。`
        };
      }
      if (binding !== null && typeof binding !== "string") {
        return {
          accepted: false,
          conflicts: [],
          importedOverrideCount: 0,
          unknownCommandIds: [],
          reason: `命令 ${commandId} 的快捷键值必须是字符串或 null。`
        };
      }
      try {
        prepared.set(commandId, binding === null ? null : canonicalizeInputBinding(binding));
      } catch (error) {
        return {
          accepted: false,
          conflicts: [],
          importedOverrideCount: 0,
          unknownCommandIds: [],
          reason: `命令 ${commandId} 的快捷键无效：${error instanceof Error ? error.message : String(error)}`
        };
      }
      if (!this.entries.has(commandId)) unknownCommandIds.push(commandId);
    }

    const conflicts = this.listConflictsFor(prepared);
    if (conflicts.length > 0) {
      return {
        accepted: false,
        conflicts,
        importedOverrideCount: 0,
        unknownCommandIds: Object.freeze(unknownCommandIds.sort()),
        reason: "快捷键配置包含冲突，未应用任何更改。"
      };
    }

    this.overrides.clear();
    for (const [commandId, binding] of prepared) this.overrides.set(commandId, binding);
    this.bumpRevision();
    return {
      accepted: true,
      conflicts: [],
      importedOverrideCount: prepared.size,
      unknownCommandIds: Object.freeze(unknownCommandIds.sort())
    };
  }

  serializeOverrides(): Readonly<Record<EditorCommandId, InputBinding | null>> {
    return Object.freeze(Object.fromEntries(this.overrides));
  }

  listConflicts(): readonly KeybindingConflict[] {
    return this.listConflictsFor(this.overrides);
  }

  private listConflictsFor(
    overrides: ReadonlyMap<EditorCommandId, InputBinding | null>
  ): readonly KeybindingConflict[] {
    const descriptors = [...this.entries.values()]
      .map((entry) => this.describe(entry.contribution, overrides))
      .sort((left, right) => left.commandId.localeCompare(right.commandId));
    const groups = new Map<string, { binding: InputBinding; context: string; ids: string[] }>();
    for (const descriptor of descriptors) {
      for (const binding of descriptor.effectiveBindings) {
        const ids = descriptors
          .filter(
            (candidate) =>
              contextsCanBeActiveTogether(descriptor.context, candidate.context)
              && candidate.effectiveBindings.includes(binding)
          )
          .map((candidate) => candidate.commandId)
          .sort();
        if (ids.length < 2) continue;
        const key = `${descriptor.context}\u0000${binding}`;
        groups.set(key, { binding, context: descriptor.context, ids });
      }
    }
    return [...groups.values()]
      .sort(
        (left, right) =>
          left.context.localeCompare(right.context) || left.binding.localeCompare(right.binding)
      )
      .map((group) => ({
        binding: group.binding,
        context: group.context,
        commandIds: Object.freeze(group.ids)
      }));
  }

  resolve(binding: InputBinding, eventContext: InputEventContext): InputResolution {
    const canonical = canonicalizeInputBinding(binding);
    const activeContexts = new Set(eventContext.activeContexts);
    const candidates = this.list().filter(
      (descriptor) =>
        activeContexts.has(descriptor.context) &&
        (!eventContext.editableTarget || descriptor.allowInEditable) &&
        descriptor.effectiveBindings.includes(canonical)
    );
    if (candidates.length === 1) return { binding: canonical, commandId: candidates[0]?.commandId };
    if (candidates.length > 1) {
      return {
        binding: canonical,
        conflict: {
          binding: canonical,
          context: candidates[0]?.context ?? "global",
          commandIds: candidates.map((candidate) => candidate.commandId).sort()
        }
      };
    }
    return { binding: canonical };
  }

  private prepare(source: KeybindingContribution, ownerId: string): KeybindingContribution {
    if (source.apiVersion !== KEYBINDING_API_VERSION) {
      throw new Error(
        `命令 ${source.commandId} 的输入绑定使用 API v${String(source.apiVersion)}，当前仅支持 v${KEYBINDING_API_VERSION}。`
      );
    }
    if (source.ownerId !== ownerId) {
      throw new Error(`命令 ${source.commandId} 的输入绑定 owner 与批量 owner 不一致。`);
    }
    if (!CONTEXT_PATTERN.test(source.context)) {
      throw new Error(`命令 ${source.commandId} 的输入上下文 ${source.context} 无效。`);
    }
    const defaults = source.defaultBindings.map(canonicalizeInputBinding);
    if (new Set(defaults).size !== defaults.length) {
      throw new Error(`命令 ${source.commandId} 重复声明默认输入绑定。`);
    }
    return Object.freeze({
      ...source,
      defaultBindings: Object.freeze(defaults)
    });
  }

  private write(
    source: KeybindingContribution,
    replace: boolean
  ): KeybindingRegistration {
    assertOwnerId(source.ownerId);
    const contribution = this.prepare(source, source.ownerId);
    const existing = this.entries.get(contribution.commandId);
    if (!replace && existing) {
      throw new Error(
        `命令 ${contribution.commandId} 的输入绑定已注册；热替换必须显式调用 replace。`
      );
    }
    if (existing && existing.contribution.ownerId !== contribution.ownerId) {
      throw new Error(
        `命令 ${contribution.commandId} 的输入绑定已由 ${existing.contribution.ownerId} 拥有。`
      );
    }
    const token = Symbol(contribution.commandId);
    this.entries.set(contribution.commandId, { contribution, token });
    this.bumpRevision();
    return {
      commandId: contribution.commandId,
      dispose: () => {
        const current = this.entries.get(contribution.commandId);
        if (!current || current.token !== token) return false;
        this.entries.delete(contribution.commandId);
        this.bumpRevision();
        return true;
      }
    };
  }

  private describe(
    contribution: KeybindingContribution,
    overrides: ReadonlyMap<EditorCommandId, InputBinding | null> = this.overrides
  ): KeybindingDescriptor {
    const hasOverride = overrides.has(contribution.commandId);
    const override = hasOverride ? overrides.get(contribution.commandId) : undefined;
    const effectiveBindings = !hasOverride
      ? [...contribution.defaultBindings]
      : typeof override === "string"
        ? [override]
        : [];
    return Object.freeze({
      ...contribution,
      override,
      effectiveBindings: Object.freeze(effectiveBindings)
    });
  }

  private commandIdsForOverlappingContexts(
    context: string,
    binding: InputBinding
  ): EditorCommandId[] {
    return this.list()
      .filter(
        (descriptor) =>
          contextsCanBeActiveTogether(context, descriptor.context)
          && descriptor.effectiveBindings.includes(binding)
      )
      .map((descriptor) => descriptor.commandId);
  }

  private bumpRevision(): void {
    this.revisionState.value += 1;
  }
}

function contextsCanBeActiveTogether(left: string, right: string): boolean {
  if (left === right) return true;
  return left === "global" || right === "global";
}

function assertOwnerId(ownerId: string): void {
  if (!OWNER_ID_PATTERN.test(ownerId)) {
    throw new Error(`输入绑定 owner ${ownerId || "<empty>"} 无效。`);
  }
}
