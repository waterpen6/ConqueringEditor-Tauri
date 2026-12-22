import type {
  CanonicalEventAction,
  CanonicalEventCondition,
  CanonicalEventDefinition,
  CanonicalEventScenario,
  EventAttributes,
  EventScenarioState
} from "../types/contracts";
import type { EventNodeKind } from "./contracts";
import type { EventNodeRegistry } from "./registry";

export type EventRoutingType = "opening" | "condition" | "chain" | "decision";
export type EventFeatureFilter = "all" | "opening" | "prerequisite" | "condition" | "decision";

type EventRoutingState = Readonly<{
  attributes: Readonly<EventAttributes>;
  triggerAttributes: Readonly<EventAttributes>;
  choicesAttributes: Readonly<EventAttributes>;
  conditions: readonly unknown[];
}>;

export function eventPrerequisiteId(event: EventRoutingState): string {
  return event.attributes.prerequisite?.trim()
    || event.attributes.prerequisiteId?.trim()
    || "";
}

export function isEventDecisionEnabled(event: EventRoutingState): boolean {
  const explicit = booleanAttribute(event.choicesAttributes.enabled);
  if (explicit !== null) return explicit;
  const type = event.attributes.type?.trim().toLocaleLowerCase();
  return type === "decision" || type === "choice";
}

export function eventUsesOpeningTrigger(event: EventRoutingState): boolean {
  const mode = event.triggerAttributes.mode?.trim();
  if (mode) return mode === "opening";
  const round = effectiveEventAttribute(event, "round").trim();
  const rounds = roundValues(effectiveEventAttribute(event, "rounds"));
  const hasOpeningRound = round === "0" || rounds.includes("0");
  const hasOtherRound = Boolean(round && round !== "-1" && round !== "0")
    || rounds.some((value) => value !== "0");
  const hasPeriod = activeScheduleValue(effectiveEventAttribute(event, "period"), "0");
  const hasRandomRange = activeScheduleValue(effectiveEventAttribute(event, "randomStart"), "-1")
    || activeScheduleValue(effectiveEventAttribute(event, "randomEnd"), "-1");

  if (hasOpeningRound) return !hasOtherRound && !hasPeriod && !hasRandomRange;
  const hasExplicitSchedule = hasOtherRound || rounds.length > 0 || hasPeriod || hasRandomRange;
  return !hasExplicitSchedule && event.attributes.type?.trim().toLocaleLowerCase() === "opening";
}

export function eventHasTriggerRule(event: EventRoutingState): boolean {
  return Boolean(
    eventPrerequisiteId(event)
    || event.conditions.length
    || activeScheduleValue(effectiveEventAttribute(event, "round"), "-1")
    || roundValues(effectiveEventAttribute(event, "rounds")).length
    || activeScheduleValue(effectiveEventAttribute(event, "period"), "0")
    || activeScheduleValue(effectiveEventAttribute(event, "randomStart"), "-1")
    || activeScheduleValue(effectiveEventAttribute(event, "randomEnd"), "-1")
    || effectiveEventAttribute(event, "country").trim()
    || effectiveEventAttribute(event, "phase").trim()
  );
}

export function inferEventRoutingType(event: EventRoutingState): EventRoutingType {
  if (isEventDecisionEnabled(event)) return "decision";
  if (eventPrerequisiteId(event)) return "chain";
  if (eventUsesOpeningTrigger(event)) return "opening";
  return "condition";
}

export function normalizeEventRouting(
  event: CanonicalEventDefinition
): CanonicalEventDefinition {
  const attributes: EventAttributes = canonicalEventAttributes(event.attributes);
  const triggerAttributes: EventAttributes = normalizeTriggerAttributes(event.triggerAttributes);
  const noticeAttributes = canonicalAlias(event.notice.attributes, "body", "text");
  const actions = event.actions.map((action) => ({
    ...action,
    attributes: canonicalActionAttributes(action.attributes)
  }));
  const choices = event.choices.map((choice) => ({
    ...choice,
    attributes: canonicalAlias(choice.attributes, "text", "name"),
    actions: choice.actions.map((action) => ({
      ...action,
      attributes: canonicalActionAttributes(action.attributes)
    }))
  }));
  const prerequisite = eventPrerequisiteId(event);
  if (prerequisite && eventUsesOpeningTrigger(event)) {
    delete attributes.round;
    delete attributes.rounds;
    delete triggerAttributes.round;
    delete triggerAttributes.rounds;
    triggerAttributes.mode = "conditions";
  }
  if (!prerequisite) attributes.delay = "0";
  if (!prerequisite) {
    delete attributes.branchMode;
    delete attributes.weight;
  } else if (attributes.branchMode !== "weighted") {
    delete attributes.weight;
  }
  const failurePolicy = attributes.failurePolicy ?? "wait";
  if (failurePolicy !== "fallback") delete attributes.fallbackEventId;
  if (failurePolicy !== "wait") delete attributes.failureTimeout;

  let normalized = {
    ...event,
    attributes,
    triggerAttributes,
    notice: { ...event.notice, attributes: noticeAttributes },
    actions,
    choices
  };
  if (!prerequisite && !eventHasTriggerRule(normalized)) {
    normalized = {
      ...normalized,
      triggerAttributes: { ...normalized.triggerAttributes, mode: "opening", round: "0" }
    };
  }
  const type = inferEventRoutingType(normalized);
  normalized.attributes.type = type;
  if (type !== "condition") {
    normalized.attributes.once = "1";
    normalized.attributes.cooldown = "0";
  }
  return normalized;
}

