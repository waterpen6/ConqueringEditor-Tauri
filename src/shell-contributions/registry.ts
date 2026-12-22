import { readonly, shallowRef, type DeepReadonly, type Ref } from "vue";
import {
  SHELL_CONTRIBUTION_API_VERSION,
  type BackgroundServiceContribution,
  type LauncherPanelContribution,
  type SettingsPanelContribution,
  type GlobalOverlayContribution,
  type ShellContribution,
  type ShellContributionId,
  type ShellContributionRegistration,
  type StatusItemContribution,
  type ToolbarActionContribution
} from "./contracts";

interface RegistryEntry {
  contribution: ShellContribution;
  ownerId: string;
  token: symbol;
}

const CONTRIBUTION_ID_PATTERN = /^[a-z][a-z0-9-]*(?:\.[a-z][a-z0-9-]*)+$/;
const COMMAND_ID_PATTERN = CONTRIBUTION_ID_PATTERN;
const GROUP_ID_PATTERN = /^[a-z][a-z0-9]*(?:-[a-z0-9]+)*$/;
const MESSAGE_KEY_PATTERN = CONTRIBUTION_ID_PATTERN;
const OWNER_ID_PATTERN = /^[a-z][a-z0-9]*(?::[a-z][a-z0-9-]*)*$/;
const TOOLBAR_PLACEMENTS = new Set(["leading", "trailing"]);
const TOOLBAR_PRESENTATIONS = new Set(["icon", "quiet", "primary"]);
const TOOLBAR_RESPONSIVE_BEHAVIORS = new Set([
  "persistent",
  "compact-icon",
  "compact-hidden",
  "medium-hidden",
  "narrow-hidden"
]);
const STATUS_PLACEMENTS = new Set(["leading", "trailing"]);

export class ShellContributionRegistry {
  readonly revision: DeepReadonly<Ref<number>>;

  private readonly entries = new Map<ShellContributionId, RegistryEntry>();
  private readonly revisionState = shallowRef(0);

  constructor(initialContributions: readonly ShellContribution[] = []) {
    this.revision = readonly(this.revisionState);
    if (initialContributions.length > 0) {
      this.replaceOwner("core", initialContributions);
    }
  }

  register(
    contribution: ShellContribution,
    ownerId = "extension"
  ): ShellContributionRegistration {
    return this.write(contribution, ownerId, false);
  }

  replace(
    contribution: ShellContribution,
    ownerId = "extension"
  ): ShellContributionRegistration {
    return this.write(contribution, ownerId, true);
  }

  unregister(id: ShellContributionId): boolean {
    const current = this.entries.get(id);
    if (!current) return false;
    this.entries.delete(id);
    this.bumpRevision();
    return true;
  }

  unregisterOwner(ownerId: string): boolean {
    let changed = false;
    for (const [id, entry] of this.entries) {
      if (entry.ownerId !== ownerId) continue;
      this.entries.delete(id);
      changed = true;
    }
    if (changed) this.bumpRevision();
    return changed;
  }

  validateOwner(ownerId: string, contributions: readonly ShellContribution[]): void {
    this.prepareOwner(ownerId, contributions);
  }

