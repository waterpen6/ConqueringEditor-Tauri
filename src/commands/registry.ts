import { readonly, shallowRef, type DeepReadonly, type Ref } from "vue";
import {
  EDITOR_COMMAND_API_VERSION,
  KEYBINDING_API_VERSION,
  type EditorCommandContribution,
  type EditorCommandId,
  type EditorCommandRegistration,
  type EditorCommandRuntime,
  type KeybindingContribution
} from "./contracts";
import { KeybindingRegistry } from "./keybinding-registry";

interface CommandEntry {
  contribution: EditorCommandContribution;
  ownerId: string;
  token: symbol;
}

const COMMAND_ID_PATTERN = /^[a-z][a-z0-9-]*(?:\.[a-z][a-z0-9-]*)+$/;
const OWNER_ID_PATTERN = /^[a-z][a-z0-9]*(?::[a-z][a-z0-9-]*)*$/;

export class EditorCommandRegistry {
  readonly revision: DeepReadonly<Ref<number>>;

  private readonly entries = new Map<EditorCommandId, CommandEntry>();
  private readonly revisionState = shallowRef(0);

  constructor(
    readonly keybindings: KeybindingRegistry,
    initialCommands: readonly EditorCommandContribution[] = []
  ) {
    this.revision = readonly(this.revisionState);
    if (initialCommands.length > 0) this.replaceOwner("core", initialCommands);
  }

  register(
    contribution: EditorCommandContribution,
    ownerId = "extension"
  ): EditorCommandRegistration {
    return this.write(contribution, ownerId, false);
  }

  replace(
    contribution: EditorCommandContribution,
    ownerId = "extension"
  ): EditorCommandRegistration {
    return this.write(contribution, ownerId, true);
  }

  unregister(id: EditorCommandId): boolean {
    const entry = this.entries.get(id);
    if (!entry) return false;
    this.entries.delete(id);
    this.syncOwnerBindings(entry.ownerId);
    this.bumpRevision();
    return true;
  }

  validateOwner(ownerId: string, contributions: readonly EditorCommandContribution[]): void {
    this.prepareOwner(ownerId, contributions);
  }

  replaceOwner(ownerId: string, contributions: readonly EditorCommandContribution[]): void {
    const prepared = this.prepareOwner(ownerId, contributions);
    for (const [id, entry] of this.entries) {
      if (entry.ownerId === ownerId) this.entries.delete(id);
    }
    for (const contribution of prepared) {
      this.entries.set(contribution.id, {
        contribution,
        ownerId,
        token: Symbol(contribution.id)
      });
    }
    this.syncOwnerBindings(ownerId);
    this.bumpRevision();
  }

  private prepareOwner(
    ownerId: string,
    contributions: readonly EditorCommandContribution[]
  ): readonly EditorCommandContribution[] {
    assertOwnerId(ownerId);
    const prepared = contributions.map(freezeCommand);
    const ids = new Set<EditorCommandId>();
    for (const contribution of prepared) {
      this.assertContribution(contribution);
      if (ids.has(contribution.id)) {
        throw new Error(`命令 owner ${ownerId} 重复声明 ${contribution.id}。`);
      }
      const existing = this.entries.get(contribution.id);
      if (existing && existing.ownerId !== ownerId) {
        throw new Error(`命令 ${contribution.id} 已由 ${existing.ownerId} 注册。`);
      }
      ids.add(contribution.id);
    }
    this.keybindings.validateOwner(ownerId, toKeybindingContributions(ownerId, prepared));
    return prepared;
  }

  unregisterOwner(ownerId: string): boolean {
    let changed = false;
    for (const [id, entry] of this.entries) {
      if (entry.ownerId !== ownerId) continue;
      this.entries.delete(id);
      changed = true;
    }
    if (!changed) return false;
    this.keybindings.unregisterOwner(ownerId);
    this.bumpRevision();
    return true;
  }

  has(id: EditorCommandId): boolean {
    return this.entries.has(id);
  }

  get(id: EditorCommandId): EditorCommandContribution | undefined {
    return this.entries.get(id)?.contribution;
  }

  ownerOf(id: EditorCommandId): string | undefined {
    return this.entries.get(id)?.ownerId;
  }

