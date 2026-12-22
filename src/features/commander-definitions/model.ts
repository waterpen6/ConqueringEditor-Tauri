import {
  countryDisplayName,
  countryRuntimeResourceKey,
  standardCountryName
} from "../countries/model";
import type {
  CanonicalCommanderDefinition,
  CanonicalCountryProfile,
  CanonicalCountryVisualAtlas,
  ImportPreview
} from "../../types/contracts";

export const MAX_RUNTIME_COMMANDER_NAME_BYTES = 19;
export const NEW_GENERAL_PORTRAIT_WIDTH = 250;
export const NEW_GENERAL_PORTRAIT_HEIGHT = 260;

export interface CommanderCountryOption {
  value: string;
  label: string;
}

export interface CommanderDefinitionCreateRequest {
  definition: CanonicalCommanderDefinition;
  portraitSourcePath?: string;
}

export interface CommanderCountryOptionSources {
  commanders?: readonly CanonicalCommanderDefinition[];
  countryProfiles?: readonly CanonicalCountryProfile[];
  countryVisualAtlases?: readonly CanonicalCountryVisualAtlas[];
  scenarioArtifacts?: readonly ImportPreview[];
  locale?: string;
}

export function buildCommanderCountryOptions(
  sources: CommanderCountryOptionSources
): readonly CommanderCountryOption[] {
  const labels = new Map<string, string>();
  const addCountry = (rawValue: string, preferredLabel = ""): void => {
    const value = rawValue.trim().toLocaleLowerCase("en-US");
    if (!value || !/^[a-z0-9_-]{1,32}$/u.test(value)) return;
    const label = preferredLabel.trim() || standardCountryName(value) || value;
    if (!labels.has(value) || preferredLabel.trim()) labels.set(value, label);
  };

  for (const atlas of sources.countryVisualAtlases ?? []) {
    for (const sprite of atlas.sprites) {
      const match = /^flag_([a-z0-9_-]+)\.png$/iu.exec(sprite.name);
      if (match?.[1]) addCountry(match[1]);
    }
  }
  for (const profile of sources.countryProfiles ?? []) {
    addCountry(
      countryRuntimeResourceKey(profile.country),
      countryDisplayName(profile.country, profile.country.name || profile.country.id, profile.displayName)
    );
  }
  for (const artifact of sources.scenarioArtifacts ?? []) {
    for (const country of artifact.scenario?.countries ?? []) {
      addCountry(
        countryRuntimeResourceKey(country),
        countryDisplayName(country, country.name || country.id)
      );
    }
  }
  for (const commander of sources.commanders ?? []) addCountry(commander.country);

  return [...labels].map(([value, label]) => ({ value, label })).sort((left, right) =>
    left.label.localeCompare(right.label, sources.locale ?? "zh-CN")
      || left.value.localeCompare(right.value, "en-US")
  );
}

const encoder = new TextEncoder();
const CONTROL_CHARACTER = /[\u0000-\u001f\u007f]/u;

export function isRuntimeCommanderName(value: string): boolean {
  const byteLength = encoder.encode(value).byteLength;
  return byteLength >= 1
    && byteLength <= MAX_RUNTIME_COMMANDER_NAME_BYTES
    && value.trim() === value
    && !CONTROL_CHARACTER.test(value);
}
