import type {
  CanonicalCountryProfile,
  CanonicalCountryProfileProject,
  CanonicalCountryScenarioOverride,
  CanonicalScenario,
  CanonicalScenarioCountry,
  CountryProfileField,
  ImportPreview
} from "../../types/contracts";

export type CountryProfileScenarioArtifact = Pick<
  ImportPreview,
  "importId" | "artifactPath"
> & { scenario: CanonicalScenario };

export const COUNTRY_PROFILE_FIELDS: readonly CountryProfileField[] = Object.freeze([
  "name",
  "label",
  "commander",
  "ai",
  "controlMode",
  "defeated",
  "taxFactor",
  "money",
  "industry",
  "techLevel",
  "alliance",
  "red",
  "green",
  "blue",
  "alpha"
]);

export const COUNTRY_APPEARANCE_FIELDS = ["red", "green", "blue", "alpha"] as const;
export type CountryAppearance = Pick<CanonicalScenarioCountry, typeof COUNTRY_APPEARANCE_FIELDS[number]>;

export function sameCountryAppearance(left: CountryAppearance, right: CountryAppearance): boolean {
  return COUNTRY_APPEARANCE_FIELDS.every(field => left[field] === right[field]);
}

export function withSharedCountryAppearance(
  project: CanonicalCountryProfileProject,
  countryId: string,
  appearance: CountryAppearance
): CanonicalCountryProfileProject {
  const profile = countryProfile(project, countryId);
  if (!profile) throw new Error(`国家 ${countryId} 不存在`);
  const next = withCountryProfile(project, {
    ...profile,
    country: { ...profile.country, ...Object.fromEntries(COUNTRY_APPEARANCE_FIELDS.map(field => [field, appearance[field]])) }
  });
  return {
    ...next,
    scenarioOverrides: next.scenarioOverrides.map(override => override.countryId === countryId
      ? { ...override, fields: override.fields.filter(field => !COUNTRY_APPEARANCE_FIELDS.some(color => color === field)) }
      : override).filter(override => override.fields.length > 0)
  };
}

export interface CountryScenarioReference {
  importId: string;
  scenarioFileName: string;
  scenarioId: string;
  country: CanonicalScenarioCountry;
}

export function buildCountryReferences(
  artifacts: readonly CountryProfileScenarioArtifact[]
): Map<string, CountryScenarioReference[]> {
  const result = new Map<string, CountryScenarioReference[]>();
  for (const artifact of artifacts) {
    for (const country of artifact.scenario.countries) {
      const entries = result.get(country.id) ?? [];
      entries.push({
        importId: artifact.importId,
        scenarioFileName: artifact.scenario.fileName || scenarioFileName(artifact.artifactPath),
        scenarioId: artifact.scenario.id,
        country: cloneCountry(country)
      });
      result.set(country.id, entries);
    }
  }
  for (const entries of result.values()) {
    entries.sort((left, right) =>
      left.scenarioFileName.localeCompare(right.scenarioFileName, "zh-CN")
    );
  }
  return result;
}

export function resolveCountryProfileProject(
  source: CanonicalCountryProfileProject | null,
  artifacts: readonly CountryProfileScenarioArtifact[],
  indexedReferences?: ReadonlyMap<string, readonly CountryScenarioReference[]>
): CanonicalCountryProfileProject {
  const references = indexedReferences ?? buildCountryReferences(artifacts);
  if (!source?.initialized) {
    return deriveCountryProfileProject(references);
  }

  const profiles = source.profiles.map(cloneProfile);
  const knownIds = new Set(profiles.map((profile) => profile.country.id));
  const scenarioOverrides = source.scenarioOverrides.map(cloneOverride);
  for (const [countryId, entries] of references) {
    if (knownIds.has(countryId) || !entries[0]) continue;
    const country = cloneCountry(entries[0].country);
    profiles.push({ displayName: "", country });
    for (const entry of entries.slice(1)) {
      const fields = changedCountryFields(country, entry.country);
      if (fields.length > 0) {
        scenarioOverrides.push({
          scenarioFileName: entry.scenarioFileName,
          countryId,
          fields
        });
      }
    }
  }
  return normalizeProject({
    initialized: true,
    version: 1,
    profiles,
    scenarioOverrides
  });
}

export function countryProfile(
  project: CanonicalCountryProfileProject,
  countryId: string
): CanonicalCountryProfile | null {
  return project.profiles.find((profile) => profile.country.id === countryId) ?? null;
}

export function countryOverrideFields(
  project: CanonicalCountryProfileProject,
  scenarioFileName: string,
  countryId: string
): readonly CountryProfileField[] {
  return project.scenarioOverrides.find(
    (entry) =>
      entry.countryId === countryId
      && entry.scenarioFileName.toLocaleLowerCase() === scenarioFileName.toLocaleLowerCase()
  )?.fields ?? [];
}

