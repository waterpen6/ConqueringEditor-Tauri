import type { ArmyFieldContribution } from "../../army-fields";
import type { ArtifactImporterContribution } from "../../artifact-importers";
import type { CardFieldContribution } from "../../card-fields";
import type { CampaignWorkspaceViewContribution } from "../../campaign-views";
import { EDITOR_COMMAND_API_VERSION, type EditorCommandContribution } from "../../commands";
import type { CountryFieldContribution } from "../../country-fields";
import type { EventAssetSlotContribution } from "../../event-assets";
import type { EventInspectorSectionContribution } from "../../event-inspectors";
import type { EventWorkspaceViewContribution } from "../../event-workspace-views";
import type { EventNodeContribution } from "../../event-nodes";
import type { EventPopupRegionContribution } from "../../event-popup";
import type { LocaleMessageBundleContribution } from "../../i18n";
import type { InterfacePanelContribution } from "../../interface-panels";
import type { ManagedResourceExporterContribution } from "../../managed-resource-exporters";
import type { MapContextActionContribution } from "../../map-context-actions";
import type { MapToolContribution } from "../../map-tools";
import type { ScenarioEditorContribution } from "../../scenario-editors";
import type { ScenarioRuleContribution } from "../../scenario-rules";
import type { ScenarioWorkspaceActionContribution } from "../../scenario-workspace-actions";
import type { GlobalSearchProviderContribution } from "../../search-providers";
import type { ShellContribution } from "../../shell-contributions";
import { type EditorModuleBackgroundTaskDescriptor, type EditorModuleBackgroundTaskSnapshot, type EditorExtensionPackage, type EditorModuleBeforePublish, type EditorModuleCommand, type EditorModuleContribution, type EditorModuleDisposer, type EditorModuleLifecycleContext, type ExtensionPackageId, type ModuleId } from "../contracts";
import { generatedEditorCommands } from "./generated-commands";

export interface RegistryEntry {
  contribution: EditorModuleContribution;
  token: symbol;
  packageId?: ExtensionPackageId;
  activation?: ModuleActivation;
}

export interface PackageEntry {
  contribution: EditorExtensionPackage;
  token: symbol;
}

export interface OwnerRegistry<T> {
  validateOwner(ownerId: string, contributions: readonly T[]): void;
  replaceOwner(ownerId: string, contributions: readonly T[]): void;
}

export interface OwnerMutation {
  readonly registryName: string;
  apply(): void;
  rollback(): void;
}

export interface OwnedModuleContributions {
  readonly commands: readonly EditorCommandContribution[];
  readonly localeMessages: readonly LocaleMessageBundleContribution[];
  readonly mapTools: readonly MapToolContribution[];
  readonly mapContextActions: readonly MapContextActionContribution[];
  readonly scenarioEditors: readonly ScenarioEditorContribution[];
  readonly scenarioRules: readonly ScenarioRuleContribution[];
  readonly scenarioWorkspaceActions: readonly ScenarioWorkspaceActionContribution[];
  readonly eventNodes: readonly EventNodeContribution[];
  readonly eventAssetSlots: readonly EventAssetSlotContribution[];
  readonly eventPopupRegions: readonly EventPopupRegionContribution[];
  readonly eventInspectorSections: readonly EventInspectorSectionContribution[];
  readonly eventWorkspaceViews: readonly EventWorkspaceViewContribution[];
  readonly countryFields: readonly CountryFieldContribution[];
  readonly armyFields: readonly ArmyFieldContribution[];
  readonly cardFields: readonly CardFieldContribution[];
  readonly campaignViews: readonly CampaignWorkspaceViewContribution[];
  readonly shellContributions: readonly ShellContribution[];
  readonly managedResourceExporters: readonly ManagedResourceExporterContribution[];
  readonly artifactImporters: readonly ArtifactImporterContribution[];
  readonly interfacePanels: readonly InterfacePanelContribution[];
  readonly searchProviders: readonly GlobalSearchProviderContribution[];
}

export interface ModuleActivation {
  readonly moduleId: ModuleId;
  readonly ownerId: string;
  readonly packageId?: ExtensionPackageId;
  readonly controller: AbortController;
  readonly disposers: EditorModuleDisposer[];
  readonly tasks: Map<string, ModuleBackgroundTask>;
  readonly onTasksChanged: () => void;
  ready: boolean;
  acceptingTasks: boolean;
  disposed: boolean;
}

export interface ModuleBackgroundTask {
  readonly snapshot: EditorModuleBackgroundTaskSnapshot;
  readonly controller: AbortController;
  promise: Promise<unknown>;
  settled: boolean;
}

