import { readonly, shallowRef, type DeepReadonly, type Ref } from "vue";
import {
  EVENT_POPUP_REGION_API_VERSION,
  type EventPopupModeKey,
  type EventPopupRegionContribution,
  type EventPopupRegionKey,
  type EventPopupRegionRegistration
} from "./contracts";

interface RegistryEntry {
  contribution: EventPopupRegionContribution;
  ownerId: string;
  token: symbol;
}

const REGION_KEYS = new Set<EventPopupRegionKey>([
  "image",
  "title",
  "body",
  "effect",
  "choices",
  "confirm"
]);
const MODE_KEYS = new Set<EventPopupModeKey>(["withImage", "withoutImage"]);
const OWNER_ID_PATTERN = /^[a-z][a-z0-9]*(?::[a-z][a-z0-9-]*)*$/;
const REGION_POLICIES: Record<
  EventPopupRegionKey,
  Pick<EventPopupRegionContribution, "kind" | "supportsFontSize" | "activeModes">
> = {
  image: { kind: "media", supportsFontSize: false, activeModes: ["withImage"] },
  title: {
    kind: "text",
    supportsFontSize: true,
    activeModes: ["withImage", "withoutImage"]
  },
  body: {
    kind: "text",
    supportsFontSize: true,
    activeModes: ["withImage", "withoutImage"]
  },
  effect: {
    kind: "text",
    supportsFontSize: true,
    activeModes: ["withImage", "withoutImage"]
  },
  choices: {
    kind: "choices",
    supportsFontSize: false,
    activeModes: ["withImage", "withoutImage"]
  },
  confirm: {
    kind: "control",
    supportsFontSize: false,
    activeModes: ["withImage", "withoutImage"]
  }
};

export class EventPopupRegionRegistry {
  readonly revision: DeepReadonly<Ref<number>>;

  private readonly entries = new Map<EventPopupRegionKey, RegistryEntry>();
  private readonly revisionState = shallowRef(0);

  constructor(
    initial: readonly EventPopupRegionContribution[] = [],
    initialOwner = "extension"
  ) {
    this.revision = readonly(this.revisionState);
    if (initial.length > 0) this.replaceOwner(initialOwner, initial);
  }

  register(
    contribution: EventPopupRegionContribution,
    ownerId = "extension"
  ): EventPopupRegionRegistration {
    return this.write(contribution, ownerId, false);
  }

  replace(
    contribution: EventPopupRegionContribution,
    ownerId = "extension"
  ): EventPopupRegionRegistration {
    return this.write(contribution, ownerId, true);
  }

  unregister(region: EventPopupRegionKey, ownerId = "extension"): boolean {
    const current = this.entries.get(region);
    if (!current || current.ownerId !== ownerId) return false;
    this.entries.delete(region);
    this.bumpRevision();
    return true;
  }

  validateOwner(
    ownerId: string,
    contributions: readonly EventPopupRegionContribution[]
  ): void {
    this.prepareOwner(ownerId, contributions);
  }

  replaceOwner(
    ownerId: string,
    contributions: readonly EventPopupRegionContribution[]
  ): void {
    const prepared = this.prepareOwner(ownerId, contributions);
    const ownedRegions = [...this.entries]
      .filter(([, entry]) => entry.ownerId === ownerId)
      .map(([region]) => region);
    if (ownedRegions.length === 0 && prepared.length === 0) return;
    ownedRegions.forEach((region) => this.entries.delete(region));
    for (const contribution of prepared) {
      this.entries.set(contribution.region, {
        contribution,
        ownerId,
        token: Symbol(contribution.region)
      });
    }
    this.bumpRevision();
  }

  unregisterOwner(ownerId: string): boolean {
    assertOwnerId(ownerId);
    let removed = false;
    for (const [region, entry] of this.entries) {
      if (entry.ownerId !== ownerId) continue;
      this.entries.delete(region);
      removed = true;
    }
    if (removed) this.bumpRevision();
    return removed;
  }

  has(region: EventPopupRegionKey): boolean {
    return this.entries.has(region);
  }

  get(region: EventPopupRegionKey): EventPopupRegionContribution | undefined {
    return this.entries.get(region)?.contribution;
  }

  list(): readonly EventPopupRegionContribution[] {
    return [...this.entries.values()]
      .map((entry) => entry.contribution)
      .sort((left, right) => left.order - right.order || left.label.localeCompare(right.label));
  }

  ownerOf(region: EventPopupRegionKey): string | undefined {
    return this.entries.get(region)?.ownerId;
  }

