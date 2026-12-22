import { armyRuntimeTypeKey, buildArmyDefinitionIndex, resolveIndexedArmyDefinition } from '../features/armies/model';
import { resolveArmyVisualTarget } from '../features/country-visuals/model';
import type { CanonicalArmyDefinitionCatalog, CanonicalCountryVisualProject } from '../types/contracts';



export function buildMapTuningGroups(catalog: CanonicalArmyDefinitionCatalog | null | undefined,
  visuals: CanonicalCountryVisualProject | null | undefined): Map<string, string> {
  const groups = new Map<string, string>();
  const countries = new Set(['others', ...(catalog?.groups.map(group => group.countryId) ?? [])]);
  for (const atlas of visuals?.atlases ?? []) for (const sprite of atlas.sprites) {
    const flag = /^flag_(.+)\.png$/iu.exec(sprite.name);
    if (flag) { countries.add(flag[1]!); groups.set(`type:${sprite.name}:flag`, 'flag'); }
    const building = /^buildmark_(city|factory)_\d+\.png$/u.exec(sprite.name);
    if (building) groups.set(`type:${sprite.name}:construction`, `construction:${building[1]}`);
  }
  const atlas = visuals?.atlases.find(item => item.descriptorFile === 'army_hd.xml');
  if (!atlas) return groups;
  const types = new Set(catalog?.groups.flatMap(group => group.definitions.map(definition => definition.armyType)) ?? []);
  const definitions = buildArmyDefinitionIndex(catalog ?? null);
  for (const country of countries) for (const type of types) {
    const definition = resolveIndexedArmyDefinition(definitions, [country], type);
    const armyType = definition?.armyType ?? type;
    const visual = resolveArmyVisualTarget(atlas, armyType, country, definition?.attributes.sprite);
    const sprite = visual?.templateSpriteName ?? visual?.spriteName;
    if (!sprite) continue;
    for (const kind of ['model', 'health']) groups.set(`type:${sprite}:${kind}`, `${kind}:${armyRuntimeTypeKey(armyType)}`);
  }
  return groups;
}
