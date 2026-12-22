import { readonly, shallowRef, type DeepReadonly, type Ref } from "vue";
import {
  MAP_CONTEXT_ACTION_API_VERSION,
  type MapContextActionContribution,
  type MapContextActionId,
  type MapContextActionRegistration
} from "./contracts";

interface RegistryEntry {
  readonly contribution: MapContextActionContribution;
  readonly ownerId: string;
  readonly token: symbol;
}

const ACTION_ID_PATTERN = /^[a-z][a-z0-9]*(?:-[a-z0-9]+)*$/;
const GROUP_ID_PATTERN = /^[a-z][a-z0-9]*(?:-[a-z0-9]+)*$/;
const OWNER_ID_PATTERN = /^[a-z][a-z0-9]*(?::[a-z][a-z0-9-]*)*$/;

export class MapContextActionRegistry {
  readonly revision: DeepReadonly<Ref<number>>;

  private readonly entries = new Map<MapContextActionId, RegistryEntry>();
  private readonly revisionState = shallowRef(0);

  constructor(initial: readonly MapContextActionContribution[] = []) {
    this.revision = readonly(this.revisionState);
    if (initial.length > 0) this.replaceOwner("extension", initial);
  }

  register(
    contribution: MapContextActionContribution,
    ownerId = "extension"
  ): MapContextActionRegistration {
    return this.write(contribution, ownerId, false);
  }

  replace(
    contribution: MapContextActionContribution,
    ownerId = "extension"
  ): MapContextActionRegistration {
    return this.write(contribution, ownerId, true);
  }

  unregister(id: MapContextActionId, ownerId = "extension"): boolean {
    const current = this.entries.get(id);
    if (!current || current.ownerId !== ownerId) return false;
    this.entries.delete(id);
    this.bumpRevision();
    return true;
  }

  validateOwner(ownerId: string, contributions: readonly MapContextActionContribution[]): void {
    this.prepareOwner(ownerId, contributions);
  }

  replaceOwner(ownerId: string, contributions: readonly MapContextActionContribution[]): void {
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

  get(id: MapContextActionId): MapContextActionContribution | undefined {
    return this.entries.get(id)?.contribution;
  }

  ownerOf(id: MapContextActionId): string | undefined {
    return this.entries.get(id)?.ownerId;
  }

  generationOf(id: MapContextActionId): symbol | undefined {
    return this.entries.get(id)?.token;
  }

  list(): readonly MapContextActionContribution[] {
    return [...this.entries.values()]
      .map((entry) => entry.contribution)
      .sort(
        (left, right) =>
          left.order - right.order || left.label.localeCompare(right.label)
      );
  }

  private write(
    source: MapContextActionContribution,
    ownerId: string,
    replace: boolean
  ): MapContextActionRegistration {
    assertOwnerId(ownerId);
    assertContribution(source);
    const existing = this.entries.get(source.id);
    if (!replace && existing) {
      throw new Error(`地图上下文动作 ${source.id} 已注册；热替换必须显式调用 replace。`);
    }
    if (existing && existing.ownerId !== ownerId) {
      throw new Error(
        `地图上下文动作 ${source.id} 已由 ${existing.ownerId} 注册，${ownerId} 无权替换。`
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
    sources: readonly MapContextActionContribution[]
  ): readonly MapContextActionContribution[] {
    assertOwnerId(ownerId);
    const prepared = sources.map(freezeContribution);
    const ids = new Set<MapContextActionId>();
    for (const contribution of prepared) {
      assertContribution(contribution);
      if (ids.has(contribution.id)) {
        throw new Error(`地图上下文动作 owner ${ownerId} 重复声明 ${contribution.id}。`);
      }
      ids.add(contribution.id);
      const existing = this.entries.get(contribution.id);
      if (existing && existing.ownerId !== ownerId) {
        throw new Error(
          `地图上下文动作 ${contribution.id} 已由 ${existing.ownerId} 注册，${ownerId} 无权接管。`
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
  source: MapContextActionContribution
): MapContextActionContribution {
  return Object.freeze({
    ...source,
    localeMessages: source.localeMessages
      ? Object.freeze(
          source.localeMessages.map((bundle) =>
            Object.freeze({
              ...bundle,
              messages: Object.freeze({ ...bundle.messages })
            })
          )
        )
      : undefined
  });
}

function assertContribution(contribution: MapContextActionContribution): void {
  if (contribution.apiVersion !== MAP_CONTEXT_ACTION_API_VERSION) {
    throw new Error(
      `地图上下文动作 ${contribution.id || "<unknown>"} 使用 API v${String(contribution.apiVersion)}，当前仅支持 v${MAP_CONTEXT_ACTION_API_VERSION}。`
    );
  }
  if (!ACTION_ID_PATTERN.test(contribution.id)) {
    throw new Error(
      `地图上下文动作 ID ${contribution.id || "<empty>"} 不符合 kebab-case 命名约束。`
    );
  }
  if (!GROUP_ID_PATTERN.test(contribution.group)) {
    throw new Error(
      `地图上下文动作 ${contribution.id} 的分组 ${contribution.group || "<empty>"} 格式无效。`
    );
  }
  if (!contribution.label.trim() || !contribution.description.trim()) {
    throw new Error(`地图上下文动作 ${contribution.id} 必须提供非空标签和说明。`);
  }
  if (!Number.isFinite(contribution.order)) {
    throw new Error(`地图上下文动作 ${contribution.id} 的排序值必须是有限数。`);
  }
  if (
    contribution.focusTarget !== undefined
    && contribution.focusTarget !== "canvas"
    && contribution.focusTarget !== "area-details"
  ) {
    throw new Error(`地图上下文动作 ${contribution.id} 包含无效焦点目标。`);
  }
  if (typeof contribution.execute !== "function") {
    throw new Error(`地图上下文动作 ${contribution.id} 未提供执行处理器。`);
  }
  for (const callback of [
    contribution.visible,
    contribution.disabled,
    contribution.disabledReason,
    contribution.choices
  ]) {
    if (callback !== undefined && typeof callback !== "function") {
      throw new Error(`地图上下文动作 ${contribution.id} 包含无效状态处理器。`);
    }
  }
  const namespace = `map.context.${contribution.id}`;
  for (const key of [contribution.labelKey, contribution.descriptionKey]) {
    if (key && !key.startsWith(`${namespace}.`)) {
      throw new Error(
        `地图上下文动作 ${contribution.id} 的本地化键 ${key} 必须属于 ${namespace}.。`
      );
    }
  }
  for (const bundle of contribution.localeMessages ?? []) {
    if (bundle.namespace !== namespace && !bundle.namespace.startsWith(`${namespace}.`)) {
      throw new Error(
        `地图上下文动作 ${contribution.id} 的语言 namespace ${bundle.namespace} 必须归属于 ${namespace}。`
      );
    }
  }
}

function assertOwnerId(ownerId: string): void {
  if (!OWNER_ID_PATTERN.test(ownerId)) {
    throw new Error(`地图上下文动作 owner ${ownerId || "<empty>"} 格式无效。`);
  }
}
