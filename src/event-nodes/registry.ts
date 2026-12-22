import { readonly, shallowRef, type DeepReadonly, type Ref } from "vue";
import {
  EVENT_NODE_API_VERSION,
  type EventFieldDefinition,
  type EventNodeContribution,
  type EventNodeKind,
  type EventNodeRegistration
} from "./contracts";
import { eventNodeNamespace } from "./keys";

interface RegistryEntry {
  contribution: EventNodeContribution;
  ownerId: string;
  token: symbol;
}

const NODE_TYPE_PATTERN = /^[a-z][A-Za-z0-9]*$/;
const FIELD_NAME_PATTERN = /^[A-Za-z_][A-Za-z0-9_.-]*$/;
const OWNER_ID_PATTERN = /^[a-z][a-z0-9]*(?::[a-z][a-z0-9-]*)*$/;
const NODE_KINDS = new Set<EventNodeKind>(["condition", "action"]);

export class EventNodeRegistry {
  readonly revision: DeepReadonly<Ref<number>>;

  private readonly entries = new Map<string, RegistryEntry>();
  private readonly revisionState = shallowRef(0);

  constructor(
    initial: readonly EventNodeContribution[] = [],
    initialOwner = "extension"
  ) {
    this.revision = readonly(this.revisionState);
    if (initial.length > 0) this.replaceOwner(initialOwner, initial);
  }

  register(
    contribution: EventNodeContribution,
    ownerId = "extension"
  ): EventNodeRegistration {
    return this.write(contribution, ownerId, false);
  }

  replace(
    contribution: EventNodeContribution,
    ownerId = "extension"
  ): EventNodeRegistration {
    return this.write(contribution, ownerId, true);
  }

  unregister(kind: EventNodeKind, type: string, ownerId = "extension"): boolean {
    const key = registryKey(kind, type);
    const current = this.entries.get(key);
    if (!current || current.ownerId !== ownerId) return false;
    this.entries.delete(key);
    this.bumpRevision();
    return true;
  }

  validateOwner(ownerId: string, contributions: readonly EventNodeContribution[]): void {
    this.prepareOwner(ownerId, contributions);
  }

  replaceOwner(ownerId: string, contributions: readonly EventNodeContribution[]): void {
    const prepared = this.prepareOwner(ownerId, contributions);
    const ownedKeys = [...this.entries]
      .filter(([, entry]) => entry.ownerId === ownerId)
      .map(([key]) => key);
    if (ownedKeys.length === 0 && prepared.length === 0) return;
    ownedKeys.forEach((key) => this.entries.delete(key));
    for (const contribution of prepared) {
      const key = registryKey(contribution.kind, contribution.type);
      this.entries.set(key, { contribution, ownerId, token: Symbol(key) });
    }
    this.bumpRevision();
  }

  unregisterOwner(ownerId: string): boolean {
    assertOwnerId(ownerId);
    let removed = false;
    for (const [key, entry] of this.entries) {
      if (entry.ownerId !== ownerId) continue;
      this.entries.delete(key);
      removed = true;
    }
    if (removed) this.bumpRevision();
    return removed;
  }

  has(kind: EventNodeKind, type: string): boolean {
    return this.entries.has(registryKey(kind, type));
  }

  get(kind: EventNodeKind, type: string): EventNodeContribution | undefined {
    return this.entries.get(registryKey(kind, type))?.contribution;
  }

  list(kind: EventNodeKind): readonly EventNodeContribution[] {
    return [...this.entries.values()]
      .map((entry) => entry.contribution)
      .filter((contribution) => contribution.kind === kind)
      .sort((left, right) => left.order - right.order || left.label.localeCompare(right.label));
  }

  ownerOf(kind: EventNodeKind, type: string): string | undefined {
    return this.entries.get(registryKey(kind, type))?.ownerId;
  }

  createAttributes(kind: EventNodeKind, type: string): Record<string, string> {
    const contribution = this.get(kind, type);
    if (!contribution) throw new Error(`事件节点 ${kind}:${type} 尚未注册。`);
    return { type, ...(contribution.defaults ?? {}) };
  }

