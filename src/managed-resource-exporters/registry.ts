import { readonly, shallowRef, type DeepReadonly, type Ref } from "vue";
import {
  MANAGED_RESOURCE_EXPORTER_API_VERSION,
  type ManagedResourceExporterContribution,
  type ManagedResourceExporterRegistration
} from "./contracts";
import type { ProjectArtifactFormat } from "../types/contracts";

interface RegistryEntry {
  contribution: ManagedResourceExporterContribution;
  ownerId: string;
  token: symbol;
}

const CONTRIBUTION_ID_PATTERN = /^[a-z][a-z0-9-]*(?:\.[a-z][a-z0-9-]*)+$/;
const RESOURCE_KIND_PATTERN = /^[a-z][a-z0-9]*(?:-[a-z0-9]+)*$/;
const FORMAT_PATTERN = RESOURCE_KIND_PATTERN;
const OWNER_ID_PATTERN = /^[a-z][a-z0-9]*(?::[a-z][a-z0-9-]*)*$/;

export class ManagedResourceExporterRegistry {
  readonly revision: DeepReadonly<Ref<number>>;

  private readonly entries = new Map<string, RegistryEntry>();
  private readonly revisionState = shallowRef(0);

  constructor(
    initial: readonly ManagedResourceExporterContribution[] = [],
    initialOwner = "extension"
  ) {
    this.revision = readonly(this.revisionState);
    if (initial.length > 0) this.replaceOwner(initialOwner, initial);
  }

  register(
    contribution: ManagedResourceExporterContribution,
    ownerId = "extension"
  ): ManagedResourceExporterRegistration {
    return this.write(contribution, ownerId, false);
  }

  replace(
    contribution: ManagedResourceExporterContribution,
    ownerId = "extension"
  ): ManagedResourceExporterRegistration {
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
    contributions: readonly ManagedResourceExporterContribution[]
  ): void {
    this.prepareOwner(ownerId, contributions);
  }

