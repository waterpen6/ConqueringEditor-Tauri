import { readonly, shallowRef, type DeepReadonly, type Ref } from "vue";
import type { ArmyFieldRegistry } from "../army-fields";
import type { ArtifactImporterRegistry } from "../artifact-importers";
import type { CardFieldRegistry } from "../card-fields";
import type { CampaignWorkspaceViewRegistry } from "../campaign-views";
import { type EditorCommandRegistry } from "../commands";
import type { CountryFieldRegistry } from "../country-fields";
import type { EventAssetSlotRegistry } from "../event-assets";
import type { EventInspectorSectionRegistry } from "../event-inspectors";
import type { EventWorkspaceViewRegistry } from "../event-workspace-views";
import type { EventNodeRegistry } from "../event-nodes";
import type { EventPopupRegionRegistry } from "../event-popup";
import type { LocaleRegistry } from "../i18n";
import type { InterfacePanelRegistry } from "../interface-panels";
import type { ManagedResourceExporterRegistry } from "../managed-resource-exporters";
import type { MapContextActionRegistry } from "../map-context-actions";
import type { MapToolRegistry } from "../map-tools";
import type { ScenarioEditorRegistry } from "../scenario-editors";
import type { ScenarioRuleRegistry } from "../scenario-rules";
import type { ScenarioWorkspaceActionRegistry } from "../scenario-workspace-actions";
import type { GlobalSearchProviderRegistry } from "../search-providers";
import type { ShellContributionRegistry } from "../shell-contributions";
import { EDITOR_EXTENSION_PACKAGE_API_VERSION, EDITOR_MODULE_API_VERSION, type EditorModuleBackgroundTaskDrain, type EditorModuleBackgroundTaskSnapshot, type EditorExtensionPackage, type EditorModuleBeforePublish, type EditorModuleContribution, type EditorModuleLifecycleIssue, type ExtensionPackageId, type ExtensionPackageRegistration, type ModuleId, type ModuleRegistration, type RegisteredModuleCommand } from "./contracts";
import type { RegistryEntry, PackageEntry, OwnerMutation, ModuleActivation } from "./registry/internals";
import { MODULE_ID_PATTERN, EXTENSION_PACKAGE_ID_PATTERN, SEMVER_PATTERN, BACKGROUND_TASK_DRAIN_TIMEOUT_MS, MAX_LIFECYCLE_ISSUES, freezeExtensionPackage, freezeContribution, moduleOwner, ownedContributions, shellContributionMessageKeys, pushOwnerMutation, commitOwnerMutations, rollbackCommittedOwnerMutations, applyBeforePublishGate, disposePreparedActivations, activateModuleLifecycles, activateModuleLifecycle, disposeModuleActivation, sameBackgroundTaskSnapshots, waitForBackgroundTasks, backgroundTaskTimeoutError, moduleDependencyOrder, errorMessage, assertCapabilityList, assertAcyclicDependencies } from "./registry/internals";

export class EditorModuleRegistry {
  readonly revision: DeepReadonly<Ref<number>>;
  readonly lifecycleIssues: DeepReadonly<Ref<readonly EditorModuleLifecycleIssue[]>>;
  readonly backgroundTaskRevision: DeepReadonly<Ref<number>>;

  private readonly entries = new Map<ModuleId, RegistryEntry>();
  private readonly packages = new Map<ExtensionPackageId, PackageEntry>();
  private readonly revisionState = shallowRef(0);
  private readonly lifecycleIssueState = shallowRef<readonly EditorModuleLifecycleIssue[]>([]);
  private readonly backgroundTaskRevisionState = shallowRef(0);
  private lifecycleIssueSequence = 0;
  private backgroundTaskSequence = 0;

  constructor(
    initialModules: readonly EditorModuleContribution[] = [],
    private readonly commandRegistry?: EditorCommandRegistry,
    private readonly localeRegistry?: LocaleRegistry,
    private readonly mapToolRegistry?: MapToolRegistry,
    private readonly scenarioEditorRegistry?: ScenarioEditorRegistry,
    private readonly eventNodeRegistry?: EventNodeRegistry,
    private readonly eventAssetSlotRegistry?: EventAssetSlotRegistry,
    private readonly eventPopupRegionRegistry?: EventPopupRegionRegistry,
    private readonly countryFieldRegistry?: CountryFieldRegistry,
    private readonly shellContributionRegistry?: ShellContributionRegistry,
    private readonly managedResourceExporterRegistry?: ManagedResourceExporterRegistry,
    private readonly armyFieldRegistry?: ArmyFieldRegistry,
    private readonly cardFieldRegistry?: CardFieldRegistry,
    private readonly interfacePanelRegistry?: InterfacePanelRegistry,
    private readonly scenarioRuleRegistry?: ScenarioRuleRegistry,
    private readonly artifactImporterRegistry?: ArtifactImporterRegistry,
    private readonly globalSearchProviderRegistry?: GlobalSearchProviderRegistry,
    private readonly eventInspectorSectionRegistry?: EventInspectorSectionRegistry,
    private readonly eventWorkspaceViewRegistry?: EventWorkspaceViewRegistry,
    private readonly mapContextActionRegistry?: MapContextActionRegistry,
    private readonly scenarioWorkspaceActionRegistry?: ScenarioWorkspaceActionRegistry,
    private readonly campaignWorkspaceViewRegistry?: CampaignWorkspaceViewRegistry
  ) {
    this.revision = readonly(this.revisionState);
    this.lifecycleIssues = readonly(this.lifecycleIssueState);
    this.backgroundTaskRevision = readonly(this.backgroundTaskRevisionState);
    initialModules.forEach((contribution) => this.register(contribution));
  }

