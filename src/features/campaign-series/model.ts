import type { CampaignCardSeries } from "../../types/contracts";

const STORAGE_PREFIX = "conquering-editor.campaign-series-aliases.v1";
const MAX_DISPLAY_NAME_LENGTH = 80;

export type CampaignSeriesAliases = Partial<Record<CampaignCardSeries, string>>;

export const CAMPAIGN_SERIES_IDS: readonly CampaignCardSeries[] = Object.freeze([
  "axis",
  "allies",
  "wto",
  "nato"
]);

export function campaignSeriesDisplayName(
  series: string,
  aliases: Readonly<CampaignSeriesAliases>,
  fallback: string
): string {
  return isCampaignSeries(series) ? aliases[series]?.trim() || fallback : fallback;
}

export function readCampaignSeriesAliases(
  projectRoot: string | undefined
): CampaignSeriesAliases {
  if (typeof localStorage === "undefined" || !projectRoot) return {};
  try {
    const parsed = JSON.parse(localStorage.getItem(storageKey(projectRoot)) ?? "{}") as unknown;
    if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) return {};
    const aliases: CampaignSeriesAliases = {};
    for (const series of CAMPAIGN_SERIES_IDS) {
      const value = (parsed as Record<string, unknown>)[series];
      if (typeof value === "string" && value.trim()) {
        aliases[series] = value.trim().slice(0, MAX_DISPLAY_NAME_LENGTH);
      }
    }
    return aliases;
  } catch {
    return {};
  }
}

export function writeCampaignSeriesAlias(
  projectRoot: string | undefined,
  series: CampaignCardSeries,
  displayName: string,
  current: Readonly<CampaignSeriesAliases>
): CampaignSeriesAliases {
  if (!projectRoot) return { ...current };
  const value = displayName.trim().slice(0, MAX_DISPLAY_NAME_LENGTH);
  const next: CampaignSeriesAliases = { ...current };
  if (value) next[series] = value;
  else delete next[series];
  if (typeof localStorage !== "undefined") {
    localStorage.setItem(storageKey(projectRoot), JSON.stringify(next));
  }
  return next;
}

export function isCampaignSeries(value: string): value is CampaignCardSeries {
  return CAMPAIGN_SERIES_IDS.includes(value as CampaignCardSeries);
}

function storageKey(projectRoot: string): string {
  return `${STORAGE_PREFIX}:${projectRoot
    .replace(/\\/gu, "/")
    .replace(/\/+$/gu, "")
    .toLocaleLowerCase()}`;
}
