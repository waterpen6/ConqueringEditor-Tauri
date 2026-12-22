import { readonly, shallowRef, type DeepReadonly, type Ref } from "vue";
import {
  CARD_FIELD_API_VERSION,
  type CardFieldBinding,
  type CardFieldContribution,
  type CardFieldGroup,
  type CardFieldRegistration
} from "./contracts";

interface RegistryEntry {
  contribution: CardFieldContribution;
  ownerId: string;
  token: symbol;
}

const FIELD_ID_PATTERN = /^[a-z][a-z0-9]*(?:-[a-z0-9]+)*$/;
const ATTRIBUTE_NAME_PATTERN = /^[A-Za-z_:][A-Za-z0-9_.:-]*$/;
const OWNER_ID_PATTERN = /^[a-z][a-z0-9]*(?::[a-z][a-z0-9-]*)*$/;
const CORE_XML_ATTRIBUTES = new Set([
  "id", "name", "title", "type", "price", "industry", "round", "tech",
  "relatedArmyId", "maxTimes", "intro", "image", "baseimage", "introImage"
]);
const GROUPS = new Set<CardFieldGroup>([
  "identity", "availability", "cost", "content", "assets"
]);

export class CardFieldRegistry {
  readonly revision: DeepReadonly<Ref<number>>;
  private readonly entries = new Map<string, RegistryEntry>();
  private readonly revisionState = shallowRef(0);

  constructor(initial: readonly CardFieldContribution[] = []) {
    this.revision = readonly(this.revisionState);
    if (initial.length > 0) this.replaceOwner("extension", initial);
  }

  register(contribution: CardFieldContribution, ownerId = "extension"): CardFieldRegistration {
    return this.write(contribution, ownerId, false);
  }

  replace(contribution: CardFieldContribution, ownerId = "extension"): CardFieldRegistration {
    return this.write(contribution, ownerId, true);
  }

  validateOwner(ownerId: string, contributions: readonly CardFieldContribution[]): void {
    this.prepareOwner(ownerId, contributions);
  }

  replaceOwner(ownerId: string, contributions: readonly CardFieldContribution[]): void {
    const prepared = this.prepareOwner(ownerId, contributions);
    const ownedIds = [...this.entries]
      .filter(([, entry]) => entry.ownerId === ownerId)
      .map(([id]) => id);
    if (ownedIds.length === 0 && prepared.length === 0) return;
    ownedIds.forEach((id) => this.entries.delete(id));
    prepared.forEach((contribution) => {
      this.entries.set(contribution.id, {
        contribution,
        ownerId,
        token: Symbol(contribution.id)
      });
    });
    this.bumpRevision();
  }

  unregisterOwner(ownerId: string): boolean {
    assertOwnerId(ownerId);
    let changed = false;
    for (const [id, entry] of this.entries) {
      if (entry.ownerId !== ownerId) continue;
      this.entries.delete(id);
      changed = true;
    }
    if (changed) this.bumpRevision();
    return changed;
  }

  has(id: string): boolean { return this.entries.has(id); }
  get(id: string): CardFieldContribution | undefined { return this.entries.get(id)?.contribution; }
  ownerOf(id: string): string | undefined { return this.entries.get(id)?.ownerId; }

  list(): readonly CardFieldContribution[] {
    return [...this.entries.values()]
      .map((entry) => entry.contribution)
      .sort((left, right) => left.order - right.order || left.label.localeCompare(right.label));
  }

  listGroup(group: CardFieldGroup): readonly CardFieldContribution[] {
    return this.list().filter((contribution) => contribution.group === group);
  }

