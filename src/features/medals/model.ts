import type {
  CanonicalAirForceMedalLevel,
  CanonicalArmourMedalLevel,
  CanonicalArtilleryMedalLevel,
  CanonicalCommerceMedalLevel,
  CanonicalCommanderRankRule,
  CanonicalInfantryMedalLevel,
  CanonicalMedal,
  CanonicalMedalRules,
  CanonicalNavyMedalLevel
} from "../../types/contracts";

export const MEDAL_RULES_IMPORT_ID = "project-medal-rules";
export const MEDAL_LEVEL_COUNT = 3;
export const COMMANDER_RANK_COUNT = 15;

export const MEDAL_IDS = Object.freeze([
  "infantry",
  "airForce",
  "artillery",
  "armour",
  "navy",
  "commerce"
] as const satisfies readonly CanonicalMedal["id"][]);

export type MedalId = (typeof MEDAL_IDS)[number];
export type MedalLevel =
  | CanonicalInfantryMedalLevel
  | CanonicalAirForceMedalLevel
  | CanonicalArtilleryMedalLevel
  | CanonicalArmourMedalLevel
  | CanonicalNavyMedalLevel
  | CanonicalCommerceMedalLevel;

export type MedalFieldKey =
  | "infantryUpgrade"
  | "infantryAssault"
  | "infantryDefence"
  | "airAttackBonus"
  | "airRangeBonus"
  | "airNoCooldown"
  | "artilleryUpgrade"
  | "rocketUpgrade"
  | "artilleryDefence"
  | "armourUpgrade"
  | "tankUpgrade"
  | "heavyTankUpgrade"
  | "navyLandTransport"
  | "destroyerUpgrade"
  | "cruiserUpgrade"
  | "battleshipUpgrade"
  | "carrierUpgrade"
  | "moneyPercent"
  | "industryPercent";

export type CommanderRankFieldKey = Exclude<
  keyof CanonicalCommanderRankRule,
  "level" | "sourceAttributes"
>;

export interface RuleFieldDefinition<TKey extends string> {
  readonly key: TKey;
  readonly kind: "number" | "boolean";
  readonly labelKey: string;
  readonly min?: number;
  readonly max?: number;
  readonly suffixKey?: string;
}

const upgradeField = (
  key: MedalFieldKey,
  labelKey: string
): RuleFieldDefinition<MedalFieldKey> => ({
  key,
  kind: "number",
  labelKey,
  min: 0,
  max: 5
});

const medalField = (
  definition: RuleFieldDefinition<MedalFieldKey>
): RuleFieldDefinition<MedalFieldKey> => Object.freeze(definition);

export const MEDAL_FIELD_DEFINITIONS: Readonly<
  Record<MedalId, readonly RuleFieldDefinition<MedalFieldKey>[]>
> = Object.freeze({
  infantry: Object.freeze([
    upgradeField("infantryUpgrade", "medals.field.infantry-upgrade"),
    medalField({
      key: "infantryAssault",
      kind: "boolean",
      labelKey: "medals.field.infantry-assault"
    }),
    medalField({
      key: "infantryDefence",
      kind: "boolean",
      labelKey: "medals.field.infantry-defence"
    })
  ]),
  airForce: Object.freeze([
    medalField({
      key: "airAttackBonus",
      kind: "number",
      labelKey: "medals.field.air-attack-bonus",
      min: 0,
      max: 20
    }),
    medalField({
      key: "airRangeBonus",
      kind: "number",
      labelKey: "medals.field.air-range-bonus",
      min: 0,
      max: 2000
    }),
    medalField({
      key: "airNoCooldown",
      kind: "boolean",
      labelKey: "medals.field.air-no-cooldown"
    })
  ]),
  artillery: Object.freeze([
    upgradeField("artilleryUpgrade", "medals.field.artillery-upgrade"),
    upgradeField("rocketUpgrade", "medals.field.rocket-upgrade"),
    medalField({
      key: "artilleryDefence",
      kind: "boolean",
      labelKey: "medals.field.artillery-defence"
    })
  ]),
  armour: Object.freeze([
    upgradeField("armourUpgrade", "medals.field.armour-upgrade"),
    upgradeField("tankUpgrade", "medals.field.tank-upgrade"),
    upgradeField("heavyTankUpgrade", "medals.field.heavy-tank-upgrade")
  ]),
  navy: Object.freeze([
    medalField({
      key: "navyLandTransport",
      kind: "boolean",
      labelKey: "medals.field.navy-land-transport"
    }),
    upgradeField("destroyerUpgrade", "medals.field.destroyer-upgrade"),
    upgradeField("cruiserUpgrade", "medals.field.cruiser-upgrade"),
    upgradeField("battleshipUpgrade", "medals.field.battleship-upgrade"),
    upgradeField("carrierUpgrade", "medals.field.carrier-upgrade")
  ]),
  commerce: Object.freeze([
    medalField({
      key: "moneyPercent",
      kind: "number",
      labelKey: "medals.field.money-percent",
      min: 0,
      max: 500,
      suffixKey: "medals.unit.percent"
    }),
    medalField({
      key: "industryPercent",
      kind: "number",
      labelKey: "medals.field.industry-percent",
      min: 0,
      max: 500,
      suffixKey: "medals.unit.percent"
    })
  ])
});

