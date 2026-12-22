import type { ArmyFieldContribution } from "../../army-fields";
import { profileArmyRuntimeId } from "./runtime-profile";
import type {
  ArmyDefinitionIdentity,
  CanonicalArmyDefinition,
  CanonicalArmyDefinitionCatalog,
  CanonicalArmyDefinitionGroup,
  CanonicalArmyDefinitionPlacement,
  CanonicalArmyMatchup
} from "../../types/contracts";

export interface ArmyDefinitionRow {
  readonly identity: ArmyDefinitionIdentity;
  readonly definition: CanonicalArmyDefinition;
  readonly group: CanonicalArmyDefinitionGroup;
}

export type ArmyDefinitionIndex = ReadonlyMap<string, CanonicalArmyDefinition>;
export type ArmyDefinitionDomain = "land" | "navy" | "air";

const EMPTY_ARMY_DEFINITION_INDEX: ArmyDefinitionIndex = new Map();
const armyDefinitionIndexes = new WeakMap<CanonicalArmyDefinitionCatalog, ArmyDefinitionIndex>();
const armyIndexProfiles = new WeakMap<ArmyDefinitionIndex, string>();

export interface ArmyFieldValidationIssue {
  readonly code: "required" | "integer" | "number" | "range";
  readonly contribution: ArmyFieldContribution;
}

export interface ArmyDefinitionValidation {
  readonly fields: readonly ArmyFieldValidationIssue[];
  readonly minMaxOrder: boolean;
  readonly runtimeFieldErrors: Readonly<Record<string, "strength" | "range-order" | "adjacent-range">>;
  readonly matchupIndexes: Readonly<Record<number, "target" | "attackBonus" | "damageReduction">>;
}

const UTILITY_ARMY_TYPES = new Set([
  "carrier",
  "airstrike",
  "bomber",
  "airborne",
  "nuclearbomb",
  "运输船",
  "空袭",
  "轰炸机",
  "空降兵",
  "核弹"
]);

const BUILT_IN_ARMY_RUNTIME_IDS = new Map<string, number>([
  ["infantry", 0], ["步兵", 0],
  ["panzer", 1], ["装甲车", 1],
  ["artillery", 2], ["火炮", 2],
  ["rocket", 3], ["rocketlauncher", 3], ["火箭炮", 3],
  ["tank", 4], ["坦克", 4],
  ["heavytank", 5], ["重型坦克", 5],
  ["destroyer", 6], ["驱逐舰", 6],
  ["cruiser", 7], ["巡洋舰", 7],
  ["battleship", 8], ["战列舰", 8],
  ["aircraftcarrier", 9], ["航空母舰", 9],
  ["carrier", 10], ["运输船", 10],
  ["airstrike", 11], ["空袭", 11],
  ["bomber", 12], ["轰炸机", 12],
  ["airborne", 13], ["空降兵", 13],
  ["nuclearbomb", 14], ["核弹", 14],
  ["eliteinfantry", 15], ["精英步兵", 15]
]);

export function isUtilityArmyType(armyType: string): boolean {
  return UTILITY_ARMY_TYPES.has(armyType.trim().toLocaleLowerCase("en-US"));
}

export function sameRuntimeArmyType(left: string, right: string, runtimeProfile?: string | null): boolean {
  const normalizedLeft = normalizedArmyType(left);
  const normalizedRight = normalizedArmyType(right);
  if (!normalizedLeft || !normalizedRight) return false;
  if (normalizedLeft === normalizedRight) return true;
  const leftId = armyRuntimeId(normalizedLeft, runtimeProfile);
  return leftId !== null && leftId === armyRuntimeId(normalizedRight, runtimeProfile);
}

function normalizedArmyType(value: string): string {
  return value.trim().toLocaleLowerCase("en-US").replace(/[\s_-]+/gu, "");
}

