import type {
  CanonicalScenarioArea,
  CanonicalScenarioArmy,
  ConstructionKind,
  ScenarioAreaObjectState,
  ScenarioArmyDraft
} from "../../types/contracts";
import type { TranslationParams } from "../../i18n/contracts";
import type { ScenarioEditorValidationIssue } from "../../scenario-editors/contracts";

export const MAX_AREA_ARMIES = 4;
export const MAX_ARMY_DISPLAY_NAME_LENGTH = 32;

type ScenarioAreaObjectStateSource = {
  readonly construction: Readonly<ScenarioAreaObjectState["construction"]>;
  readonly resourceBuilding?: Readonly<NonNullable<ScenarioAreaObjectState["resourceBuilding"]>>;
  readonly installation: ScenarioAreaObjectState["installation"];
  readonly armies: readonly Readonly<ScenarioArmyDraft>[];
};

export function maximumConstructionLevel(kind: ConstructionKind): number {
  if (kind === "city" || kind === "industry") return 10;
  if (kind === "airport") return 1;
  return 0;
}

export function createArmyDraft(army?: CanonicalScenarioArmy): ScenarioArmyDraft {
  return {
    instanceId: army?.instanceId ?? null,
    commanderPortrait: army?.sourceAttributes.commanderPortrait ?? "",
    absoluteHp: army?.sourceAttributes.editorHpMode === "absolute-v1" ? true : undefined,
    unitType: army?.unitType ?? "infantry",
    displayName: army?.displayName ?? null,
    level: army?.level ?? 1,
    cards: army?.cards ?? 0,
    strength: army?.strength ?? null,
    hp: army?.hp ?? null,
    maxHp: army?.maxHp ?? null,
    movement: army?.movement ?? null,
    minAttack: army?.minAttack ?? null,
    maxAttack: army?.maxAttack ?? null,
    exp: army?.exp ?? null,
    active: army?.active ?? null,
    direction: army?.direction ?? null,
    morale: army?.morale ?? null,
    moraleUpTurn: army?.moraleUpTurn ?? null
  };
}

export function createScenarioAreaObjectState(area: CanonicalScenarioArea): ScenarioAreaObjectState {
  return {
    construction: { ...area.construction },
    installation: area.installation,
    armies: area.armies.map(createArmyDraft)
  };
}

export function cloneScenarioAreaObjectState(
  state: ScenarioAreaObjectStateSource
): ScenarioAreaObjectState {
  return {
    construction: { ...state.construction },
    ...(state.resourceBuilding ? { resourceBuilding: { ...state.resourceBuilding } } : {}),
    installation: state.installation,
    armies: state.armies.map((army) => ({ ...army }))
  };
}

export function scenarioAreaObjectStatesEqual(
  left: ScenarioAreaObjectState,
  right: ScenarioAreaObjectState
): boolean {
  
  
  const orderedFields = (_key: string, value: unknown): unknown => {
    if (!value || typeof value !== "object" || Array.isArray(value)) return value;
    const fields = value as Record<string, unknown>;
    return Object.fromEntries(Object.keys(fields).sort().map(key => [key, fields[key]]));
  };
  return JSON.stringify(left, orderedFields) === JSON.stringify(right, orderedFields);
}

export function normalizeConstructionLevel(state: ScenarioAreaObjectState): void {
  const maximum = maximumConstructionLevel(state.construction.kind);
  state.construction.level = maximum === 0 ? 0 : Math.min(maximum, Math.max(1, state.construction.level));
}

export function validateScenarioConstructionState(
  state: ScenarioAreaObjectState
): ScenarioEditorValidationIssue[] {
  const issues: ScenarioEditorValidationIssue[] = [];
  const maximum = maximumConstructionLevel(state.construction.kind);
  if (
    (maximum === 0 && state.construction.level !== 0) ||
    (maximum > 0 && (state.construction.level < 1 || state.construction.level > maximum))
  ) {
    issues.push(
      issue(
        "construction-level",
        "construction.level",
        `建筑等级必须在 ${maximum === 0 ? 0 : 1} 到 ${maximum} 之间。`,
        { minimum: maximum === 0 ? 0 : 1, maximum }
      )
    );
  }
  return issues;
}