export function eventMatchesFeatureFilter(
  event: CanonicalEventDefinition,
  filter: EventFeatureFilter
): boolean {
  if (filter === "all") return true;
  if (filter === "opening") return eventUsesOpeningTrigger(event);
  if (filter === "prerequisite") return Boolean(eventPrerequisiteId(event));
  if (filter === "condition") return event.conditions.length > 0;
  return isEventDecisionEnabled(event);
}

export function cloneEventScenarioState(
  scenario: Pick<CanonicalEventScenario, "attributes" | "events">
): EventScenarioState {
  return {
    attributes: { ...scenario.attributes },
    events: scenario.events.map(cloneEventDefinition)
  };
}

export function cloneEventDefinition(event: CanonicalEventDefinition): CanonicalEventDefinition {
  return {
    sourceIndex: event.sourceIndex,
    attributes: { ...event.attributes },
    triggerAttributes: { ...event.triggerAttributes },
    notice: {
      attributes: { ...event.notice.attributes },
      imagesAttributes: { ...event.notice.imagesAttributes },
      images: event.notice.images.map((image) => ({ attributes: { ...image.attributes } }))
    },
    conditionsAttributes: { ...event.conditionsAttributes },
    conditions: event.conditions.map((condition) => ({ attributes: { ...condition.attributes } })),
    actionsAttributes: { ...event.actionsAttributes },
    actions: event.actions.map((action) => ({ attributes: { ...action.attributes } })),
    choicesAttributes: { ...event.choicesAttributes },
    choices: event.choices.map((choice) => ({
      attributes: { ...choice.attributes },
      actionsAttributes: { ...choice.actionsAttributes },
      actions: choice.actions.map((action) => ({ attributes: { ...action.attributes } }))
    })),
    extensionLocked: event.extensionLocked
  };
}

export function createEventDefinition(
  id: string,
  defaults: Readonly<{ name?: string; noticeTitle?: string }> = {}
): CanonicalEventDefinition {
  return {
    sourceIndex: null,
    attributes: {
      id,
      name: defaults.name ?? "新事件",
      type: "opening",
      once: "1",
      cooldown: "0",
      delay: "0"
    },
    triggerAttributes: { mode: "opening", round: "0", chance: "100", sustainTurns: "1" },
    notice: {
      attributes: { enabled: "1", title: defaults.noticeTitle ?? "战报", body: "" },
      imagesAttributes: {},
      images: []
    },
    conditionsAttributes: { join: "all" },
    conditions: [],
    actionsAttributes: {},
    actions: [],
    choicesAttributes: {},
    choices: [],
    extensionLocked: false
  };
}

export function nextEventId(events: readonly CanonicalEventDefinition[], prefix = "event"): string {
  const ids = new Set(events.map((event) => event.attributes.id));
  let index = events.length + 1;
  while (ids.has(`${prefix}-${index}`)) index += 1;
  return `${prefix}-${index}`;
}

export function scenarioDisplayKey(
  scenario: CanonicalEventScenario,
  fallback = `剧本绑定 ${scenario.sourceIndex + 1}`
): string {
  return firstAttribute(scenario.attributes, ["key", "id", "file", "name"])
    || (scenario.attributes.series && scenario.attributes.level
      ? `${scenario.attributes.series}${scenario.attributes.level}`
      : fallback);
}

export function eventDisplayName(
  event: Readonly<{ attributes: Readonly<EventAttributes> }>,
  fallback = "未命名事件"
): string {
  return firstAttribute(event.attributes, ["name", "title", "id"]) || fallback;
}