  register(contribution: EditorModuleContribution): ModuleRegistration {
    return this.write(contribution, false);
  }

  replace(
    contribution: EditorModuleContribution,
    beforePublish?: EditorModuleBeforePublish
  ): ModuleRegistration {
    return this.write(contribution, true, beforePublish);
  }

  registerPackage(contribution: EditorExtensionPackage): ExtensionPackageRegistration {
    return this.writePackage(contribution, false);
  }

  replacePackage(
    contribution: EditorExtensionPackage,
    beforePublish?: EditorModuleBeforePublish
  ): ExtensionPackageRegistration {
    return this.writePackage(contribution, true, beforePublish);
  }

  unregister(id: ModuleId, beforePublish?: EditorModuleBeforePublish): boolean {
    return this.remove(id, beforePublish);
  }

  unregisterPackage(
    id: ExtensionPackageId,
    beforePublish?: EditorModuleBeforePublish
  ): boolean {
    return this.removePackage(id, beforePublish);
  }

  has(id: ModuleId): boolean {
    return this.entries.has(id);
  }

  hasPackage(id: ExtensionPackageId): boolean {
    return this.packages.has(id);
  }

  get(id: ModuleId): EditorModuleContribution | undefined {
    return this.entries.get(id)?.contribution;
  }

  getGeneration(id: ModuleId): symbol | undefined {
    return this.entries.get(id)?.token;
  }

  getPackage(id: ExtensionPackageId): EditorExtensionPackage | undefined {
    return this.packages.get(id)?.contribution;
  }

  list(): readonly EditorModuleContribution[] {
    return [...this.entries.values()]
      .map((entry) => entry.contribution)
      .sort((left, right) => left.order - right.order || left.label.localeCompare(right.label));
  }

  listPackages(): readonly EditorExtensionPackage[] {
    return [...this.packages.values()]
      .map((entry) => entry.contribution)
      .sort((left, right) => left.id.localeCompare(right.id));
  }

  listCommands(): readonly RegisteredModuleCommand[] {
    return this.list().flatMap((module) =>
      (module.commands ?? []).map((command) => ({ ...command, moduleId: module.id }))
    );
  }

  listBackgroundTasks(
    moduleIds?: readonly ModuleId[]
  ): readonly EditorModuleBackgroundTaskSnapshot[] {
    const selected = moduleIds ? new Set(moduleIds) : null;
    return Object.freeze(
      [...this.entries.values()]
        .filter((entry) => !selected || selected.has(entry.contribution.id))
        .flatMap((entry) =>
          [...(entry.activation?.tasks.values() ?? [])].map((task) => task.snapshot)
        )
        .sort((left, right) =>
          left.startedAt - right.startedAt
          || left.sequence - right.sequence
          || left.moduleId.localeCompare(right.moduleId)
          || left.id.localeCompare(right.id)
        )
    );
  }

  async drainBackgroundTasks(
    moduleIds: readonly ModuleId[],
    expected: readonly EditorModuleBackgroundTaskSnapshot[],
    timeoutMs = BACKGROUND_TASK_DRAIN_TIMEOUT_MS
  ): Promise<EditorModuleBackgroundTaskDrain> {
    if (!Number.isFinite(timeoutMs) || timeoutMs <= 0) {
      throw new Error("模块后台任务退出等待时间必须为正有限数。");
    }
    const current = this.listBackgroundTasks(moduleIds);
    if (!sameBackgroundTaskSnapshots(expected, current)) {
      throw new Error("模块后台任务在退出确认期间已经变化。");
    }

    const selected = new Set(moduleIds);
    const activations = [...this.entries.values()]
      .filter((entry) => selected.has(entry.contribution.id) && entry.activation)
      .map((entry) => entry.activation!);
    for (const activation of activations) activation.acceptingTasks = false;

    let resumed = false;
    const resume = (): void => {
      if (resumed) return;
      resumed = true;
      for (const activation of activations) {
        if (!activation.disposed) activation.acceptingTasks = activation.ready;
      }
    };

    try {
      const pending = activations.flatMap((activation) => [...activation.tasks.values()]);
      for (const task of pending) task.controller.abort();
      await waitForBackgroundTasks(pending, timeoutMs);
      const remaining = activations.flatMap((activation) => [...activation.tasks.values()]);
      if (remaining.length > 0) throw backgroundTaskTimeoutError(remaining, timeoutMs);
    } catch (error) {
      resume();
      throw error;
    }

    return Object.freeze({
      tasks: Object.freeze([...expected]),
      resume
    });
  }

