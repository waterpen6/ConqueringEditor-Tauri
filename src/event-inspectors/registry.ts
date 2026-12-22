import { readonly, shallowRef, type DeepReadonly, type Ref } from "vue";
import {
  EVENT_INSPECTOR_SECTION_API_VERSION,
  type EventInspectorSectionContribution,
  type EventInspectorSectionId,
  type EventInspectorSectionRegistration
} from "./contracts";

interface RegistryEntry {
  contribution: EventInspectorSectionContribution;
  ownerId: string;
  token: symbol;
}

const SECTION_ID_PATTERN = /^[a-z][a-z0-9]*(?:-[a-z0-9]+)*$/;
const OWNER_ID_PATTERN = /^[a-z][a-z0-9]*(?::[a-z][a-z0-9-]*)*$/;
const CAPABILITY_PATTERN = /^[a-z][a-z0-9]*(?:[.-][a-z0-9]+)*$/;

export class EventInspectorSectionRegistry {
  readonly revision: DeepReadonly<Ref<number>>;

  private readonly entries = new Map<EventInspectorSectionId, RegistryEntry>();
  private readonly revisionState = shallowRef(0);

  constructor(
    initial: readonly EventInspectorSectionContribution[] = [],
    initialOwner = "extension"
  ) {
    this.revision = readonly(this.revisionState);
    if (initial.length > 0) this.replaceOwner(initialOwner, initial);
  }

  register(
    contribution: EventInspectorSectionContribution,
    ownerId = "extension"
  ): EventInspectorSectionRegistration {
    return this.write(contribution, ownerId, false);
  }

  replace(
    contribution: EventInspectorSectionContribution,
    ownerId = "extension"
  ): EventInspectorSectionRegistration {
    return this.write(contribution, ownerId, true);
  }

  unregister(id: EventInspectorSectionId, ownerId = "extension"): boolean {
    const current = this.entries.get(id);
    if (!current || current.ownerId !== ownerId) return false;
    this.entries.delete(id);
    this.bumpRevision();
    return true;
  }

  validateOwner(
    ownerId: string,
    contributions: readonly EventInspectorSectionContribution[]
  ): void {
    this.prepareOwner(ownerId, contributions);
  }

  replaceOwner(
    ownerId: string,
    contributions: readonly EventInspectorSectionContribution[]
  ): void {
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
    const ownedIds = [...this.entries]
      .filter(([, entry]) => entry.ownerId === ownerId)
      .map(([id]) => id);
    if (ownedIds.length === 0) return false;
    ownedIds.forEach((id) => this.entries.delete(id));
    this.bumpRevision();
    return true;
  }

  has(id: EventInspectorSectionId): boolean {
    return this.entries.has(id);
  }

  get(id: EventInspectorSectionId): EventInspectorSectionContribution | undefined {
    return this.entries.get(id)?.contribution;
  }

  list(): readonly EventInspectorSectionContribution[] {
    return [...this.entries.values()]
      .map((entry) => entry.contribution)
      .sort((left, right) => left.order - right.order || left.label.localeCompare(right.label));
  }

  ownerOf(id: EventInspectorSectionId): string | undefined {
    return this.entries.get(id)?.ownerId;
  }

  private write(
    source: EventInspectorSectionContribution,
    ownerId: string,
    replace: boolean
  ): EventInspectorSectionRegistration {
    assertOwnerId(ownerId);
    const contribution = freezeContribution(source);
    assertContribution(contribution);
    const existing = this.entries.get(contribution.id);
    if (!replace && existing) {
      throw new Error(`事件详情贡献 ${contribution.id} 已注册；热替换必须显式调用 replace。`);
    }
    if (existing && existing.ownerId !== ownerId) {
      throw new Error(
        `事件详情贡献 ${contribution.id} 已由 ${existing.ownerId} 注册，${ownerId} 无权替换。`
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
    sources: readonly EventInspectorSectionContribution[]
  ): readonly EventInspectorSectionContribution[] {
    assertOwnerId(ownerId);
    const prepared = sources.map(freezeContribution);
    const ids = new Set<string>();
    for (const contribution of prepared) {
      assertContribution(contribution);
      if (ids.has(contribution.id)) {
        throw new Error(`事件详情 owner ${ownerId} 重复声明 ${contribution.id}。`);
      }
      ids.add(contribution.id);
      const existing = this.entries.get(contribution.id);
      if (existing && existing.ownerId !== ownerId) {
        throw new Error(
          `事件详情贡献 ${contribution.id} 已由 ${existing.ownerId} 注册，${ownerId} 无权接管。`
        );
      }
    }
    return prepared;
  }

  private bumpRevision(): void {
    this.revisionState.value += 1;
  }
}

function freezeContribution(
  source: EventInspectorSectionContribution
): EventInspectorSectionContribution {
  return Object.freeze({
    ...source,
    localeMessages: source.localeMessages
      ? Object.freeze(
          source.localeMessages.map((bundle) =>
            Object.freeze({ ...bundle, messages: Object.freeze({ ...bundle.messages }) })
          )
        )
      : undefined
  });
}

function assertContribution(contribution: EventInspectorSectionContribution): void {
  if (contribution.apiVersion !== EVENT_INSPECTOR_SECTION_API_VERSION) {
    throw new Error(`事件详情贡献 ${contribution.id || "<unknown>"} 的 API 版本不受支持。`);
  }
  if (!SECTION_ID_PATTERN.test(contribution.id)) {
    throw new Error(`事件详情贡献 ID ${contribution.id || "<empty>"} 不符合 kebab-case 约束。`);
  }
  if (!contribution.label.trim() || !contribution.description.trim()) {
    throw new Error(`事件详情贡献 ${contribution.id} 必须提供标签和说明。`);
  }
  if (!Number.isFinite(contribution.order) || typeof contribution.component !== "function") {
    throw new Error(`事件详情贡献 ${contribution.id} 的排序或组件加载器无效。`);
  }
  if (contribution.capability && !CAPABILITY_PATTERN.test(contribution.capability)) {
    throw new Error(`事件详情贡献 ${contribution.id} 的能力标识无效。`);
  }
  const namespace = `events.inspector.${contribution.id}`;
  for (const key of [contribution.labelKey, contribution.descriptionKey]) {
    if (key && !key.startsWith(`${namespace}.`)) {
      throw new Error(`事件详情贡献 ${contribution.id} 的本地化键不属于 ${namespace}。`);
    }
  }
  for (const bundle of contribution.localeMessages ?? []) {
    if (bundle.namespace !== namespace && !bundle.namespace.startsWith(`${namespace}.`)) {
      throw new Error(`事件详情贡献 ${contribution.id} 的语言包越过 namespace。`);
    }
  }
}

function assertOwnerId(ownerId: string): void {
  if (!OWNER_ID_PATTERN.test(ownerId)) {
    throw new Error(`事件详情 owner ${ownerId || "<empty>"} 格式无效。`);
  }
}
