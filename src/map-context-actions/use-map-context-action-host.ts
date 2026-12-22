import {
  onScopeDispose,
  shallowReadonly,
  shallowRef,
  watch,
  type Ref
} from "vue";
import { runtimeErrorMessage } from "../extension-diagnostics";
import type {
  MapContextActionChoice,
  MapContextActionChoiceId,
  MapContextActionContext,
  MapContextActionId,
  MapContextMenuRequest,
  ResolvedMapContextAction
} from "./contracts";
import type { MapContextActionRegistry } from "./registry";

export interface MapContextActionHostIssue {
  readonly actionId: MapContextActionId;
  readonly phase: "context" | "resolve" | "execute";
  readonly message: string;
}

export interface MapContextActionHostOptions {
  readonly registry: MapContextActionRegistry;
  createContext(request: MapContextMenuRequest, signal: AbortSignal): MapContextActionContext;
  onIssue?(issue: MapContextActionHostIssue): void;
}

export interface MapContextActionHost {
  readonly request: Readonly<Ref<MapContextMenuRequest | null>>;
  readonly actions: Readonly<Ref<readonly ResolvedMapContextAction[]>>;
  prepare(request: MapContextMenuRequest): boolean;
  open(request: MapContextMenuRequest): boolean;
  close(): void;
  refresh(): void;
  execute(id: MapContextActionId, choiceId?: MapContextActionChoiceId): Promise<boolean>;
}

interface MenuSession {
  readonly request: MapContextMenuRequest;
  readonly controller: AbortController;
}

interface ActiveExecution {
  readonly id: MapContextActionId;
  readonly generation: symbol;
  readonly controller: AbortController;
}

export function useMapContextActionHost(
  options: MapContextActionHostOptions
): MapContextActionHost {
  const requestState = shallowRef<MapContextMenuRequest | null>(null);
  const actionState = shallowRef<readonly ResolvedMapContextAction[]>([]);
  const executions = new Set<ActiveExecution>();
  let session: MenuSession | null = null;

  function prepare(request: MapContextMenuRequest): boolean {
    return startSession(request, false);
  }

  function open(request: MapContextMenuRequest): boolean {
    return startSession(request, true);
  }

  function startSession(request: MapContextMenuRequest, visible: boolean): boolean {
    if (!isValidRequest(request)) return false;
    close();
    session = { request, controller: new AbortController() };
    requestState.value = visible ? request : null;
    refresh();
    if (actionState.value.length > 0) return true;
    close();
    return false;
  }

  function close(): void {
    session?.controller.abort();
    session = null;
    requestState.value = null;
    actionState.value = [];
  }

  function refresh(): void {
    const current = session;
    if (!current || current.controller.signal.aborted) return;
    let context: MapContextActionContext;
    try {
      context = options.createContext(current.request, current.controller.signal);
    } catch (error) {
      report("<context>", "context", error);
      close();
      return;
    }

    const resolved: ResolvedMapContextAction[] = [];
    for (const contribution of options.registry.list()) {
      try {
        if (contribution.visible?.(context) === false) continue;
        const disabled = contribution.disabled?.(context) ?? false;
        const choices = resolveChoices(contribution.id, contribution.choices?.(context));
        const disabledReason = disabled
          ? contribution.disabledReason?.(context) ?? contribution.description
          : "";
        resolved.push({
          contribution,
          label: contribution.labelKey
            ? context.translate(contribution.labelKey, {}, contribution.label)
            : contribution.label,
          description: contribution.descriptionKey
            ? context.translate(contribution.descriptionKey, {}, contribution.description)
            : contribution.description,
          disabled,
          disabledReason,
          choices
        });
      } catch (error) {
        report(contribution.id, "resolve", error);
      }
    }
    actionState.value = resolved;
  }

  async function execute(
    id: MapContextActionId,
    choiceId?: MapContextActionChoiceId
  ): Promise<boolean> {
    const current = session;
    const resolved = actionState.value.find(
      (candidate) => candidate.contribution.id === id
    );
    if (!current || !resolved || resolved.disabled || current.controller.signal.aborted) {
      return false;
    }
    const generation = options.registry.generationOf(id);
    if (!generation || options.registry.get(id) !== resolved.contribution) {
      refresh();
      return false;
    }

    let context: MapContextActionContext;
    try {
      context = options.createContext(current.request, current.controller.signal);
    } catch (error) {
      report(id, "context", error);
      close();
      return false;
    }

    let resolvedChoice: MapContextActionChoice | undefined;
    try {
      const latestChoices = resolveChoices(
        id,
        resolved.contribution.choices?.(context)
      );
      if (resolved.contribution.choices) {
        if (!choiceId) return false;
        resolvedChoice = latestChoices.find((choice) => choice.id === choiceId);
        if (!resolvedChoice || resolvedChoice.disabled) {
          refresh();
          return false;
        }
      } else if (choiceId !== undefined) {
        return false;
      }
    } catch (error) {
      report(id, "resolve", error);
      refresh();
      return false;
    }

    session = null;
    requestState.value = null;
    actionState.value = [];
    const execution: ActiveExecution = {
      id,
      generation,
      controller: current.controller
    };
    executions.add(execution);
    try {
      await resolved.contribution.execute(context, resolvedChoice?.id);
      return !context.signal.aborted
        && options.registry.generationOf(id) === generation;
    } catch (error) {
      if (!context.signal.aborted) report(id, "execute", error);
      return false;
    } finally {
      executions.delete(execution);
      execution.controller.abort();
    }
  }

  function report(
    actionId: MapContextActionId,
    phase: MapContextActionHostIssue["phase"],
    error: unknown
  ): void {
    options.onIssue?.({
      actionId,
      phase,
      message: runtimeErrorMessage(error, "Unknown map context action failure")
    });
  }

  watch(options.registry.revision, () => {
    for (const execution of executions) {
      if (options.registry.generationOf(execution.id) !== execution.generation) {
        execution.controller.abort();
      }
    }
    refresh();
  });
  onScopeDispose(() => {
    close();
    for (const execution of executions) execution.controller.abort();
    executions.clear();
  });

  return {
    request: shallowReadonly(requestState),
    actions: shallowReadonly(actionState),
    prepare,
    open,
    close,
    refresh,
    execute
  };
}