export function armyRuntimeTypeKey(value: string): string {
  const normalized = normalizedArmyType(value);
  return String(armyRuntimeId(normalized) ?? normalized);
}

function armyRuntimeId(normalized: string, runtimeProfile?: string | null): number | null {
  if (/^[0-9]+$/u.test(normalized)) {
    const value = Number(normalized);
    return Number.isSafeInteger(value) && value >= 0 ? value : null;
  }
  const builtIn = BUILT_IN_ARMY_RUNTIME_IDS.get(normalized);
  if (builtIn !== undefined) return builtIn;
  const profileId = profileArmyRuntimeId(normalized, runtimeProfile);
  if (profileId !== undefined) return profileId;
  if (runtimeProfile === "fuxing-v1") return null;
  const custom = /^customarmy([1-9][0-9]*)$/u.exec(normalized);
  return custom ? 15 + Number(custom[1]) : null;
}

export function armyDefinitionDomain(
  definition: Pick<CanonicalArmyDefinition, "armyType" | "attributes">
): ArmyDefinitionDomain {
  const runtimeId = armyRuntimeId(normalizedArmyType(definition.armyType));
  if (runtimeId !== null && runtimeId >= 6 && runtimeId <= 10) return "navy";
  if (runtimeId !== null && runtimeId >= 11 && runtimeId <= 14) return "air";

  const declared = definition.attributes.domain?.trim().toLocaleLowerCase("en-US");
  if (declared === "navy") return "navy";
  if (declared === "air" || declared === "airforce") return "air";

  const airUnit = definition.attributes.airunit ?? definition.attributes.airforce;
  if (enabledArmyAttribute(airUnit)) return "air";
  const targeting = definition.attributes.targeting?.trim().toLocaleLowerCase("en-US");
  if (targeting === "airstrike" || targeting === "airborne") return "air";
  if (declared === "land") return "land";
  return definition.attributes.attackclass?.trim().toLocaleLowerCase("en-US") === "air"
    ? "air"
    : "land";
}

function enabledArmyAttribute(value: string | undefined): boolean {
  const normalized = value?.trim().toLocaleLowerCase("en-US") ?? "";
  return Boolean(normalized) && !["0", "false", "no", "off"].includes(normalized);
}

export function armyDefinitionRows(
  catalog: CanonicalArmyDefinitionCatalog | null
): readonly ArmyDefinitionRow[] {
  if (!catalog) return [];
  return catalog.groups.flatMap((group) =>
    group.definitions.map((definition) => ({
      identity: { countryId: group.countryId, armyType: definition.armyType },
      definition,
      group
    }))
  );
}

export function buildArmyDefinitionIndex(
  catalog: CanonicalArmyDefinitionCatalog | null | undefined
): ArmyDefinitionIndex {
  if (!catalog) return EMPTY_ARMY_DEFINITION_INDEX;
  const cached = armyDefinitionIndexes.get(catalog);
  if (cached) return cached;
  const index = new Map<string, CanonicalArmyDefinition>();
  for (const group of catalog.groups) {
    const countryId = normalizeArmyLookupKey(group.countryId);
    for (const definition of group.definitions) {
      const key = armyDefinitionLookupKey(countryId, definition.armyType);
      if (!index.has(key)) index.set(key, definition);
      const runtimeId = armyDefinitionRuntimeId(definition.armyType, catalog.runtimeProfile);
      const runtimeKey = `${countryId}\u0000\u0000${runtimeId}`;
      if (runtimeId !== null && !index.has(runtimeKey)) index.set(runtimeKey, definition);
    }
  }
  armyDefinitionIndexes.set(catalog, index);
  if (catalog.runtimeProfile) armyIndexProfiles.set(index, catalog.runtimeProfile);
  return index;
}