export function effectiveScenarioCountry(
  profileCountry: CanonicalScenarioCountry,
  scenarioCountry: CanonicalScenarioCountry,
  overrideFields: readonly CountryProfileField[]
): CanonicalScenarioCountry {
  const result = cloneCountry(profileCountry);
  result.id = scenarioCountry.id;
  for (const field of overrideFields) result[field] = scenarioCountry[field];
  return result;
}

export function withCountryProfile(
  project: CanonicalCountryProfileProject,
  profile: CanonicalCountryProfile
): CanonicalCountryProfileProject {
  const profiles = project.profiles
    .filter((entry) => entry.country.id !== profile.country.id)
    .map(cloneProfile);
  profiles.push(cloneProfile(profile));
  return normalizeProject({ ...project, initialized: true, version: 1, profiles });
}

export function withoutCountryProfile(
  project: CanonicalCountryProfileProject,
  countryId: string
): CanonicalCountryProfileProject {
  return normalizeProject({
    ...project,
    initialized: true,
    version: 1,
    profiles: project.profiles
      .filter((entry) => entry.country.id !== countryId)
      .map(cloneProfile),
    scenarioOverrides: project.scenarioOverrides
      .filter((entry) => entry.countryId !== countryId)
      .map(cloneOverride)
  });
}

export function withScenarioCountryOverride(
  project: CanonicalCountryProfileProject,
  scenarioFileName: string,
  countryId: string,
  fields: readonly CountryProfileField[]
): CanonicalCountryProfileProject {
  const scenarioOverrides = project.scenarioOverrides
    .filter(
      (entry) =>
        entry.countryId !== countryId
        || entry.scenarioFileName.toLocaleLowerCase() !== scenarioFileName.toLocaleLowerCase()
    )
    .map(cloneOverride);
  const normalizedFields = COUNTRY_PROFILE_FIELDS.filter((field) => fields.includes(field));
  if (normalizedFields.length > 0) {
    scenarioOverrides.push({ scenarioFileName, countryId, fields: normalizedFields });
  }
  return normalizeProject({ ...project, initialized: true, version: 1, scenarioOverrides });
}

export function changedCountryFields(
  baseline: CanonicalScenarioCountry,
  candidate: CanonicalScenarioCountry
): CountryProfileField[] {
  return COUNTRY_PROFILE_FIELDS.filter((field) => baseline[field] !== candidate[field]);
}

export function cloneCountry(country: CanonicalScenarioCountry): CanonicalScenarioCountry {
  return { ...country };
}

function deriveCountryProfileProject(
  references: ReadonlyMap<string, readonly CountryScenarioReference[]>
): CanonicalCountryProfileProject {
  const profiles: CanonicalCountryProfile[] = [];
  const scenarioOverrides: CanonicalCountryScenarioOverride[] = [];
  for (const [countryId, entries] of references) {
    const first = entries[0];
    if (!first) continue;
    const country = cloneCountry(first.country);
    profiles.push({ displayName: "", country });
    for (const entry of entries.slice(1)) {
      const fields = changedCountryFields(country, entry.country);
      if (fields.length > 0) {
        scenarioOverrides.push({
          scenarioFileName: entry.scenarioFileName,
          countryId,
          fields
        });
      }
    }
  }
  return normalizeProject({
    initialized: true,
    version: 1,
    profiles,
    scenarioOverrides
  });
}

function normalizeProject(
  project: CanonicalCountryProfileProject
): CanonicalCountryProfileProject {
  const profiles = project.profiles.map(cloneProfile).sort((left, right) =>
    left.country.id.localeCompare(right.country.id, "zh-CN")
  );
  const scenarioOverrides = project.scenarioOverrides
    .map(cloneOverride)
    .sort((left, right) =>
      left.scenarioFileName.localeCompare(right.scenarioFileName, "zh-CN")
      || left.countryId.localeCompare(right.countryId, "zh-CN")
    );
  return { initialized: true, version: 1, profiles, scenarioOverrides };
}

function cloneProfile(profile: CanonicalCountryProfile): CanonicalCountryProfile {
  return { displayName: profile.displayName, country: cloneCountry(profile.country) };
}

function cloneOverride(
  entry: CanonicalCountryScenarioOverride
): CanonicalCountryScenarioOverride {
  return {
    scenarioFileName: entry.scenarioFileName,
    countryId: entry.countryId,
    fields: [...entry.fields]
  };
}

function scenarioFileName(path: string): string {
  return path.replace(/\\/g, "/").split("/").pop() ?? path;
}