  list(): readonly EditorCommandContribution[] {
    return [...this.entries.values()]
      .map((entry) => entry.contribution)
      .sort(
        (left, right) =>
          (left.order ?? 0) - (right.order ?? 0) || left.label.localeCompare(right.label)
      );
  }

  async execute(id: EditorCommandId, runtime: EditorCommandRuntime): Promise<boolean> {
    const command = this.get(id);
    if (!command || command.isVisible?.(runtime) === false || command.isEnabled?.(runtime) === false) {
      return false;
    }
    await command.run(runtime);
    return true;
  }

  private write(
    source: EditorCommandContribution,
    ownerId: string,
    replace: boolean
  ): EditorCommandRegistration {
    assertOwnerId(ownerId);
    const contribution = freezeCommand(source);
    this.assertContribution(contribution);
    const existing = this.entries.get(contribution.id);
    if (!replace && existing) {
      throw new Error(`命令 ${contribution.id} 已注册；热替换必须显式调用 replace。`);
    }
    if (existing && existing.ownerId !== ownerId) {
      throw new Error(`命令 ${contribution.id} 已由 ${existing.ownerId} 注册。`);
    }
    const ownerCommands = [...this.entries.values()]
      .filter((entry) => entry.ownerId === ownerId && entry.contribution.id !== contribution.id)
      .map((entry) => entry.contribution);
    ownerCommands.push(contribution);
    this.keybindings.validateOwner(ownerId, toKeybindingContributions(ownerId, ownerCommands));

    const token = Symbol(contribution.id);
    this.entries.set(contribution.id, { contribution, ownerId, token });
    this.syncOwnerBindings(ownerId);
    this.bumpRevision();
    return {
      id: contribution.id,
      dispose: () => {
        const current = this.entries.get(contribution.id);
        if (!current || current.token !== token) return false;
        this.entries.delete(contribution.id);
        this.syncOwnerBindings(ownerId);
        this.bumpRevision();
        return true;
      }
    };
  }

  private assertContribution(contribution: EditorCommandContribution): void {
    if (contribution.apiVersion !== EDITOR_COMMAND_API_VERSION) {
      throw new Error(
        `命令 ${contribution.id || "<unknown>"} 使用 API v${String(contribution.apiVersion)}，当前仅支持 v${EDITOR_COMMAND_API_VERSION}。`
      );
    }
    if (!COMMAND_ID_PATTERN.test(contribution.id)) {
      throw new Error(`命令 ID ${contribution.id || "<empty>"} 必须使用点分 kebab-case。`);
    }
    if (!contribution.label.trim() || typeof contribution.run !== "function") {
      throw new Error(`命令 ${contribution.id} 缺少非空标签或执行器。`);
    }
    if (contribution.order !== undefined && !Number.isFinite(contribution.order)) {
      throw new Error(`命令 ${contribution.id} 的排序值必须是有限数。`);
    }
  }

  private syncOwnerBindings(ownerId: string): void {
    const commands = [...this.entries.values()]
      .filter((entry) => entry.ownerId === ownerId)
      .map(({ contribution }) => contribution);
    this.keybindings.replaceOwner(ownerId, toKeybindingContributions(ownerId, commands));
  }

  private bumpRevision(): void {
    this.revisionState.value += 1;
  }
}

function toKeybindingContributions(
  ownerId: string,
  commands: readonly EditorCommandContribution[]
): KeybindingContribution[] {
  return commands.map((contribution) => ({
    apiVersion: KEYBINDING_API_VERSION,
    commandId: contribution.id,
    ownerId,
    defaultBindings: contribution.defaultBindings ?? [],
    context: contribution.bindingContext ?? "global",
    allowInEditable: contribution.allowInEditable ?? false
  }));
}

function freezeCommand(source: EditorCommandContribution): EditorCommandContribution {
  return Object.freeze({
    ...source,
    label: source.label.trim(),
    ...(source.description !== undefined
      ? { description: source.description.trim() }
      : {}),
    keywords: source.keywords ? Object.freeze([...source.keywords]) : undefined,
    defaultBindings: source.defaultBindings
      ? Object.freeze([...source.defaultBindings])
      : undefined
  });
}

function assertOwnerId(ownerId: string): void {
  if (!OWNER_ID_PATTERN.test(ownerId)) {
    throw new Error(`命令 owner ${ownerId || "<empty>"} 无效。`);
  }
}
