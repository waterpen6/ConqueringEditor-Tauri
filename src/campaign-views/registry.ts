import { readonly, shallowRef, type DeepReadonly, type Ref } from "vue";
import {
  CAMPAIGN_VIEW_API_VERSION,
  type CampaignViewId,
  type CampaignWorkspaceViewContribution,
  type CampaignWorkspaceViewRegistration,
  type CampaignWorkspaceViewRegistryView
} from "./contracts";

interface RegistryEntry {
  contribution: CampaignWorkspaceViewContribution;
  ownerId: string;
  token: symbol;
}

const ID_PATTERN = /^[a-z][a-z0-9]*(?:-[a-z0-9]+)*$/;
const OWNER_PATTERN = /^[a-z][a-z0-9]*(?::[a-z][a-z0-9-]*)*$/;

export class CampaignWorkspaceViewRegistry implements CampaignWorkspaceViewRegistryView {
  readonly revision: DeepReadonly<Ref<number>>;
  private readonly entries = new Map<CampaignViewId, RegistryEntry>();
  private readonly revisionState = shallowRef(0);

  constructor(initial: readonly CampaignWorkspaceViewContribution[] = []) {
    this.revision = readonly(this.revisionState);
    if (initial.length) this.replaceOwner("extension", initial);
  }

  register(
    contribution: CampaignWorkspaceViewContribution,
    ownerId = "extension"
  ): CampaignWorkspaceViewRegistration {
    return this.write(contribution, ownerId, false);
  }

  replace(
    contribution: CampaignWorkspaceViewContribution,
    ownerId = "extension"
  ): CampaignWorkspaceViewRegistration {
    return this.write(contribution, ownerId, true);
  }

  unregister(id: CampaignViewId, ownerId = "extension"): boolean {
    const current = this.entries.get(id);
    if (!current || current.ownerId !== ownerId) return false;
    this.entries.delete(id);
    this.bumpRevision();
    return true;
  }

  validateOwner(
    ownerId: string,
    contributions: readonly CampaignWorkspaceViewContribution[]
  ): void {
    this.prepareOwner(ownerId, contributions);
  }

  replaceOwner(
    ownerId: string,
    contributions: readonly CampaignWorkspaceViewContribution[]
  ): void {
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
    assertOwner(ownerId);
    let removed = false;
    for (const [id, entry] of this.entries) {
      if (entry.ownerId !== ownerId) continue;
      this.entries.delete(id);
      removed = true;
    }
    if (removed) this.bumpRevision();
    return removed;
  }

  get(id: CampaignViewId): CampaignWorkspaceViewContribution | undefined {
    return this.entries.get(id)?.contribution;
  }

  getGeneration(id: CampaignViewId): symbol | undefined {
    return this.entries.get(id)?.token;
  }

  ownerOf(id: CampaignViewId): string | undefined {
    return this.entries.get(id)?.ownerId;
  }

  list(): readonly CampaignWorkspaceViewContribution[] {
    return [...this.entries.values()]
      .map((entry) => entry.contribution)
      .sort((left, right) => left.order - right.order || left.label.localeCompare(right.label));
  }

  private write(
    source: CampaignWorkspaceViewContribution,
    ownerId: string,
    replace: boolean
  ): CampaignWorkspaceViewRegistration {
    assertOwner(ownerId);
    assertContribution(source);
    const existing = this.entries.get(source.id);
    if (!replace && existing) {
      throw new Error(`战役工作区视图 ${source.id} 已注册；热替换必须显式调用 replace。`);
    }
    if (existing && existing.ownerId !== ownerId) {
      throw new Error(`战役工作区视图 ${source.id} 已由 ${existing.ownerId} 注册，${ownerId} 无权替换。`);
    }
    const contribution = freezeContribution(source);
    const token = Symbol(source.id);
    this.entries.set(source.id, { contribution, ownerId, token });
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
    sources: readonly CampaignWorkspaceViewContribution[]
  ): readonly CampaignWorkspaceViewContribution[] {
    assertOwner(ownerId);
    const prepared = sources.map(freezeContribution);
    const ids = new Set<string>();
    for (const contribution of prepared) {
      assertContribution(contribution);
      if (ids.has(contribution.id)) {
        throw new Error(`战役工作区视图 owner ${ownerId} 重复声明 ${contribution.id}。`);
      }
      ids.add(contribution.id);
      const existing = this.entries.get(contribution.id);
      if (existing && existing.ownerId !== ownerId) {
        throw new Error(`战役工作区视图 ${contribution.id} 已由 ${existing.ownerId} 注册，${ownerId} 无权接管。`);
      }
    }
    return prepared;
  }

  private bumpRevision(): void {
    this.revisionState.value += 1;
  }
}

function assertOwner(ownerId: string): void {
  if (!OWNER_PATTERN.test(ownerId)) throw new Error(`战役工作区视图 owner ${ownerId || "<empty>"} 无效。`);
}

function assertContribution(contribution: CampaignWorkspaceViewContribution): void {
  if (contribution.apiVersion !== CAMPAIGN_VIEW_API_VERSION) {
    throw new Error(`战役工作区视图 ${contribution.id || "<empty>"} API 版本不受支持。`);
  }
  if (!ID_PATTERN.test(contribution.id)) {
    throw new Error(`战役工作区视图 ID ${contribution.id || "<empty>"} 必须使用 kebab-case。`);
  }
  if (!contribution.label.trim() || !contribution.description.trim()) {
    throw new Error(`战役工作区视图 ${contribution.id} 必须提供标签和说明。`);
  }
  if (!Number.isFinite(contribution.order) || typeof contribution.component !== "function") {
    throw new Error(`战役工作区视图 ${contribution.id} 的排序或组件加载器无效。`);
  }
}

function freezeContribution(
  source: CampaignWorkspaceViewContribution
): CampaignWorkspaceViewContribution {
  return Object.freeze({
    ...source,
    componentProps: source.componentProps
      ? Object.freeze({ ...source.componentProps })
      : undefined
  });
}