export function resolveIndexedArmyDefinition(
  index: ArmyDefinitionIndex,
  countryIds: readonly (string | null | undefined)[],
  armyType: string
): CanonicalArmyDefinition | null {
  const normalizedType = normalizeArmyLookupKey(armyType);
  const runtimeId = armyDefinitionRuntimeId(armyType, armyIndexProfiles.get(index));
  for (const countryId of armyDefinitionCountryKeys(countryIds)) {
    const definition = index.get(`${countryId}\u0000${normalizedType}`)
      ?? (runtimeId === null ? undefined : index.get(`${countryId}\u0000\u0000${runtimeId}`));
    if (definition) return definition;
  }
  
  
  if (/^[0-9]+$/u.test(normalizedType)) {
    return resolveIndexedArmyDefinition(index, countryIds, "infantry");
  }
  return null;
}

export function armyDefinitionCountryKeys(countryIds: readonly (string | null | undefined)[]): string[] {
  const candidates = [...countryIds, ...countryIds.map(id => id?.trim().replace(/\d+$/u, "")), "others"];
  return [...new Set(candidates.filter((id): id is string => Boolean(id))
    .map(normalizeArmyLookupKey).filter(Boolean))];
}

function armyDefinitionRuntimeId(value: string, runtimeProfile?: string | null): number | null {
  if (runtimeProfile === "fuxing-v1") return armyRuntimeId(normalizedArmyType(value), runtimeProfile);
  const key = value === 'heavy tank' ? 'heavytank' : value === 'aircraft carrier' ? 'aircraftcarrier' : value;
  const builtIn = BUILT_IN_ARMY_RUNTIME_IDS.get(key);
  if (builtIn !== undefined) return builtIn;
  const custom = /^customarmy([1-9][0-9]*)$/iu.exec(key);
  return custom ? 15 + Number(custom[1]) : null;
}

function armyDefinitionLookupKey(countryId: string, armyType: string): string {
  return `${normalizeArmyLookupKey(countryId)}\u0000${normalizeArmyLookupKey(armyType)}`;
}

function normalizeArmyLookupKey(value: string): string {
  return value.trim().toLocaleLowerCase("en-US");
}

export function cloneArmyDefinition(
  definition: CanonicalArmyDefinition
): CanonicalArmyDefinition {
  return {
    ...definition,
    attributes: { ...definition.attributes },
    matchups: definition.matchups.map(cloneArmyMatchup)
  };
}

 
export function mergeArmyDefinitionDraft(
  latest: CanonicalArmyDefinition,
  baseline: CanonicalArmyDefinition,
  draft: CanonicalArmyDefinition
): CanonicalArmyDefinition {
  const result = cloneArmyDefinition(latest);
  if (draft.armyType !== baseline.armyType) result.armyType = draft.armyType;
  for (const field of ["strength", "movement", "minAttack", "maxAttack"] as const) {
    if (draft[field] !== baseline[field]) result[field] = draft[field];
  }
  for (const name of new Set([...Object.keys(baseline.attributes), ...Object.keys(draft.attributes)])) {
    if (draft.attributes[name] === baseline.attributes[name]) continue;
    if (draft.attributes[name] === undefined) delete result.attributes[name];
    else result.attributes[name] = draft.attributes[name];
  }
  if (JSON.stringify(draft.matchups) !== JSON.stringify(baseline.matchups)) {
    result.matchups = draft.matchups.map(cloneArmyMatchup);
  }
  return result;
}

export function cloneArmyMatchup(matchup: CanonicalArmyMatchup): CanonicalArmyMatchup {
  return { ...matchup, attributes: { ...matchup.attributes } };
}

export function createArmyDefinition(type = ""): CanonicalArmyDefinition {
  return {
    armyType: type,
    strength: isUtilityArmyType(type) ? 0 : 1,
    movement: 0,
    minAttack: 0,
    maxAttack: 0,
    attributes: {},
    matchups: [],
    extensionsPresent: false
  };
}

export function createArmyPlacement(
  countryId = "others",
  type = ""
): CanonicalArmyDefinitionPlacement {
  return { countryId, definition: createArmyDefinition(type) };
}