  clearLifecycleIssues(): void {
    if (this.lifecycleIssueState.value.length === 0) return;
    this.lifecycleIssueState.value = [];
  }

  private write(
    source: EditorModuleContribution,
    replace: boolean,
    beforePublish?: EditorModuleBeforePublish
  ): ModuleRegistration {
    this.assertContribution(source);
    if (!replace && this.entries.has(source.id)) {
      throw new Error(`模块 ${source.id} 已注册；热替换必须显式调用 replace。`);
    }
    const currentEntry = this.entries.get(source.id);
    if (currentEntry?.packageId) {
      throw new Error(
        `模块 ${source.id} 属于扩展包 ${currentEntry.packageId}；必须通过 replacePackage 替换整个扩展包。`
      );
    }

    const contribution = freezeContribution(source);
    const graph = this.graphWith(contribution);
    this.assertNavigationGraph(graph);
    this.assertDependencyGraph(graph);
    this.assertCommandGraph(graph);
    const ownerId = moduleOwner(contribution.id);
    const previous = this.entries.get(contribution.id)?.contribution;
    const mutations = this.prepareOwnerMutations(ownerId, contribution, previous);
    commitOwnerMutations(ownerId, mutations);
    let activation: ModuleActivation | undefined;
    try {
      activation = activateModuleLifecycle(
        contribution,
        undefined,
        undefined,
        () => this.bumpBackgroundTaskRevision(),
        () => this.nextBackgroundTaskSequence()
      );
    } catch (error) {
      rollbackCommittedOwnerMutations(ownerId, mutations, error);
    }
    applyBeforePublishGate(
      ownerId,
      mutations,
      beforePublish,
      () => activation ? disposeModuleActivation(activation) : []
    );
    const token = Symbol(contribution.id);
    this.entries.set(contribution.id, { contribution, token, activation });
    this.bumpRevision();
    this.deactivate(currentEntry?.activation, "replace");

    return {
      id: contribution.id,
      dispose: () => {
        const current = this.entries.get(contribution.id);
        if (!current || current.token !== token) return false;
        return this.remove(contribution.id);
      }
    };
  }

  private writePackage(
    source: EditorExtensionPackage,
    replace: boolean,
    beforePublish?: EditorModuleBeforePublish
  ): ExtensionPackageRegistration {
    this.assertPackage(source);
    if (!replace && this.packages.has(source.id)) {
      throw new Error(`扩展包 ${source.id} 已注册；热替换必须显式调用 replacePackage。`);
    }

    const contribution = freezeExtensionPackage(source);
    const previousEntries = new Map<ModuleId, RegistryEntry>();
    const previousGraph = this.graphWith();
    for (const [moduleId, entry] of this.entries) {
      if (entry.packageId === contribution.id) {
        previousEntries.set(moduleId, entry);
      }
    }
    const previousModules = new Map(
      [...previousEntries].map(([moduleId, entry]) => [moduleId, entry.contribution] as const)
    );
    const nextModules = new Map(
      contribution.modules.map((module) => [module.id, module] as const)
    );
    for (const moduleId of nextModules.keys()) {
      const existing = this.entries.get(moduleId);
      if (existing && existing.packageId !== contribution.id) {
        throw new Error(
          existing.packageId
            ? `模块 ${moduleId} 已由扩展包 ${existing.packageId} 注册。`
            : `模块 ${moduleId} 已作为独立模块注册。`
        );
      }
    }

    const graph = new Map<ModuleId, EditorModuleContribution>();
    for (const [moduleId, entry] of this.entries) {
      if (entry.packageId !== contribution.id) graph.set(moduleId, entry.contribution);
    }
    for (const [moduleId, module] of nextModules) graph.set(moduleId, module);
    this.assertNavigationGraph(graph);
    this.assertDependencyGraph(graph);
    this.assertCommandGraph(graph);

    const mutations: OwnerMutation[] = [];
    const changedModuleIds = new Set([
      ...previousModules.keys(),
      ...nextModules.keys()
    ]);
    for (const moduleId of [...changedModuleIds].sort()) {
      mutations.push(
        ...this.prepareOwnerMutations(
          moduleOwner(moduleId),
          nextModules.get(moduleId),
          previousModules.get(moduleId)
        )
      );
    }
    commitOwnerMutations(`extension:${contribution.id}`, mutations);

    let activations: ReadonlyMap<ModuleId, ModuleActivation>;
    try {
      activations = activateModuleLifecycles(
        graph,
        nextModules,
        contribution.id,
        contribution.version,
        () => this.bumpBackgroundTaskRevision(),
        () => this.nextBackgroundTaskSequence()
      );
    } catch (error) {
      rollbackCommittedOwnerMutations(`extension:${contribution.id}`, mutations, error);
    }

    applyBeforePublishGate(
      `extension:${contribution.id}`,
      mutations,
      beforePublish,
      () => disposePreparedActivations(
        activations,
        moduleDependencyOrder(graph).reverse()
      )
    );

    for (const moduleId of previousModules.keys()) this.entries.delete(moduleId);
    const token = Symbol(contribution.id);
    for (const [moduleId, module] of nextModules) {
      this.entries.set(moduleId, {
        contribution: module,
        token,
        packageId: contribution.id,
        activation: activations.get(moduleId)
      });
    }
    this.packages.set(contribution.id, { contribution, token });
    this.bumpRevision();
    this.deactivateEntries(
      previousEntries,
      moduleDependencyOrder(previousGraph).reverse(),
      "replace"
    );

    return {
      id: contribution.id,
      dispose: () => {
        const current = this.packages.get(contribution.id);
        if (!current || current.token !== token) return false;
        return this.removePackage(contribution.id);
      }
    };
  }