  private write(
    source: EventPopupRegionContribution,
    ownerId: string,
    replace: boolean
  ): EventPopupRegionRegistration {
    assertOwnerId(ownerId);
    const contribution = freezeContribution(source);
    this.assertContribution(contribution);
    const existing = this.entries.get(contribution.region);
    if (!replace && existing) {
      throw new Error(`事件弹窗区域 ${source.region} 已注册；热替换必须显式调用 replace。`);
    }
    if (existing && existing.ownerId !== ownerId) {
      throw new Error(
        `事件弹窗区域 ${source.region} 已由 ${existing.ownerId} 注册，${ownerId} 无权替换。`
      );
    }
    const token = Symbol(source.region);
    this.entries.set(source.region, { contribution, ownerId, token });
    this.bumpRevision();
    return {
      region: source.region,
      dispose: () => {
        const current = this.entries.get(source.region);
        if (!current || current.token !== token) return false;
        this.entries.delete(source.region);
        this.bumpRevision();
        return true;
      }
    };
  }

  private prepareOwner(
    ownerId: string,
    sources: readonly EventPopupRegionContribution[]
  ): readonly EventPopupRegionContribution[] {
    assertOwnerId(ownerId);
    const prepared = sources.map(freezeContribution);
    const regions = new Set<EventPopupRegionKey>();
    for (const contribution of prepared) {
      this.assertContribution(contribution);
      if (regions.has(contribution.region)) {
        throw new Error(`事件弹窗区域 owner ${ownerId} 重复声明 ${contribution.region}。`);
      }
      regions.add(contribution.region);
      const existing = this.entries.get(contribution.region);
      if (existing && existing.ownerId !== ownerId) {
        throw new Error(
          `事件弹窗区域 ${contribution.region} 已由 ${existing.ownerId} 注册，${ownerId} 无权接管。`
        );
      }
    }
    return prepared;
  }

  private assertContribution(contribution: EventPopupRegionContribution): void {
    if (contribution.apiVersion !== EVENT_POPUP_REGION_API_VERSION) {
      throw new Error(
        `事件弹窗区域 ${contribution.region} 使用 API v${String(contribution.apiVersion)}，当前仅支持 v${EVENT_POPUP_REGION_API_VERSION}。`
      );
    }
    if (!REGION_KEYS.has(contribution.region)) {
      throw new Error(`事件弹窗区域 ${String(contribution.region)} 不属于当前运行时协议。`);
    }
    if (!contribution.label.trim() || !contribution.description.trim() || !contribution.previewText.trim()) {
      throw new Error(`事件弹窗区域 ${contribution.region} 必须提供标签、说明和预览内容。`);
    }
    if (!Number.isFinite(contribution.order)) {
      throw new Error(`事件弹窗区域 ${contribution.region} 的排序值必须是有限数。`);
    }
    if (
      contribution.activeModes.length === 0
      || new Set(contribution.activeModes).size !== contribution.activeModes.length
      || contribution.activeModes.some((mode) => !MODE_KEYS.has(mode))
    ) {
      throw new Error(`事件弹窗区域 ${contribution.region} 的模式声明无效。`);
    }
    const policy = REGION_POLICIES[contribution.region];
    if (
      contribution.kind !== policy.kind ||
      contribution.supportsFontSize !== policy.supportsFontSize ||
      contribution.activeModes.length !== policy.activeModes.length ||
      policy.activeModes.some((mode) => !contribution.activeModes.includes(mode))
    ) {
      throw new Error(`事件弹窗区域 ${contribution.region} 的类型、模式或字号能力超出固定协议。`);
    }
    const namespace = `events.popup.region.${contribution.region}`;
    for (const key of [
      contribution.labelKey,
      contribution.descriptionKey,
      contribution.previewTextKey
    ]) {
      if (key && !key.startsWith(`${namespace}.`)) {
        throw new Error(`事件弹窗区域 ${contribution.region} 的本地化键 ${key} 越权。`);
      }
    }
    for (const bundle of contribution.localeMessages ?? []) {
      if (bundle.namespace !== namespace && !bundle.namespace.startsWith(`${namespace}.`)) {
        throw new Error(
          `事件弹窗区域 ${contribution.region} 的语言 namespace ${bundle.namespace} 必须归属于 ${namespace}。`
        );
      }
    }
  }

  private bumpRevision(): void {
    this.revisionState.value += 1;
  }
}

function freezeContribution(
  source: EventPopupRegionContribution
): EventPopupRegionContribution {
  return Object.freeze({
    ...source,
    activeModes: Object.freeze([...source.activeModes]),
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
    throw new Error(`事件弹窗区域 owner ${ownerId || "<empty>"} 格式无效。`);
  }
}
