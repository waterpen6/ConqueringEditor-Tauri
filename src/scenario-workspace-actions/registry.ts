import { readonly, shallowRef, type DeepReadonly, type Ref } from "vue";
import type { ScenarioMode } from "../types/contracts";
import {
  SCENARIO_WORKSPACE_ACTION_API_VERSION,
  type ScenarioWorkspaceActionContribution,
  type ScenarioWorkspaceActionId,
  type ScenarioWorkspaceActionRegistration
} from "./contracts";

interface RegistryEntry {
  contribution: ScenarioWorkspaceActionContribution;
  ownerId: string;
  token: symbol;
}

const ACTION_ID_PATTERN = /^[a-z][a-z0-9]*(?:-[a-z0-9]+)*$/;
const OWNER_ID_PATTERN = /^[a-z][a-z0-9]*(?::[a-z][a-z0-9-]*)*$/;
const SCENARIO_MODES = new Set<ScenarioMode>(["conquest", "battle"]);

export class ScenarioWorkspaceActionRegistry {
  readonly revision: DeepReadonly<Ref<number>>;

  private readonly entries = new Map<string, RegistryEntry>();
  private readonly revisionState = shallowRef(0);

  constructor(initial: readonly ScenarioWorkspaceActionContribution[] = []) {
    this.revision = readonly(this.revisionState);
    if (initial.length > 0) this.replaceOwner("extension", initial);
  }

  register(
    contribution: ScenarioWorkspaceActionContribution,
    ownerId = "extension"
  ): ScenarioWorkspaceActionRegistration {
    return this.write(contribution, ownerId, false);
  }

  replace(
    contribution: ScenarioWorkspaceActionContribution,
    ownerId = "extension"
  ): ScenarioWorkspaceActionRegistration {
    return this.write(contribution, ownerId, true);
  }

  unregister(
    mode: ScenarioMode,
    id: ScenarioWorkspaceActionId,
    ownerId = "extension"
  ): boolean {
    const key = registryKey(mode, id);
    const current = this.entries.get(key);
    if (!current || current.ownerId !== ownerId) return false;
    this.entries.delete(key);
    this.bumpRevision();
    return true;
  }

  validateOwner(
    ownerId: string,
    contributions: readonly ScenarioWorkspaceActionContribution[]
  ): void {
    this.prepareOwner(ownerId, contributions);
  }

  replaceOwner(
    ownerId: string,
    contributions: readonly ScenarioWorkspaceActionContribution[]
  ): void {
    const prepared = this.prepareOwner(ownerId, contributions);
    const ownedKeys = [...this.entries]
      .filter(([, entry]) => entry.ownerId === ownerId)
      .map(([key]) => key);
    if (ownedKeys.length === 0 && prepared.length === 0) return;
    ownedKeys.forEach((key) => this.entries.delete(key));
    prepared.forEach((contribution) => {
      this.entries.set(registryKey(contribution.mode, contribution.id), {
        contribution,
        ownerId,
        token: Symbol(`${contribution.mode}:${contribution.id}`)
      });
    });
    this.bumpRevision();
  }

  unregisterOwner(ownerId: string): boolean {
    assertOwnerId(ownerId);
    const keys = [...this.entries]
      .filter(([, entry]) => entry.ownerId === ownerId)
      .map(([key]) => key);
    if (keys.length === 0) return false;
    keys.forEach((key) => this.entries.delete(key));
    this.bumpRevision();
    return true;
  }

  has(mode: ScenarioMode, id: ScenarioWorkspaceActionId): boolean {
    return this.entries.has(registryKey(mode, id));
  }

  get(
    mode: ScenarioMode,
    id: ScenarioWorkspaceActionId
  ): ScenarioWorkspaceActionContribution | undefined {
    return this.entries.get(registryKey(mode, id))?.contribution;
  }

  list(mode: ScenarioMode): readonly ScenarioWorkspaceActionContribution[] {
    return [...this.entries.values()]
      .map((entry) => entry.contribution)
      .filter((contribution) => contribution.mode === mode)
      .sort(
        (left, right) => left.order - right.order || left.label.localeCompare(right.label)
      );
  }

