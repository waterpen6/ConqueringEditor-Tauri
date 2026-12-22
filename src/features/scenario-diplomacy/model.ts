import type {
  CanonicalDiplomacyRules,
  CanonicalScenario,
  DiplomacyBetrayalPolicy,
  DiplomacyRelationState
} from "../../types/contracts";

import { isCustomAlliance, isNumericAlliance } from "../countries/alliance";

export const MAX_DIPLOMACY_RELATIONS = 499500;
export const DIPLOMACY_RELATION_STATES = ["war", "peace", "alliance"] as const;
export type DiplomacyCellState = DiplomacyRelationState | "unset";

export interface DiplomacyDraft {
  readonly configured: boolean;
  readonly enabled: boolean;
  readonly allowAlliedAttack: boolean;
  readonly betrayalPolicy: DiplomacyBetrayalPolicy;
  readonly allowAlliedOccupation: boolean;
  readonly alliedOccupationPolicy: DiplomacyBetrayalPolicy;
  readonly relations: Readonly<Record<string, DiplomacyRelationState>>;
}

export interface DiplomacyDraftIssue {
  readonly path: string;
  readonly code: "alliance" | "pair" | "state" | "limit";
  readonly messageKey: string;
  readonly messageParams?: Readonly<Record<string, string | number>>;
}

export function createDiplomacyDraft(
  rules: CanonicalDiplomacyRules | null | undefined
): DiplomacyDraft {
  const relations: Record<string, DiplomacyRelationState> = {};
  for (const relation of rules?.relations ?? []) {
    const key = diplomacyPairKey(relation.from, relation.to);
    if (key) relations[key] = relation.state;
  }
  return {
    configured: Boolean(rules),
    enabled: rules?.enabled ?? false,
    allowAlliedAttack: rules?.allowAlliedAttack ?? false,
    betrayalPolicy: rules?.betrayalPolicy ?? "war",
    allowAlliedOccupation: rules?.allowAlliedOccupation ?? false,
    alliedOccupationPolicy: rules?.alliedOccupationPolicy ?? "war",
    relations
  };
}

export function serializeDiplomacyDraft(
  draft: DiplomacyDraft
): CanonicalDiplomacyRules | null {
  if (!draft.configured) return null;
  return {
    enabled: draft.enabled,
    allowAlliedAttack: draft.allowAlliedAttack,
    betrayalPolicy: draft.betrayalPolicy,
    allowAlliedOccupation: draft.allowAlliedOccupation,
    alliedOccupationPolicy: draft.alliedOccupationPolicy,
    relations: Object.entries(draft.relations)
      .map(([key, state]) => {
        const [from = "", to = ""] = key.split(":");
        return { from, to, state };
      })
      .sort((left, right) => {
        if (left.from !== right.from) return left.from < right.from ? -1 : 1;
        return left.to === right.to ? 0 : left.to < right.to ? -1 : 1;
      })
  };
}

export function diplomacyDraftEqual(
  draft: DiplomacyDraft,
  baseline: CanonicalDiplomacyRules | null | undefined
): boolean {
  return diplomacyFingerprint(serializeDiplomacyDraft(draft)) === diplomacyFingerprint(baseline);
}

export function diplomacyFingerprint(
  rules: CanonicalDiplomacyRules | null | undefined
): string {
  if (!rules) return "unconfigured";
  return JSON.stringify({
    ...rules,
    relations: [...rules.relations].sort((left, right) =>
      diplomacyPairKey(left.from, left.to).localeCompare(diplomacyPairKey(right.from, right.to))
    )
  });
}

export function diplomacyPairKey(first: string, second: string): string {
  const from = normalizeDiplomacyAlliance(first);
  const to = normalizeDiplomacyAlliance(second);
  if (!from || !to || from === to) return "";
  return from < to ? `${from}:${to}` : `${to}:${from}`;
}

