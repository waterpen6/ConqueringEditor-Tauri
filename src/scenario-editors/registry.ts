import { readonly, shallowRef, type DeepReadonly, type Ref } from "vue";
import type { ScenarioMode } from "../types/contracts";
import {
  SCENARIO_EDITOR_API_VERSION,
  type ScenarioEditorContribution,
  type ScenarioEditorRegistration,
  type ScenarioEditorSectionId
} from "./contracts";

interface RegistryEntry {
  contribution: ScenarioEditorContribution;
  ownerId: string;
  token: symbol;
}

const SECTION_ID_PATTERN = /^[a-z][a-z0-9]*(?:-[a-z0-9]+)*$/;
const OWNER_ID_PATTERN = /^[a-z][a-z0-9]*(?::[a-z][a-z0-9-]*)*$/;
const SCENARIO_MODES = new Set<ScenarioMode>(["conquest", "battle"]);

export class ScenarioEditorRegistry {
  readonly revision: DeepReadonly<Ref<number>>;

  private readonly entries = new Map<string, RegistryEntry>();
  private readonly revisionState = shallowRef(0);

  constructor(initial: readonly ScenarioEditorContribution[] = []) {
    this.revision = readonly(this.revisionState);
    if (initial.length > 0) this.replaceOwner("extension", initial);
  }

  register(
    contribution: ScenarioEditorContribution,
    ownerId = "extension"
  ): ScenarioEditorRegistration {
    return this.write(contribution, ownerId, false);
  }

  replace(
    contribution: ScenarioEditorContribution,
    ownerId = "extension"
  ): ScenarioEditorRegistration {
    return this.write(contribution, ownerId, true);
  }

  unregister(
    mode: ScenarioMode,
    id: ScenarioEditorSectionId,
    ownerId = "extension"
  ): boolean {
    const key = registryKey(mode, id);
    const current = this.entries.get(key);
    if (!current || current.ownerId !== ownerId) return false;
    this.entries.delete(key);
    this.bumpRevision();
    return true;
  }

  validateOwner(ownerId: string, contributions: readonly ScenarioEditorContribution[]): void {
    this.prepareOwner(ownerId, contributions);
  }

  replaceOwner(ownerId: string, contributions: readonly ScenarioEditorContribution[]): void {
    const prepared = this.prepareOwner(ownerId, contributions);
    for (const [key, entry] of this.entries) {
      if (entry.ownerId === ownerId) this.entries.delete(key);
    }
    for (const contribution of prepared) {
      this.entries.set(registryKey(contribution.mode, contribution.id), {
        contribution,
        ownerId,
        token: Symbol(`${contribution.mode}:${contribution.id}`)
      });
    }
    this.bumpRevision();
  }

  unregisterOwner(ownerId: string): boolean {
    assertOwnerId(ownerId);
    let removed = false;
    for (const [key, entry] of this.entries) {
      if (entry.ownerId !== ownerId) continue;
      this.entries.delete(key);
      removed = true;
    }
    if (removed) this.bumpRevision();
    return removed;
  }

  has(mode: ScenarioMode, id: ScenarioEditorSectionId): boolean {
    return this.entries.has(registryKey(mode, id));
  }

  get(
    mode: ScenarioMode,
    id: ScenarioEditorSectionId
  ): ScenarioEditorContribution | undefined {
    return this.entries.get(registryKey(mode, id))?.contribution;
  }

  list(mode: ScenarioMode): readonly ScenarioEditorContribution[] {
    return [...this.entries.values()]
      .map((entry) => entry.contribution)
      .filter((contribution) => contribution.mode === mode)
      .sort((left, right) => left.order - right.order || left.label.localeCompare(right.label));
  }

  ownerOf(mode: ScenarioMode, id: ScenarioEditorSectionId): string | undefined {
    return this.entries.get(registryKey(mode, id))?.ownerId;
  }

  private write(
    source: ScenarioEditorContribution,
    ownerId: string,
    replace: boolean
  ): ScenarioEditorRegistration {
    assertOwnerId(ownerId);
    assertContribution(source);
    const key = registryKey(source.mode, source.id);
    const existing = this.entries.get(key);
    if (!replace && existing) {
      throw new Error(`场景编辑贡献 ${key} 已注册；热替换必须显式调用 replace。`);
    }
    if (existing && existing.ownerId !== ownerId) {
      throw new Error(`场景编辑贡献 ${key} 已由 ${existing.ownerId} 注册，${ownerId} 无权替换。`);
    }

    const contribution = freezeContribution(source);
    const token = Symbol(key);
    this.entries.set(key, { contribution, ownerId, token });
    this.bumpRevision();
    return {
      id: contribution.id,
      mode: contribution.mode,
      dispose: () => {
        const current = this.entries.get(key);
        if (!current || current.token !== token) return false;
        this.entries.delete(key);
        this.bumpRevision();
        return true;
      }
    };
  }

