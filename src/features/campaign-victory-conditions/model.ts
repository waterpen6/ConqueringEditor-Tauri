import type {
  CanonicalBattlePresentation,
  CanonicalBattleVictoryConditionType,
  CanonicalScenario,
  CanonicalScenarioArmy,
  CanonicalStringTableProject,
  StringTableValuePatch
} from "../../types/contracts";
import { documentFor, entryValue } from "../string-tables/model";
import { isArmyInstanceIdentity } from "../scenario-army-identity";

export const CAMPAIGN_VICTORY_CONDITION_TYPES = Object.freeze([
  { id: "eliminateEnemies", label: "消灭全部敌军", target: false },
  { id: "occupyArea", label: "占领指定地块", target: true },
  { id: "defeatArmy", label: "击败指定兵模", target: true }
] as const satisfies readonly {
  id: Exclude<CanonicalBattleVictoryConditionType, "turnLimit">;
  label: string;
  target: boolean;
}[]);

export const CAMPAIGN_GREAT_VICTORY_CONDITION_TYPES = Object.freeze([
  { id: "turnLimit", label: "在指定回合内胜利", target: false },
  ...CAMPAIGN_VICTORY_CONDITION_TYPES
] as const satisfies readonly {
  id: CanonicalBattleVictoryConditionType;
  label: string;
  target: boolean;
}[]);

export type CampaignVictoryConditionType = CanonicalBattleVictoryConditionType;

export interface CampaignVictoryConditionDraft {
  victory: string;
  greatVictory: string;
  victoryCondition: Exclude<CanonicalBattleVictoryConditionType, "turnLimit">;
  victoryTarget: string;
  greatVictoryCondition: CanonicalBattleVictoryConditionType;
  greatVictoryTarget: string;
  age: string;
}

export interface CampaignBattleIntroCopy {
  title: string;
  intro: string;
  titleKey: string;
  introKey: string;
}


export const DEFAULT_VICTORY_TURNS = 100_000;
export const DEFAULT_GREAT_VICTORY_TURNS = 10;
export const MIN_VICTORY_TURNS = 1;
export const MAX_VICTORY_TURNS = 100_000;

export function battleVictoryTurns(
  battle: Pick<CanonicalBattlePresentation, "victory">,
  fallback = DEFAULT_VICTORY_TURNS
): number {
  return normalizedTurnValue(battle.victory, fallback);
}

export function battleGreatVictoryTurns(
  battle: Pick<CanonicalBattlePresentation, "greatVictory">,
  fallback = DEFAULT_GREAT_VICTORY_TURNS
): number {
  return normalizedTurnValue(battle.greatVictory, fallback);
}

export function normalizedTurnValue(value: string | undefined, fallback: number): number {
  const parsed = Number(value);
  return Number.isSafeInteger(parsed)
    && parsed >= MIN_VICTORY_TURNS
    && parsed <= MAX_VICTORY_TURNS
    ? parsed
    : fallback;
}

export function victoryConditionDraft(
  battle: CanonicalBattlePresentation,
  draft: CampaignVictoryConditionDraft
): CanonicalBattlePresentation {
  return {
    ...battle,
    victory: draft.victory.trim(),
    greatVictory: draft.greatVictory.trim(),
    victoryCondition: draft.victoryCondition,
    ...(conditionNeedsTarget(draft.victoryCondition)
      ? { victoryTarget: draft.victoryTarget.trim() }
      : { victoryTarget: undefined }),
    greatVictoryCondition: draft.greatVictoryCondition,
    ...(conditionNeedsTarget(draft.greatVictoryCondition)
      ? { greatVictoryTarget: draft.greatVictoryTarget.trim() }
      : { greatVictoryTarget: undefined }),
    age: draft.age.trim() || undefined
  };
}

export function validateVictoryConditionDraft(
  draft: CampaignVictoryConditionDraft,
  scenario: CanonicalScenario | null
): string {
  const normal = Number(draft.victory.trim());
  const great = Number(draft.greatVictory.trim());
  if (!Number.isSafeInteger(normal) || normal < MIN_VICTORY_TURNS || normal > MAX_VICTORY_TURNS) {
    return `胜利失败期限必须是 ${MIN_VICTORY_TURNS} 到 ${MAX_VICTORY_TURNS} 的整数。`;
  }
  if (!Number.isSafeInteger(great) || great < MIN_VICTORY_TURNS || great > MAX_VICTORY_TURNS) {
    return `重大胜利回合参考必须是 ${MIN_VICTORY_TURNS} 到 ${MAX_VICTORY_TURNS} 的整数。`;
  }
  if (great > normal) {
    return "重大胜利回合参考不能大于胜利失败期限。";
  }
  const victoryTargetError = validateConditionTarget(
    draft.victoryCondition,
    draft.victoryTarget,
    scenario,
    "胜利"
  );
  if (victoryTargetError) return victoryTargetError;
  const greatTargetError = validateConditionTarget(
    draft.greatVictoryCondition,
    draft.greatVictoryTarget,
    scenario,
    "重大胜利"
  );
  if (greatTargetError) return greatTargetError;
  if (invalidDisplayText(draft.age, 64)) {
    return "年代不能包含控制字符，且 UTF-8 编码后不能超过 64 字节。";
  }
  return "";
}

