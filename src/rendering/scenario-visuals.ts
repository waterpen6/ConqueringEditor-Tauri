import type { CanonicalScenarioCountry } from "../types/contracts";
import { isCustomAlliance } from "../features/countries/alliance";


export const SCENARIO_CLOSED_AREA_RGBA = 0xffffffff;
export const SCENARIO_NEUTRAL_AREA_RGBA = 0xffffff00;

export const SCENARIO_CLOSED_SEA_AREA_RGBA = 0xb9bfc3c0;
export const SCENARIO_TRANSPARENT_AREA_RGBA = 0xffffff00;

export function scenarioCountryRgba(
  country: Pick<CanonicalScenarioCountry, "red" | "green" | "blue" | "alpha">
): number {
  const red = scenarioColorChannel(country.red, 128);
  const green = scenarioColorChannel(country.green, 128);
  const blue = scenarioColorChannel(country.blue, 128);
  const alpha = scenarioColorChannel(country.alpha, 255);
  return (((red << 24) | (green << 16) | (blue << 8) | alpha) >>> 0);
}

export function scenarioCountryHex(
  country: Pick<CanonicalScenarioCountry, "red" | "green" | "blue">
): number {
  const red = scenarioColorChannel(country.red, 128);
  const green = scenarioColorChannel(country.green, 128);
  const blue = scenarioColorChannel(country.blue, 128);
  return (red << 16) | (green << 8) | blue;
}

export function scenarioArmyBaseHex(
  country: Pick<CanonicalScenarioCountry, "alliance">
): number {
  const alliance = country.alliance.trim().toLocaleLowerCase("en-US");
  if (isCustomAlliance(alliance)) return Number.parseInt(alliance.slice(1), 16);
  const index = alliance === "n"
    ? 4
    : /^[a-z]$/u.test(alliance)
      ? alliance.charCodeAt(0) - 96
      : 4;
  if (index < 1) return 0xcccccc;
  if (index === 4) return 0xffffff;
  const hue = ALLIANCE_HUES[(index - 1) % ALLIANCE_HUES.length]!;
  const darkGroup = index > ALLIANCE_HUES.length;
  return hsvToHex(hue, darkGroup ? 0.34 : 0.55, darkGroup ? 0.74 : 1);
}

const ALLIANCE_HUES = [195, 112, 359, 332, 305, 288, 262, 230, 168, 140, 82, 54, 26] as const;

function hsvToHex(hue: number, saturation: number, value: number): number {
  const normalizedHue = ((hue % 360) + 360) % 360;
  const chroma = value * saturation;
  const segment = normalizedHue / 60;
  const secondary = chroma * (1 - Math.abs((segment % 2) - 1));
  const [red, green, blue] = segment < 1
    ? [chroma, secondary, 0]
    : segment < 2
      ? [secondary, chroma, 0]
      : segment < 3
        ? [0, chroma, secondary]
        : segment < 4
          ? [0, secondary, chroma]
          : segment < 5
            ? [secondary, 0, chroma]
            : [chroma, 0, secondary];
  const match = value - chroma;
  return (toByte(red + match) << 16) | (toByte(green + match) << 8) | toByte(blue + match);
}

function toByte(value: number): number {
  return Math.round(Math.min(1, Math.max(0, value)) * 255);
}

function scenarioColorChannel(value: string, fallback: number): number {
  const parsed = Number(value);
  return Number.isFinite(parsed)
    ? Math.min(255, Math.max(0, Math.round(parsed)))
    : fallback;
}
