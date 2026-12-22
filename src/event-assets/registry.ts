import { readonly, shallowRef, type DeepReadonly, type Ref } from "vue";
import {
  EVENT_ASSET_SLOT_API_VERSION,
  type EventAssetRole,
  type EventAssetSlotContribution,
  type EventAssetSlotRegistration
} from "./contracts";

interface RegistryEntry {
  contribution: EventAssetSlotContribution;
  ownerId: string;
  token: symbol;
}

const EXTENSION_PATTERN = /^[a-z0-9]+$/;
const OWNER_ID_PATTERN = /^[a-z][a-z0-9]*(?::[a-z][a-z0-9-]*)*$/;
const ROLE_POLICIES: Record<
  EventAssetRole,
  {
    targetDirectory: EventAssetSlotContribution["targetDirectory"];
    acceptedKind: EventAssetSlotContribution["acceptedKinds"][number];
  }
> = {
  "notice-image": { targetDirectory: "event_images", acceptedKind: "event-image" },
  background: { targetDirectory: "event_media", acceptedKind: "media-image" },
  "popup-background": { targetDirectory: "event_media", acceptedKind: "media-image" },
  audio: { targetDirectory: "event_media", acceptedKind: "media-audio" },
  "popup-image": { targetDirectory: "event_popup", acceptedKind: "popup-image" }
};

export class EventAssetSlotRegistry {
  readonly revision: DeepReadonly<Ref<number>>;

  private readonly entries = new Map<EventAssetRole, RegistryEntry>();
  private readonly revisionState = shallowRef(0);

  constructor(
    initial: readonly EventAssetSlotContribution[] = [],
    initialOwner = "extension"
  ) {
    this.revision = readonly(this.revisionState);
    if (initial.length > 0) this.replaceOwner(initialOwner, initial);
  }

  register(
    contribution: EventAssetSlotContribution,
    ownerId = "extension"
  ): EventAssetSlotRegistration {
    return this.write(contribution, ownerId, false);
  }

  replace(
    contribution: EventAssetSlotContribution,
    ownerId = "extension"
  ): EventAssetSlotRegistration {
    return this.write(contribution, ownerId, true);
  }

  unregister(role: EventAssetRole, ownerId = "extension"): boolean {
    const current = this.entries.get(role);
    if (!current || current.ownerId !== ownerId) return false;
    this.entries.delete(role);
    this.bumpRevision();
    return true;
  }

  validateOwner(ownerId: string, contributions: readonly EventAssetSlotContribution[]): void {
    this.prepareOwner(ownerId, contributions);
  }

  replaceOwner(ownerId: string, contributions: readonly EventAssetSlotContribution[]): void {
    const prepared = this.prepareOwner(ownerId, contributions);
    const ownedRoles = [...this.entries]
      .filter(([, entry]) => entry.ownerId === ownerId)
      .map(([role]) => role);
    if (ownedRoles.length === 0 && prepared.length === 0) return;
    ownedRoles.forEach((role) => this.entries.delete(role));
    for (const contribution of prepared) {
      this.entries.set(contribution.role, {
        contribution,
        ownerId,
        token: Symbol(contribution.role)
      });
    }
    this.bumpRevision();
  }

  unregisterOwner(ownerId: string): boolean {
    assertOwnerId(ownerId);
    let removed = false;
    for (const [role, entry] of this.entries) {
      if (entry.ownerId !== ownerId) continue;
      this.entries.delete(role);
      removed = true;
    }
    if (removed) this.bumpRevision();
    return removed;
  }

  has(role: EventAssetRole): boolean {
    return this.entries.has(role);
  }

  get(role: EventAssetRole): EventAssetSlotContribution | undefined {
    return this.entries.get(role)?.contribution;
  }

  list(): readonly EventAssetSlotContribution[] {
    return [...this.entries.values()]
      .map((entry) => entry.contribution)
      .sort((left, right) => left.order - right.order || left.label.localeCompare(right.label));
  }

  ownerOf(role: EventAssetRole): string | undefined {
    return this.entries.get(role)?.ownerId;
  }

  private write(
    source: EventAssetSlotContribution,
    ownerId: string,
    replace: boolean
  ): EventAssetSlotRegistration {
    assertOwnerId(ownerId);
    const contribution = freezeContribution(source);
    this.assertContribution(contribution);
    const existing = this.entries.get(contribution.role);
    if (!replace && existing) {
      throw new Error(`事件资产槽位 ${source.role} 已注册；热替换必须显式调用 replace。`);
    }
    if (existing && existing.ownerId !== ownerId) {
      throw new Error(
        `事件资产槽位 ${source.role} 已由 ${existing.ownerId} 注册，${ownerId} 无权替换。`
      );
    }
    const token = Symbol(source.role);
    this.entries.set(source.role, { contribution, ownerId, token });
    this.bumpRevision();
    return {
      role: source.role,
      dispose: () => {
        const current = this.entries.get(source.role);
        if (!current || current.token !== token) return false;
        this.entries.delete(source.role);
        this.bumpRevision();
        return true;
      }
    };
  }