function resolveChoices(
  actionId: MapContextActionId,
  source: readonly MapContextActionChoice[] | undefined
): readonly MapContextActionChoice[] {
  if (source === undefined) return [];
  if (!Array.isArray(source)) {
    throw new Error(`地图上下文动作 ${actionId} 的 choices 必须返回数组。`);
  }
  if (source.length > 2_000) {
    throw new Error(`地图上下文动作 ${actionId} 的 choices 超过 2000 项上限。`);
  }
  const ids = new Set<MapContextActionChoiceId>();
  return Object.freeze(source.map((choice, index) => {
    if (!choice || typeof choice !== "object") {
      throw new Error(`地图上下文动作 ${actionId} 的第 ${index + 1} 个 choice 无效。`);
    }
    if (typeof choice.id !== "string" || !choice.id || choice.id.length > 256) {
      throw new Error(`地图上下文动作 ${actionId} 包含无效 choice ID。`);
    }
    if (ids.has(choice.id)) {
      throw new Error(`地图上下文动作 ${actionId} 重复声明 choice ${choice.id}。`);
    }
    ids.add(choice.id);
    if (typeof choice.label !== "string" || !choice.label.trim() || choice.label.length > 500) {
      throw new Error(`地图上下文动作 ${actionId} 的 choice ${choice.id} 缺少有效标签。`);
    }
    for (const [field, value] of [
      ["description", choice.description],
      ["disabledReason", choice.disabledReason]
    ] as const) {
      if (value !== undefined && typeof value !== "string") {
        throw new Error(
          `地图上下文动作 ${actionId} 的 choice ${choice.id} 包含无效 ${field}。`
        );
      }
      if (value && value.length > 2_000) {
        throw new Error(
          `地图上下文动作 ${actionId} 的 choice ${choice.id} 的 ${field} 过长。`
        );
      }
    }
    for (const [field, value] of [
      ["selected", choice.selected],
      ["disabled", choice.disabled]
    ] as const) {
      if (value !== undefined && typeof value !== "boolean") {
        throw new Error(
          `地图上下文动作 ${actionId} 的 choice ${choice.id} 包含无效 ${field}。`
        );
      }
    }
    if (
      choice.selectionMode !== undefined
      && choice.selectionMode !== "radio"
      && choice.selectionMode !== "checkbox"
    ) {
      throw new Error(
        `地图上下文动作 ${actionId} 的 choice ${choice.id} 包含无效 selectionMode。`
      );
    }
    assertChoiceVisual(actionId, choice);
    return Object.freeze({ ...choice });
  }));
}

function assertChoiceVisual(actionId: MapContextActionId, choice: MapContextActionChoice): void {
  const visual = choice.visual;
  if (visual === undefined) return;
  if (!visual || typeof visual !== "object") {
    throw new Error(`地图上下文动作 ${actionId} 的 choice ${choice.id} 包含无效视觉元数据。`);
  }
  if (visual.kind === "alliance") {
    if (
      typeof visual.alliance === "string"
      && visual.alliance.length > 0
      && visual.alliance.length <= 32
    ) return;
    throw new Error(`地图上下文动作 ${actionId} 的 choice ${choice.id} 包含无效视觉元数据。`);
  }
  if (visual.kind === "alliance-create") return;
  if (typeof visual.countryId !== "string") {
    throw new Error(`地图上下文动作 ${actionId} 的 choice ${choice.id} 包含无效视觉元数据。`);
  }
  if (
    visual.kind === "country"
    && visual.countryId.length <= 256
    && (visual.alliance === undefined
      || (typeof visual.alliance === "string" && visual.alliance.length <= 32))
  ) return;
  if (
    visual.kind === "army"
    && visual.countryId.length <= 256
    && typeof visual.armyType === "string"
    && visual.armyType.length > 0
    && visual.armyType.length <= 256
  ) return;
  throw new Error(`地图上下文动作 ${actionId} 的 choice ${choice.id} 包含无效视觉元数据。`);
}

function isValidRequest(request: MapContextMenuRequest): boolean {
  return Number.isFinite(request.x)
    && Number.isFinite(request.y)
    && Number.isFinite(request.point.x)
    && Number.isFinite(request.point.y);
}
