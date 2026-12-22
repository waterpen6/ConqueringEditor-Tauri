import type { CanonicalEventDefinition } from "../types/contracts";
import {
  eventHasTriggerRule,
  inferEventRoutingType,
  isEventDecisionEnabled
} from "../event-nodes/model";

export type WorkflowIssueLevel = "error" | "warning";

export interface WorkflowIssue {
  readonly level: WorkflowIssueLevel;
  readonly code: string;
  readonly eventIndex: number;
  readonly messageKey: string;
  readonly params: Readonly<Record<string, string | number>>;
  readonly fallback: string;
}

export interface WorkflowDiagnostics {
  readonly issues: readonly WorkflowIssue[];
  readonly byEvent: ReadonlyMap<number, readonly WorkflowIssue[]>;
  readonly errors: number;
  readonly warnings: number;
}

export function analyzeWorkflow(
  events: readonly CanonicalEventDefinition[]
): WorkflowDiagnostics {
  const issues: WorkflowIssue[] = [];
  const byId = new Map<string, number>();
  const parentEdges = new Map<number, number[]>();
  const controlEdges = new Map<number, number[]>();

  events.forEach((event, index) => {
    const id = event.attributes.id?.trim() ?? "";
    if (!id) {
      issues.push(issue(index, "missing-id", "events.view.workflow.issue.missing-id", {}, "缺少事件 ID，无法建立可靠引用。"));
    } else if (byId.has(id)) {
      issues.push(issue(index, "duplicate-id", "events.view.workflow.issue.duplicate-id", { id }, `事件 ID “${id}”重复。`));
      issues.push(issue(byId.get(id) ?? index, "duplicate-id", "events.view.workflow.issue.duplicate-id", { id }, `事件 ID “${id}”重复。`));
    } else {
      byId.set(id, index);
    }

    const type = inferEventRoutingType(event);
    if ((type === "condition" || type === "decision") && !eventHasTriggerRule(event)) {
      issues.push(issue(
        index,
        "missing-trigger",
        "events.view.workflow.issue.missing-trigger",
        {},
        type === "decision" ? "决议至少需要一种触发时机。" : "事件至少需要一种触发时机。"
      ));
    }
    if (!isEventDecisionEnabled(event) && event.actions.length === 0 && !isNarrativeOnly(event)) {
      issues.push(issue(index, "missing-actions", "events.view.workflow.issue.missing-actions", {}, "事件至少需要一个执行动作。"));
    }
    if (isEventDecisionEnabled(event) && event.choices.length < 2) {
      issues.push(issue(index, "missing-choices", "events.view.workflow.issue.missing-choices", {}, "玩家决议至少需要两个选项。"));
    }
    const choiceIds = new Set<string>();
    for (const choice of event.choices) {
      const choiceId = choice.attributes.id?.trim() ?? "";
      if (choiceId && choiceIds.has(choiceId)) {
        issues.push(issue(index, "duplicate-choice-id", "events.view.workflow.issue.duplicate-choice-id", { id: choiceId }, `选项 ID“${choiceId}”重复。`));
      }
      if (choiceId) choiceIds.add(choiceId);
    }
    validateIntegerRange(
      issues,
      event.triggerAttributes.chance ?? event.attributes.chance,
      1,
      100,
      index,
      "invalid-chance",
      "events.view.workflow.issue.invalid-chance",
      "触发概率必须是 1 到 100 的整数。"
    );
    validateIntegerRange(
      issues,
      event.attributes.cooldown,
      0,
      Number.MAX_SAFE_INTEGER,
      index,
      "invalid-cooldown",
      "events.view.workflow.issue.invalid-cooldown",
      "冷却回合必须是非负整数。"
    );
    validateIntegerRange(
      issues,
      event.attributes.delay,
      0,
      Number.MAX_SAFE_INTEGER,
      index,
      "invalid-delay",
      "events.view.workflow.issue.invalid-delay",
      "延迟回合必须是非负整数。"
    );
    analyzeTriggerMode(event, index, issues);
    analyzeConditionGroups(event, index, issues);
    if (event.extensionLocked) {
      issues.push(issue(index, "extension-locked", "events.view.workflow.issue.extension-locked", {}, "事件包含未加载扩展节点，结构化动作保持只读。", "warning"));
    }

  });

  const choicesByEvent = new Map<string, Set<string>>(events.flatMap((event) => {
    const id = event.attributes.id?.trim();
    const choiceIds = event.choices.flatMap((choice) => {
      const choiceId = choice.attributes.id?.trim();
      return choiceId ? [choiceId] : [];
    });
    return id ? [[id, new Set(choiceIds)] as const] : [];
  }));

  events.forEach((event, index) => {
    const currentId = event.attributes.id?.trim() ?? "";
    const recordReference = (target: string, label: string, immediate = false): number | undefined => {
      if (!target) {
        issues.push(issue(index, "missing-reference", "events.view.workflow.issue.missing-reference", { label }, `${label}不能为空。`));
        return undefined;
      }
      const targetIndex = byId.get(target);
      if (targetIndex === undefined) {
        issues.push(issue(index, "dangling-reference", "events.view.workflow.issue.dangling-reference", { id: target, label }, `${label}“${target}”不存在。`));
        return undefined;
      }
      if (target === currentId) {
        issues.push(issue(index, "self-reference", "events.view.workflow.issue.self-reference", { label }, `${label}不能引用事件自身。`));
        return undefined;
      }
      if (immediate) {
        const targets = controlEdges.get(index) ?? [];
        targets.push(targetIndex);
        controlEdges.set(index, targets);
      }
      return targetIndex;
    };
    const prerequisite = event.attributes.prerequisite?.trim()
      || event.attributes.prerequisiteId?.trim()
      || "";
    if (prerequisite) {
      const parentIndex = recordReference(prerequisite, "前置事件");
      if (parentIndex !== undefined) {
        const children = parentEdges.get(parentIndex) ?? [];
        children.push(index);
        parentEdges.set(parentIndex, children);
      }
    }
    const next = event.attributes.next?.trim() || event.attributes.nextEventId?.trim() || "";
    if (next) {
      issues.push(issue(index, "unsupported-next", "events.view.workflow.issue.unsupported-next", { id: next }, "游戏不读取 next/nextEventId；请使用前置事件或事件控制动作。"));
    }
    if ((event.attributes.failurePolicy ?? "wait") === "fallback") {
      recordReference(event.attributes.fallbackEventId?.trim() ?? "", "备用事件", true);
    }
    const triggerEventId = event.triggerAttributes.eventId?.trim() ?? "";
    if (triggerEventId) {
      recordReference(triggerEventId, "生命周期事件过滤");
      const choiceId = event.triggerAttributes.choiceId?.trim() ?? "";
      if (choiceId && !choicesByEvent.get(triggerEventId)?.has(choiceId)) {
        issues.push(issue(index, "dangling-choice", "events.view.workflow.issue.dangling-choice", { id: choiceId }, `生命周期过滤引用了不存在的选项“${choiceId}”。`));
      }
    } else if (event.triggerAttributes.choiceId?.trim()) {
      issues.push(issue(index, "choice-without-event", "events.view.workflow.issue.choice-without-event", {}, "按选项过滤必须同时指定事件 ID。"));
    }
    for (const condition of event.conditions) {
      if (condition.attributes.type !== "eventChoice") continue;
      const target = condition.attributes.eventId?.trim() || condition.attributes.event?.trim() || "";
      recordReference(target, "决议结果事件");
      const choiceId = condition.attributes.choiceId?.trim() ?? "";
      if (!choiceId || !choicesByEvent.get(target)?.has(choiceId)) {
        issues.push(issue(index, "dangling-choice", "events.view.workflow.issue.dangling-choice", { id: choiceId }, `决议结果引用了不存在的选项“${choiceId}”。`));
      }
    }
    for (const action of [...event.actions, ...event.choices.flatMap((choice) => choice.actions)]) {
      const type = action.attributes.type ?? "";
      if (!["disableEvent", "enableEvent", "resetEvent", "queueEvent", "cancelPendingEvent"].includes(type)) continue;
      const target = action.attributes.eventId?.trim() || action.attributes.event?.trim() || "";
      const delay = Number(action.attributes.delay ?? 0);
      recordReference(target, "事件控制目标", type === "resetEvent" || type === "queueEvent" && delay === 0);
    }
  });

  const branchModes = new Map<string, Set<string>>();
  events.forEach((event) => {
    const parent = event.attributes.prerequisite?.trim() || event.attributes.prerequisiteId?.trim() || "";
    if (!parent) return;
    const modes = branchModes.get(parent) ?? new Set<string>();
    modes.add(event.attributes.branchMode?.trim() || "exclusive");
    branchModes.set(parent, modes);
  });
  events.forEach((event, index) => {
    const parent = event.attributes.prerequisite?.trim() || event.attributes.prerequisiteId?.trim() || "";
    const modes = branchModes.get(parent);
    if (modes?.has("weighted") && modes.has("exclusive")) {
      issues.push(issue(index, "mixed-branch-mode", "events.view.workflow.issue.mixed-branch-mode", { id: parent }, `父事件“${parent}”的同级分支混用了权重和普通互斥模式。`));
    }
  });

  reportGraphCycles(
    events.length,
    parentEdges,
    (index) => issues.push(issue(index, "cycle", "events.view.workflow.issue.cycle", {}, "事件前置关系形成循环，运行时无法按顺序收敛。"))
  );
  reportGraphCycles(
    events.length,
    controlEdges,
    (index) => issues.push(issue(index, "control-cycle", "events.view.workflow.issue.control-cycle", {}, "事件的零延迟控制或备用跳转形成循环。"))
  );

  const byEvent = new Map<number, WorkflowIssue[]>();
  for (const current of issues) {
    const target = byEvent.get(current.eventIndex) ?? [];
    if (!target.some((candidate) => candidate.code === current.code && candidate.fallback === current.fallback)) {
      target.push(current);
      byEvent.set(current.eventIndex, target);
    }
  }
  const normalized = [...byEvent].map(([index, rows]) => [index, Object.freeze(rows)] as const);
  const uniqueIssues = normalized.flatMap(([, rows]) => rows);
  const errors = uniqueIssues.filter((current) => current.level === "error").length;
  return {
    issues: Object.freeze(uniqueIssues),
    byEvent: new Map(normalized),
    errors,
    warnings: uniqueIssues.length - errors
  };
}