  private assertPackage(contribution: EditorExtensionPackage): void {
    if (contribution.apiVersion !== EDITOR_EXTENSION_PACKAGE_API_VERSION) {
      throw new Error(
        `扩展包 ${contribution.id || "<unknown>"} 使用 API v${String(contribution.apiVersion)}，当前仅支持 v${EDITOR_EXTENSION_PACKAGE_API_VERSION}。`
      );
    }
    if (!EXTENSION_PACKAGE_ID_PATTERN.test(contribution.id)) {
      throw new Error(`扩展包 ID ${contribution.id || "<empty>"} 格式无效。`);
    }
    if (!SEMVER_PATTERN.test(contribution.version)) {
      throw new Error(`扩展包 ${contribution.id} 的版本 ${contribution.version || "<empty>"} 不是有效 SemVer。`);
    }
    if (!contribution.label.trim() || !contribution.description.trim()) {
      throw new Error(`扩展包 ${contribution.id} 必须提供非空标签和说明。`);
    }
    if (contribution.modules.length === 0) {
      throw new Error(`扩展包 ${contribution.id} 至少必须提供一个模块。`);
    }
    const moduleIds = new Set<ModuleId>();
    for (const module of contribution.modules) {
      this.assertContribution(module);
      if (moduleIds.has(module.id)) {
        throw new Error(`扩展包 ${contribution.id} 重复声明模块 ${module.id}。`);
      }
      moduleIds.add(module.id);
    }
  }

  private assertContribution(contribution: EditorModuleContribution): void {
    if (contribution.apiVersion !== EDITOR_MODULE_API_VERSION) {
      throw new Error(
        `模块 ${contribution.id || "<unknown>"} 使用 API v${String(contribution.apiVersion)}，当前仅支持 v${EDITOR_MODULE_API_VERSION}。`
      );
    }
    if (!MODULE_ID_PATTERN.test(contribution.id)) {
      throw new Error(`模块 ID ${contribution.id || "<empty>"} 不符合 kebab-case 命名约束。`);
    }
    if (!contribution.label.trim() || !contribution.description.trim()) {
      throw new Error(`模块 ${contribution.id} 必须提供非空标签和说明。`);
    }
    if (!Number.isFinite(contribution.order)) {
      throw new Error(`模块 ${contribution.id} 的排序值必须是有限数。`);
    }
    if (contribution.navigation !== false && typeof contribution.workspace !== "function") {
      throw new Error(`可导航模块 ${contribution.id} 未提供工作区加载器。`);
    }
    if (contribution.workspace !== undefined && typeof contribution.workspace !== "function") {
      throw new Error(`模块 ${contribution.id} 的工作区加载器无效。`);
    }
    if (
      contribution.defaultWorkspace &&
      (contribution.navigation === false || typeof contribution.workspace !== "function")
    ) {
      throw new Error(`默认工作区模块 ${contribution.id} 必须可导航并提供工作区加载器。`);
    }
    if (
      contribution.lifecycle !== undefined &&
      typeof contribution.lifecycle.activate !== "function"
    ) {
      throw new Error(`模块 ${contribution.id} 的生命周期激活器无效。`);
    }

    const commandIds = new Set<string>();
    for (const command of contribution.commands ?? []) {
      if (!command.id.startsWith(`${contribution.id}.`)) {
        throw new Error(`命令 ${command.id} 必须使用模块前缀 ${contribution.id}.。`);
      }
      if (!command.label.trim() || typeof command.run !== "function") {
        throw new Error(`命令 ${command.id} 缺少可执行处理器或标签。`);
      }
      if (commandIds.has(command.id)) {
        throw new Error(`模块 ${contribution.id} 重复声明命令 ${command.id}。`);
      }
      commandIds.add(command.id);
    }

    for (const bundle of contribution.localeMessages ?? []) {
      if (
        bundle.namespace !== contribution.id &&
        !bundle.namespace.startsWith(`${contribution.id}.`)
      ) {
        throw new Error(
          `模块 ${contribution.id} 的语言 namespace ${bundle.namespace} 必须归属于 ${contribution.id}。`
        );
      }
    }

    for (const shellContribution of contribution.shellContributions ?? []) {
      if (!shellContribution.id.startsWith(`${contribution.id}.`)) {
        throw new Error(
          `Shell 贡献 ${shellContribution.id} 必须使用模块前缀 ${contribution.id}.。`
        );
      }
      if (
        shellContribution.kind === "background-service"
        && (contribution.navigation !== false || contribution.workspace !== undefined)
      ) {
        throw new Error(
          `后台服务贡献 ${shellContribution.id} 只能由无导航且不提供工作区的模块提供。`
        );
      }
      for (const key of shellContributionMessageKeys(shellContribution)) {
        if (!key.startsWith(`${contribution.id}.`)) {
          throw new Error(
            `Shell 贡献 ${shellContribution.id} 的本地化键 ${key} 必须属于 ${contribution.id}. namespace。`
          );
        }
      }
    }

    for (const exporter of contribution.managedResourceExporters ?? []) {
      if (!exporter.id.startsWith(`${contribution.id}.`)) {
        throw new Error(
          `受管资源导出器 ${exporter.id} 必须使用模块前缀 ${contribution.id}.。`
        );
      }
    }

    for (const importer of contribution.artifactImporters ?? []) {
      if (!importer.id.startsWith(`${contribution.id}.`)) {
        throw new Error(
          `制品导入器 ${importer.id} 必须使用模块前缀 ${contribution.id}.。`
        );
      }
    }

    for (const panel of contribution.interfacePanels ?? []) {
      if (!panel.id.startsWith(`${contribution.id}.`)) {
        throw new Error(
          `界面面板 ${panel.id} 必须使用模块前缀 ${contribution.id}.。`
        );
      }
    }

    for (const provider of contribution.searchProviders ?? []) {
      if (!provider.id.startsWith(`${contribution.id}.`)) {
        throw new Error(
          `全局搜索 Provider ${provider.id} 必须使用模块前缀 ${contribution.id}.。`
        );
      }
    }

    assertCapabilityList(contribution.id, "提供", contribution.capabilities ?? []);
    assertCapabilityList(contribution.id, "依赖", contribution.requires ?? []);
    const provided = new Set(contribution.capabilities ?? []);
    const selfDependency = (contribution.requires ?? []).find((required) => provided.has(required));
    if (selfDependency) {
      throw new Error(`模块 ${contribution.id} 不能依赖自身提供的能力 ${selfDependency}。`);
    }
  }

