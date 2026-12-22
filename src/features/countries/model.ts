import { isCustomAlliance, isNumericAlliance } from "./alliance";
import type {
  CountryFieldContribution,
  CountryFieldGroup
} from "../../country-fields";
import type {
  CanonicalScenario,
  CanonicalScenarioCountry
} from "../../types/contracts";

export const COUNTRY_FIELD_GROUPS: readonly CountryFieldGroup[] = Object.freeze([
  "identity",
  "command",
  "economy",
  "diplomacy",
  "appearance"
]);

export const SCENARIO_FACTION_CODES: readonly string[] = Object.freeze(
  "abcefghijklmopqrstuvwxyz".split("")
);

export const LEGACY_COUNTRY_DEFEAT_RULES: Readonly<Record<string, string>> = Object.freeze({
  all: "失去全部地块（含海域）",
  area: "失去全部地块（含海域）",
  total: "失去全部地块（含海域）",
  none: "不自动战败",
  never: "不自动战败"
});

export function nextCustomCountryId(usedIds: ReadonlySet<string>): string {
  const normalizedIds = new Set([...usedIds].map(id => id.toLocaleLowerCase("en-US")));
  for (let index = 1; index < 10000; index += 1) {
    const candidate = index < 10 ? `custom${index}` : `c${index}`;
    if (!normalizedIds.has(candidate)) return candidate;
  }
  return "";
}

export function createDefaultCountry(id: string, displayName: string): CanonicalScenarioCountry {
  return {
    id, name: id, label: displayName, commander: "common3", ai: "1", controlMode: "", defeated: "land",
    taxFactor: "1", money: "0", industry: "0", techLevel: "1", alliance: "n",
    red: "128", green: "128", blue: "128", alpha: "255"
  };
}

export interface CountryStats {
  areas: number;
  armies: number;
}

export interface CountryCopySource {
  key: string;
  importId: string;
  scenarioFileName: string;
  country: CanonicalScenarioCountry;
}

export type CountryValidationCode = "required" | "bytes" | "option" | "number" | "integer" | "range";

export interface CountryValidationIssue {
  contribution: CountryFieldContribution;
  code: CountryValidationCode;
}

const STANDARD_COUNTRY_NAMES: Readonly<Record<string, string>> = Object.freeze({
  de: "德国",
  ru: "苏联",
  gb: "英国",
  fr: "法国",
  it: "意大利",
  pl: "波兰",
  es: "西班牙",
  yu: "南斯拉夫",
  ro: "罗马尼亚",
  gr: "希腊",
  bg: "保加利亚",
  hu: "匈牙利",
  fl: "芬兰",
  dk: "丹麦",
  nl: "荷兰",
  be: "比利时",
  no: "挪威",
  tr: "土耳其",
  pt: "葡萄牙",
  se: "瑞典",
  ch: "瑞士",
  am: "美国",
  cn: "中国",
  tw: "中国台湾",
  ja: "日本",
  au: "澳大利亚",
  ca: "加拿大",
  mx: "墨西哥",
  nk: "朝鲜",
  rk: "韩国",
  in: "印度",
  ne: "中立",
  te: "测试",
  tes: "测试",
  test: "测试",
  others: "通用"
});

export function buildCountryStats(scenario: CanonicalScenario): Map<string, CountryStats> {
  const result = new Map<string, CountryStats>();
  for (const country of scenario.countries) {
    result.set(country.id, { areas: 0, armies: 0 });
  }
  for (const area of Object.values(scenario.areas)) {
    const stats = result.get(area.countryId);
    if (!stats) continue;
    stats.areas += 1;
    stats.armies += area.armies.length;
  }
  return result;
}

export function validateCountryValues(
  country: CanonicalScenarioCountry | null,
  fields: readonly CountryFieldContribution[]
): readonly CountryValidationIssue[] {
  if (!country) return [];
  const issues: CountryValidationIssue[] = [];
  for (const contribution of fields) {
    const value = country[contribution.field];
    if (contribution.required && !value.trim()) {
      issues.push({ contribution, code: "required" });
      continue;
    }
    if (
      contribution.maxBytes !== undefined
      && new TextEncoder().encode(value).byteLength > contribution.maxBytes
    ) {
      issues.push({ contribution, code: "bytes" });
      continue;
    }
    if (
      contribution.editor === "select"
      && contribution.options
      && !contribution.options.some((option) => option.value === value)
      && !(contribution.field === "alliance" && (value === "d" || isCustomAlliance(value) || isNumericAlliance(value)))
      && !(contribution.field === "defeated" && Object.hasOwn(LEGACY_COUNTRY_DEFEAT_RULES, value))
    ) {
      issues.push({ contribution, code: "option" });
      continue;
    }
    if (contribution.editor !== "number") continue;
    const number = Number(value);
    if (!Number.isFinite(number)) {
      issues.push({ contribution, code: "number" });
      continue;
    }
    if (contribution.step === 1 && !Number.isInteger(number)) {
      issues.push({ contribution, code: "integer" });
      continue;
    }
    if (
      (contribution.min !== undefined && number < contribution.min)
      || (contribution.max !== undefined && number > contribution.max)
    ) {
      issues.push({ contribution, code: "range" });
    }
  }
  return issues;
}

export function countryMatchesSearch(
  country: CanonicalScenarioCountry,
  fields: readonly CountryFieldContribution[],
  query: string,
  locale: string
): boolean {
  const normalized = query.trim().toLocaleLowerCase(locale);
  if (!normalized) return true;
  return fields
    .filter((field) => field.searchable)
    .some((field) => country[field.field].toLocaleLowerCase(locale).includes(normalized));
}

export function copyCountryAttributes(
  source: CanonicalScenarioCountry,
  target: CanonicalScenarioCountry
): CanonicalScenarioCountry {
  return { ...source, id: target.id };
}

export function countryDisplayName(
  country: CanonicalScenarioCountry,
  fallback: string,
  preferredName = ""
): string {
  const preferred = preferredName.trim();
  const configuredLabel = country.label.trim();
  const resourceName = country.name.trim();
  return (preferred ? STANDARD_COUNTRY_NAMES[preferred.toLocaleLowerCase()] ?? preferred : "")
    || (configuredLabel && configuredLabel !== country.id
      ? STANDARD_COUNTRY_NAMES[configuredLabel.toLocaleLowerCase()] ?? configuredLabel
      : "")
    || STANDARD_COUNTRY_NAMES[country.id.toLocaleLowerCase()]
    || STANDARD_COUNTRY_NAMES[resourceName.toLocaleLowerCase()]
    || resourceName
    || country.id.trim()
    || fallback;
}

export function standardCountryName(countryId: string): string {
  return STANDARD_COUNTRY_NAMES[countryId.toLocaleLowerCase()] ?? "";
}

export function countryRuntimeResourceKey(country: CanonicalScenarioCountry): string {
  const name = country.name.trim();
  return name || "others";
}

export function numericCountryValue(value: string): number {
  const parsed = Number(value);
  return Number.isFinite(parsed) ? parsed : 0;
}

export function clampCountryChannel(value: string): number {
  return Math.max(0, Math.min(255, Math.round(numericCountryValue(value))));
}

export function countryColor(country: CanonicalScenarioCountry): string {
  const alpha = clampCountryChannel(country.alpha) / 255;
  return `rgba(${clampCountryChannel(country.red)}, ${clampCountryChannel(country.green)}, ${clampCountryChannel(country.blue)}, ${alpha})`;
}

export function countryFingerprint(country: CanonicalScenarioCountry | null): string {
  return country ? JSON.stringify(country) : "";
}
