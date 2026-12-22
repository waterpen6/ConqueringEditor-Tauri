import { readonly, shallowRef, type DeepReadonly, type Ref } from "vue";
import {
  MAP_TOOL_API_VERSION,
  type MapToolContribution,
  type MapToolId,
  type MapToolRegistration
} from "./contracts";

interface RegistryEntry {
  contribution: MapToolContribution;
  ownerId: string;
  token: symbol;
}

const MAP_TOOL_ID_PATTERN = /^[a-z][a-z0-9]*(?:-[a-z0-9]+)*$/;
const OWNER_ID_PATTERN = /^[a-z][a-z0-9]*(?::[a-z][a-z0-9-]*)*$/;

export class MapToolRegistry {
  readonly revision: DeepReadonly<Ref<number>>;

  private readonly entries = new Map<MapToolId, RegistryEntry>();
  private readonly revisionState = shallowRef(0);

  constructor(initialTools: readonly MapToolContribution[] = []) {
    this.revision = readonly(this.revisionState);
    if (initialTools.length > 0) this.replaceOwner("extension", initialTools);
  }

  register(contribution: MapToolContribution, ownerId = "extension"): MapToolRegistration {
    return this.write(contribution, ownerId, false);
  }

  replace(contribution: MapToolContribution, ownerId = "extension"): MapToolRegistration {
    return this.write(contribution, ownerId, true);
  }

  unregister(id: MapToolId, ownerId = "extension"): boolean {
    const current = this.entries.get(id);
    if (!current || current.ownerId !== ownerId) return false;
    this.entries.delete(id);
    this.bumpRevision();
    return true;
  }

  validateOwner(ownerId: string, contributions: readonly MapToolContribution[]): void {
    this.prepareOwner(ownerId, contributions);
  }

  replaceOwner(ownerId: string, contributions: readonly MapToolContribution[]): void {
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

  has(id: MapToolId): boolean {
    return this.entries.has(id);
  }

  get(id: MapToolId): MapToolContribution | undefined {
    return this.entries.get(id)?.contribution;
  }

  list(): readonly MapToolContribution[] {
    return [...this.entries.values()]
      .map((entry) => entry.contribution)
      .sort((left, right) => left.order - right.order || left.label.localeCompare(right.label));
  }

  ownerOf(id: MapToolId): string | undefined {
    return this.entries.get(id)?.ownerId;
  }

  private write(
    source: MapToolContribution,
    ownerId: string,
    replace: boolean
  ): MapToolRegistration {
    assertOwnerId(ownerId);
    assertContribution(source);
    const existing = this.entries.get(source.id);
    if (!replace && existing) {
      throw new Error(`地图工具 ${source.id} 已注册；热替换必须显式调用 replace。`);
    }
    if (existing && existing.ownerId !== ownerId) {
      throw new Error(`地图工具 ${source.id} 已由 ${existing.ownerId} 注册，${ownerId} 无权替换。`);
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
    sources: readonly MapToolContribution[]
  ): readonly MapToolContribution[] {
    assertOwnerId(ownerId);
    const prepared = sources.map(freezeContribution);
    const ids = new Set<MapToolId>();
    for (const contribution of prepared) {
      assertContribution(contribution);
      if (ids.has(contribution.id)) {
        throw new Error(`地图工具 owner ${ownerId} 重复声明 ${contribution.id}。`);
      }
      ids.add(contribution.id);
      const existing = this.entries.get(contribution.id);
      if (existing && existing.ownerId !== ownerId) {
        throw new Error(
          `地图工具 ${contribution.id} 已由 ${existing.ownerId} 注册，${ownerId} 无权接管。`
        );
      }
    }
    return prepared;
  }

  private bumpRevision(): void {
    this.revisionState.value += 1;
  }
}

function freezeContribution(source: MapToolContribution): MapToolContribution {
  return Object.freeze({
    ...source,
    surfaceKinds: source.surfaceKinds
      ? Object.freeze([...source.surfaceKinds])
      : undefined,
    scenarioModes: source.scenarioModes
      ? Object.freeze([...source.scenarioModes])
      : undefined,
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

function assertContribution(contribution: MapToolContribution): void {
  if (contribution.apiVersion !== MAP_TOOL_API_VERSION) {
    throw new Error(
      `地图工具 ${contribution.id || "<unknown>"} 使用 API v${String(contribution.apiVersion)}，当前仅支持 v${MAP_TOOL_API_VERSION}。`
    );
  }
  if (!MAP_TOOL_ID_PATTERN.test(contribution.id)) {
    throw new Error(`地图工具 ID ${contribution.id || "<empty>"} 不符合 kebab-case 命名约束。`);
  }
  if (!contribution.label.trim() || !contribution.description.trim()) {
    throw new Error(`地图工具 ${contribution.id} 必须提供非空标签和说明。`);
  }
  if (!Number.isFinite(contribution.order)) {
    throw new Error(`地图工具 ${contribution.id} 的排序值必须是有限数。`);
  }
  if (
    contribution.surfaceKinds
    && (
      contribution.surfaceKinds.length === 0
      || new Set(contribution.surfaceKinds).size !== contribution.surfaceKinds.length
      || contribution.surfaceKinds.some((kind) => kind !== "map" && kind !== "scenario")
    )
  ) {
    throw new Error(`地图工具 ${contribution.id} 的 surfaceKinds 无效。`);
  }
  if (
    contribution.scenarioModes
    && (
      contribution.scenarioModes.length === 0
      || new Set(contribution.scenarioModes).size !== contribution.scenarioModes.length
      || contribution.scenarioModes.some((mode) => mode !== "conquest" && mode !== "battle")
      || !contribution.surfaceKinds?.includes("scenario")
    )
  ) {
    throw new Error(`地图工具 ${contribution.id} 的 scenarioModes 无效。`);
  }
  if (typeof contribution.createController !== "function") {
    throw new Error(`地图工具 ${contribution.id} 未提供控制器工厂。`);
  }
  if (contribution.capability !== undefined && !contribution.capability.trim()) {
    throw new Error(`地图工具 ${contribution.id} 的能力标识不能为空。`);
  }
  const namespace = `map.tool.${contribution.id}`;
  for (const key of [contribution.labelKey, contribution.descriptionKey]) {
    if (key && !key.startsWith(`${namespace}.`)) {
      throw new Error(`地图工具 ${contribution.id} 的本地化键 ${key} 必须属于 ${namespace}.。`);
    }
  }
  for (const bundle of contribution.localeMessages ?? []) {
    if (bundle.namespace !== namespace && !bundle.namespace.startsWith(`${namespace}.`)) {
      throw new Error(
        `地图工具 ${contribution.id} 的语言 namespace ${bundle.namespace} 必须归属于 ${namespace}。`
      );
    }
  }
}

function assertOwnerId(ownerId: string): void {
  if (!OWNER_ID_PATTERN.test(ownerId)) {
    throw new Error(`地图工具 owner ${ownerId || "<empty>"} 格式无效。`);
  }
}