  private assertCommandGraph(
    graph: ReadonlyMap<ModuleId, EditorModuleContribution>
  ): void {
    const owners = new Map<string, ModuleId>();
    for (const [moduleId, contribution] of graph) {
      const commands = ownedContributions(
        contribution,
        Boolean(this.commandRegistry)
      ).commands;
      for (const command of commands) {
        const existing = owners.get(command.id);
        if (existing === moduleId) {
          throw new Error(`模块 ${moduleId} 重复声明命令 ${command.id}。`);
        }
        if (existing) {
          throw new Error(`命令 ${command.id} 已由模块 ${existing} 注册。`);
        }
        owners.set(command.id, moduleId);
      }
    }

    const currentModuleCommandIds = new Set(
      [...this.entries.values()].flatMap((entry) =>
        ownedContributions(entry.contribution, Boolean(this.commandRegistry))
          .commands
          .map((command) => command.id)
      )
    );
    const availableCommandIds = new Set(
      (this.commandRegistry?.list() ?? [])
        .map((command) => command.id)
        .filter((commandId) => !currentModuleCommandIds.has(commandId))
    );
    for (const commandId of owners.keys()) availableCommandIds.add(commandId);
    for (const [moduleId, contribution] of graph) {
      for (const shellContribution of contribution.shellContributions ?? []) {
        if (
          shellContribution.kind === "toolbar-action" &&
          !availableCommandIds.has(shellContribution.commandId)
        ) {
          throw new Error(
            `模块 ${moduleId} 的工具栏贡献 ${shellContribution.id} 引用了未注册命令 ${shellContribution.commandId}。`
          );
        }
      }
    }
  }

  private remove(id: ModuleId, beforePublish?: EditorModuleBeforePublish): boolean {
    const current = this.entries.get(id);
    if (!current) return false;
    if (current.packageId) {
      throw new Error(
        `模块 ${id} 属于扩展包 ${current.packageId}；必须通过 unregisterPackage 卸载整个扩展包。`
      );
    }
    const graph = this.graphWith();
    graph.delete(id);
    this.assertNavigationGraph(graph);
    this.assertDependencyGraph(graph);
    this.assertCommandGraph(graph);
    const ownerId = moduleOwner(id);
    const mutations = this.prepareOwnerMutations(ownerId, undefined, current.contribution);
    commitOwnerMutations(ownerId, mutations);
    applyBeforePublishGate(ownerId, mutations, beforePublish);
    this.entries.delete(id);
    this.bumpRevision();
    this.deactivate(current.activation, "unregister");
    return true;
  }

