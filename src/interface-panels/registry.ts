import { readonly, shallowRef, type DeepReadonly, type Ref } from "vue";
import {
  INTERFACE_PANEL_API_VERSION,
  type InterfacePanelContribution,
  type InterfacePanelId,
  type InterfacePanelRegistration,
  type InterfacePanelRegistryView
} from "./contracts";

interface RegistryEntry {
  contribution: InterfacePanelContribution;
  ownerId: string;
  token: symbol;
}

const PANEL_ID_PATTERN = /^[a-z][a-z0-9-]*(?:\.[a-z][a-z0-9-]*)+$/;
const MESSAGE_KEY_PATTERN = PANEL_ID_PATTERN;
const RESOURCE_ID_PATTERN = /^[a-z][a-z0-9]*(?:-[a-z0-9]+)*$/;
const OWNER_ID_PATTERN = /^[a-z][a-z0-9]*(?::[a-z][a-z0-9-]*)*$/;

export class InterfacePanelRegistry implements InterfacePanelRegistryView {
  readonly revision: DeepReadonly<Ref<number>>;

  private readonly entries = new Map<InterfacePanelId, RegistryEntry>();
  private readonly revisionState = shallowRef(0);

  constructor(initialContributions: readonly InterfacePanelContribution[] = []) {
    this.revision = readonly(this.revisionState);
    if (initialContributions.length > 0) {
      this.replaceOwner("extension", initialContributions);
    }
  }

  register(
    contribution: InterfacePanelContribution,
    ownerId = "extension"
  ): InterfacePanelRegistration {
    return this.write(contribution, ownerId, false);
  }

  replace(
    contribution: InterfacePanelContribution,
    ownerId = "extension"
  ): InterfacePanelRegistration {
    return this.write(contribution, ownerId, true);
  }

  unregister(id: InterfacePanelId, ownerId = "extension"): boolean {
    const current = this.entries.get(id);
    if (!current || current.ownerId !== ownerId) return false;
    this.entries.delete(id);
    this.bumpRevision();
    return true;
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

  validateOwner(ownerId: string, contributions: readonly InterfacePanelContribution[]): void {
    this.prepareOwner(ownerId, contributions);
  }

  replaceOwner(ownerId: string, contributions: readonly InterfacePanelContribution[]): void {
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

  has(id: InterfacePanelId): boolean {
    return this.entries.has(id);
  }

  get(id: InterfacePanelId): InterfacePanelContribution | undefined {
    return this.entries.get(id)?.contribution;
  }

  getGeneration(id: InterfacePanelId): symbol | undefined {
    return this.entries.get(id)?.token;
  }

  ownerOf(id: InterfacePanelId): string | undefined {
    return this.entries.get(id)?.ownerId;
  }

  list(): readonly InterfacePanelContribution[] {
    return [...this.entries.values()]
      .map((entry) => entry.contribution)
      .sort((left, right) => left.order - right.order || left.id.localeCompare(right.id));
  }

  private write(
    source: InterfacePanelContribution,
    ownerId: string,
    replace: boolean
  ): InterfacePanelRegistration {
    assertOwnerId(ownerId);
    const contribution = freezeContribution(source);
    assertContribution(contribution);
    const existing = this.entries.get(contribution.id);
    if (existing && existing.ownerId !== ownerId) {
      throw new Error(
        `界面面板 ${contribution.id} 已由 ${existing.ownerId} 注册，${ownerId} 无权接管。`
      );
    }
    if (existing && !replace) {
      throw new Error(
        `界面面板 ${contribution.id} 已由 ${ownerId} 注册；热替换必须显式调用 replace。`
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
    sources: readonly InterfacePanelContribution[]
  ): readonly InterfacePanelContribution[] {
    assertOwnerId(ownerId);
    const prepared = sources.map(freezeContribution);
    const ids = new Set<InterfacePanelId>();
    for (const contribution of prepared) {
      assertContribution(contribution);
      if (ids.has(contribution.id)) {
        throw new Error(`界面面板 owner ${ownerId} 重复声明 ${contribution.id}。`);
      }
      const existing = this.entries.get(contribution.id);
      if (existing && existing.ownerId !== ownerId) {
        throw new Error(
          `界面面板 ${contribution.id} 已由 ${existing.ownerId} 注册，${ownerId} 无权接管。`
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

function freezeContribution(source: InterfacePanelContribution): InterfacePanelContribution {
  return Object.freeze({
    ...source,
    componentProps: source.componentProps
      ? Object.freeze({ ...source.componentProps })
      : undefined,
    resourceKinds: source.resourceKinds
      ? Object.freeze([...source.resourceKinds])
      : undefined,
    formats: source.formats ? Object.freeze([...source.formats]) : undefined,
    localeMessages: source.localeMessages
      ? Object.freeze(
          source.localeMessages.map((bundle) =>
            Object.freeze({ ...bundle, messages: Object.freeze({ ...bundle.messages }) })
          )
        )
      : undefined
  });
}

function assertContribution(contribution: InterfacePanelContribution): void {
  if (contribution.apiVersion !== INTERFACE_PANEL_API_VERSION) {
    throw new Error(
      `界面面板 ${contribution.id || "<unknown>"} 使用 API v${String(contribution.apiVersion)}，当前仅支持 v${INTERFACE_PANEL_API_VERSION}。`
    );
  }
  if (!PANEL_ID_PATTERN.test(contribution.id)) {
    throw new Error(`界面面板 ID ${contribution.id || "<empty>"} 必须使用点分 kebab-case。`);
  }
  if (!contribution.label.trim() || !contribution.description.trim()) {
    throw new Error(`界面面板 ${contribution.id} 必须提供非空标签和说明。`);
  }
  if (!Number.isFinite(contribution.order) || typeof contribution.component !== "function") {
    throw new Error(`界面面板 ${contribution.id} 的排序或组件加载器无效。`);
  }
  if (contribution.navigation !== undefined && typeof contribution.navigation !== "boolean") {
    throw new Error(`界面面板 ${contribution.id} 的导航标记必须是布尔值。`);
  }
  assertMessageKey(contribution.id, "labelKey", contribution.labelKey);
  assertMessageKey(contribution.id, "descriptionKey", contribution.descriptionKey);
  assertUniqueIds(contribution.id, "资源类型", contribution.resourceKinds ?? []);
  assertUniqueIds(contribution.id, "格式", contribution.formats ?? []);
}

function assertOwnerId(ownerId: string): void {
  if (!OWNER_ID_PATTERN.test(ownerId)) {
    throw new Error(`界面面板 owner ${ownerId || "<empty>"} 无效。`);
  }
}

function assertMessageKey(
  panelId: InterfacePanelId,
  field: string,
  key: string | undefined
): void {
  if (key !== undefined && !MESSAGE_KEY_PATTERN.test(key)) {
    throw new Error(`界面面板 ${panelId} 的 ${field} ${key || "<empty>"} 无效。`);
  }
}

function assertUniqueIds(
  panelId: InterfacePanelId,
  role: string,
  values: readonly string[]
): void {
  const seen = new Set<string>();
  for (const value of values) {
    if (!RESOURCE_ID_PATTERN.test(value)) {
      throw new Error(`界面面板 ${panelId} 的${role} ${value || "<empty>"} 无效。`);
    }
    if (seen.has(value)) {
      throw new Error(`界面面板 ${panelId} 重复声明${role} ${value}。`);
    }
    seen.add(value);
  }
}