export function createNode(
  registry: EventNodeRegistry,
  kind: "condition",
  type: string,
  id: string
): CanonicalEventCondition;
export function createNode(
  registry: EventNodeRegistry,
  kind: "action",
  type: string
): CanonicalEventAction;
export function createNode(
  registry: EventNodeRegistry,
  kind: EventNodeKind,
  type: string,
  id?: string
): CanonicalEventCondition | CanonicalEventAction {
  const attributes = registry.createAttributes(kind, type);
  if (kind === "condition") attributes.id = id ?? "condition";
  return { attributes };
}

export function replaceNodeType(
  registry: EventNodeRegistry,
  kind: EventNodeKind,
  attributes: EventAttributes,
  type: string
): EventAttributes {
  const previous = registry.get(kind, attributes.type ?? "");
  const replacement = registry.get(kind, type);
  const next = { ...attributes };
  for (const field of previous?.fields ?? []) delete next[field.name];
  return {
    ...next,
    ...registry.createAttributes(kind, type),
    ...(kind === "condition" && attributes.id ? { id: attributes.id } : {}),
    ...(kind === "condition" && replacement?.allowNegate !== false && attributes.negate
      ? { negate: attributes.negate }
      : {})
  };
}

export function moveItem<T>(values: readonly T[], from: number, to: number): T[] {
  if (from < 0 || from >= values.length || to < 0 || to >= values.length || from === to) {
    return [...values];
  }
  const next = [...values];
  const item = next.splice(from, 1)[0] as T;
  next.splice(to, 0, item);
  return next;
}

function firstAttribute(attributes: EventAttributes, names: readonly string[]): string {
  return names.map((name) => attributes[name]?.trim()).find(Boolean) ?? "";
}

function effectiveEventAttribute(event: EventRoutingState, name: string): string {
  return event.triggerAttributes[name] ?? event.attributes[name] ?? "";
}

function booleanAttribute(value: string | undefined): boolean | null {
  const normalized = value?.trim().toLocaleLowerCase();
  if (["1", "true"].includes(normalized ?? "")) return true;
  if (["0", "false"].includes(normalized ?? "")) return false;
  return null;
}

function roundValues(value: string): string[] {
  return value.split(/[\s,;，；]+/u).map((part) => part.trim()).filter(Boolean);
}

function activeScheduleValue(value: string, disabledValue: string): boolean {
  const normalized = value.trim();
  return Boolean(normalized && normalized !== disabledValue);
}

function canonicalEventAttributes(source: EventAttributes): EventAttributes {
  const next = canonicalAlias(source, "prerequisite", "prerequisiteId");
  for (const name of EVENT_TRIGGER_ATTRIBUTE_NAMES) delete next[name];
  return next;
}

const EVENT_TRIGGER_ATTRIBUTE_NAMES = [
  "mode", "round", "rounds", "chance", "period", "randomStart", "randomEnd",
  "sustainTurns", "country", "phase", "area", "sourceCountry", "targetCountry",
  "eventId", "choiceId", "army"
] as const;

function canonicalAlias(
  source: EventAttributes,
  primary: string,
  alias: string
): EventAttributes {
  const next = { ...source };
  if (next[primary] === undefined && next[alias] !== undefined) next[primary] = next[alias];
  delete next[alias];
  return next;
}

function canonicalActionAttributes(source: EventAttributes): EventAttributes {
  return EVENT_CONTROL_ACTION_TYPES.has(source.type ?? "")
    ? canonicalAlias(source, "eventId", "event")
    : { ...source };
}

const EVENT_CONTROL_ACTION_TYPES = new Set([
  "disableEvent", "enableEvent", "resetEvent", "queueEvent", "cancelPendingEvent"
]);

function normalizeTriggerAttributes(source: EventAttributes): EventAttributes {
  const next = { ...source };
  const mode = next.mode;
  const scheduleFields = ["round", "rounds", "period", "randomStart", "randomEnd"] as const;
  const keepByMode: Readonly<Record<string, readonly string[]>> = {
    opening: ["round"],
    exact: ["round"],
    rounds: ["rounds"],
    periodic: ["round", "period"],
    random: ["randomStart", "randomEnd"],
    conditions: [],
    lifecycle: []
  };
  if (mode && keepByMode[mode]) {
    const keep = new Set(keepByMode[mode]);
    for (const field of scheduleFields) if (!keep.has(field)) delete next[field];
    if (mode === "opening") next.round = "0";
    if (mode !== "lifecycle") {
      for (const field of ["phase", "area", "sourceCountry", "targetCountry", "eventId", "choiceId", "army"]) {
        delete next[field];
      }
    }
  }
  return next;
}