  private removePackage(
    id: ExtensionPackageId,
    beforePublish?: EditorModuleBeforePublish
  ): boolean {
    if (!this.packages.has(id)) return false;
    const previousEntries = new Map<ModuleId, RegistryEntry>();
    const previousModules = new Map<ModuleId, EditorModuleContribution>();
    const previousGraph = this.graphWith();
    const graph = new Map<ModuleId, EditorModuleContribution>();
    for (const [moduleId, entry] of this.entries) {
      if (entry.packageId === id) {
        previousEntries.set(moduleId, entry);
        previousModules.set(moduleId, entry.contribution);
      } else {
        graph.set(moduleId, entry.contribution);
      }
    }
    this.assertNavigationGraph(graph);
    this.assertDependencyGraph(graph);
    this.assertCommandGraph(graph);

    const mutations: OwnerMutation[] = [];
    for (const [moduleId, previous] of [...previousModules.entries()].sort(([left], [right]) =>
      left.localeCompare(right)
    )) {
      mutations.push(
        ...this.prepareOwnerMutations(moduleOwner(moduleId), undefined, previous)
      );
    }
    commitOwnerMutations(`extension:${id}`, mutations);
    applyBeforePublishGate(`extension:${id}`, mutations, beforePublish);
    for (const moduleId of previousModules.keys()) this.entries.delete(moduleId);
    this.packages.delete(id);
    this.bumpRevision();
    this.deactivateEntries(
      previousEntries,
      moduleDependencyOrder(previousGraph).reverse(),
      "unregister"
    );
    return true;
  }

  private graphWith(
    candidate?: EditorModuleContribution
  ): Map<ModuleId, EditorModuleContribution> {
    const graph = new Map<ModuleId, EditorModuleContribution>();
    for (const [id, entry] of this.entries) graph.set(id, entry.contribution);
    if (candidate) graph.set(candidate.id, candidate);
    return graph;
  }

  private assertDependencyGraph(
    graph: ReadonlyMap<ModuleId, EditorModuleContribution>
  ): void {
    const providers = new Map<string, ModuleId>();
    for (const [moduleId, contribution] of graph) {
      for (const capability of contribution.capabilities ?? []) {
        const existing = providers.get(capability);
        if (existing && existing !== moduleId) {
          throw new Error(
            `能力 ${capability} 已由模块 ${existing} 提供，模块 ${moduleId} 不能重复提供。`
          );
        }
        providers.set(capability, moduleId);
      }
    }

    const dependencies = new Map<ModuleId, ModuleId[]>();
    for (const [moduleId, contribution] of graph) {
      const requiredProviders: ModuleId[] = [];
      for (const capability of contribution.requires ?? []) {
        const provider = providers.get(capability);
        if (!provider) {
          throw new Error(`模块 ${moduleId} 缺少能力依赖 ${capability}。`);
        }
        if (provider === moduleId) {
          throw new Error(`模块 ${moduleId} 不能通过自身满足能力依赖 ${capability}。`);
        }
        requiredProviders.push(provider);
      }
      dependencies.set(moduleId, requiredProviders);
    }
    assertAcyclicDependencies(dependencies);
  }

  private assertNavigationGraph(
    graph: ReadonlyMap<ModuleId, EditorModuleContribution>
  ): void {
    const defaults = [...graph.values()].filter((module) => module.defaultWorkspace);
    if (defaults.length <= 1) return;
    throw new Error(
      `默认工作区只能有一个，当前由 ${defaults.map((module) => module.id).sort().join("、")} 重复声明。`
    );
  }