export const MODULE_ID_PATTERN = /^[a-z][a-z0-9]*(?:-[a-z0-9]+)*$/;
export const EXTENSION_PACKAGE_ID_PATTERN = /^[a-z][a-z0-9]*(?:[.-][a-z0-9]+)*$/;
export const BACKGROUND_TASK_ID_PATTERN = /^[a-z][a-z0-9]*(?:[.-][a-z0-9]+)*$/;
export const SEMVER_PATTERN = /^(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)(?:-[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*)?(?:\+[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*)?$/;
export const CAPABILITY_PATTERN = /^[a-z][a-z0-9-]*(?:\.[a-z0-9][a-z0-9-]*)+$/;
export const BACKGROUND_TASK_DRAIN_TIMEOUT_MS = 5_000;
export const MAX_LIFECYCLE_ISSUES = 50;

export function freezeExtensionPackage(source: EditorExtensionPackage): EditorExtensionPackage {
  return Object.freeze({
    ...source,
    modules: Object.freeze(source.modules.map(freezeContribution))
  });
}

export function freezeContribution(source: EditorModuleContribution): EditorModuleContribution {
  const commands = source.commands?.map((command) => freezeCommand(command));
  const localeMessages = source.localeMessages?.map(freezeLocaleMessages);
  const mapTools = source.mapTools?.map(freezeMapTool);
  const mapContextActions = source.mapContextActions?.map(freezeMapContextAction);
  const scenarioEditors = source.scenarioEditors?.map(freezeScenarioEditor);
  const scenarioRules = source.scenarioRules?.map(freezeScenarioRule);
  const scenarioWorkspaceActions = source.scenarioWorkspaceActions?.map(
    freezeScenarioWorkspaceAction
  );
  const eventNodes = source.eventNodes?.map(freezeEventNode);
  const eventAssetSlots = source.eventAssetSlots?.map(freezeEventAssetSlot);
  const eventPopupRegions = source.eventPopupRegions?.map(freezeEventPopupRegion);
  const eventInspectorSections = source.eventInspectorSections?.map(
    freezeEventInspectorSection
  );
  const eventWorkspaceViews = source.eventWorkspaceViews?.map(freezeEventWorkspaceView);
  const countryFields = source.countryFields?.map(freezeCountryField);
  const armyFields = source.armyFields?.map(freezeArmyField);
  const cardFields = source.cardFields?.map(freezeCardField);
  const campaignViews = source.campaignViews?.map(freezeCampaignView);
  const shellContributions = source.shellContributions?.map(freezeShellContribution);
  const managedResourceExporters = source.managedResourceExporters?.map(
    freezeManagedResourceExporter
  );
  const artifactImporters = source.artifactImporters?.map(freezeArtifactImporter);
  const interfacePanels = source.interfacePanels?.map(freezeInterfacePanel);
  const searchProviders = source.searchProviders?.map(freezeSearchProvider);
  return Object.freeze({
    ...source,
    workspaceProps: source.workspaceProps ? Object.freeze({ ...source.workspaceProps }) : undefined,
    commands: commands ? Object.freeze(commands) : undefined,
    localeMessages: localeMessages ? Object.freeze(localeMessages) : undefined,
    mapTools: mapTools ? Object.freeze(mapTools) : undefined,
    mapContextActions: mapContextActions ? Object.freeze(mapContextActions) : undefined,
    scenarioEditors: scenarioEditors ? Object.freeze(scenarioEditors) : undefined,
    scenarioRules: scenarioRules ? Object.freeze(scenarioRules) : undefined,
    scenarioWorkspaceActions: scenarioWorkspaceActions
      ? Object.freeze(scenarioWorkspaceActions)
      : undefined,
    eventNodes: eventNodes ? Object.freeze(eventNodes) : undefined,
    eventAssetSlots: eventAssetSlots ? Object.freeze(eventAssetSlots) : undefined,
    eventPopupRegions: eventPopupRegions ? Object.freeze(eventPopupRegions) : undefined,
    eventInspectorSections: eventInspectorSections
      ? Object.freeze(eventInspectorSections)
      : undefined,
    eventWorkspaceViews: eventWorkspaceViews ? Object.freeze(eventWorkspaceViews) : undefined,
    countryFields: countryFields ? Object.freeze(countryFields) : undefined,
    armyFields: armyFields ? Object.freeze(armyFields) : undefined,
    cardFields: cardFields ? Object.freeze(cardFields) : undefined,
    campaignViews: campaignViews ? Object.freeze(campaignViews) : undefined,
    shellContributions: shellContributions ? Object.freeze(shellContributions) : undefined,
    managedResourceExporters: managedResourceExporters
      ? Object.freeze(managedResourceExporters)
      : undefined,
    artifactImporters: artifactImporters ? Object.freeze(artifactImporters) : undefined,
    interfacePanels: interfacePanels ? Object.freeze(interfacePanels) : undefined,
    searchProviders: searchProviders ? Object.freeze(searchProviders) : undefined,
    lifecycle: source.lifecycle ? Object.freeze({ ...source.lifecycle }) : undefined,
    capabilities: source.capabilities ? Object.freeze([...source.capabilities]) : undefined,
    requires: source.requires ? Object.freeze([...source.requires]) : undefined
  });
}

export function freezeEventNode(contribution: EventNodeContribution): EventNodeContribution {
  return Object.freeze({
    ...contribution,
    fields: Object.freeze(
      contribution.fields.map((field) =>
        Object.freeze({
          ...field,
          options: field.options
            ? Object.freeze(field.options.map((option) => Object.freeze({ ...option })))
            : undefined,
          visibleWhen: field.visibleWhen
            ? Object.freeze({ ...field.visibleWhen })
            : undefined
        })
      )
    ),
    defaults: contribution.defaults
      ? Object.freeze({ ...contribution.defaults })
      : undefined,
    localeMessages: contribution.localeMessages
      ? Object.freeze(contribution.localeMessages.map(freezeLocaleMessages))
      : undefined
  });
}

export function freezeEventAssetSlot(
  contribution: EventAssetSlotContribution
): EventAssetSlotContribution {
  return Object.freeze({
    ...contribution,
    acceptedKinds: Object.freeze([...contribution.acceptedKinds]),
    extensions: Object.freeze([...contribution.extensions]),
    localeMessages: contribution.localeMessages
      ? Object.freeze(contribution.localeMessages.map(freezeLocaleMessages))
      : undefined
  });
}

export function freezeEventPopupRegion(
  contribution: EventPopupRegionContribution
): EventPopupRegionContribution {
  return Object.freeze({
    ...contribution,
    activeModes: Object.freeze([...contribution.activeModes]),
    localeMessages: contribution.localeMessages
      ? Object.freeze(contribution.localeMessages.map(freezeLocaleMessages))
      : undefined
  });
}

export function freezeEventInspectorSection(
  contribution: EventInspectorSectionContribution
): EventInspectorSectionContribution {
  return Object.freeze({
    ...contribution,
    localeMessages: contribution.localeMessages
      ? Object.freeze(contribution.localeMessages.map(freezeLocaleMessages))
      : undefined
  });
}

export function freezeEventWorkspaceView(
  contribution: EventWorkspaceViewContribution
): EventWorkspaceViewContribution {
  return Object.freeze({
    ...contribution,
    localeMessages: contribution.localeMessages
      ? Object.freeze(contribution.localeMessages.map(freezeLocaleMessages))
      : undefined
  });
}

export function freezeScenarioEditor(
  contribution: ScenarioEditorContribution
): ScenarioEditorContribution {
  return Object.freeze({
    ...contribution,
    localeMessages: contribution.localeMessages
      ? Object.freeze(contribution.localeMessages.map(freezeLocaleMessages))
      : undefined
  });
}

export function freezeScenarioRule(contribution: ScenarioRuleContribution): ScenarioRuleContribution {
  return Object.freeze({
    ...contribution,
    localeMessages: contribution.localeMessages
      ? Object.freeze(contribution.localeMessages.map(freezeLocaleMessages))
      : undefined
  });
}

export function freezeScenarioWorkspaceAction(
  contribution: ScenarioWorkspaceActionContribution
): ScenarioWorkspaceActionContribution {
  return Object.freeze({
    ...contribution,
    localeMessages: contribution.localeMessages
      ? Object.freeze(contribution.localeMessages.map(freezeLocaleMessages))
      : undefined
  });
}

export function freezeCountryField(
  contribution: CountryFieldContribution
): CountryFieldContribution {
  return Object.freeze({
    ...contribution,
    options: contribution.options
      ? Object.freeze(contribution.options.map((option) => Object.freeze({ ...option })))
      : undefined,
    localeMessages: contribution.localeMessages
      ? Object.freeze(contribution.localeMessages.map(freezeLocaleMessages))
      : undefined
  });
}

export function freezeArmyField(contribution: ArmyFieldContribution): ArmyFieldContribution {
  return Object.freeze({
    ...contribution,
    binding: Object.freeze({
      ...contribution.binding,
      ...(contribution.binding.kind === "attribute" && contribution.binding.mirrors
        ? { mirrors: Object.freeze([...contribution.binding.mirrors]) }
        : {})
    }),
    options: contribution.options
      ? Object.freeze(contribution.options.map((option) => Object.freeze({ ...option })))
      : undefined,
    localeMessages: contribution.localeMessages
      ? Object.freeze(contribution.localeMessages.map(freezeLocaleMessages))
      : undefined
  });
}

export function freezeCardField(contribution: CardFieldContribution): CardFieldContribution {
  return Object.freeze({
    ...contribution,
    binding: Object.freeze({ ...contribution.binding }),
    options: contribution.options
      ? Object.freeze(contribution.options.map((option) => Object.freeze({ ...option })))
      : undefined,
    localeMessages: contribution.localeMessages
      ? Object.freeze(contribution.localeMessages.map(freezeLocaleMessages))
      : undefined
  });
}

export function freezeMapTool(contribution: MapToolContribution): MapToolContribution {
  return Object.freeze({
    ...contribution,
    surfaceKinds: contribution.surfaceKinds
      ? Object.freeze([...contribution.surfaceKinds])
      : undefined,
    scenarioModes: contribution.scenarioModes
      ? Object.freeze([...contribution.scenarioModes])
      : undefined,
    localeMessages: contribution.localeMessages
      ? Object.freeze(contribution.localeMessages.map(freezeLocaleMessages))
      : undefined
  });
}

export function freezeMapContextAction(
  contribution: MapContextActionContribution
): MapContextActionContribution {
  return Object.freeze({
    ...contribution,
    localeMessages: contribution.localeMessages
      ? Object.freeze(contribution.localeMessages.map(freezeLocaleMessages))
      : undefined
  });
}

export function freezeLocaleMessages(
  contribution: LocaleMessageBundleContribution
): LocaleMessageBundleContribution {
  return Object.freeze({
    ...contribution,
    messages: Object.freeze({ ...contribution.messages })
  });
}

export function freezeCommand(command: EditorModuleCommand): EditorModuleCommand {
  return Object.freeze({
    ...command,
    keywords: command.keywords ? Object.freeze([...command.keywords]) : undefined
  });
}

export function freezeShellContribution(contribution: ShellContribution): ShellContribution {
  if (contribution.kind === "toolbar-action") {
    return Object.freeze({
      ...contribution,
      busy: contribution.busy ? Object.freeze({ ...contribution.busy }) : undefined
    });
  }
  return Object.freeze({
    ...contribution,
    componentProps: contribution.componentProps
      ? Object.freeze({ ...contribution.componentProps })
      : undefined
  });
}

export function freezeManagedResourceExporter(
  contribution: ManagedResourceExporterContribution
): ManagedResourceExporterContribution {
  return Object.freeze({
    ...contribution,
    localeMessages: contribution.localeMessages
      ? Object.freeze(contribution.localeMessages.map(freezeLocaleMessages))
      : undefined
  });
}

export function freezeArtifactImporter(
  contribution: ArtifactImporterContribution
): ArtifactImporterContribution {
  return Object.freeze({
    ...contribution,
    sourceKinds: Object.freeze([...contribution.sourceKinds]),
    fileExtensions: Object.freeze([...contribution.fileExtensions]),
    localeMessages: contribution.localeMessages
      ? Object.freeze(contribution.localeMessages.map(freezeLocaleMessages))
      : undefined
  });
}

export function freezeInterfacePanel(
  contribution: InterfacePanelContribution
): InterfacePanelContribution {
  return Object.freeze({
    ...contribution,
    componentProps: contribution.componentProps
      ? Object.freeze({ ...contribution.componentProps })
      : undefined,
    resourceKinds: contribution.resourceKinds
      ? Object.freeze([...contribution.resourceKinds])
      : undefined,
    formats: contribution.formats ? Object.freeze([...contribution.formats]) : undefined,
    localeMessages: contribution.localeMessages
      ? Object.freeze(contribution.localeMessages.map(freezeLocaleMessages))
      : undefined
  });
}

export function freezeSearchProvider(
  contribution: GlobalSearchProviderContribution
): GlobalSearchProviderContribution {
  return Object.freeze({
    ...contribution,
    localeMessages: contribution.localeMessages
      ? Object.freeze(contribution.localeMessages.map(freezeLocaleMessages))
      : undefined
  });
}

export function freezeCampaignView(
  contribution: CampaignWorkspaceViewContribution
): CampaignWorkspaceViewContribution {
  return Object.freeze({
    ...contribution,
    componentProps: contribution.componentProps
      ? Object.freeze({ ...contribution.componentProps })
      : undefined
  });
}

export function moduleOwner(moduleId: ModuleId): string {
  return `module:${moduleId}`;
}

export function ownedContributions(
  contribution?: EditorModuleContribution,
  includeGeneratedCommands = true
): OwnedModuleContributions {
  return {
    commands: contribution
      ? [
          ...(contribution.commands ?? []).map(toEditorCommandContribution),
          ...(includeGeneratedCommands ? generatedEditorCommands(contribution) : [])
        ]
      : [],
    localeMessages: contribution ? allLocaleMessages(contribution) : [],
    mapTools: contribution?.mapTools ?? [],
    mapContextActions: contribution?.mapContextActions ?? [],
    scenarioEditors: contribution?.scenarioEditors ?? [],
    scenarioRules: contribution?.scenarioRules ?? [],
    scenarioWorkspaceActions: contribution?.scenarioWorkspaceActions ?? [],
    eventNodes: contribution?.eventNodes ?? [],
    eventAssetSlots: contribution?.eventAssetSlots ?? [],
    eventPopupRegions: contribution?.eventPopupRegions ?? [],
    eventInspectorSections: contribution?.eventInspectorSections ?? [],
    eventWorkspaceViews: contribution?.eventWorkspaceViews ?? [],
    countryFields: contribution?.countryFields ?? [],
    armyFields: contribution?.armyFields ?? [],
    cardFields: contribution?.cardFields ?? [],
    campaignViews: contribution?.campaignViews ?? [],
    shellContributions: contribution?.shellContributions ?? [],
    managedResourceExporters: contribution?.managedResourceExporters ?? [],
    artifactImporters: contribution?.artifactImporters ?? [],
    interfacePanels: contribution?.interfacePanels ?? [],
    searchProviders: contribution?.searchProviders ?? []
  };
}

export function shellContributionMessageKeys(contribution: ShellContribution): readonly string[] {
  const keys = [contribution.labelKey];
  if (contribution.kind === "toolbar-action") keys.push(contribution.busy?.labelKey);
  if (contribution.kind === "settings-panel") keys.push(contribution.descriptionKey);
  return keys.filter((key): key is string => Boolean(key));
}

export function pushOwnerMutation<T>(
  mutations: OwnerMutation[],
  registryName: string,
  registry: OwnerRegistry<T> | undefined,
  ownerId: string,
  next: readonly T[],
  previous: readonly T[],
  missingRegistryError?: string
): void {
  if (!registry) {
    if (missingRegistryError) throw new Error(missingRegistryError);
    return;
  }

  registry.validateOwner(ownerId, next);
  registry.validateOwner(ownerId, previous);
  mutations.push({
    registryName,
    apply: () => registry.replaceOwner(ownerId, next),
    rollback: () => registry.replaceOwner(ownerId, previous)
  });
}

export function commitOwnerMutations(ownerId: string, mutations: readonly OwnerMutation[]): void {
  const attempted: OwnerMutation[] = [];
  try {
    for (const mutation of mutations) {
      attempted.push(mutation);
      mutation.apply();
    }
  } catch (error) {
    const rollbackErrors: Error[] = [];
    for (const mutation of attempted.reverse()) {
      try {
        mutation.rollback();
      } catch (rollbackError) {
        rollbackErrors.push(
          new Error(
            `${mutation.registryName} 回滚失败：${errorMessage(rollbackError)}`,
            { cause: rollbackError }
          )
        );
      }
    }
    if (rollbackErrors.length > 0) {
      throw new AggregateError(
        [error, ...rollbackErrors],
        `模块 owner ${ownerId} 提交失败且回滚不完整。`
      );
    }
    throw error;
  }
}

export function rollbackCommittedOwnerMutations(
  ownerId: string,
  mutations: readonly OwnerMutation[],
  cause: unknown,
  phase = "激活失败"
): never {
  const rollbackErrors: Error[] = [];
  for (const mutation of [...mutations].reverse()) {
    try {
      mutation.rollback();
    } catch (rollbackError) {
      rollbackErrors.push(
        new Error(
          `${mutation.registryName} 回滚失败：${errorMessage(rollbackError)}`,
          { cause: rollbackError }
        )
      );
    }
  }
  if (rollbackErrors.length > 0) {
    throw new AggregateError(
      [cause, ...rollbackErrors],
      `模块 owner ${ownerId} ${phase}且贡献回滚不完整。`
    );
  }
  throw cause;
}

export function applyBeforePublishGate(
  ownerId: string,
  mutations: readonly OwnerMutation[],
  beforePublish?: EditorModuleBeforePublish,
  disposePrepared: () => readonly Error[] = () => []
): void {
  if (!beforePublish) return;
  try {
    const result: unknown = beforePublish();
    if (isPromiseLike(result)) {
      void Promise.resolve(result).catch(() => undefined);
      throw new Error(`模块 owner ${ownerId} 的发布门禁必须同步完成。`);
    }
  } catch (error) {
    const cleanupErrors = disposePrepared();
    const cause = cleanupErrors.length > 0
      ? new AggregateError(
        [error, ...cleanupErrors],
        `模块 owner ${ownerId} 发布门禁失败且新版本资源清理不完整。`
      )
      : error;
    rollbackCommittedOwnerMutations(ownerId, mutations, cause, "发布门禁失败");
  }
}

export function disposePreparedActivations(
  activations: ReadonlyMap<ModuleId, ModuleActivation>,
  order: readonly ModuleId[]
): readonly Error[] {
  const errors: Error[] = [];
  for (const moduleId of order) {
    const activation = activations.get(moduleId);
    if (activation) errors.push(...disposeModuleActivation(activation));
  }
  return errors;
}

export function activateModuleLifecycles(
  graph: ReadonlyMap<ModuleId, EditorModuleContribution>,
  modules: ReadonlyMap<ModuleId, EditorModuleContribution>,
  packageId: ExtensionPackageId,
  packageVersion: string,
  onTasksChanged: () => void,
  nextTaskSequence: () => number
): ReadonlyMap<ModuleId, ModuleActivation> {
  const activations = new Map<ModuleId, ModuleActivation>();
  const activatedOrder: ModuleId[] = [];
  try {
    for (const moduleId of moduleDependencyOrder(graph)) {
      const contribution = modules.get(moduleId);
      if (!contribution) continue;
      const activation = activateModuleLifecycle(
        contribution,
        packageId,
        packageVersion,
        onTasksChanged,
        nextTaskSequence
      );
      if (!activation) continue;
      activations.set(moduleId, activation);
      activatedOrder.push(moduleId);
    }
    return activations;
  } catch (error) {
    const cleanupErrors: Error[] = [];
    for (const moduleId of activatedOrder.reverse()) {
      cleanupErrors.push(...disposeModuleActivation(activations.get(moduleId)!));
    }
    if (cleanupErrors.length > 0) {
      throw new AggregateError(
        [error, ...cleanupErrors],
        `扩展包 ${packageId} 激活失败且新版本资源清理不完整。`
      );
    }
    throw error;
  }
}

export function activateModuleLifecycle(
  contribution: EditorModuleContribution,
  packageId?: ExtensionPackageId,
  packageVersion?: string,
  onTasksChanged: () => void = () => undefined,
  nextTaskSequence: () => number = (() => {
    let sequence = 0;
    return () => ++sequence;
  })()
): ModuleActivation | undefined {
  if (!contribution.lifecycle) return undefined;

  const ownerId = moduleOwner(contribution.id);
  const activation: ModuleActivation = {
    moduleId: contribution.id,
    ownerId,
    packageId,
    controller: new AbortController(),
    disposers: [],
    tasks: new Map(),
    onTasksChanged,
    ready: false,
    acceptingTasks: false,
    disposed: false
  };
  let acceptingDisposers = true;
  const context: EditorModuleLifecycleContext = Object.freeze({
    moduleId: contribution.id,
    ownerId,
    packageId,
    packageVersion,
    signal: activation.controller.signal,
    onDispose: (disposer: EditorModuleDisposer) => {
      if (!acceptingDisposers) {
        throw new Error(
          `模块 ${contribution.id} 只能在同步 activate 调用期间登记资源清理器。`
        );
      }
      if (typeof disposer !== "function") {
        throw new Error(`模块 ${contribution.id} 登记了无效的资源清理器。`);
      }
      activation.disposers.push(disposer);
    },
    runTask: <T>(
      descriptor: EditorModuleBackgroundTaskDescriptor,
      runner: (signal: AbortSignal) => PromiseLike<T>
    ): Promise<T> => runModuleBackgroundTask(
      activation,
      descriptor,
      runner,
      nextTaskSequence
    )
  });

  try {
    const result: unknown = contribution.lifecycle.activate(context);
    if (isPromiseLike(result)) {
      void Promise.resolve(result).catch(() => undefined);
      throw new Error(
        `模块 ${contribution.id} 的 activate 必须同步完成，不能返回 Promise。`
      );
    }
    if (result !== undefined && typeof result !== "function") {
      throw new Error(`模块 ${contribution.id} 的 activate 返回了无效清理器。`);
    }
    if (typeof result === "function") activation.disposers.push(result as EditorModuleDisposer);
    acceptingDisposers = false;
    activation.ready = true;
    activation.acceptingTasks = true;
    return activation;
  } catch (error) {
    acceptingDisposers = false;
    const cleanupErrors = disposeModuleActivation(activation);
    if (cleanupErrors.length > 0) {
      throw new AggregateError(
        [error, ...cleanupErrors],
        `模块 ${contribution.id} 激活失败且部分资源清理不完整。`
      );
    }
    throw error;
  }
}

export function disposeModuleActivation(activation: ModuleActivation): Error[] {
  if (activation.disposed) return [];
  activation.disposed = true;
  activation.acceptingTasks = false;
  const errors: Error[] = [];
  const activeTasks = [...activation.tasks.values()];
  try {
    activation.controller.abort();
  } catch (error) {
    errors.push(new Error(`中止信号失败：${errorMessage(error)}`, { cause: error }));
  }
  for (const task of activeTasks) {
    try {
      task.controller.abort();
    } catch (error) {
      errors.push(new Error(
        `后台任务 ${task.snapshot.id} 中止失败：${errorMessage(error)}`,
        { cause: error }
      ));
    }
  }
  if (activeTasks.length > 0) {
    errors.push(new Error(
      `模块仍有 ${activeTasks.length} 个后台任务未退出；该卸载绕过了生命周期退出协调。`
    ));
  }
  for (const disposer of [...activation.disposers].reverse()) {
    try {
      disposer();
    } catch (error) {
      errors.push(new Error(`资源清理失败：${errorMessage(error)}`, { cause: error }));
    }
  }
  activation.disposers.length = 0;
  return errors;
}

export function runModuleBackgroundTask<T>(
  activation: ModuleActivation,
  descriptor: EditorModuleBackgroundTaskDescriptor,
  runner: (signal: AbortSignal) => PromiseLike<T>,
  nextTaskSequence: () => number
): Promise<T> {
  if (!activation.ready) {
    throw new Error(
      `模块 ${activation.moduleId} 只能在同步 activate 成功后启动后台任务。`
    );
  }
  if (activation.disposed || !activation.acceptingTasks) {
    throw new Error(`模块 ${activation.moduleId} 正在退出，不能启动新的后台任务。`);
  }
  if (!BACKGROUND_TASK_ID_PATTERN.test(descriptor.id)) {
    throw new Error(
      `模块 ${activation.moduleId} 的后台任务 ID ${descriptor.id || "<empty>"} 格式无效。`
    );
  }
  if (!descriptor.label.trim()) {
    throw new Error(`模块 ${activation.moduleId} 的后台任务 ${descriptor.id} 缺少标签。`);
  }
  if (descriptor.labelKey !== undefined && !descriptor.labelKey.trim()) {
    throw new Error(`模块 ${activation.moduleId} 的后台任务 ${descriptor.id} 标签键无效。`);
  }
  if (typeof runner !== "function") {
    throw new Error(`模块 ${activation.moduleId} 的后台任务 ${descriptor.id} runner 无效。`);
  }
  if (activation.tasks.has(descriptor.id)) {
    throw new Error(`模块 ${activation.moduleId} 的后台任务 ${descriptor.id} 已在运行。`);
  }

  const controller = new AbortController();
  const snapshot: EditorModuleBackgroundTaskSnapshot = Object.freeze({
    id: descriptor.id,
    label: descriptor.label,
    ...(descriptor.labelKey ? { labelKey: descriptor.labelKey } : {}),
    sequence: nextTaskSequence(),
    moduleId: activation.moduleId,
    ownerId: activation.ownerId,
    ...(activation.packageId ? { packageId: activation.packageId } : {}),
    startedAt: Date.now()
  });
  const task: ModuleBackgroundTask = {
    snapshot,
    controller,
    promise: Promise.resolve(),
    settled: false
  };
  activation.tasks.set(descriptor.id, task);
  activation.onTasksChanged();

  let result: Promise<T>;
  try {
    const pending = runner(controller.signal);
    if (!isPromiseLike(pending)) {
      throw new Error(
        `模块 ${activation.moduleId} 的后台任务 ${descriptor.id} 必须返回 Promise。`
      );
    }
    result = Promise.resolve(pending);
  } catch (error) {
    result = Promise.reject(error);
  }

  const tracked = result.finally(() => {
    task.settled = true;
    if (activation.tasks.get(descriptor.id) !== task) return;
    activation.tasks.delete(descriptor.id);
    activation.onTasksChanged();
  });
  task.promise = tracked;
  void tracked.catch(() => undefined);
  return tracked;
}

export function sameBackgroundTaskSnapshots(
  left: readonly EditorModuleBackgroundTaskSnapshot[],
  right: readonly EditorModuleBackgroundTaskSnapshot[]
): boolean {
  return left.length === right.length && left.every((task, index) => {
    const candidate = right[index];
    return candidate !== undefined
      && task.sequence === candidate.sequence
      && task.moduleId === candidate.moduleId
      && task.ownerId === candidate.ownerId
      && task.id === candidate.id;
  });
}

export async function waitForBackgroundTasks(
  tasks: readonly ModuleBackgroundTask[],
  timeoutMs: number
): Promise<void> {
  if (tasks.length === 0) return;
  let timeoutHandle: ReturnType<typeof setTimeout> | undefined;
  try {
    await Promise.race([
      Promise.allSettled(tasks.map((task) => task.promise)).then(() => undefined),
      new Promise<never>((_, reject) => {
        timeoutHandle = setTimeout(
          () => reject(backgroundTaskTimeoutError(tasks, timeoutMs)),
          timeoutMs
        );
      })
    ]);
  } finally {
    if (timeoutHandle !== undefined) clearTimeout(timeoutHandle);
  }
}

export function backgroundTaskTimeoutError(
  tasks: readonly ModuleBackgroundTask[],
  timeoutMs: number
): Error {
  const labels = tasks
    .filter((task) => !task.settled)
    .map((task) => `${task.snapshot.moduleId}:${task.snapshot.id}`)
    .sort()
    .join(", ");
  return new Error(
    `模块后台任务未在 ${Math.ceil(timeoutMs)}ms 内退出：${labels || "<unknown>"}。`
  );
}

export function moduleDependencyOrder(
  graph: ReadonlyMap<ModuleId, EditorModuleContribution>
): ModuleId[] {
  const providers = new Map<string, ModuleId>();
  for (const [moduleId, contribution] of graph) {
    for (const capability of contribution.capabilities ?? []) {
      providers.set(capability, moduleId);
    }
  }

  const dependencies = new Map<ModuleId, ModuleId[]>();
  for (const [moduleId, contribution] of graph) {
    dependencies.set(
      moduleId,
      (contribution.requires ?? [])
        .map((capability) => providers.get(capability))
        .filter((provider): provider is ModuleId => Boolean(provider))
        .sort()
    );
  }

  const state = new Map<ModuleId, "visiting" | "visited">();
  const order: ModuleId[] = [];
  const visit = (moduleId: ModuleId): void => {
    if (state.get(moduleId) === "visited") return;
    if (state.get(moduleId) === "visiting") {
      throw new Error(`模块能力依赖形成循环：${moduleId}。`);
    }
    state.set(moduleId, "visiting");
    for (const dependency of dependencies.get(moduleId) ?? []) visit(dependency);
    state.set(moduleId, "visited");
    order.push(moduleId);
  };
  for (const moduleId of [...graph.keys()].sort()) visit(moduleId);
  return order;
}

export function isPromiseLike(value: unknown): value is PromiseLike<unknown> {
  return (
    (typeof value === "object" || typeof value === "function") &&
    value !== null &&
    typeof (value as PromiseLike<unknown>).then === "function"
  );
}

export function errorMessage(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

export function assertCapabilityList(
  moduleId: ModuleId,
  role: "提供" | "依赖",
  capabilities: readonly string[]
): void {
  const seen = new Set<string>();
  for (const capability of capabilities) {
    if (!CAPABILITY_PATTERN.test(capability)) {
      throw new Error(`模块 ${moduleId} ${role}的能力 ${capability || "<empty>"} 格式无效。`);
    }
    if (seen.has(capability)) {
      throw new Error(`模块 ${moduleId} 重复${role}能力 ${capability}。`);
    }
    seen.add(capability);
  }
}

export function assertAcyclicDependencies(
  dependencies: ReadonlyMap<ModuleId, readonly ModuleId[]>
): void {
  const visiting = new Set<ModuleId>();
  const visited = new Set<ModuleId>();

  function visit(moduleId: ModuleId, path: readonly ModuleId[]): void {
    if (visited.has(moduleId)) return;
    if (visiting.has(moduleId)) {
      const start = path.indexOf(moduleId);
      const cycle = [...path.slice(Math.max(0, start)), moduleId];
      throw new Error(`模块能力依赖形成循环：${cycle.join(" -> ")}。`);
    }
    visiting.add(moduleId);
    const nextPath = [...path, moduleId];
    for (const dependency of dependencies.get(moduleId) ?? []) visit(dependency, nextPath);
    visiting.delete(moduleId);
    visited.add(moduleId);
  }

  for (const moduleId of dependencies.keys()) visit(moduleId, []);
}

export function allLocaleMessages(
  contribution: EditorModuleContribution
): readonly LocaleMessageBundleContribution[] {
  return [
    ...(contribution.localeMessages ?? []),
    ...(contribution.mapTools ?? []).flatMap((tool) => tool.localeMessages ?? []),
    ...(contribution.mapContextActions ?? []).flatMap(
      (action) => action.localeMessages ?? []
    ),
    ...(contribution.scenarioEditors ?? []).flatMap(
      (editor) => editor.localeMessages ?? []
    ),
    ...(contribution.scenarioRules ?? []).flatMap(
      (rule) => rule.localeMessages ?? []
    ),
    ...(contribution.scenarioWorkspaceActions ?? []).flatMap(
      (action) => action.localeMessages ?? []
    ),
    ...(contribution.eventNodes ?? []).flatMap((node) => node.localeMessages ?? []),
    ...(contribution.eventAssetSlots ?? []).flatMap((slot) => slot.localeMessages ?? []),
    ...(contribution.eventPopupRegions ?? []).flatMap(
      (region) => region.localeMessages ?? []
    ),
    ...(contribution.eventInspectorSections ?? []).flatMap(
      (section) => section.localeMessages ?? []
    ),
    ...(contribution.eventWorkspaceViews ?? []).flatMap(
      (view) => view.localeMessages ?? []
    ),
    ...(contribution.countryFields ?? []).flatMap((field) => field.localeMessages ?? []),
    ...(contribution.armyFields ?? []).flatMap((field) => field.localeMessages ?? []),
    ...(contribution.cardFields ?? []).flatMap((field) => field.localeMessages ?? []),
    ...(contribution.managedResourceExporters ?? []).flatMap(
      (exporter) => exporter.localeMessages ?? []
    ),
    ...(contribution.artifactImporters ?? []).flatMap(
      (importer) => importer.localeMessages ?? []
    ),
    ...(contribution.interfacePanels ?? []).flatMap(
      (panel) => panel.localeMessages ?? []
    ),
    ...(contribution.searchProviders ?? []).flatMap(
      (provider) => provider.localeMessages ?? []
    )
  ];
}

export function toEditorCommandContribution(command: EditorModuleCommand): EditorCommandContribution {
  return {
    ...command,
    apiVersion: EDITOR_COMMAND_API_VERSION
  };
}