export const COMMANDER_RANK_FIELDS: readonly RuleFieldDefinition<CommanderRankFieldKey>[] = Object.freeze([
  {
    key: "attack",
    kind: "number",
    labelKey: "medals.rank.attack",
    min: 0,
    max: 20
  },
  {
    key: "defence",
    kind: "number",
    labelKey: "medals.rank.defence",
    min: 0,
    max: 20
  },
  {
    key: "turnRecovery",
    kind: "number",
    labelKey: "medals.rank.turn-recovery",
    min: 0,
    max: 9999
  },
  {
    key: "instantRecovery",
    kind: "number",
    labelKey: "medals.rank.instant-recovery",
    min: 0,
    max: 9999
  },
  {
    key: "maxHpPercentage",
    kind: "number",
    labelKey: "medals.rank.max-hp-percentage",
    min: 0,
    max: 500,
    suffixKey: "medals.unit.percent"
  },
  {
    key: "coolDown",
    kind: "number",
    labelKey: "medals.rank.cool-down",
    min: 0,
    max: 99
  }
] satisfies readonly RuleFieldDefinition<CommanderRankFieldKey>[]);

export interface MedalRuleDraftIssue {
  readonly path: string;
  readonly code: "structure" | "type" | "range";
  readonly messageKey: string;
  readonly messageParams?: Readonly<Record<string, string | number>>;
}

export function cloneMedalRules(rules: CanonicalMedalRules): CanonicalMedalRules {
  return structuredClone(rules);
}

export function medalRulesEqual(
  left: CanonicalMedalRules | null,
  right: CanonicalMedalRules | null
): boolean {
  return JSON.stringify(left) === JSON.stringify(right);
}

export function medalLabelKey(id: MedalId): string {
  return id === "airForce" ? "medals.type.air-force" : `medals.type.${id}`;
}

export function readMedalField(
  level: MedalLevel,
  key: MedalFieldKey
): number | boolean {
  const value = (level as unknown as Record<string, unknown>)[key];
  if (typeof value !== "number" && typeof value !== "boolean") {
    throw new Error(`勋章等级字段 ${key} 不属于当前勋章类型。`);
  }
  return value;
}

export function updateMedalField(
  rules: CanonicalMedalRules,
  medalId: MedalId,
  levelValue: number,
  field: RuleFieldDefinition<MedalFieldKey>,
  value: number | boolean
): CanonicalMedalRules {
  assertFieldValue(field, value);
  const next = cloneMedalRules(rules);
  const medal = next.medals.find((candidate) => candidate.id === medalId);
  const level = medal?.levels.find((candidate) => candidate.level === levelValue);
  if (!medal || !level || !MEDAL_FIELD_DEFINITIONS[medalId].some(
    (candidate) => candidate.key === field.key
  )) {
    throw new Error(`勋章规则目标 ${medalId}/${levelValue}/${field.key} 不存在。`);
  }
  (level as unknown as Record<string, unknown>)[field.key] = value;
  return next;
}