  private prepareOwnerMutations(
    ownerId: string,
    nextModule?: EditorModuleContribution,
    previousModule?: EditorModuleContribution
  ): readonly OwnerMutation[] {
    const includeGeneratedCommands = Boolean(this.commandRegistry);
    const next = ownedContributions(nextModule, includeGeneratedCommands);
    const previous = ownedContributions(previousModule, includeGeneratedCommands);
    const mutations: OwnerMutation[] = [];

    pushOwnerMutation(
      mutations,
      "EditorCommandRegistry",
      this.commandRegistry,
      ownerId,
      next.commands,
      previous.commands,
      next.commands.length > 0 || previous.commands.length > 0
        ? `模块 ${nextModule?.id ?? previousModule?.id ?? ownerId} 提供命令，但模块注册表未配置 EditorCommandRegistry。`
        : undefined
    );
    pushOwnerMutation(
      mutations,
      "LocaleRegistry",
      this.localeRegistry,
      ownerId,
      next.localeMessages,
      previous.localeMessages,
      next.localeMessages.length > 0 || previous.localeMessages.length > 0
        ? `模块 ${nextModule?.id ?? previousModule?.id ?? ownerId} 提供语言消息，但模块注册表未配置 LocaleRegistry。`
        : undefined
    );
    pushOwnerMutation(
      mutations,
      "MapToolRegistry",
      this.mapToolRegistry,
      ownerId,
      next.mapTools,
      previous.mapTools,
      next.mapTools.length > 0 || previous.mapTools.length > 0
        ? `模块 ${nextModule?.id ?? previousModule?.id ?? ownerId} 提供地图工具，但模块注册表未配置 MapToolRegistry。`
        : undefined
    );
    pushOwnerMutation(
      mutations,
      "MapContextActionRegistry",
      this.mapContextActionRegistry,
      ownerId,
      next.mapContextActions,
      previous.mapContextActions,
      next.mapContextActions.length > 0 || previous.mapContextActions.length > 0
        ? `模块 ${nextModule?.id ?? previousModule?.id ?? ownerId} 提供地图上下文动作，但模块注册表未配置 MapContextActionRegistry。`
        : undefined
    );
    pushOwnerMutation(
      mutations,
      "ScenarioEditorRegistry",
      this.scenarioEditorRegistry,
      ownerId,
      next.scenarioEditors,
      previous.scenarioEditors,
      next.scenarioEditors.length > 0 || previous.scenarioEditors.length > 0
        ? `模块 ${nextModule?.id ?? previousModule?.id ?? ownerId} 提供场景编辑贡献，但模块注册表未配置 ScenarioEditorRegistry。`
        : undefined
    );
    pushOwnerMutation(
      mutations,
      "ScenarioRuleRegistry",
      this.scenarioRuleRegistry,
      ownerId,
      next.scenarioRules,
      previous.scenarioRules,
      next.scenarioRules.length > 0 || previous.scenarioRules.length > 0
        ? `模块 ${nextModule?.id ?? previousModule?.id ?? ownerId} 提供场景规则贡献，但模块注册表未配置 ScenarioRuleRegistry。`
        : undefined
    );
    pushOwnerMutation(
      mutations,
      "ScenarioWorkspaceActionRegistry",
      this.scenarioWorkspaceActionRegistry,
      ownerId,
      next.scenarioWorkspaceActions,
      previous.scenarioWorkspaceActions,
      next.scenarioWorkspaceActions.length > 0
        || previous.scenarioWorkspaceActions.length > 0
        ? `模块 ${nextModule?.id ?? previousModule?.id ?? ownerId} 提供场景工作区动作，但模块注册表未配置 ScenarioWorkspaceActionRegistry。`
        : undefined
    );
    pushOwnerMutation(
      mutations,
      "EventNodeRegistry",
      this.eventNodeRegistry,
      ownerId,
      next.eventNodes,
      previous.eventNodes,
      next.eventNodes.length > 0 || previous.eventNodes.length > 0
        ? `模块 ${nextModule?.id ?? previousModule?.id ?? ownerId} 提供事件节点贡献，但模块注册表未配置 EventNodeRegistry。`
        : undefined
    );
    pushOwnerMutation(
      mutations,
      "EventAssetSlotRegistry",
      this.eventAssetSlotRegistry,
      ownerId,
      next.eventAssetSlots,
      previous.eventAssetSlots,
      next.eventAssetSlots.length > 0 || previous.eventAssetSlots.length > 0
        ? `模块 ${nextModule?.id ?? previousModule?.id ?? ownerId} 提供事件资产槽位，但模块注册表未配置 EventAssetSlotRegistry。`
        : undefined
    );
    pushOwnerMutation(
      mutations,
      "EventPopupRegionRegistry",
      this.eventPopupRegionRegistry,
      ownerId,
      next.eventPopupRegions,
      previous.eventPopupRegions,
      next.eventPopupRegions.length > 0 || previous.eventPopupRegions.length > 0
        ? `模块 ${nextModule?.id ?? previousModule?.id ?? ownerId} 提供事件弹窗区域，但模块注册表未配置 EventPopupRegionRegistry。`
        : undefined
    );
    pushOwnerMutation(
      mutations,
      "EventInspectorSectionRegistry",
      this.eventInspectorSectionRegistry,
      ownerId,
      next.eventInspectorSections,
      previous.eventInspectorSections,
      next.eventInspectorSections.length > 0 || previous.eventInspectorSections.length > 0
        ? `模块 ${nextModule?.id ?? previousModule?.id ?? ownerId} 提供事件详情贡献，但模块注册表未配置 EventInspectorSectionRegistry。`
        : undefined
    );
    pushOwnerMutation(
      mutations,
      "EventWorkspaceViewRegistry",
      this.eventWorkspaceViewRegistry,
      ownerId,
      next.eventWorkspaceViews,
      previous.eventWorkspaceViews,
      next.eventWorkspaceViews.length > 0 || previous.eventWorkspaceViews.length > 0
        ? `模块 ${nextModule?.id ?? previousModule?.id ?? ownerId} 提供事件工作区视图，但模块注册表未配置 EventWorkspaceViewRegistry。`
        : undefined
    );
    pushOwnerMutation(
      mutations,
      "CountryFieldRegistry",
      this.countryFieldRegistry,
      ownerId,
      next.countryFields,
      previous.countryFields,
      next.countryFields.length > 0 || previous.countryFields.length > 0
        ? `模块 ${nextModule?.id ?? previousModule?.id ?? ownerId} 提供国家字段贡献，但模块注册表未配置 CountryFieldRegistry。`
        : undefined
    );
    pushOwnerMutation(
      mutations,
      "ArmyFieldRegistry",
      this.armyFieldRegistry,
      ownerId,
      next.armyFields,
      previous.armyFields,
      next.armyFields.length > 0 || previous.armyFields.length > 0
        ? `模块 ${nextModule?.id ?? previousModule?.id ?? ownerId} 提供兵种字段贡献，但模块注册表未配置 ArmyFieldRegistry。`
        : undefined
    );
    pushOwnerMutation(
      mutations,
      "CardFieldRegistry",
      this.cardFieldRegistry,
      ownerId,
      next.cardFields,
      previous.cardFields,
      next.cardFields.length > 0 || previous.cardFields.length > 0
        ? `模块 ${nextModule?.id ?? previousModule?.id ?? ownerId} 提供卡片字段贡献，但模块注册表未配置 CardFieldRegistry。`
        : undefined
    );
    pushOwnerMutation(
      mutations,
      "ShellContributionRegistry",
      this.shellContributionRegistry,
      ownerId,
      next.shellContributions,
      previous.shellContributions,
      next.shellContributions.length > 0 || previous.shellContributions.length > 0
        ? `模块 ${nextModule?.id ?? previousModule?.id ?? ownerId} 提供 Shell 贡献，但模块注册表未配置 ShellContributionRegistry。`
        : undefined
    );
    pushOwnerMutation(
      mutations,
      "ManagedResourceExporterRegistry",
      this.managedResourceExporterRegistry,
      ownerId,
      next.managedResourceExporters,
      previous.managedResourceExporters,
      next.managedResourceExporters.length > 0 || previous.managedResourceExporters.length > 0
        ? `模块 ${nextModule?.id ?? previousModule?.id ?? ownerId} 提供受管资源导出器，但模块注册表未配置 ManagedResourceExporterRegistry。`
        : undefined
    );
    pushOwnerMutation(
      mutations,
      "ArtifactImporterRegistry",
      this.artifactImporterRegistry,
      ownerId,
      next.artifactImporters,
      previous.artifactImporters,
      next.artifactImporters.length > 0 || previous.artifactImporters.length > 0
        ? `模块 ${nextModule?.id ?? previousModule?.id ?? ownerId} 提供制品导入器，但模块注册表未配置 ArtifactImporterRegistry。`
        : undefined
    );
    pushOwnerMutation(
      mutations,
      "InterfacePanelRegistry",
      this.interfacePanelRegistry,
      ownerId,
      next.interfacePanels,
      previous.interfacePanels,
      next.interfacePanels.length > 0 || previous.interfacePanels.length > 0
        ? `模块 ${nextModule?.id ?? previousModule?.id ?? ownerId} 提供界面面板，但模块注册表未配置 InterfacePanelRegistry。`
        : undefined
    );
    pushOwnerMutation(
      mutations,
      "GlobalSearchProviderRegistry",
      this.globalSearchProviderRegistry,
      ownerId,
      next.searchProviders,
      previous.searchProviders,
      next.searchProviders.length > 0 || previous.searchProviders.length > 0
        ? `模块 ${nextModule?.id ?? previousModule?.id ?? ownerId} 提供全局搜索 Provider，但模块注册表未配置 GlobalSearchProviderRegistry。`
        : undefined
    );
    pushOwnerMutation(
      mutations,
      "CampaignWorkspaceViewRegistry",
      this.campaignWorkspaceViewRegistry,
      ownerId,
      next.campaignViews,
      previous.campaignViews,
      next.campaignViews.length > 0 || previous.campaignViews.length > 0
        ? `模块 ${nextModule?.id ?? previousModule?.id ?? ownerId} 提供 Campaign 子工作区，但模块注册表未配置 CampaignWorkspaceViewRegistry。`
        : undefined
    );

    return mutations;
  }