export function normalizeDiplomacyAlliance(value: string): string {
  if (isCustomAlliance(value)) return value;
  if (/^[a-z]$/.test(value) && value !== "d" && value !== "n") return value;
  if (!isNumericAlliance(value) || ["0", "4", "14", "93"].includes(value)) return "";
  const numeric = Number(value);
  if (numeric >= 0x01000000 && numeric <= 0x01ffffff) {
    return `x${(numeric & 0xffffff).toString(16).padStart(6, "0")}`;
  }
  if (numeric > 26) return value;
  const alliance = String.fromCharCode(96 + numeric);
  return alliance === "d" || alliance === "n" ? "" : alliance;
}

export function scenarioDiplomacyAlliances(
  scenario: CanonicalScenario,
  draft: DiplomacyDraft
): readonly string[] {
  const alliances = new Set<string>();
  for (const country of scenario.countries) {
    const alliance = normalizeDiplomacyAlliance(country.alliance);
    if (alliance) alliances.add(alliance);
  }
  for (const key of Object.keys(draft.relations)) {
    const [from, to] = key.split(":");
    if (from) alliances.add(from);
    if (to) alliances.add(to);
  }
  return [...alliances].sort();
}

export function relationState(
  draft: DiplomacyDraft,
  first: string,
  second: string
): DiplomacyCellState {
  const key = diplomacyPairKey(first, second);
  return key ? draft.relations[key] ?? "unset" : "unset";
}

export function effectiveRelationState(
  draft: DiplomacyDraft,
  first: string,
  second: string
): DiplomacyRelationState {
  const from = normalizeDiplomacyAlliance(first);
  const to = normalizeDiplomacyAlliance(second);
  if (first === "93" || second === "93") return first === second ? "alliance" : "peace";
  if (!from || !to) {
    const neutral = (value: string): boolean => value === "d" || value === "4";
    const unaligned = (value: string): boolean => value === "n" || value === "14" || value === "-1";
    if (neutral(first) && neutral(second)) return "alliance";
    
    return to && (neutral(first) || unaligned(first)) ? "war" : "peace";
  }
  if (from === to) return "alliance";
  if (!draft.enabled) return "war";
  const direct = relationState(draft, from, to);
  if (direct === "war" || direct === "alliance") return direct;
  
  const component = (start: string): Set<string> => {
    const members = new Set([start]);
    for (const member of members) {
      for (const [key, state] of Object.entries(draft.relations)) {
        if (state !== "alliance") continue;
        const [left = "", right = ""] = key.split(":");
        if (left === member) members.add(right);
        if (right === member) members.add(left);
      }
    }
    return members;
  };
  const left = component(from);
  const right = component(to);
  for (const member of left) {
    for (const other of right) {
      if (relationState(draft, member, other) === "war") return "war";
    }
  }
  return "peace";
}

export function withDiplomacyRelation(
  draft: DiplomacyDraft,
  first: string,
  second: string,
  state: DiplomacyCellState
): DiplomacyDraft {
  const key = diplomacyPairKey(first, second);
  if (!key) return draft;
  const relations = { ...draft.relations };
  if (state === "unset") delete relations[key];
  else relations[key] = state;
  return { ...draft, relations };
}

export function validateDiplomacyDraft(
  draft: DiplomacyDraft
): readonly DiplomacyDraftIssue[] {
  if (!draft.configured) return [];
  const issues: DiplomacyDraftIssue[] = [];
  const entries = Object.entries(draft.relations);
  if (entries.length > MAX_DIPLOMACY_RELATIONS) {
    issues.push({
      path: "diplomacy.relations",
      code: "limit",
      messageKey: "diplomacy.validation.limit",
      messageParams: { maximum: MAX_DIPLOMACY_RELATIONS }
    });
  }
  entries.forEach(([key, state], index) => {
    const path = `diplomacy.relations[${index}]`;
    const [from = "", to = "", extra] = key.split(":");
    if (!normalizeDiplomacyAlliance(from) || !normalizeDiplomacyAlliance(to)) {
      issues.push({ path, code: "alliance", messageKey: "diplomacy.validation.alliance" });
    } else if (extra !== undefined || from >= to) {
      issues.push({ path, code: "pair", messageKey: "diplomacy.validation.pair" });
    }
    if (!DIPLOMACY_RELATION_STATES.includes(state)) {
      issues.push({ path: `${path}.state`, code: "state", messageKey: "diplomacy.validation.state" });
    }
  });
  return issues;
}