export function campaignBattleIntroCopy(
  project: CanonicalStringTableProject | null | undefined,
  battle: Pick<CanonicalBattlePresentation, "series" | "level" | "title" | "name">
): CampaignBattleIntroCopy {
  const titleKey = `${battle.series} battle name ${battle.level}`;
  const introKey = `${battle.series} battle intro ${battle.level}`;
  const title = entryValue(project, "cn", "desktop", titleKey)
    ?? entryValue(project, "cn", "ipad", titleKey)
    ?? battle.title
    ?? battle.name;
  const intro = entryValue(project, "cn", "desktop", introKey)
    ?? entryValue(project, "cn", "ipad", introKey)
    ?? "";
  return {
    title: decodeGameMultilineText(title),
    intro: decodeGameMultilineText(intro),
    titleKey,
    introKey
  };
}

export function campaignBattleIntroPatches(
  project: CanonicalStringTableProject | null | undefined,
  battle: Pick<CanonicalBattlePresentation, "series" | "level" | "title" | "name">,
  title: string,
  intro: string
): StringTableValuePatch[] {
  const copy = campaignBattleIntroCopy(project, battle);
  const values = [
    [copy.titleKey, encodeGameMultilineText(title)],
    [copy.introKey, encodeGameMultilineText(intro)]
  ] as const;
  const patches: StringTableValuePatch[] = [];
  for (const device of ["desktop", "ipad"] as const) {
    if (!documentFor(project, "cn", device)) continue;
    for (const [key, value] of values) {
      if (entryValue(project, "cn", device, key) === value) continue;
      patches.push({ locale: "cn", device, key, value });
    }
  }
  return patches;
}

function decodeGameMultilineText(value: string): string {
  return value.replaceAll("\\n", "\n");
}

function encodeGameMultilineText(value: string): string {
  return value.replaceAll("\r\n", "\n").replaceAll("\r", "\n").replaceAll("\n", "\\n");
}

export function conditionNeedsTarget(kind: CanonicalBattleVictoryConditionType): boolean {
  return kind === "occupyArea" || kind === "defeatArmy";
}

export function victoryConditionText(
  kind: CanonicalBattleVictoryConditionType,
  target: string | undefined,
  turns: number,
  scenario: CanonicalScenario | null
): string {
  if (kind === "turnLimit") return `${turns} 回合内`;
  if (kind === "eliminateEnemies") return "消灭全部敌军";
  if (kind === "occupyArea") return target ? `占领地块 ${target}` : "选择目标地块";
  const army = target ? findScenarioArmy(scenario, target) : null;
  if (army) return `击败${army.displayName?.trim() || army.unitType}`;
  const parsed = target ? parseArmyTarget(target) : null;
  return parsed ? `击败地块 ${parsed.areaId} 的第 ${parsed.armyIndex + 1} 支部队` : "选择目标兵模";
}

export function findScenarioArmy(
  scenario: CanonicalScenario | null,
  instanceId: string
): CanonicalScenarioArmy | null {
  if (!scenario) return null;
  for (const area of Object.values(scenario.areas)) {
    const army = area.armies.find((candidate) => candidate.instanceId === instanceId);
    if (army) return army;
  }
  return null;
}

export function parseArmyTarget(
  value: string
): { areaId: number; armyIndex: number } | null {
  const match = /^area:(0|[1-9]\d*):army:(0|[1-9]\d*)$/.exec(value);
  if (!match) return null;
  return { areaId: Number(match[1]), armyIndex: Number(match[2]) };
}

function validateConditionTarget(
  kind: CanonicalBattleVictoryConditionType,
  target: string,
  scenario: CanonicalScenario | null,
  label: string
): string {
  if (!conditionNeedsTarget(kind)) return "";
  if (!scenario) return `${label}目标需要先载入对应剧本。`;
  if (kind === "occupyArea") {
    if (!/^(?:0|[1-9]\d*)$/.test(target)) return `${label}尚未选择目标地块。`;
    return scenario.areas[target] ? "" : `${label}目标地块 ${target} 不在当前剧本中。`;
  }
  if (!isArmyInstanceIdentity(target)) return `${label}尚未选择目标兵模。`;
  return findScenarioArmy(scenario, target)
    ? ""
    : `${label}目标兵模已经不在当前剧本中，请重新选择。`;
}

function invalidDisplayText(value: string, maximumBytes: number): boolean {
  return /[\u0000-\u001f\u007f]/u.test(value)
    || new TextEncoder().encode(value).length > maximumBytes;
}