function isNarrativeOnly(event: CanonicalEventDefinition): boolean {
  const title = event.notice.attributes.title?.trim() ?? "";
  const body = event.notice.attributes.body?.trim() || event.notice.attributes.text?.trim() || "";
  const enabled = event.notice.attributes.enabled?.trim().toLocaleLowerCase();
  const visible = enabled === "1" || enabled === "true"
    || !enabled && Boolean(title && body);
  return visible && Boolean(title && body);
}

function analyzeTriggerMode(
  event: CanonicalEventDefinition,
  eventIndex: number,
  issues: WorkflowIssue[]
): void {
  const trigger = event.triggerAttributes;
  const mode = trigger.mode?.trim() ?? "";
  if (!mode) return;
  const modes = new Set(["opening", "exact", "rounds", "periodic", "random", "conditions", "lifecycle"]);
  if (!modes.has(mode)) {
    issues.push(issue(eventIndex, "invalid-trigger-mode", "events.view.workflow.issue.invalid-trigger-mode", { mode }, `未知触发模式“${mode}”。`));
    return;
  }
  const effective = (name: string) => trigger[name] ?? event.attributes[name] ?? "";
  const round = integerOrNull(effective("round"));
  const rounds = effective("rounds").split(/[\s,;，；]+/u).filter(Boolean).map(Number);
  const period = integerOrNull(effective("period"));
  const randomStart = integerOrNull(effective("randomStart"));
  const randomEnd = integerOrNull(effective("randomEnd"));
  const activeRound = round !== null && round >= 0;
  const activePeriod = period !== null && period > 0;
  const activeRandom = randomStart !== null && randomStart >= 0 || randomEnd !== null && randomEnd >= 0;
  const roundsValid = rounds.length <= 1_024 && rounds.every((value, index) =>
    Number.isInteger(value) && value > 0 && (index === 0 || value > rounds[index - 1]!)
  );
  const scheduleValid = mode === "opening"
    ? round === 0 && !rounds.length && !activePeriod && !activeRandom
    : mode === "exact"
      ? round !== null && round > 0 && !rounds.length && !activePeriod && !activeRandom
      : mode === "rounds"
        ? !activeRound && rounds.length > 0 && roundsValid && !activePeriod && !activeRandom
        : mode === "periodic"
          ? round !== null && round > 0 && period !== null && period > 0 && !rounds.length && !activeRandom
          : mode === "random"
            ? !activeRound && !rounds.length && !activePeriod && randomStart !== null && randomStart > 0 && randomEnd !== null && randomEnd >= randomStart
            : !activeRound && !rounds.length && !activePeriod && !activeRandom;
  if (!scheduleValid) {
    issues.push(issue(eventIndex, "trigger-mode-conflict", "events.view.workflow.issue.trigger-mode-conflict", { mode }, `触发模式“${mode}”与调度字段冲突。`));
  }
  const phases = new Set([
    "roundStart", "countryTurnStart", "countryTurnEnd", "territoryChanged", "countryDefeated",
    "unitSpawned", "unitRemoved", "combatResolved", "constructionChanged", "eventResolved"
  ]);
  const phase = trigger.phase?.trim() ?? "";
  if (mode === "lifecycle" && !phases.has(phase)) {
    issues.push(issue(eventIndex, "invalid-lifecycle-phase", "events.view.workflow.issue.invalid-lifecycle-phase", {}, "生命周期触发必须选择受支持的阶段。"));
  }
  const lifecycleFilters = ["area", "sourceCountry", "targetCountry", "eventId", "choiceId", "army"];
  if (mode !== "lifecycle" && lifecycleFilters.some((name) => trigger[name]?.trim())) {
    issues.push(issue(eventIndex, "orphan-lifecycle-filter", "events.view.workflow.issue.orphan-lifecycle-filter", {}, "生命周期过滤字段只能用于生命周期模式。"));
  }
  if (mode === "lifecycle" && phases.has(phase)) {
    const allowedByPhase: Readonly<Record<string, readonly string[]>> = {
      roundStart: [],
      countryTurnStart: [],
      countryTurnEnd: [],
      territoryChanged: ["area", "sourceCountry", "targetCountry"],
      countryDefeated: ["targetCountry"],
      unitSpawned: ["area", "targetCountry", "army"],
      unitRemoved: ["area", "targetCountry", "army"],
      combatResolved: ["area", "sourceCountry", "targetCountry"],
      constructionChanged: ["area"],
      eventResolved: ["eventId", "choiceId"]
    };
    const invalid = lifecycleFilters.find((name) => trigger[name]?.trim()
      && !allowedByPhase[phase]?.includes(name));
    if (invalid) {
      issues.push(issue(eventIndex, "invalid-lifecycle-filter", "events.view.workflow.issue.invalid-lifecycle-filter", { field: invalid }, `${invalid} 不能用于生命周期阶段“${phase}”。`));
    }
  }
  if (mode === "conditions" && event.conditions.length === 0 && !event.attributes.prerequisite?.trim()
      && !event.attributes.prerequisiteId?.trim() && !trigger.country?.trim()) {
    issues.push(issue(eventIndex, "empty-condition-trigger", "events.view.workflow.issue.empty-condition-trigger", {}, "仅条件模式至少需要一个条件、前置事件或限定国家。"));
  }
  const sustain = integerOrNull(trigger.sustainTurns ?? "1");
  if (sustain === null || sustain < 1 || sustain > 999) {
    issues.push(issue(eventIndex, "invalid-sustain", "events.view.workflow.issue.invalid-sustain", {}, "持续满足回合必须是 1 到 999 的整数。"));
  } else if (sustain > 1 && !["conditions", "periodic"].includes(mode)) {
    issues.push(issue(eventIndex, "invalid-sustain-mode", "events.view.workflow.issue.invalid-sustain-mode", {}, "该触发模式不能持续满足多个回合。"));
  }
}