  private prepareOwner(
    ownerId: string,
    sources: readonly ScenarioEditorContribution[]
  ): readonly ScenarioEditorContribution[] {
    assertOwnerId(ownerId);
    const prepared = sources.map(freezeContribution);
    const keys = new Set<string>();
    for (const contribution of prepared) {
      assertContribution(contribution);
      const key = registryKey(contribution.mode, contribution.id);
      if (keys.has(key)) {
        throw new Error(`场景编辑 owner ${ownerId} 重复声明 ${key}。`);
      }
      keys.add(key);
      const existing = this.entries.get(key);
      if (existing && existing.ownerId !== ownerId) {
        throw new Error(
          `场景编辑贡献 ${key} 已由 ${existing.ownerId} 注册，${ownerId} 无权接管。`
        );
      }
    }
    return prepared;
  }

  private bumpRevision(): void {
    this.revisionState.value += 1;
  }
}

function registryKey(mode: ScenarioMode, id: ScenarioEditorSectionId): string {
  return `${mode}:${id}`;
}

function freezeContribution(source: ScenarioEditorContribution): ScenarioEditorContribution {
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

function assertContribution(contribution: ScenarioEditorContribution): void {
  if (contribution.apiVersion !== SCENARIO_EDITOR_API_VERSION) {
    throw new Error(
      `场景编辑贡献 ${contribution.id || "<unknown>"} 使用 API v${String(contribution.apiVersion)}，当前仅支持 v${SCENARIO_EDITOR_API_VERSION}。`
    );
  }
  if (!SCENARIO_MODES.has(contribution.mode)) {
    throw new Error(`场景编辑贡献 ${contribution.id || "<unknown>"} 的场景模式无效。`);
  }
  if (!SECTION_ID_PATTERN.test(contribution.id)) {
    throw new Error(
      `场景编辑贡献 ID ${contribution.id || "<empty>"} 不符合 kebab-case 命名约束。`
    );
  }
  if (!contribution.label.trim() || !contribution.description.trim()) {
    throw new Error(`场景编辑贡献 ${contribution.mode}:${contribution.id} 必须提供非空标签和说明。`);
  }
  if (!Number.isFinite(contribution.order)) {
    throw new Error(`场景编辑贡献 ${contribution.mode}:${contribution.id} 的排序值必须是有限数。`);
  }
  if (typeof contribution.component !== "function") {
    throw new Error(`场景编辑贡献 ${contribution.mode}:${contribution.id} 未提供组件加载器。`);
  }
  if (contribution.validate !== undefined && typeof contribution.validate !== "function") {
    throw new Error(`场景编辑贡献 ${contribution.mode}:${contribution.id} 的校验器无效。`);
  }
  if (
    contribution.viewportMarkers !== undefined &&
    typeof contribution.viewportMarkers !== "function"
  ) {
    throw new Error(`场景编辑贡献 ${contribution.mode}:${contribution.id} 的视口 marker 工厂无效。`);
  }
  if (contribution.capability !== undefined && !contribution.capability.trim()) {
    throw new Error(`场景编辑贡献 ${contribution.mode}:${contribution.id} 的能力标识不能为空。`);
  }

  const namespace = `scenario.editor.${contribution.mode}.${contribution.id}`;
  for (const key of [contribution.labelKey, contribution.descriptionKey]) {
    if (key && !key.startsWith(`${namespace}.`)) {
      throw new Error(
        `场景编辑贡献 ${contribution.mode}:${contribution.id} 的本地化键 ${key} 必须属于 ${namespace}.。`
      );
    }
  }
  for (const bundle of contribution.localeMessages ?? []) {
    if (bundle.namespace !== namespace && !bundle.namespace.startsWith(`${namespace}.`)) {
      throw new Error(
        `场景编辑贡献 ${contribution.mode}:${contribution.id} 的语言 namespace ${bundle.namespace} 必须归属于 ${namespace}。`
      );
    }
  }
}

function assertOwnerId(ownerId: string): void {
  if (!OWNER_ID_PATTERN.test(ownerId)) {
    throw new Error(`场景编辑 owner ${ownerId || "<empty>"} 格式无效。`);
  }
}
