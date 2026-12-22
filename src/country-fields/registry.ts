import { readonly, shallowRef, type DeepReadonly, type Ref } from "vue";
import {
  COUNTRY_FIELD_API_VERSION,
  type CountryFieldContribution,
  type CountryFieldGroup,
  type CountryFieldRegistration
} from "./contracts";

interface RegistryEntry {
  contribution: CountryFieldContribution;
  ownerId: string;
  token: symbol;
}

const FIELD_ID_PATTERN = /^[a-z][a-z0-9]*(?:-[a-z0-9]+)*$/;
const OWNER_ID_PATTERN = /^[a-z][a-z0-9]*(?::[a-z][a-z0-9-]*)*$/;
const GROUPS = new Set<CountryFieldGroup>([
  "identity",
  "command",
  "economy",
  "diplomacy",
  "appearance"
]);

export class CountryFieldRegistry {
  readonly revision: DeepReadonly<Ref<number>>;

  private readonly entries = new Map<string, RegistryEntry>();
  private readonly revisionState = shallowRef(0);

  constructor(initial: readonly CountryFieldContribution[] = []) {
    this.revision = readonly(this.revisionState);
    if (initial.length > 0) this.replaceOwner("extension", initial);
  }

  register(
    contribution: CountryFieldContribution,
    ownerId = "extension"
  ): CountryFieldRegistration {
    return this.write(contribution, ownerId, false);
  }

  replace(
    contribution: CountryFieldContribution,
    ownerId = "extension"
  ): CountryFieldRegistration {
    return this.write(contribution, ownerId, true);
  }

  unregister(id: string, ownerId = "extension"): boolean {
    const current = this.entries.get(id);
    if (!current || current.ownerId !== ownerId) return false;
    this.entries.delete(id);
    this.bumpRevision();
    return true;
  }

  validateOwner(ownerId: string, contributions: readonly CountryFieldContribution[]): void {
    this.prepareOwner(ownerId, contributions);
  }

  replaceOwner(ownerId: string, contributions: readonly CountryFieldContribution[]): void {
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
    this.bumpRevision();
  }

  unregisterOwner(ownerId: string): boolean {
    assertOwnerId(ownerId);
    let removed = false;
    for (const [id, entry] of this.entries) {
      if (entry.ownerId !== ownerId) continue;
      this.entries.delete(id);
      removed = true;
    }
    if (removed) this.bumpRevision();
    return removed;
  }

  has(id: string): boolean {
    return this.entries.has(id);
  }

  get(id: string): CountryFieldContribution | undefined {
    return this.entries.get(id)?.contribution;
  }

  list(): readonly CountryFieldContribution[] {
    return [...this.entries.values()]
      .map((entry) => entry.contribution)
      .sort((left, right) => left.order - right.order || left.label.localeCompare(right.label));
  }

  listGroup(group: CountryFieldGroup): readonly CountryFieldContribution[] {
    return this.list().filter((contribution) => contribution.group === group);
  }

  ownerOf(id: string): string | undefined {
    return this.entries.get(id)?.ownerId;
  }

