import { readonly, shallowRef, type DeepReadonly, type Ref } from "vue";
import {
  GLOBAL_SEARCH_PROVIDER_API_VERSION,
  type GlobalSearchProviderContribution,
  type GlobalSearchProviderRegistration
} from "./contracts";

interface RegistryEntry {
  contribution: GlobalSearchProviderContribution;
  ownerId: string;
  token: symbol;
}

const CONTRIBUTION_ID_PATTERN = /^[a-z][a-z0-9-]*(?:\.[a-z][a-z0-9-]*)+$/;
const OWNER_ID_PATTERN = /^[a-z][a-z0-9]*(?::[a-z][a-z0-9-]*)*$/;
const MESSAGE_KEY_PATTERN = CONTRIBUTION_ID_PATTERN;
const MAX_QUERY_LENGTH = 128;

export class GlobalSearchProviderRegistry {
  readonly revision: DeepReadonly<Ref<number>>;

  private readonly entries = new Map<string, RegistryEntry>();
  private readonly revisionState = shallowRef(0);

  constructor(
    initial: readonly GlobalSearchProviderContribution[] = [],
    initialOwner = "core"
  ) {
    this.revision = readonly(this.revisionState);
    if (initial.length > 0) this.replaceOwner(initialOwner, initial);
  }

  register(
    contribution: GlobalSearchProviderContribution,
    ownerId = "extension"
  ): GlobalSearchProviderRegistration {
    return this.write(contribution, ownerId, false);
  }

  replace(
    contribution: GlobalSearchProviderContribution,
    ownerId = "extension"
  ): GlobalSearchProviderRegistration {
    return this.write(contribution, ownerId, true);
  }

  unregister(id: string, ownerId = "extension"): boolean {
    const current = this.entries.get(id);
    if (!current || current.ownerId !== ownerId) return false;
    this.entries.delete(id);
    this.bumpRevision();
    return true;
  }

  validateOwner(
    ownerId: string,
    contributions: readonly GlobalSearchProviderContribution[]
  ): void {
    this.prepareOwner(ownerId, contributions);
  }

  replaceOwner(
    ownerId: string,
    contributions: readonly GlobalSearchProviderContribution[]
  ): void {
    const prepared = this.prepareOwner(ownerId, contributions);
    const ownedIds = [...this.entries]
      .filter(([, entry]) => entry.ownerId === ownerId)
      .map(([id]) => id);
    if (ownedIds.length === 0 && prepared.length === 0) return;
    ownedIds.forEach((id) => this.entries.delete(id));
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

  get(id: string): GlobalSearchProviderContribution | undefined {
    return this.entries.get(id)?.contribution;
  }

  ownerOf(id: string): string | undefined {
    return this.entries.get(id)?.ownerId;
  }

  generationOf(id: string): symbol | undefined {
    return this.entries.get(id)?.token;
  }

  list(): readonly GlobalSearchProviderContribution[] {
    return [...this.entries.values()]
      .map((entry) => entry.contribution)
      .sort((left, right) => left.order - right.order || left.id.localeCompare(right.id));
  }

  private write(
    source: GlobalSearchProviderContribution,
    ownerId: string,
    replace: boolean
  ): GlobalSearchProviderRegistration {
    assertOwnerId(ownerId);
    const contribution = freezeContribution(source);
    assertContribution(contribution);
    const existing = this.entries.get(contribution.id);
    if (existing && existing.ownerId !== ownerId) {
      throw new Error(
        `全局搜索 Provider ${contribution.id} 已由 ${existing.ownerId} 注册，${ownerId} 无权接管。`
      );
    }
    if (existing && !replace) {
      throw new Error(
        `全局搜索 Provider ${contribution.id} 已注册；热替换必须显式调用 replace。`
      );
    }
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
    sources: readonly GlobalSearchProviderContribution[]
  ): readonly GlobalSearchProviderContribution[] {
    assertOwnerId(ownerId);
    const prepared = sources.map(freezeContribution);
    const ids = new Set<string>();
    for (const contribution of prepared) {
      assertContribution(contribution);
      if (ids.has(contribution.id)) {
        throw new Error(`全局搜索 Provider owner ${ownerId} 重复声明 ${contribution.id}。`);
      }
      const existing = this.entries.get(contribution.id);
      if (existing && existing.ownerId !== ownerId) {
        throw new Error(
          `全局搜索 Provider ${contribution.id} 已由 ${existing.ownerId} 注册，${ownerId} 无权接管。`
        );
      }
      ids.add(contribution.id);
    }
    return prepared;
  }

  private bumpRevision(): void {
    this.revisionState.value += 1;
  }
}

function freezeContribution(
  source: GlobalSearchProviderContribution
): GlobalSearchProviderContribution {
  return Object.freeze({
    ...source,
    id: source.id.trim(),
    label: source.label.trim(),
    localeMessages: source.localeMessages
      ? Object.freeze(
          source.localeMessages.map((bundle) =>
            Object.freeze({ ...bundle, messages: Object.freeze({ ...bundle.messages }) })
          )
        )
      : undefined
  });
}

function assertContribution(contribution: GlobalSearchProviderContribution): void {
  if (contribution.apiVersion !== GLOBAL_SEARCH_PROVIDER_API_VERSION) {
    throw new Error(
      `全局搜索 Provider ${contribution.id || "<unknown>"} 使用 API v${String(contribution.apiVersion)}，当前仅支持 v${GLOBAL_SEARCH_PROVIDER_API_VERSION}。`
    );
  }
  if (!CONTRIBUTION_ID_PATTERN.test(contribution.id)) {
    throw new Error(
      `全局搜索 Provider ID ${contribution.id || "<empty>"} 必须使用点分 kebab-case。`
    );
  }
  if (!contribution.label) {
    throw new Error(`全局搜索 Provider ${contribution.id} 必须提供非空标签。`);
  }
  if (!Number.isFinite(contribution.order)) {
    throw new Error(`全局搜索 Provider ${contribution.id} 的排序值必须是有限数。`);
  }
  const minimumQueryLength = contribution.minimumQueryLength ?? 2;
  if (
    !Number.isInteger(minimumQueryLength) ||
    minimumQueryLength < 1 ||
    minimumQueryLength > MAX_QUERY_LENGTH
  ) {
    throw new Error(`全局搜索 Provider ${contribution.id} 的最小查询长度无效。`);
  }
  if (typeof contribution.search !== "function") {
    throw new Error(`全局搜索 Provider ${contribution.id} 缺少 search 实现。`);
  }
  assertMessageKey(contribution.id, "labelKey", contribution.labelKey);
  for (const bundle of contribution.localeMessages ?? []) {
    if (
      bundle.namespace !== contribution.id &&
      !bundle.namespace.startsWith(`${contribution.id}.`)
    ) {
      throw new Error(
        `全局搜索 Provider ${contribution.id} 的语言 namespace ${bundle.namespace} 越权。`
      );
    }
  }
}

function assertMessageKey(id: string, field: string, key: string | undefined): void {
  if (key === undefined) return;
  if (!MESSAGE_KEY_PATTERN.test(key) || !key.startsWith(`${id}.`)) {
    throw new Error(`全局搜索 Provider ${id} 的 ${field} 必须属于自身 namespace。`);
  }
}

function assertOwnerId(ownerId: string): void {
  if (!OWNER_ID_PATTERN.test(ownerId)) {
    throw new Error(`全局搜索 Provider owner ${ownerId || "<empty>"} 无效。`);
  }
}