  replaceOwner(ownerId: string, contributions: readonly ShellContribution[]): void {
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

  has(id: ShellContributionId): boolean {
    return this.entries.has(id);
  }

  get(id: ShellContributionId): ShellContribution | undefined {
    return this.entries.get(id)?.contribution;
  }

  ownerOf(id: ShellContributionId): string | undefined {
    return this.entries.get(id)?.ownerId;
  }

  generationOf(id: ShellContributionId): symbol | undefined {
    return this.entries.get(id)?.token;
  }

  list(): readonly ShellContribution[] {
    return this.sortedEntries().map((entry) => entry.contribution);
  }

  listToolbarActions(): readonly ToolbarActionContribution[] {
    return this.sortedEntries()
      .map((entry) => entry.contribution)
      .filter((item): item is ToolbarActionContribution => item.kind === "toolbar-action");
  }

  listStatusItems(): readonly StatusItemContribution[] {
    return this.sortedEntries()
      .map((entry) => entry.contribution)
      .filter((item): item is StatusItemContribution => item.kind === "status-item");
  }

  listSettingsPanels(): readonly SettingsPanelContribution[] {
    return this.sortedEntries()
      .map((entry) => entry.contribution)
      .filter((item): item is SettingsPanelContribution => item.kind === "settings-panel");
  }

  listGlobalOverlays(): readonly GlobalOverlayContribution[] {
    return this.sortedEntries()
      .map((entry) => entry.contribution)
      .filter((item): item is GlobalOverlayContribution => item.kind === "global-overlay");
  }

  listLauncherPanels(): readonly LauncherPanelContribution[] {
    return this.sortedEntries()
      .map((entry) => entry.contribution)
      .filter((item): item is LauncherPanelContribution => item.kind === "launcher-panel");
  }

  listBackgroundServices(): readonly BackgroundServiceContribution[] {
    return this.sortedEntries()
      .map((entry) => entry.contribution)
      .filter((item): item is BackgroundServiceContribution => item.kind === "background-service");
  }

  private write(
    source: ShellContribution,
    ownerId: string,
    replace: boolean
  ): ShellContributionRegistration {
    assertOwnerId(ownerId);
    const contribution = freezeContribution(source);
    this.assertContribution(contribution);
    const existing = this.entries.get(contribution.id);
    if (existing && existing.ownerId !== ownerId) {
      throw new Error(
        `Shell 贡献 ${contribution.id} 已由 ${existing.ownerId} 注册，${ownerId} 无权接管。`
      );
    }
    if (existing && !replace) {
      throw new Error(
        `Shell 贡献 ${contribution.id} 已由 ${ownerId} 注册；热替换必须显式调用 replace。`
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
    contributions: readonly ShellContribution[]
  ): readonly ShellContribution[] {
    assertOwnerId(ownerId);
    const prepared = contributions.map(freezeContribution);
    const ids = new Set<ShellContributionId>();
    for (const contribution of prepared) {
      this.assertContribution(contribution);
      if (ids.has(contribution.id)) {
        throw new Error(`Shell 贡献 owner ${ownerId} 重复声明 ${contribution.id}。`);
      }
      const existing = this.entries.get(contribution.id);
      if (existing && existing.ownerId !== ownerId) {
        throw new Error(
          `Shell 贡献 ${contribution.id} 已由 ${existing.ownerId} 注册，${ownerId} 无权接管。`
        );
      }
      ids.add(contribution.id);
    }
    return prepared;
  }

  private assertContribution(contribution: ShellContribution): void {
    if (contribution.apiVersion !== SHELL_CONTRIBUTION_API_VERSION) {
      throw new Error(
        `Shell 贡献 ${contribution.id || "<unknown>"} 使用 API v${String(contribution.apiVersion)}，当前仅支持 v${SHELL_CONTRIBUTION_API_VERSION}。`
      );
    }
    if (!CONTRIBUTION_ID_PATTERN.test(contribution.id)) {
      throw new Error(
        `Shell 贡献 ID ${contribution.id || "<empty>"} 必须使用点分 kebab-case。`
      );
    }
    if (!contribution.label.trim()) {
      throw new Error(`Shell 贡献 ${contribution.id} 必须提供非空标签。`);
    }
    if (!Number.isFinite(contribution.order)) {
      throw new Error(`Shell 贡献 ${contribution.id} 的排序值必须是有限数。`);
    }
    assertMessageKey(contribution.id, "labelKey", contribution.labelKey);

    if (contribution.kind === "toolbar-action") {
      if (!COMMAND_ID_PATTERN.test(contribution.commandId)) {
        throw new Error(`工具栏贡献 ${contribution.id} 引用了无效命令 ${contribution.commandId}。`);
      }
      if (!TOOLBAR_PLACEMENTS.has(contribution.placement)) {
        throw new Error(`工具栏贡献 ${contribution.id} 的位置无效。`);
      }
      if (!GROUP_ID_PATTERN.test(contribution.group)) {
        throw new Error(`工具栏贡献 ${contribution.id} 的分组 ${contribution.group} 无效。`);
      }
      if (!TOOLBAR_PRESENTATIONS.has(contribution.presentation)) {
        throw new Error(`工具栏贡献 ${contribution.id} 的呈现类型无效。`);
      }
      if (!TOOLBAR_RESPONSIVE_BEHAVIORS.has(contribution.responsive)) {
        throw new Error(`工具栏贡献 ${contribution.id} 的响应式行为无效。`);
      }
      if (contribution.busy) {
        if (!contribution.busy.label.trim()) {
          throw new Error(`工具栏贡献 ${contribution.id} 的忙碌标签不能为空。`);
        }
        if (contribution.busy.source === "background" && contribution.busy.action) {
          throw new Error(`工具栏贡献 ${contribution.id} 的后台忙碌状态不能声明 action。`);
        }
        assertMessageKey(contribution.id, "busy.labelKey", contribution.busy.labelKey);
      }
      return;
    }

    if (typeof contribution.component !== "function") {
      throw new Error(`Shell 贡献 ${contribution.id} 未提供组件加载器。`);
    }
    if (contribution.kind === "status-item") {
      if (!STATUS_PLACEMENTS.has(contribution.placement)) {
        throw new Error(`状态项贡献 ${contribution.id} 的位置无效。`);
      }
      return;
    }
    if (contribution.kind === "global-overlay") {
      if (typeof contribution.isVisible !== "function") {
        throw new Error(`全局浮层贡献 ${contribution.id} 未提供可见性判定器。`);
      }
      return;
    }
    if (
      contribution.kind === "launcher-panel"
      || contribution.kind === "background-service"
    ) return;
    if (!contribution.description.trim()) {
      throw new Error(`设置面板贡献 ${contribution.id} 必须提供非空说明。`);
    }
    assertMessageKey(contribution.id, "descriptionKey", contribution.descriptionKey);
  }

  private sortedEntries(): RegistryEntry[] {
    return [...this.entries.values()].sort((left, right) => {
      const leftPlacement = contributionPlacement(left.contribution);
      const rightPlacement = contributionPlacement(right.contribution);
      return (
        leftPlacement.localeCompare(rightPlacement) ||
        left.contribution.order - right.contribution.order ||
        left.contribution.id.localeCompare(right.contribution.id)
      );
    });
  }

  private bumpRevision(): void {
    this.revisionState.value += 1;
  }
}

function freezeContribution(source: ShellContribution): ShellContribution {
  if (source.kind === "toolbar-action") {
    return Object.freeze({
      ...source,
      busy: source.busy ? Object.freeze({ ...source.busy }) : undefined
    });
  }
  return Object.freeze({
    ...source,
    componentProps: source.componentProps
      ? Object.freeze({ ...source.componentProps })
      : undefined
  });
}

function contributionPlacement(contribution: ShellContribution): string {
  if (contribution.kind === "launcher-panel") return "launcher";
  if (contribution.kind === "background-service") return "service";
  if (contribution.kind === "settings-panel") return "settings";
  if (contribution.kind === "global-overlay") return "overlay";
  return contribution.placement;
}

function assertOwnerId(ownerId: string): void {
  if (!OWNER_ID_PATTERN.test(ownerId)) {
    throw new Error(`Shell 贡献 owner ${ownerId || "<empty>"} 无效。`);
  }
}

function assertMessageKey(
  contributionId: string,
  field: string,
  key: string | undefined
): void {
  if (key !== undefined && !MESSAGE_KEY_PATTERN.test(key)) {
    throw new Error(`Shell 贡献 ${contributionId} 的 ${field} ${key || "<empty>"} 无效。`);
  }
}