  private write(
    source: CountryFieldContribution,
    ownerId: string,
    replace: boolean
  ): CountryFieldRegistration {
    assertOwnerId(ownerId);
    assertContribution(source);
    const existing = this.entries.get(source.id);
    if (!replace && existing) {
      throw new Error(`国家字段 ${source.id} 已注册；热替换必须显式调用 replace。`);
    }
    if (existing && existing.ownerId !== ownerId) {
      throw new Error(`国家字段 ${source.id} 已由 ${existing.ownerId} 注册，${ownerId} 无权替换。`);
    }
    const fieldOwner = [...this.entries.values()].find(
      (entry) =>
        entry.ownerId !== ownerId && entry.contribution.field === source.field
    );
    if (fieldOwner) {
      throw new Error(
        `国家数据字段 ${source.field} 已由 ${fieldOwner.ownerId} 通过 ${fieldOwner.contribution.id} 装配。`
      );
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

  private prepareOwner(
    ownerId: string,
    sources: readonly CountryFieldContribution[]
  ): readonly CountryFieldContribution[] {
    assertOwnerId(ownerId);
    const prepared = sources.map(freezeContribution);
    const ids = new Set<string>();
    const fields = new Set<string>();
    for (const contribution of prepared) {
      assertContribution(contribution);
      if (ids.has(contribution.id)) {
        throw new Error(`国家字段 owner ${ownerId} 重复声明 ${contribution.id}。`);
      }
      if (fields.has(contribution.field)) {
        throw new Error(`国家字段 owner ${ownerId} 重复装配数据字段 ${contribution.field}。`);
      }
      ids.add(contribution.id);
      fields.add(contribution.field);
      const existing = this.entries.get(contribution.id);
      if (existing && existing.ownerId !== ownerId) {
        throw new Error(
          `国家字段 ${contribution.id} 已由 ${existing.ownerId} 注册，${ownerId} 无权接管。`
        );
      }
      const fieldOwner = [...this.entries.values()].find(
        (entry) => entry.ownerId !== ownerId && entry.contribution.field === contribution.field
      );
      if (fieldOwner) {
        throw new Error(
          `国家数据字段 ${contribution.field} 已由 ${fieldOwner.ownerId} 通过 ${fieldOwner.contribution.id} 装配。`
        );
      }
    }
    return prepared;
  }

  private bumpRevision(): void {
    this.revisionState.value += 1;
  }
}

function freezeContribution(source: CountryFieldContribution): CountryFieldContribution {
  return Object.freeze({
    ...source,
    options: source.options
      ? Object.freeze(source.options.map((option) => Object.freeze({ ...option })))
      : undefined,
    localeMessages: source.localeMessages
      ? Object.freeze(
          source.localeMessages.map((bundle) =>
            Object.freeze({ ...bundle, messages: Object.freeze({ ...bundle.messages }) })
          )
        )
      : undefined
  });
}

function assertContribution(contribution: CountryFieldContribution): void {
  if (contribution.apiVersion !== COUNTRY_FIELD_API_VERSION) {
    throw new Error(
      `国家字段 ${contribution.id || "<unknown>"} 使用 API v${String(contribution.apiVersion)}，当前仅支持 v${COUNTRY_FIELD_API_VERSION}。`
    );
  }
  if (!FIELD_ID_PATTERN.test(contribution.id)) {
    throw new Error(`国家字段 ID ${contribution.id || "<empty>"} 不符合 kebab-case 命名约束。`);
  }
  if (!contribution.label.trim() || !contribution.description.trim()) {
    throw new Error(`国家字段 ${contribution.id} 必须提供非空标签和说明。`);
  }
  if (!GROUPS.has(contribution.group) || !Number.isFinite(contribution.order)) {
    throw new Error(`国家字段 ${contribution.id} 的分组或排序值无效。`);
  }
  if (contribution.editor === "select" && (!contribution.options || contribution.options.length === 0)) {
    throw new Error(`国家字段 ${contribution.id} 的选择器必须提供选项。`);
  }
  const namespace = `countries.field.${contribution.id}`;
  for (const key of [contribution.labelKey, contribution.descriptionKey]) {
    if (key && !key.startsWith(`${namespace}.`)) {
      throw new Error(`国家字段 ${contribution.id} 的本地化键 ${key} 必须属于 ${namespace}.。`);
    }
  }
  for (const option of contribution.options ?? []) {
    if (option.labelKey && !option.labelKey.startsWith(`${namespace}.`)) {
      throw new Error(`国家字段 ${contribution.id} 的选项键 ${option.labelKey} 越权。`);
    }
  }
  for (const bundle of contribution.localeMessages ?? []) {
    if (bundle.namespace !== namespace && !bundle.namespace.startsWith(`${namespace}.`)) {
      throw new Error(`国家字段 ${contribution.id} 的语言 namespace ${bundle.namespace} 越权。`);
    }
  }
}

function assertOwnerId(ownerId: string): void {
  if (!OWNER_ID_PATTERN.test(ownerId)) {
    throw new Error(`国家字段 owner ${ownerId || "<empty>"} 格式无效。`);
  }
}
