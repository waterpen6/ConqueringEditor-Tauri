import type {
  CanonicalFogOfWarOverride,
  CanonicalMapDisplayProject
} from "../../types/contracts";

export const DEFAULT_FOG_OF_WAR_COLOR = "#b8b09c";
export const DEFAULT_FOG_OF_WAR_OPACITY_PERCENT = 32;
export const MIN_FOG_OF_WAR_OPACITY_PERCENT = 0;
export const MAX_FOG_OF_WAR_OPACITY_PERCENT = 78;

export function fogOfWarForScenario(
  project: CanonicalMapDisplayProject | null | undefined,
  scenarioId: string
): CanonicalFogOfWarOverride {
  const configured = project?.fogOverrides?.find((entry) => entry.scenarioId === scenarioId);
  return normalizeFogOfWarOverride(scenarioId, configured);
}

export function normalizeFogOfWarOverride(
  scenarioId: string,
  value?: Partial<CanonicalFogOfWarOverride> | null
): CanonicalFogOfWarOverride {
  const color = typeof value?.color === "string" && /^#[0-9a-f]{6}$/i.test(value.color)
    ? value.color.toLocaleLowerCase("en-US")
    : DEFAULT_FOG_OF_WAR_COLOR;
  const opacity = Number.isInteger(value?.opacityPercent)
    ? Number(value?.opacityPercent)
    : DEFAULT_FOG_OF_WAR_OPACITY_PERCENT;
  return {
    scenarioId,
    enabled: value?.enabled === true,
    color,
    opacityPercent: Math.min(
      MAX_FOG_OF_WAR_OPACITY_PERCENT,
      Math.max(MIN_FOG_OF_WAR_OPACITY_PERCENT, opacity)
    )
  };
}

export function withFogOfWarOverride(
  project: CanonicalMapDisplayProject | null | undefined,
  replacement: CanonicalFogOfWarOverride
): CanonicalFogOfWarOverride[] {
  return [
    ...(project?.fogOverrides ?? []).filter(
      (entry) => entry.scenarioId !== replacement.scenarioId
    ),
    normalizeFogOfWarOverride(replacement.scenarioId, replacement)
  ].sort((left, right) => left.scenarioId.localeCompare(right.scenarioId, "en-US"));
}