  ownerOf(mode: ScenarioMode, id: ScenarioWorkspaceActionId): string | undefined {
    return this.entries.get(registryKey(mode, id))?.ownerId;
  }

  private write(
    source: ScenarioWorkspaceActionContribution,
    ownerId: string,
    replace: boolean
  ): ScenarioWorkspaceActionRegistration {
    assertOwnerId(ownerId);
    assertContribution(source);
    const key = registryKey(source.mode, source.id);
    const existing = this.entries.get(key);
    if (!replace && existing) {
      throw new Error(
        `场景工作区动作 ${key} 已注册；热替换必须显式调用 replace。`
      );
    }
    if (existing && existing.ownerId !== ownerId) {
      throw new Error(
        `场景工作区动作 ${key} 已由 ${existing.ownerId} 注册，${ownerId} 无权替换。`
      );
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
    sources: readonly ScenarioWorkspaceActionContribution[]
  ): readonly ScenarioWorkspaceActionContribution[] {
    assertOwnerId(ownerId);
    const prepared = sources.map(freezeContribution);
    const keys = new Set<string>();
    for (const contribution of prepared) {
      assertContribution(contribution);
      const key = registryKey(contribution.mode, contribution.id);
      if (keys.has(key)) {
        throw new Error(`场景工作区动作 owner ${ownerId} 重复声明 ${key}。`);
      }
      keys.add(key);
      const existing = this.entries.get(key);
      if (existing && existing.ownerId !== ownerId) {
        throw new Error(
          `场景工作区动作 ${key} 已由 ${existing.ownerId} 注册，${ownerId} 无权接管。`
        );
      }
    }
    return prepared;
  }

  private bumpRevision(): void {
    this.revisionState.value += 1;
  }
}

function registryKey(mode: ScenarioMode, id: ScenarioWorkspaceActionId): string {
  return `${mode}:${id}`;
}

function freezeContribution(
  source: ScenarioWorkspaceActionContribution
): ScenarioWorkspaceActionContribution {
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

function assertContribution(contribution: ScenarioWorkspaceActionContribution): void {
  if (contribution.apiVersion !== SCENARIO_WORKSPACE_ACTION_API_VERSION) {
    throw new Error(`场景工作区动作 ${contribution.id || "<unknown>"} 的 API 版本不受支持。`);
  }
  if (!SCENARIO_MODES.has(contribution.mode)) {
    throw new Error(`场景工作区动作 ${contribution.id || "<unknown>"} 的场景模式无效。`);
  }
  if (!ACTION_ID_PATTERN.test(contribution.id)) {
    throw new Error(`场景工作区动作 ID ${contribution.id || "<empty>"} 不符合 kebab-case 约束。`);
  }
  if (!contribution.label.trim() || !contribution.description.trim()) {
    throw new Error(
      `场景工作区动作 ${contribution.mode}:${contribution.id} 必须提供标签和说明。`
    );
  }
  if (!Number.isFinite(contribution.order) || typeof contribution.component !== "function") {
    throw new Error(
      `场景工作区动作 ${contribution.mode}:${contribution.id} 的排序或组件加载器无效。`
    );
  }
  const namespace = `scenario.workspace-action.${contribution.mode}.${contribution.id}`;
  for (const key of [contribution.labelKey, contribution.descriptionKey]) {
    if (key && !key.startsWith(`${namespace}.`)) {
      throw new Error(
        `场景工作区动作 ${contribution.mode}:${contribution.id} 的本地化键不属于 ${namespace}。`
      );
    }
  }
  for (const bundle of contribution.localeMessages ?? []) {
    if (bundle.namespace !== namespace && !bundle.namespace.startsWith(`${namespace}.`)) {
      throw new Error(
        `场景工作区动作 ${contribution.mode}:${contribution.id} 的语言包越过 namespace。`
      );
    }
  }
}

function assertOwnerId(ownerId: string): void {
  if (!OWNER_ID_PATTERN.test(ownerId)) {
    throw new Error(`场景工作区动作 owner ${ownerId || "<empty>"} 格式无效。`);
  }
}