function reportGraphCycles(
  eventCount: number,
  edges: ReadonlyMap<number, readonly number[]>,
  report: (index: number) => void
): void {
  const state = new Map<number, "visiting" | "visited">();
  const stack: number[] = [];
  const reported = new Set<number>();
  const visit = (index: number): void => {
    const current = state.get(index);
    if (current === "visiting") {
      const start = stack.lastIndexOf(index);
      for (const member of stack.slice(Math.max(0, start))) {
        if (!reported.has(member)) {
          report(member);
          reported.add(member);
        }
      }
      return;
    }
    if (current === "visited") return;
    state.set(index, "visiting");
    stack.push(index);
    for (const target of edges.get(index) ?? []) visit(target);
    stack.pop();
    state.set(index, "visited");
  };
  for (let index = 0; index < eventCount; index += 1) visit(index);
}

function analyzeConditionGroups(
  event: CanonicalEventDefinition,
  eventIndex: number,
  issues: WorkflowIssue[]
): void {
  const ids = new Set<string>();
  const groups = new Map<string, string>();
  const memberships: string[] = [];
  for (const condition of event.conditions) {
    const id = condition.attributes.id?.trim() ?? "";
    if (id && ids.has(id)) {
      issues.push(issue(eventIndex, "duplicate-condition-id", "events.view.workflow.issue.duplicate-condition-id", { id }, `条件 ID“${id}”重复。`));
    }
    if (id) ids.add(id);
    if (condition.attributes.type === "conditionGroup") {
      const parent = condition.attributes.parent?.trim() || condition.attributes.group?.trim() || "";
      if (id) groups.set(id, parent);
      if (parent) memberships.push(parent);
    } else {
      const group = condition.attributes.group?.trim() ?? "";
      if (group) memberships.push(group);
    }
  }
  for (const membership of memberships) {
    if (!groups.has(membership)) {
      issues.push(issue(eventIndex, "dangling-condition-group", "events.view.workflow.issue.dangling-condition-group", { id: membership }, `条件引用了不存在的条件组“${membership}”。`));
    }
  }
  for (const groupId of groups.keys()) {
    if (!memberships.includes(groupId)) {
      issues.push(issue(eventIndex, "empty-condition-group", "events.view.workflow.issue.empty-condition-group", { id: groupId }, `条件组“${groupId}”为空。`));
    }
    const visited = new Set<string>();
    let current = groupId;
    while (current) {
      if (visited.has(current)) {
        issues.push(issue(eventIndex, "condition-group-cycle", "events.view.workflow.issue.condition-group-cycle", { id: groupId }, `条件组“${groupId}”形成父级循环。`));
        break;
      }
      visited.add(current);
      current = groups.get(current) ?? "";
    }
  }
}

function integerOrNull(value: string): number | null {
  const normalized = value.trim();
  if (!/^-?\d+$/u.test(normalized)) return null;
  const parsed = Number(normalized);
  return Number.isSafeInteger(parsed) ? parsed : null;
}

function validateIntegerRange(
  target: WorkflowIssue[],
  value: string | undefined,
  min: number,
  max: number,
  eventIndex: number,
  code: string,
  messageKey: string,
  fallback: string
): void {
  if (value === undefined || value.trim() === "") return;
  const parsed = Number(value);
  if (!Number.isInteger(parsed) || parsed < min || parsed > max) {
    target.push(issue(eventIndex, code, messageKey, {}, fallback));
  }
}

function issue(
  eventIndex: number,
  code: string,
  messageKey: string,
  params: Readonly<Record<string, string | number>>,
  fallback: string,
  level: WorkflowIssueLevel = "error"
): WorkflowIssue {
  return { eventIndex, code, level, messageKey, params, fallback };
}