  replaceOwner(
    ownerId: string,
    contributions: readonly ManagedResourceExporterContribution[]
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

  has(id: string): boolean {
    return this.entries.has(id);
  }

  get(id: string): ManagedResourceExporterContribution | undefined {
    return this.entries.get(id)?.contribution;
  }

  find(
    resourceKind: string,
    format: ProjectArtifactFormat
  ): ManagedResourceExporterContribution | undefined {
    return this.list().find(
      (contribution) =>
        contribution.resourceKind === resourceKind && contribution.format === format
    );
  }

  list(): readonly ManagedResourceExporterContribution[] {
    return [...this.entries.values()]
      .map((entry) => entry.contribution)
      .sort(
        (left, right) => left.order - right.order || left.id.localeCompare(right.id)
      );
  }

  ownerOf(id: string): string | undefined {
    return this.entries.get(id)?.ownerId;
  }

  private write(
    source: ManagedResourceExporterContribution,
    ownerId: string,
    replace: boolean
  ): ManagedResourceExporterRegistration {
    assertOwnerId(ownerId);
    const contribution = freezeContribution(source);
    assertContribution(contribution);
    const existing = this.entries.get(contribution.id);
    if (existing && existing.ownerId !== ownerId) {
      throw new Error(
        `受管资源导出器 ${contribution.id} 已由 ${existing.ownerId} 注册，${ownerId} 无权接管。`
      );
    }
    if (existing && !replace) {
      throw new Error(
        `受管资源导出器 ${contribution.id} 已注册；热替换必须显式调用 replace。`
      );
    }
    this.assertMatchAvailable(contribution, ownerId, contribution.id, false);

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
    sources: readonly ManagedResourceExporterContribution[]
  ): readonly ManagedResourceExporterContribution[] {
    assertOwnerId(ownerId);
    const prepared = sources.map(freezeContribution);
    const ids = new Set<string>();
    const matches = new Set<string>();
    for (const contribution of prepared) {
      assertContribution(contribution);
      if (ids.has(contribution.id)) {
        throw new Error(`受管资源导出器 owner ${ownerId} 重复声明 ${contribution.id}。`);
      }
      const match = matchKey(contribution.resourceKind, contribution.format);
      if (matches.has(match)) {
        throw new Error(
          `受管资源导出器 owner ${ownerId} 重复装配 ${contribution.resourceKind}/${contribution.format}。`
        );
      }
      ids.add(contribution.id);
      matches.add(match);

      const existing = this.entries.get(contribution.id);
      if (existing && existing.ownerId !== ownerId) {
        throw new Error(
          `受管资源导出器 ${contribution.id} 已由 ${existing.ownerId} 注册，${ownerId} 无权接管。`
        );
      }
      this.assertMatchAvailable(contribution, ownerId, undefined, true);
    }
    return prepared;
  }

  private assertMatchAvailable(
    contribution: ManagedResourceExporterContribution,
    ownerId: string,
    ignoredId?: string,
    ignoreCurrentOwner = false
  ): void {
    for (const [id, entry] of this.entries) {
      if (id === ignoredId || (ignoreCurrentOwner && entry.ownerId === ownerId)) continue;
      if (
        entry.contribution.resourceKind !== contribution.resourceKind ||
        entry.contribution.format !== contribution.format
      ) {
        continue;
      }
      throw new Error(
        `受管资源 ${contribution.resourceKind}/${contribution.format} 已由 ${entry.ownerId} 的 ${id} 提供导出器。`
      );
    }
  }

  private bumpRevision(): void {
    this.revisionState.value += 1;
  }
}

function freezeContribution(
  source: ManagedResourceExporterContribution
): ManagedResourceExporterContribution {
  return Object.freeze({
    ...source,
    id: source.id.trim(),
    resourceKind: source.resourceKind.trim(),
    placeholder: source.placeholder.trim(),
    localeMessages: source.localeMessages
      ? Object.freeze(
          source.localeMessages.map((bundle) =>
            Object.freeze({ ...bundle, messages: Object.freeze({ ...bundle.messages }) })
          )
        )
      : undefined
  });
}

function assertContribution(contribution: ManagedResourceExporterContribution): void {
  if (contribution.apiVersion !== MANAGED_RESOURCE_EXPORTER_API_VERSION) {
    throw new Error(
      `受管资源导出器 ${contribution.id || "<unknown>"} 使用 API v${String(contribution.apiVersion)}，当前仅支持 v${MANAGED_RESOURCE_EXPORTER_API_VERSION}。`
    );
  }
  if (!CONTRIBUTION_ID_PATTERN.test(contribution.id)) {
    throw new Error(
      `受管资源导出器 ID ${contribution.id || "<empty>"} 必须使用点分 kebab-case。`
    );
  }
  if (!RESOURCE_KIND_PATTERN.test(contribution.resourceKind)) {
    throw new Error(
      `受管资源导出器 ${contribution.id} 的资源类型 ${contribution.resourceKind || "<empty>"} 无效。`
    );
  }
  if (!FORMAT_PATTERN.test(contribution.format)) {
    throw new Error(
      `受管资源导出器 ${contribution.id} 的格式 ${contribution.format || "<empty>"} 无效。`
    );
  }
  for (const [field, value] of Object.entries({
    label: contribution.label,
    description: contribution.description,
    targetLabel: contribution.targetLabel,
    actionLabel: contribution.actionLabel,
    busyLabel: contribution.busyLabel,
    completedLabel: contribution.completedLabel,
    placeholder: contribution.placeholder
  })) {
    if (!value.trim()) {
      throw new Error(`受管资源导出器 ${contribution.id} 的 ${field} 不能为空。`);
    }
  }
  if (!Number.isFinite(contribution.order)) {
    throw new Error(`受管资源导出器 ${contribution.id} 的排序值必须是有限数。`);
  }
  for (const key of contributionMessageKeys(contribution)) {
    if (!key.startsWith(`${contribution.id}.`)) {
      throw new Error(
        `受管资源导出器 ${contribution.id} 的本地化键 ${key} 必须属于 ${contribution.id}. namespace。`
      );
    }
  }
  for (const bundle of contribution.localeMessages ?? []) {
    if (bundle.namespace !== contribution.id && !bundle.namespace.startsWith(`${contribution.id}.`)) {
      throw new Error(
        `受管资源导出器 ${contribution.id} 的语言 namespace ${bundle.namespace} 越权。`
      );
    }
  }
}

function contributionMessageKeys(
  contribution: ManagedResourceExporterContribution
): readonly string[] {
  return [
    contribution.labelKey,
    contribution.descriptionKey,
    contribution.targetLabelKey,
    contribution.actionLabelKey,
    contribution.busyLabelKey,
    contribution.completedLabelKey
  ].filter((key): key is string => Boolean(key));
}

function matchKey(resourceKind: string, format: ProjectArtifactFormat): string {
  return `${resourceKind}\u0000${format}`;
}

function assertOwnerId(ownerId: string): void {
  if (!OWNER_ID_PATTERN.test(ownerId)) {
    throw new Error(`受管资源导出器 owner ${ownerId || "<empty>"} 无效。`);
  }
}
