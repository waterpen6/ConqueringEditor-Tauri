import { armyDefinitionCountryKeys, buildArmyDefinitionIndex, resolveIndexedArmyDefinition, sameRuntimeArmyType, validArmyKey } from "../armies/model";
import { createArmyInstanceIdentity } from "../scenario-army-identity";
import type {
  CanonicalArmyDefinition,
  CanonicalArmyDefinitionCatalog,
  CanonicalCardDefinition,
  CanonicalCardDefinitionCatalog,
  ScenarioArmyDraft
} from "../../types/contracts";

export const SCENARIO_ARMY_PRESET_VERSION = 1 as const;
const NON_PLACEABLE_ARMY_TYPES = new Set([
  "airborne",
  "airstrike",
  "bomber",
  "carrier",
  "nuclearbomb"
]);

export interface ScenarioArmyPreset {
  readonly unitType: string;
  readonly cardId: string;
  readonly level: number;
  readonly cards: number;
  readonly hp: number | null;
  readonly maxHp: number | null;
  readonly movement: number | null;
  readonly minAttack: number | null;
  readonly maxAttack: number | null;
}

export interface AvailableScenarioArmyType {
  readonly armyType: string;
  readonly sourceCountryId: string;
  readonly definition: CanonicalArmyDefinition;
}

export interface ScenarioArmyCardOption {
  readonly key: string;
  readonly cardId: string;
  readonly countryId: string;
  readonly relatedArmyId: string;
  readonly label: string;
  readonly definition: CanonicalCardDefinition;
}

export const DEFAULT_SCENARIO_ARMY_PRESET: ScenarioArmyPreset = Object.freeze({
  unitType: "infantry",
  cardId: "",
  level: 0,
  cards: 0,
  hp: null,
  maxHp: null,
  movement: null,
  minAttack: null,
  maxAttack: null
});

export function normalizeScenarioArmyPreset(
  source: Partial<ScenarioArmyPreset> | null | undefined
): ScenarioArmyPreset {
  const unitType = normalizeKey(source?.unitType, DEFAULT_SCENARIO_ARMY_PRESET.unitType);
  const maxHp = nullableInteger(source?.maxHp, 9_999, 1);
  const hp = Math.min(nullableInteger(source?.hp, 9_999, 1) ?? maxHp ?? 1, maxHp ?? 9_999);
  const minAttack = nullableInteger(source?.minAttack, 9_999);
  const maxAttack = Math.max(nullableInteger(source?.maxAttack, 9_999) ?? minAttack ?? 0, minAttack ?? 0);
  return {
    unitType,
    cardId: normalizeKey(source?.cardId, ""),
    level: integer(source?.level, 0, 4, 0),
    cards: integer(source?.cards, 0, 15, 0),
    hp: source?.hp === null || source?.hp === undefined ? null : hp,
    maxHp,
    movement: nullableInteger(source?.movement, 99),
    minAttack,
    maxAttack: source?.maxAttack === null || source?.maxAttack === undefined ? null : maxAttack
  };
}

export function availableScenarioArmyTypes(
  catalog: CanonicalArmyDefinitionCatalog | null,
  countryId: string
): readonly AvailableScenarioArmyType[] {
  if (!catalog || !countryId) return [];
  const index = buildArmyDefinitionIndex(catalog);
  const sources = new Map(catalog.groups.flatMap(group => group.definitions.map(definition => [definition, group.countryId] as const)));
  const result = new Map<CanonicalArmyDefinition, AvailableScenarioArmyType>();
  for (const group of catalog.groups) {
    for (const candidate of group.definitions) {
      if (!validArmyKey(candidate.armyType)) continue;
      const definition = resolveIndexedArmyDefinition(index, [countryId], candidate.armyType);
      if (!definition || result.has(definition)) continue;
      result.set(definition, { armyType: definition.armyType, sourceCountryId: sources.get(definition)!, definition });
    }
  }
  return [...result.values()].sort((left, right) =>
    left.armyType.localeCompare(right.armyType, undefined, {
      numeric: true,
      sensitivity: "base"
    })
  );
}

export function placeableScenarioArmyTypes(
  catalog: CanonicalArmyDefinitionCatalog | null,
  countryId: string
): readonly AvailableScenarioArmyType[] {
  return availableScenarioArmyTypes(catalog, countryId).filter(
    ({ armyType, definition }) =>
      !NON_PLACEABLE_ARMY_TYPES.has(armyType)
      && Number.isFinite(definition.strength)
      && definition.strength > 0
  );
}

export function resolveScenarioArmyDefinition(
  catalog: CanonicalArmyDefinitionCatalog | null,
  countryId: string,
  unitType: string
): AvailableScenarioArmyType | null {
  const definition = resolveIndexedArmyDefinition(buildArmyDefinitionIndex(catalog), [countryId], unitType);
  if (!definition || !catalog) return null;
  const group = catalog.groups.find(candidate => candidate.definitions.includes(definition));
  return group ? { armyType: definition.armyType, sourceCountryId: group.countryId, definition } : null;
}

