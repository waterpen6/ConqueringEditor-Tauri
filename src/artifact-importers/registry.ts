import { readonly, shallowRef, type DeepReadonly, type Ref } from "vue";
import {
  ARTIFACT_IMPORTER_API_VERSION,
  type ArtifactImporterContribution,
  type ArtifactImporterRegistration
} from "./contracts";

interface RegistryEntry {
  contribution: ArtifactImporterContribution;
  ownerId: string;
  token: symbol;
}

const CONTRIBUTION_ID_PATTERN = /^[a-z][a-z0-9-]*(?:\.[a-z][a-z0-9-]*)+$/;
const OWNER_ID_PATTERN = /^[a-z][a-z0-9]*(?::[a-z][a-z0-9-]*)*$/;
const EXTENSION_PATTERN = /^[a-z0-9][a-z0-9-]{0,15}$/;

export class ArtifactImporterRegistry {
  readonly revision: DeepReadonly<Ref<number>>;

  private readonly entries = new Map<string, RegistryEntry>();
  private readonly revisionState = shallowRef(0);

  constructor(
    initial: readonly ArtifactImporterContribution[] = [],
    initialOwner = "extension"
  ) {
    this.revision = readonly(this.revisionState);
    if (initial.length > 0) this.replaceOwner(initialOwner, initial);
  }

  register(
    contribution: ArtifactImporterContribution,
    ownerId = "extension"
  ): ArtifactImporterRegistration {
    return this.write(contribution, ownerId, false);
  }

  replace(
    contribution: ArtifactImporterContribution,
    ownerId = "extension"
  ): ArtifactImporterRegistration {
    return this.write(contribution, ownerId, true);
  }

  unregister(id: string, ownerId = "extension"): boolean {
    const current = this.entries.get(id);
    if (!current || current.ownerId !== ownerId) return false;
    this.entries.delete(id);
    this.bumpRevision();
    return true;
  }

  validateOwner(ownerId: string, contributions: readonly ArtifactImporterContribution[]): void {
    this.prepareOwner(ownerId, contributions);
  }