export function armyDefinitionFingerprint(
  placement: CanonicalArmyDefinitionPlacement | null
): string {
  return placement ? JSON.stringify(placement) : "";
}

export function armyIdentityKey(identity: ArmyDefinitionIdentity): string {
  return `${identity.countryId}\u0000${identity.armyType}`;
}

export function findArmyDefinition(
  catalog: CanonicalArmyDefinitionCatalog | null,
  identity: ArmyDefinitionIdentity
): CanonicalArmyDefinitionPlacement | null {
  const definition = catalog?.groups
    .find((group) => group.countryId === identity.countryId)
    ?.definitions.find((candidate) => candidate.armyType === identity.armyType);
  return definition
    ? { countryId: identity.countryId, definition: cloneArmyDefinition(definition) }
    : null;
}

export function armyDefinitionCountries(
  catalog: CanonicalArmyDefinitionCatalog | null,
  armyType: string
): readonly string[] {
  if (!catalog) return [];
  return catalog.groups
    .filter((group) => group.definitions.some((definition) => definition.armyType === armyType))
    .map((group) => group.countryId);
}

export function armyFieldValue(
  definition: CanonicalArmyDefinition,
  contribution: ArmyFieldContribution
): string {
  const binding = contribution.binding;
  if (binding.kind === "core") return String(definition[binding.field]);
  const names = [binding.name, ...(binding.mirrors ?? [])];
  const name = names.find((candidate) => definition.attributes[candidate] !== undefined);
  return name ? definition.attributes[name] ?? "" : "";
}

export function updateArmyField(
  definition: CanonicalArmyDefinition,
  contribution: ArmyFieldContribution,
  rawValue: string
): CanonicalArmyDefinition {
  const binding = contribution.binding;
  if (binding.kind === "core") {
    if (binding.field === "armyType") return { ...definition, armyType: rawValue };
    const value = rawValue === "" ? 0 : Number(rawValue);
    return { ...definition, [binding.field]: Number.isFinite(value) ? value : rawValue } as CanonicalArmyDefinition;
  }
  const attributes = { ...definition.attributes };
  const names = [binding.name, ...(binding.mirrors ?? [])];
  if (rawValue === "") names.forEach((name) => delete attributes[name]);
  else names.forEach((name) => { attributes[name] = rawValue; });
  if (binding.name === "counterclasses") {
    if (rawValue === "") delete attributes.counteroverride;
    else attributes.counteroverride = "1";
  }
  return { ...definition, attributes };
}

export function armyMatchesSearch(
  row: ArmyDefinitionRow,
  fields: readonly ArmyFieldContribution[],
  query: string,
  locale: string
): boolean {
  const normalized = query.trim().toLocaleLowerCase(locale);
  if (!normalized) return true;
  return [
    row.identity.countryId,
    row.identity.armyType,
    ...fields
      .filter((field) => field.searchable)
      .map((field) => armyFieldValue(row.definition, field))
  ].some((value) => value.toLocaleLowerCase(locale).includes(normalized));
}