export function scenarioArmyCardOptions(
  catalog: CanonicalCardDefinitionCatalog | null,
  countryId: string,
  availableTypes: readonly AvailableScenarioArmyType[],
  runtimeProfile?: string | null
): readonly ScenarioArmyCardOption[] {
  if (!catalog || !countryId) return [];
  const priorities = armyDefinitionCountryKeys([countryId]);
  const byArmyType = new Map<string, ScenarioArmyCardOption>();
  for (const sourceCountryId of priorities) {
    const group = catalog.groups.find((candidate) => candidate.countryId.trim().toLocaleLowerCase("en-US") === sourceCountryId);
    for (const definition of group?.definitions ?? []) {
      const relatedId = definition.relatedArmyId || definition.id;
      const relatedType = availableTypes.find(candidate => candidate.armyType === relatedId)
        ?? availableTypes.find(candidate => sameRuntimeArmyType(candidate.armyType, relatedId, runtimeProfile));
      if (
        !isUnitCard(definition)
        || !relatedType
        || byArmyType.has(relatedType.armyType)
      ) continue;
      byArmyType.set(relatedType.armyType, {
        key: `${sourceCountryId}\u0000${definition.id}\u0000${definition.relatedArmyId}`,
        cardId: definition.id,
        countryId: group!.countryId,
        relatedArmyId: relatedType.armyType,
        label: definition.title.trim() || definition.name.trim() || definition.id,
        definition
      });
    }
  }
  return [...byArmyType.values()].sort((left, right) =>
    left.label.localeCompare(right.label, undefined, { numeric: true, sensitivity: "base" })
  );
}

export function refreshScenarioArmyPresetFromDefinition(
  source: ScenarioArmyPreset,
  catalog: CanonicalArmyDefinitionCatalog | null,
  countryId: string,
  unitType = source.unitType,
  cards: readonly ScenarioArmyCardOption[] = []
): ScenarioArmyPreset | null {
  const resolved = resolveScenarioArmyDefinition(catalog, countryId, unitType);
  if (!resolved) return null;
  const cardId = cards.find((candidate) => candidate.relatedArmyId === unitType)?.cardId ?? "";
  return normalizeScenarioArmyPreset({
    ...source,
    unitType,
    cardId,
    hp: null,
    maxHp: null,
    movement: null,
    minAttack: null,
    maxAttack: null
  });
}

export function createScenarioArmyDraftFromPreset(
  source: ScenarioArmyPreset,
  catalog: CanonicalArmyDefinitionCatalog | null,
  countryId: string
): ScenarioArmyDraft | null {
  const preset = normalizeScenarioArmyPreset(source);
  const resolved = resolveScenarioArmyDefinition(catalog, countryId, preset.unitType);
  if (!resolved) return null;
  const definition = resolved.definition;
  const maxHp = preset.maxHp ?? clampedDefinitionValue(definition.strength, 9_999);
  const hp = preset.hp === null ? null : Math.min(preset.hp, maxHp);
  const minAttack = preset.minAttack ?? clampedDefinitionValue(definition.minAttack, 9_999);
  const maxAttack = preset.maxAttack === null ? null : Math.max(preset.maxAttack, minAttack);
  return {
    instanceId: null,
    clientInstanceId: createArmyInstanceIdentity(),
    unitType: preset.unitType,
    displayName: null,
    level: preset.level,
    cards: preset.cards,
    strength: preset.maxHp,
    hp,
    maxHp: preset.maxHp,
    movement: preset.movement,
    minAttack: preset.minAttack,
    maxAttack,
    exp: null,
    active: null,
    direction: null,
    morale: null,
    moraleUpTurn: null
  };
}

export function scenarioArmyPresetCardEnabled(cards: number, bit: 0 | 1 | 2): boolean {
  return (cards & (1 << bit)) !== 0;
}

export function setScenarioArmyPresetCard(
  cards: number,
  bit: 0 | 1 | 2,
  enabled: boolean
): number {
  const normalized = integer(cards, 0, 15, 0);
  return enabled ? normalized | (1 << bit) : normalized & ~(1 << bit);
}

function isUnitCard(definition: CanonicalCardDefinition): boolean {
  return ["army", "navy", "airforce"].includes(definition.cardType)
    && validArmyKey(definition.relatedArmyId);
}

function normalizeKey(value: unknown, fallback: string): string {
  if (typeof value !== "string") return fallback;
  const normalized = value.trim();
  if (!normalized) return fallback;
  return validArmyKey(normalized) ? normalized : fallback;
}

function nullableInteger(value: unknown, maximum: number, minimum = 0): number | null {
  if (value === null || value === undefined || value === "") return null;
  const parsed = Number(value);
  return Number.isFinite(parsed)
    ? Math.min(maximum, Math.max(minimum, Math.trunc(parsed)))
    : null;
}

function integer(value: unknown, minimum: number, maximum: number, fallback: number): number {
  const parsed = Number(value);
  return Number.isFinite(parsed)
    ? Math.min(maximum, Math.max(minimum, Math.trunc(parsed)))
    : fallback;
}

function clampedDefinitionValue(value: number, maximum: number): number {
  return integer(value, 0, maximum, 0);
}