  private write(
    source: CardFieldContribution,
    ownerId: string,
    replace: boolean
  ): CardFieldRegistration {
    assertOwnerId(ownerId);
    assertContribution(source);
    const existing = this.entries.get(source.id);
    if (!replace && existing) throw new Error(`卡片字段 ${source.id} 已注册；热替换必须显式调用 replace。`);
    if (existing && existing.ownerId !== ownerId) {
      throw new Error(`卡片字段 ${source.id} 已由 ${existing.ownerId} 注册，${ownerId} 无权替换。`);
    }
    const bindingOwner = this.findBindingOwner(source.binding, ownerId);
    if (bindingOwner) throw bindingConflict(source.binding, bindingOwner);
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

  private prepareOwner(
    ownerId: string,
    sources: readonly CardFieldContribution[]
  ): readonly CardFieldContribution[] {
    assertOwnerId(ownerId);
    const prepared = sources.map(freezeContribution);
    const ids = new Set<string>();
    const bindings = new Set<string>();
    for (const contribution of prepared) {
      assertContribution(contribution);
      if (ids.has(contribution.id)) throw new Error(`卡片字段 owner ${ownerId} 重复声明 ${contribution.id}。`);
      const key = bindingKey(contribution.binding);
      if (bindings.has(key)) throw new Error(`卡片字段 owner ${ownerId} 重复装配数据绑定 ${key}。`);
      ids.add(contribution.id);
      bindings.add(key);
      const existing = this.entries.get(contribution.id);
      if (existing && existing.ownerId !== ownerId) {
        throw new Error(`卡片字段 ${contribution.id} 已由 ${existing.ownerId} 注册，${ownerId} 无权接管。`);
      }
      const bindingOwner = this.findBindingOwner(contribution.binding, ownerId);
      if (bindingOwner) throw bindingConflict(contribution.binding, bindingOwner);
    }
    return prepared;
  }

  private findBindingOwner(binding: CardFieldBinding, ownerId: string): RegistryEntry | undefined {
    const key = bindingKey(binding);
    return [...this.entries.values()].find(
      (entry) => entry.ownerId !== ownerId && bindingKey(entry.contribution.binding) === key
    );
  }

  private bumpRevision(): void { this.revisionState.value += 1; }
}

function freezeContribution(source: CardFieldContribution): CardFieldContribution {
  return Object.freeze({
    ...source,
    binding: Object.freeze({ ...source.binding }),
    options: source.options
      ? Object.freeze(source.options.map((option) => Object.freeze({ ...option })))
      : undefined,
    localeMessages: source.localeMessages
      ? Object.freeze(source.localeMessages.map((bundle) =>
          Object.freeze({ ...bundle, messages: Object.freeze({ ...bundle.messages }) })
        ))
      : undefined
  });
}

function assertContribution(contribution: CardFieldContribution): void {
  if (contribution.apiVersion !== CARD_FIELD_API_VERSION) {
    throw new Error(`卡片字段 ${contribution.id || "<unknown>"} 使用不受支持的 API 版本。`);
  }
  if (!FIELD_ID_PATTERN.test(contribution.id)) throw new Error(`卡片字段 ID ${contribution.id || "<empty>"} 不符合 kebab-case 命名约束。`);
  if (!contribution.label.trim() || !contribution.description.trim()) throw new Error(`卡片字段 ${contribution.id} 必须提供非空标签和说明。`);
  if (!GROUPS.has(contribution.group) || !Number.isFinite(contribution.order)) throw new Error(`卡片字段 ${contribution.id} 的分组或排序值无效。`);
  if (contribution.binding.kind === "attribute") {
    if (!ATTRIBUTE_NAME_PATTERN.test(contribution.binding.name)) throw new Error(`卡片字段 ${contribution.id} 的 XML 属性名无效。`);
    if (CORE_XML_ATTRIBUTES.has(contribution.binding.name)) throw new Error(`卡片字段 ${contribution.id} 不能通过扩展属性覆盖核心字段。`);
  }
  if (contribution.editor === "select" && (!contribution.options || contribution.options.length === 0)) throw new Error(`卡片字段 ${contribution.id} 的选择器必须提供选项。`);
  const namespace = `cards.field.${contribution.id}`;
  for (const key of [contribution.labelKey, contribution.descriptionKey]) {
    if (key && !key.startsWith(`${namespace}.`)) throw new Error(`卡片字段 ${contribution.id} 的本地化键越权。`);
  }
  for (const option of contribution.options ?? []) {
    if (option.labelKey && !option.labelKey.startsWith(`${namespace}.`)) throw new Error(`卡片字段 ${contribution.id} 的选项键越权。`);
  }
  for (const bundle of contribution.localeMessages ?? []) {
    if (bundle.namespace !== namespace && !bundle.namespace.startsWith(`${namespace}.`)) throw new Error(`卡片字段 ${contribution.id} 的语言 namespace 越权。`);
  }
}

function bindingKey(binding: CardFieldBinding): string {
  return binding.kind === "core" ? `core:${binding.field}` : `attribute:${binding.name}`;
}

function bindingConflict(binding: CardFieldBinding, entry: RegistryEntry): Error {
  return new Error(`卡片数据绑定 ${bindingKey(binding)} 已由 ${entry.ownerId} 通过 ${entry.contribution.id} 装配。`);
}

function assertOwnerId(ownerId: string): void {
  if (!OWNER_ID_PATTERN.test(ownerId)) throw new Error(`卡片字段 owner ${ownerId || "<empty>"} 格式无效。`);
}