  replaceOwner(ownerId: string, contributions: readonly ArtifactImporterContribution[]): void {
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

  get(id: string): ArtifactImporterContribution | undefined {
    return this.entries.get(id)?.contribution;
  }

  list(): readonly ArtifactImporterContribution[] {
    return [...this.entries.values()]
      .map((entry) => entry.contribution)
      .sort((left, right) => left.order - right.order || left.id.localeCompare(right.id));
  }

  ownerOf(id: string): string | undefined {
    return this.entries.get(id)?.ownerId;
  }

  private write(
    source: ArtifactImporterContribution,
    ownerId: string,
    replace: boolean
  ): ArtifactImporterRegistration {
    assertOwnerId(ownerId);
    const contribution = freezeContribution(source);
    assertContribution(contribution);
    const existing = this.entries.get(contribution.id);
    if (existing && existing.ownerId !== ownerId) {
      throw new Error(
        `制品导入器 ${contribution.id} 已由 ${existing.ownerId} 注册，${ownerId} 无权接管。`
      );
    }
    if (existing && !replace) {
      throw new Error(`制品导入器 ${contribution.id} 已注册；热替换必须显式调用 replace。`);
    }
    this.assertFormatAvailable(contribution, ownerId, contribution.id, false);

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
    sources: readonly ArtifactImporterContribution[]
  ): readonly ArtifactImporterContribution[] {
    assertOwnerId(ownerId);
    const prepared = sources.map(freezeContribution);
    const ids = new Set<string>();
    const formats = new Set<string>();
    for (const contribution of prepared) {
      assertContribution(contribution);
      if (ids.has(contribution.id)) {
        throw new Error(`制品导入器 owner ${ownerId} 重复声明 ${contribution.id}。`);
      }
      if (formats.has(contribution.formatHint)) {
        throw new Error(
          `制品导入器 owner ${ownerId} 重复声明格式提示 ${contribution.formatHint}。`
        );
      }
      ids.add(contribution.id);
      formats.add(contribution.formatHint);

      const existing = this.entries.get(contribution.id);
      if (existing && existing.ownerId !== ownerId) {
        throw new Error(
          `制品导入器 ${contribution.id} 已由 ${existing.ownerId} 注册，${ownerId} 无权接管。`
        );
      }
      this.assertFormatAvailable(contribution, ownerId, undefined, true);
    }
    return prepared;
  }

  private assertFormatAvailable(
    contribution: ArtifactImporterContribution,
    ownerId: string,
    ignoredId?: string,
    ignoreCurrentOwner = false
  ): void {
    for (const [id, entry] of this.entries) {
      if (id === ignoredId || (ignoreCurrentOwner && entry.ownerId === ownerId)) continue;
      if (entry.contribution.formatHint !== contribution.formatHint) continue;
      throw new Error(
        `格式提示 ${contribution.formatHint} 已由 ${entry.ownerId} 的 ${id} 提供导入器。`
      );
    }
  }

  private bumpRevision(): void {
    this.revisionState.value += 1;
  }
}

function freezeContribution(
  source: ArtifactImporterContribution
): ArtifactImporterContribution {
  return Object.freeze({
    ...source,
    id: source.id.trim(),
    sourceKinds: Object.freeze([...source.sourceKinds]),
    fileExtensions: Object.freeze(
      source.fileExtensions.map((extension) => extension.trim().toLowerCase())
    ),
    localeMessages: source.localeMessages
      ? Object.freeze(
          source.localeMessages.map((bundle) =>
            Object.freeze({ ...bundle, messages: Object.freeze({ ...bundle.messages }) })
          )
        )
      : undefined
  });
}

function assertContribution(contribution: ArtifactImporterContribution): void {
  if (contribution.apiVersion !== ARTIFACT_IMPORTER_API_VERSION) {
    throw new Error(
      `制品导入器 ${contribution.id || "<unknown>"} 使用 API v${String(contribution.apiVersion)}，当前仅支持 v${ARTIFACT_IMPORTER_API_VERSION}。`
    );
  }
  if (!CONTRIBUTION_ID_PATTERN.test(contribution.id)) {
    throw new Error(`制品导入器 ID ${contribution.id || "<empty>"} 必须使用点分 kebab-case。`);
  }
  if (
    contribution.sourceKinds.length === 0 ||
    new Set(contribution.sourceKinds).size !== contribution.sourceKinds.length ||
    contribution.sourceKinds.some((kind) => kind !== "file" && kind !== "directory")
  ) {
    throw new Error(`制品导入器 ${contribution.id} 的来源类型无效。`);
  }
  if (
    contribution.sourceKinds.includes("file") &&
    (contribution.fileExtensions.length === 0 ||
      new Set(contribution.fileExtensions).size !== contribution.fileExtensions.length ||
      contribution.fileExtensions.some((extension) => !EXTENSION_PATTERN.test(extension)))
  ) {
    throw new Error(`制品导入器 ${contribution.id} 的文件扩展名无效。`);
  }
  if (
    contribution.sourceKinds.includes("directory") &&
    !contribution.directoryPickerLabel?.trim()
  ) {
    throw new Error(`制品导入器 ${contribution.id} 缺少目录选择标签。`);
  }
  for (const [field, value] of Object.entries({
    label: contribution.label,
    description: contribution.description,
    pathLabel: contribution.pathLabel,
    placeholder: contribution.placeholder,
    actionLabel: contribution.actionLabel,
    filePickerLabel: contribution.filePickerLabel,
    filterLabel: contribution.filterLabel
  })) {
    if (!value.trim()) throw new Error(`制品导入器 ${contribution.id} 的 ${field} 不能为空。`);
  }
  if (!Number.isFinite(contribution.order)) {
    throw new Error(`制品导入器 ${contribution.id} 的排序值必须是有限数。`);
  }
  for (const key of contributionMessageKeys(contribution)) {
    if (!key.startsWith(`${contribution.id}.`)) {
      throw new Error(`制品导入器 ${contribution.id} 的本地化键 ${key} 越出自身 namespace。`);
    }
  }
  for (const bundle of contribution.localeMessages ?? []) {
    if (bundle.namespace !== contribution.id && !bundle.namespace.startsWith(`${contribution.id}.`)) {
      throw new Error(`制品导入器 ${contribution.id} 的语言 namespace ${bundle.namespace} 越权。`);
    }
  }
}

function contributionMessageKeys(
  contribution: ArtifactImporterContribution
): readonly string[] {
  return [
    contribution.labelKey,
    contribution.descriptionKey,
    contribution.pathLabelKey,
    contribution.placeholderKey,
    contribution.actionLabelKey,
    contribution.filePickerLabelKey,
    contribution.directoryPickerLabelKey,
    contribution.filterLabelKey
  ].filter((key): key is string => Boolean(key));
}

function assertOwnerId(ownerId: string): void {
  if (!OWNER_ID_PATTERN.test(ownerId)) {
    throw new Error(`制品导入器 owner ${ownerId || "<empty>"} 无效。`);
  }
}
