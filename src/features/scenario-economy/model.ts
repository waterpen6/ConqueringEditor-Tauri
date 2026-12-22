import type { AreaType, CanonicalConstruction } from "../../types/contracts";
import type { ConstructionRule } from '../../types/gameplay-rules';

export type ScenarioAreaIncomeKind = "money" | "industry";

export interface ScenarioAreaIncomeBreakdown {
  base: number;
  area: number;
  building: number;
  total: number;
}

export function scenarioAreaIncomeBreakdown(
  kind: ScenarioAreaIncomeKind,
  areaType: AreaType,
  base: number,
  construction?: CanonicalConstruction | null,
  rules?: ConstructionRule[]
): ScenarioAreaIncomeBreakdown {
  const levels = areaIncomeLevels(areaType);
  const areaLevel = kind === "money" ? levels.city : levels.industry;
  const matchingConstruction = construction?.kind === (kind === "money" ? "city" : "industry");
  const effectiveLevel = matchingConstruction
    ? Math.max(areaLevel, construction.level)
    : areaLevel;
  const rule = rules?.find(rule => rule.id === (kind === 'money' ? 'city' : 'industry'));
  const income = (level: number) => level > 0 ? rule?.levels[level - 1]?.income ?? level * 5 : 0;
  const area = income(areaLevel);
  const building = income(effectiveLevel) - area;
  return { base, area, building, total: base + area + building };
}

function areaIncomeLevels(areaType: AreaType): { city: number; industry: number } {
  if (areaType === "capital") return { city: 3, industry: 2 };
  if (areaType === "large city") return { city: 2, industry: 1 };
  if (areaType === "normal city") return { city: 1, industry: 0 };
  return { city: 0, industry: 0 };
}