  private write(
    source: EventNodeContribution,
    ownerId: string,
    replace: boolean
  ): EventNodeRegistration {
    assertOwnerId(ownerId);
    const contribution = freezeContribution(source);
    this.assertContribution(contribution);
    const key = registryKey(source.kind, source.type);
    const existing = this.entries.get(key);
    if (!replace && existing) {
      throw new Error(`事件节点 ${key} 已注册；热替换必须显式调用 replace。`);
    }
    if (existing && existing.ownerId !== ownerId) {
      throw new Error(`事件节点 ${key} 已由 ${existing.ownerId} 注册，${ownerId} 无权替换。`);
    }
    const token = Symbol(key);
    this.entries.set(key, { contribution, ownerId, token });
    this.bumpRevision();
    return {
      kind: contribution.kind,
      type: contribution.type,
      dispose: () => {
        const current = this.entries.get(key);
        if (!current || current.token !== token) return false;
        this.entries.delete(key);
        this.bumpRevision();
        return true;
      }
    };
  }

  private prepareOwner(
    ownerId: string,
    sources: readonly EventNodeContribution[]
  ): readonly EventNodeContribution[] {
    assertOwnerId(ownerId);
    const prepared = sources.map(freezeContribution);
    const keys = new Set<string>();
    for (const contribution of prepared) {
      this.assertContribution(contribution);
      const key = registryKey(contribution.kind, contribution.type);
      if (keys.has(key)) {
        throw new Error(`事件节点 owner ${ownerId} 重复声明 ${key}。`);
      }
      keys.add(key);
      const existing = this.entries.get(key);
      if (existing && existing.ownerId !== ownerId) {
        throw new Error(
          `事件节点 ${key} 已由 ${existing.ownerId} 注册，${ownerId} 无权接管。`
        );
      }
    }
    return prepared;
  }

  private assertContribution(contribution: EventNodeContribution): void {
    if (contribution.apiVersion !== EVENT_NODE_API_VERSION) {
      throw new Error(
        `事件节点 ${contribution.type || "<unknown>"} 使用 API v${String(contribution.apiVersion)}，当前仅支持 v${EVENT_NODE_API_VERSION}。`
      );
    }
    if (!NODE_TYPE_PATTERN.test(contribution.type)) {
      throw new Error(`事件节点类型 ${contribution.type || "<empty>"} 不符合标识符约束。`);
    }
    if (!NODE_KINDS.has(contribution.kind)) {
      throw new Error(`事件节点 ${contribution.type} 的种类 ${String(contribution.kind)} 无效。`);
    }
    if (!contribution.label.trim() || !contribution.description.trim()) {
      throw new Error(`事件节点 ${contribution.type} 必须提供非空标签和说明。`);
    }
    if (!Number.isFinite(contribution.order)) {
      throw new Error(`事件节点 ${contribution.type} 的排序值必须是有限数。`);
    }
    const names = new Set<string>();
    for (const field of contribution.fields) {
      this.assertField(contribution, field, names);
    }
    for (const field of contribution.fields) {
      if (field.maxByValue && !names.has(field.maxByValue.field)) {
        throw new Error(
          `事件节点 ${contribution.type} 的字段 ${field.name} 引用了不存在的动态上限字段 ${field.maxByValue.field}。`
        );
      }
    }
    const namespace = eventNodeNamespace(contribution.kind, contribution.type);
    for (const key of [contribution.labelKey, contribution.descriptionKey]) {
      if (key && !key.startsWith(`${namespace}.`)) {
        throw new Error(
          `事件节点 ${contribution.kind}:${contribution.type} 的本地化键 ${key} 必须属于 ${namespace}.。`
        );
      }
    }
    for (const field of contribution.fields) {
      for (const key of [field.labelKey, field.placeholderKey]) {
        if (key && !key.startsWith(`${namespace}.field.`)) {
          throw new Error(`事件节点 ${contribution.type} 的字段本地化键 ${key} 越权。`);
        }
      }
      for (const option of field.options ?? []) {
        if (option.labelKey && !option.labelKey.startsWith(`${namespace}.field.`)) {
          throw new Error(`事件节点 ${contribution.type} 的选项本地化键 ${option.labelKey} 越权。`);
        }
      }
    }
    for (const bundle of contribution.localeMessages ?? []) {
      if (bundle.namespace !== namespace && !bundle.namespace.startsWith(`${namespace}.`)) {
        throw new Error(
          `事件节点 ${contribution.type} 的语言 namespace ${bundle.namespace} 必须归属于 ${namespace}。`
        );
      }
    }
  }

