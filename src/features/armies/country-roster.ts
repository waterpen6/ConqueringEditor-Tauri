import type { CanonicalArmyDefinitionCatalog } from "../../types/contracts";
import { armyDefinitionRows, buildArmyDefinitionIndex, resolveIndexedArmyDefinition } from "./model";

export function countryArmyRoster(catalog: CanonicalArmyDefinitionCatalog | null, countryId: string) {
  const rows = armyDefinitionRows(catalog);
  const index = buildArmyDefinitionIndex(catalog);
  const types = [...new Set(rows.map(row => row.definition.armyType))];
  return types.flatMap(armyType => {
    const definition = resolveIndexedArmyDefinition(index, [countryId], armyType);
    if (!definition) return [];
    const source = rows.find(row => row.definition === definition)!;
    return [{ definition, sourceCountryId: source.identity.countryId,
      exclusive: source.identity.countryId.toLowerCase() === countryId.toLowerCase() }];
  });
}


export function countryArmySpriteName(countryId: string, armyType: string): string {
  const encode = (value: string) => [...new TextEncoder().encode(value)].map(byte => byte.toString(16).padStart(2, "0")).join("");
  return `ce_${encode(countryId)}-${encode(armyType)}.png`;
}

export async function boundedCountryArmySpriteName(countryId: string, armyType: string): Promise<string> {
  const name = countryArmySpriteName(countryId, armyType);
  if (name.length <= 255) return name;
  const bytes = new TextEncoder().encode(JSON.stringify([countryId, armyType]));
  const hash = new Uint8Array(await crypto.subtle.digest("SHA-256", bytes));
  return `ce_sha256_${[...hash].map(byte => byte.toString(16).padStart(2, "0")).join("")}.png`;
}