export function validateScenarioArmiesState(
  state: ScenarioAreaObjectState,
  countryId: string,
  runtimeProfile?: string | null
): ScenarioEditorValidationIssue[] {
  const issues: ScenarioEditorValidationIssue[] = [];
  if (state.armies.length > MAX_AREA_ARMIES) {
    issues.push(
      issue("army-limit", "armies", `每个地块最多配置 ${MAX_AREA_ARMIES} 个驻军。`, {
        maximum: MAX_AREA_ARMIES
      })
    );
  }
  if (!countryId && state.armies.length > 0) {
    issues.push(issue("country-required", "armies", "无所属国家的地块不能配置驻军。"));
  }
  const existingIds = new Set<string>();
  state.armies.forEach((army, index) => {
    const label = `驻军 ${index + 1}`;
    const path = `armies.${index}`;
    const params = { index: index + 1 };
    if (
      !army.unitType.trim() ||
      army.unitType.length > 128 ||
      /[<>&\u0000-\u001f\u007f]/u.test(army.unitType)
    ) {
      issues.push(issue("army-unit-type", `${path}.unitType`, `${label}的兵种标识无效。`, params));
    }
    if (
      army.displayName !== null &&
      (Array.from(army.displayName).length > MAX_ARMY_DISPLAY_NAME_LENGTH ||
        /[\u0000-\u001f\u007f-\u009f]/u.test(army.displayName))
    ) {
      issues.push(
        issue(
          "army-display-name",
          `${path}.displayName`,
          `${label}的兵种显示名必须不超过 ${MAX_ARMY_DISPLAY_NAME_LENGTH} 个字符且不能包含控制字符。`,
          { ...params, maximum: MAX_ARMY_DISPLAY_NAME_LENGTH }
        )
      );
    }
    if (!Number.isInteger(army.level) || army.level < 0 || army.level > 4) {
      issues.push(issue("army-level", `${path}.level`, `${label}的等级必须在 0 到 4 之间。`, {
        ...params,
        maximum: 4
      }));
    }
    if (!Number.isInteger(army.cards) || army.cards < 0 || army.cards > 15) {
      issues.push(issue("army-cards", `${path}.cards`, `${label}的卡片位必须在 0 到 15 之间。`, {
        ...params,
        maximum: 15
      }));
    }
    if (army.instanceId && existingIds.has(army.instanceId)) {
      issues.push(
        issue(
          "army-duplicate-instance",
          `${path}.instanceId`,
          `${label}重复引用同一个驻军实例。`,
          params
        )
      );
    }
    if (army.instanceId) existingIds.add(army.instanceId);
    validateNullableInteger(issues, path, index, "strength", "兵力", army.strength, 9999);
    validateNullableInteger(issues, path, index, "hp", "当前 HP", army.hp, 9999, "hp", 1);
    validateNullableInteger(issues, path, index, "max-hp", "最大 HP", army.maxHp, 9999, "maxHp");
    validateNullableInteger(issues, path, index, "movement", "移动力", army.movement, 99);
    validateNullableInteger(issues, path, index, "min-attack", "最小攻击", army.minAttack, 9999, "minAttack");
    validateNullableInteger(issues, path, index, "max-attack", "最大攻击", army.maxAttack, 9999, "maxAttack");
    validateNullableInteger(issues, path, index, "exp", "经验", army.exp, 999999);
    validateNullableInteger(issues, path, index, "morale", "士气", army.morale, maximumArmyMorale(runtimeProfile));
    validateNullableInteger(
      issues,
      path,
      index,
      "morale-up-turn",
      "士气回合",
      army.moraleUpTurn,
      99,
      "moraleUpTurn"
    );
    const effectiveMaxHp = army.maxHp ?? army.strength;
    if (
      army.hp !== null &&
      effectiveMaxHp !== null &&
      effectiveMaxHp > 0 &&
      army.hp > effectiveMaxHp
    ) {
      issues.push(issue("army-hp-order", `${path}.hp`, `${label}的当前 HP 不能大于最大 HP。`, params));
    }
    if (
      army.minAttack !== null &&
      army.maxAttack !== null &&
      army.maxAttack < army.minAttack
    ) {
      issues.push(
        issue(
          "army-attack-order",
          `${path}.maxAttack`,
          `${label}的最大攻击不能小于最小攻击。`,
          params
        )
      );
    }
    if (army.direction !== null && army.direction !== -1 && army.direction !== 1) {
      issues.push(issue("army-direction", `${path}.direction`, `${label}的朝向必须为左、右或继承。`, params));
    }
  });
  return issues;
}

export function validateScenarioAreaObjectState(
  state: ScenarioAreaObjectState,
  countryId: string,
  runtimeProfile?: string | null
): ScenarioEditorValidationIssue[] {
  return [
    ...validateScenarioConstructionState(state),
    ...validateScenarioArmiesState(state, countryId, runtimeProfile)
  ];
}

export function maximumArmyMorale(runtimeProfile?: string | null): number {
  return runtimeProfile === "fuxing-v1" ? 12 : 2;
}

function validateNullableInteger(
  issues: ScenarioEditorValidationIssue[],
  path: string,
  index: number,
  code: string,
  label: string,
  value: number | null,
  maximum: number,
  property = code,
  minimum = 0
): void {
  if (value !== null && (!Number.isInteger(value) || value < minimum || value > maximum)) {
    issues.push(
      issue(
        `army-${code}`,
        `${path}.${property}`,
        `驻军 ${index + 1}的${label}必须在 ${minimum} 到 ${maximum} 之间。`,
        { index: index + 1, minimum, maximum }
      )
    );
  }
}

function issue(
  code: string,
  path: string,
  message: string,
  messageParams?: TranslationParams
): ScenarioEditorValidationIssue {
  return {
    code,
    path,
    message,
    ...(messageParams ? { messageParams } : {})
  };
}