export function validateArmyPlacement(
  placement: CanonicalArmyDefinitionPlacement | null,
  fields: readonly ArmyFieldContribution[]
): ArmyDefinitionValidation {
  if (!placement) {
    return { fields: [], minMaxOrder: false, runtimeFieldErrors: {}, matchupIndexes: {} };
  }
  const fieldIssues: ArmyFieldValidationIssue[] = [];
  for (const contribution of fields) {
    const value = armyFieldValue(placement.definition, contribution);
    if (contribution.required && !value.trim()) {
      fieldIssues.push({ code: "required", contribution });
      continue;
    }
    if (contribution.editor !== "number" || value === "") continue;
    const number = Number(value);
    if (!Number.isFinite(number)) {
      fieldIssues.push({ code: "number", contribution });
      continue;
    }
    if (contribution.integer && !Number.isInteger(number)) {
      fieldIssues.push({ code: "integer", contribution });
      continue;
    }
    if (
      (contribution.min !== undefined && number < contribution.min) ||
      (contribution.max !== undefined && number > contribution.max)
    ) {
      fieldIssues.push({ code: "range", contribution });
    }
  }
  const runtimeFieldErrors: Record<string, "strength" | "range-order" | "adjacent-range"> = {};
  if (placement.definition.strength === 0 && !isUtilityArmyType(placement.definition.armyType)) {
    runtimeFieldErrors.strength = "strength";
  }
  const minRange = optionalIntegerAttribute(placement.definition.attributes.minrange);
  const maxRange = optionalIntegerAttribute(placement.definition.attributes.maxrange);
  if (minRange !== null && maxRange !== null && minRange > maxRange) {
    runtimeFieldErrors["min-range"] = "range-order";
    runtimeFieldErrors["max-range"] = "range-order";
  }
  if (placement.definition.attributes.targeting?.toLocaleLowerCase("en-US") === "adjacent" &&
      ((minRange !== null && minRange !== 1) || (maxRange !== null && maxRange !== 1))) {
    runtimeFieldErrors["min-range"] = "adjacent-range";
    runtimeFieldErrors["max-range"] = "adjacent-range";
  }

  const matchupIndexes: Record<number, "target" | "attackBonus" | "damageReduction"> = {};
  const targets = new Set<string>();
  placement.definition.matchups.forEach((matchup, index) => {
    if (!validArmyKey(matchup.target) || targets.has(matchup.target)) {
      matchupIndexes[index] = "target";
      return;
    }
    targets.add(matchup.target);
    if (!validMatchupNumber(matchup.attackBonus, 1000)) matchupIndexes[index] = "attackBonus";
    else if (!validMatchupNumber(matchup.damageReduction, 100)) {
      matchupIndexes[index] = "damageReduction";
    }
  });
  return {
    fields: fieldIssues,
    minMaxOrder: placement.definition.minAttack > placement.definition.maxAttack,
    runtimeFieldErrors,
    matchupIndexes
  };
}

export function armyPlacementIdentity(
  placement: CanonicalArmyDefinitionPlacement
): ArmyDefinitionIdentity {
  return {
    countryId: placement.countryId,
    armyType: placement.definition.armyType
  };
}

export function hasArmyIdentity(
  catalog: CanonicalArmyDefinitionCatalog | null,
  identity: ArmyDefinitionIdentity,
  except?: ArmyDefinitionIdentity | null
): boolean {
  if (except && armyIdentityKey(identity) === armyIdentityKey(except)) return false;
  return findArmyDefinition(catalog, identity) !== null;
}

export function validArmyKey(value: string): boolean {
  return (
    value.length > 0 &&
    value.length <= 128 &&
    value.trim() === value &&
    !/[<>&\u0000-\u001f\u007f]/u.test(value)
  );
}

export function validArmyCode(value: string, previous?: string | null): boolean {
  return /^[A-Za-z_][A-Za-z0-9_-]{0,127}$/u.test(value)
    || (value === previous && validArmyKey(value));
}

export function validArmyDisplayName(value: string): boolean {
  return value.length <= 128 && !/[\p{Cc}\ufffe\uffff]/u.test(value);
}

function validMatchupNumber(value: string, maximum: number): boolean {
  if (!/^(?:[0-9]+(?:\.[0-9]*)?|\.[0-9]+)(?:[eE][+-]?[0-9]+)?$/u.test(value)) {
    return false;
  }
  const number = Number(value);
  return value.trim() !== "" && Number.isFinite(number) && number >= 0 && number <= maximum;
}

function optionalIntegerAttribute(value: string | undefined): number | null {
  if (value === undefined || value === "" || !/^-?[0-9]+$/u.test(value)) return null;
  const number = Number(value);
  return Number.isSafeInteger(number) ? number : null;
}
