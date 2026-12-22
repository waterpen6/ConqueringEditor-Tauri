import type { CanonicalCountryProfileProject, CanonicalCountryVisualProject, CanonicalScenarioCountry } from "../../types/contracts";

export interface CountrySelectSourceContent {
  countryId: string;
  matchName: string;
  title: string;
  description: string;
  photoCode: string;
  flagCode: string;
}

export function countrySelectOptions(
  visuals: CanonicalCountryVisualProject | null,
  profiles: CanonicalCountryProfileProject | null,
  scenarioCountries?: readonly CanonicalScenarioCountry[],
  sourceContents: readonly CountrySelectSourceContent[] = []
) {
  const sprites = visuals?.atlases.find((atlas) => atlas.descriptorFile === "selcountry_hd.xml")?.sprites ?? [];
  const countries = scenarioCountries ?? profiles?.profiles.map((profile) => profile.country) ?? [];
  return countries.map((country) => {
    const id = country.id;
    const source = [...sourceContents].reverse().find((entry) => entry.countryId === id)
      ?? [...sourceContents].reverse().find((entry) => entry.matchName === country.name);
    const profile = profiles?.profiles.find((entry) => entry.country.id.toLowerCase() === id.toLowerCase());
    const candidates = [...new Set([source?.flagCode || id, id, country.name, id.replace(/\d+$/u, "")].map((value) => value.toLowerCase()))];
    const sprite = (prefix: string) => candidates.flatMap((code) =>
      sprites.filter((entry) => entry.name.toLowerCase() === `${prefix}_${code}.png`)
    )[0] ?? null;
    return {
      id,
      name: source?.title || country.label || profile?.displayName || country.name || id,
      flag: sprite("sflag"),
      newFlag: sprite("newflag"),
      button: sprite("button"),
      description: source?.description || `初始资金：${country.money}\n工业：${country.industry}    科技等级：${country.techLevel}`
    };
  });
}