  private bumpRevision(): void {
    this.revisionState.value += 1;
  }

  private bumpBackgroundTaskRevision(): void {
    this.backgroundTaskRevisionState.value += 1;
  }

  private nextBackgroundTaskSequence(): number {
    this.backgroundTaskSequence = this.backgroundTaskSequence >= Number.MAX_SAFE_INTEGER
      ? 1
      : this.backgroundTaskSequence + 1;
    return this.backgroundTaskSequence;
  }

  private deactivate(
    activation: ModuleActivation | undefined,
    reason: EditorModuleLifecycleIssue["reason"]
  ): void {
    if (!activation) return;
    const hadBackgroundTasks = activation.tasks.size > 0;
    for (const error of disposeModuleActivation(activation)) {
      const issue = Object.freeze({
        id: ++this.lifecycleIssueSequence,
        moduleId: activation.moduleId,
        ownerId: activation.ownerId,
        packageId: activation.packageId,
        phase: "deactivate" as const,
        reason,
        message: errorMessage(error)
      });
      this.lifecycleIssueState.value = Object.freeze(
        [...this.lifecycleIssueState.value, issue].slice(-MAX_LIFECYCLE_ISSUES)
      );
    }
    if (hadBackgroundTasks) this.bumpBackgroundTaskRevision();
  }

  private deactivateEntries(
    entries: ReadonlyMap<ModuleId, RegistryEntry>,
    order: readonly ModuleId[],
    reason: EditorModuleLifecycleIssue["reason"]
  ): void {
    for (const moduleId of order) {
      this.deactivate(entries.get(moduleId)?.activation, reason);
    }
  }
}