export function updateCommanderRankField(
  rules: CanonicalMedalRules,
  rankLevel: number,
  field: RuleFieldDefinition<CommanderRankFieldKey>,
  value: number
): CanonicalMedalRules {
  assertFieldValue(field, value);
  const next = cloneMedalRules(rules);
  const rank = next.commanderRanks.find((candidate) => candidate.level === rankLevel);
  if (!rank) throw new Error(`军衔等级 ${rankLevel} 不存在。`);
  rank[field.key] = value;
  return next;
}

export function validateMedalRulesDraft(
  rules: CanonicalMedalRules
): readonly MedalRuleDraftIssue[] {
  const issues: MedalRuleDraftIssue[] = [];
  validateInteger(issues, "initialMedals", rules.initialMedals, 0, 999999);

  if (rules.medals.length !== MEDAL_IDS.length) {
    issues.push(structureIssue("medals", MEDAL_IDS.length));
  }
  for (const id of MEDAL_IDS) {
    const matches = rules.medals.filter((medal) => medal.id === id);
    if (matches.length !== 1) {
      issues.push(structureIssue(`medals.${id}`, 1));
      continue;
    }
    const medal = matches[0];
    if (!medal || medal.levels.length !== MEDAL_LEVEL_COUNT) {
      issues.push(structureIssue(`medals.${id}.levels`, MEDAL_LEVEL_COUNT));
      continue;
    }
    for (let levelValue = 1; levelValue <= MEDAL_LEVEL_COUNT; levelValue += 1) {
      const levels = medal.levels.filter((level) => level.level === levelValue);
      if (levels.length !== 1) {
        issues.push(structureIssue(`medals.${id}.levels.${levelValue}`, 1));
        continue;
      }
      const level = levels[0];
      if (!level) continue;
      for (const field of MEDAL_FIELD_DEFINITIONS[id]) {
        const value = (level as unknown as Record<string, unknown>)[field.key];
        validateField(issues, `medals.${id}.${levelValue}.${field.key}`, field, value);
      }
    }
  }

  if (rules.commanderRanks.length !== COMMANDER_RANK_COUNT) {
    issues.push(structureIssue("commanderRanks", COMMANDER_RANK_COUNT));
  }
  for (let level = 0; level < COMMANDER_RANK_COUNT; level += 1) {
    const ranks = rules.commanderRanks.filter((rank) => rank.level === level);
    if (ranks.length !== 1) {
      issues.push(structureIssue(`commanderRanks.${level}`, 1));
      continue;
    }
    const rank = ranks[0];
    if (!rank) continue;
    for (const field of COMMANDER_RANK_FIELDS) {
      validateField(
        issues,
        `commanderRanks.${level}.${field.key}`,
        field,
        rank[field.key]
      );
    }
  }
  return issues;
}

function assertFieldValue<TKey extends string>(
  field: RuleFieldDefinition<TKey>,
  value: number | boolean
): void {
  if (field.kind === "boolean") {
    if (typeof value !== "boolean") throw new TypeError(`${field.key} 必须是布尔值。`);
    return;
  }
  if (typeof value !== "number" || !Number.isFinite(value)) {
    throw new TypeError(`${field.key} 必须是有限数值。`);
  }
}

function validateField<TKey extends string>(
  issues: MedalRuleDraftIssue[],
  path: string,
  field: RuleFieldDefinition<TKey>,
  value: unknown
): void {
  if (field.kind === "boolean") {
    if (typeof value !== "boolean") {
      issues.push({ path, code: "type", messageKey: "medals.validation.boolean" });
    }
    return;
  }
  validateInteger(
    issues,
    path,
    value,
    field.min ?? Number.MIN_SAFE_INTEGER,
    field.max ?? Number.MAX_SAFE_INTEGER
  );
}

function validateInteger(
  issues: MedalRuleDraftIssue[],
  path: string,
  value: unknown,
  min: number,
  max: number
): void {
  if (typeof value !== "number" || !Number.isInteger(value)) {
    issues.push({ path, code: "type", messageKey: "medals.validation.integer" });
    return;
  }
  if (value < min || value > max) {
    issues.push({
      path,
      code: "range",
      messageKey: "medals.validation.range",
      messageParams: { min, max }
    });
  }
}

function structureIssue(path: string, expected: number): MedalRuleDraftIssue {
  return {
    path,
    code: "structure",
    messageKey: "medals.validation.structure",
    messageParams: { expected }
  };
}