  private prepareOwner(
    ownerId: string,
    sources: readonly EventAssetSlotContribution[]
  ): readonly EventAssetSlotContribution[] {
    assertOwnerId(ownerId);
    const prepared = sources.map(freezeContribution);
    const roles = new Set<EventAssetRole>();
    for (const contribution of prepared) {
      this.assertContribution(contribution);
      if (roles.has(contribution.role)) {
        throw new Error(`事件资产槽位 owner ${ownerId} 重复声明 ${contribution.role}。`);
      }
      roles.add(contribution.role);
      const existing = this.entries.get(contribution.role);
      if (existing && existing.ownerId !== ownerId) {
        throw new Error(
          `事件资产槽位 ${contribution.role} 已由 ${existing.ownerId} 注册，${ownerId} 无权接管。`
        );
      }
    }
    return prepared;
  }

  private assertContribution(contribution: EventAssetSlotContribution): void {
    if (contribution.apiVersion !== EVENT_ASSET_SLOT_API_VERSION) {
      throw new Error(
        `事件资产槽位 ${contribution.role} 使用 API v${String(contribution.apiVersion)}，当前仅支持 v${EVENT_ASSET_SLOT_API_VERSION}。`
      );
    }
    if (!contribution.label.trim() || !contribution.description.trim()) {
      throw new Error(`事件资产槽位 ${contribution.role} 必须提供非空标签和说明。`);
    }
    const policy = ROLE_POLICIES[contribution.role];
    if (!policy) {
      throw new Error(`事件资产槽位 ${String(contribution.role)} 不属于当前运行时协议。`);
    }
    if (
      contribution.targetDirectory !== policy.targetDirectory ||
      contribution.acceptedKinds.length !== 1 ||
      contribution.acceptedKinds[0] !== policy.acceptedKind
    ) {
      throw new Error(`事件资产槽位 ${contribution.role} 的目录或资源类型超出固定协议。`);
    }
    if (!Number.isFinite(contribution.order)) {
      throw new Error(`事件资产槽位 ${contribution.role} 的排序值必须是有限数。`);
    }
    if (contribution.extensions.length === 0) {
      throw new Error(`事件资产槽位 ${contribution.role} 必须声明允许的类型和扩展名。`);
    }
    const extensions = new Set<string>();
    for (const value of contribution.extensions) {
      const extension = value.toLowerCase();
      if (!EXTENSION_PATTERN.test(extension) || extensions.has(extension)) {
        throw new Error(`事件资产槽位 ${contribution.role} 包含无效或重复扩展名。`);
      }
      extensions.add(extension);
    }
    const namespace = `events.asset.${contribution.role}`;
    for (const key of [contribution.labelKey, contribution.descriptionKey]) {
      if (key && !key.startsWith(`${namespace}.`)) {
        throw new Error(`事件资产槽位 ${contribution.role} 的本地化键 ${key} 越权。`);
      }
    }
    for (const bundle of contribution.localeMessages ?? []) {
      if (bundle.namespace !== namespace && !bundle.namespace.startsWith(`${namespace}.`)) {
        throw new Error(
          `事件资产槽位 ${contribution.role} 的语言 namespace ${bundle.namespace} 必须归属于 ${namespace}。`
        );
      }
    }
  }

  private bumpRevision(): void {
    this.revisionState.value += 1;
  }
}

function freezeContribution(
  source: EventAssetSlotContribution
): EventAssetSlotContribution {
  return Object.freeze({
    ...source,
    acceptedKinds: Object.freeze([...source.acceptedKinds]),
    extensions: Object.freeze(source.extensions.map((extension) => extension.toLowerCase())),
    localeMessages: source.localeMessages
      ? Object.freeze(
          source.localeMessages.map((bundle) =>
            Object.freeze({ ...bundle, messages: Object.freeze({ ...bundle.messages }) })
          )
        )
      : undefined
  });
}

function assertOwnerId(ownerId: string): void {
  if (!OWNER_ID_PATTERN.test(ownerId)) {
    throw new Error(`事件资产槽位 owner ${ownerId || "<empty>"} 格式无效。`);
  }
}