  private assertField(
    contribution: EventNodeContribution,
    field: EventFieldDefinition,
    names: Set<string>
  ): void {
    if (!FIELD_NAME_PATTERN.test(field.name) || !field.label.trim()) {
      throw new Error(`事件节点 ${contribution.type} 包含无效字段定义。`);
    }
    if (names.has(field.name)) {
      throw new Error(`事件节点 ${contribution.type} 重复声明字段 ${field.name}。`);
    }
    names.add(field.name);
    if (["select", "bitmask"].includes(field.kind) && (!field.options || field.options.length === 0)) {
      throw new Error(`事件节点 ${contribution.type} 的选择字段 ${field.name} 缺少选项。`);
    }
    if (field.kind === "bitmask") {
      const bits = new Set<number>();
      for (const option of field.options ?? []) {
        const bit = Number(option.value);
        if (!Number.isSafeInteger(bit) || bit <= 0 || (bit & (bit - 1)) !== 0 || bits.has(bit)) {
          throw new Error(`事件节点 ${contribution.type} 的位掩码字段 ${field.name} 包含无效或重复位。`);
        }
        bits.add(bit);
      }
    }
    if (field.min !== undefined && field.max !== undefined && field.min > field.max) {
      throw new Error(`事件节点 ${contribution.type} 的字段 ${field.name} 数值范围颠倒。`);
    }
    if (field.maxLength !== undefined &&
        (!Number.isSafeInteger(field.maxLength) || field.maxLength < 1)) {
      throw new Error(`事件节点 ${contribution.type} 的字段 ${field.name} 长度上限无效。`);
    }
    if (field.maxByValue) {
      if (field.kind !== "number" || !FIELD_NAME_PATTERN.test(field.maxByValue.field)) {
        throw new Error(`事件节点 ${contribution.type} 的字段 ${field.name} 动态上限定义无效。`);
      }
      for (const maximum of Object.values(field.maxByValue.values)) {
        if (!Number.isFinite(maximum) || (field.min !== undefined && maximum < field.min)) {
          throw new Error(`事件节点 ${contribution.type} 的字段 ${field.name} 动态上限无效。`);
        }
      }
    }
  }

  private bumpRevision(): void {
    this.revisionState.value += 1;
  }
}

function registryKey(kind: EventNodeKind, type: string): string {
  return `${kind}:${type}`;
}

function freezeContribution(source: EventNodeContribution): EventNodeContribution {
  const fields = source.fields.map((field) =>
    Object.freeze({
      ...field,
      options: field.options
        ? Object.freeze(field.options.map((option) => Object.freeze({ ...option })))
        : undefined,
      visibleWhen: field.visibleWhen
        ? Object.freeze({
            ...field.visibleWhen,
            in: field.visibleWhen.in ? Object.freeze([...field.visibleWhen.in]) : undefined
          })
        : undefined,
      maxByValue: field.maxByValue
        ? Object.freeze({
            ...field.maxByValue,
            values: Object.freeze({ ...field.maxByValue.values })
          })
        : undefined
    })
  );
  return Object.freeze({
    ...source,
    fields: Object.freeze(fields),
    defaults: source.defaults ? Object.freeze({ ...source.defaults }) : undefined,
    localeMessages: source.localeMessages
      ? Object.freeze(source.localeMessages.map(freezeLocaleMessages))
      : undefined
  });
}

function freezeLocaleMessages(
  contribution: NonNullable<EventNodeContribution["localeMessages"]>[number]
) {
  return Object.freeze({
    ...contribution,
    messages: Object.freeze({ ...contribution.messages })
  });
}

function assertOwnerId(ownerId: string): void {
  if (!OWNER_ID_PATTERN.test(ownerId)) {
    throw new Error(`事件节点 owner ${ownerId || "<empty>"} 格式无效。`);
  }
}
