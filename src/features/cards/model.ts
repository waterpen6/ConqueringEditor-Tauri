import type { CardFieldContribution } from "../../card-fields";
import type {
  CanonicalCardDefinition,
  CanonicalCardDefinitionCatalog,
  CanonicalCardDefinitionGroup,
  CanonicalCardDefinitionPlacement,
  CardDefinitionIdentity
} from "../../types/contracts";

export interface CardDefinitionRow {
  readonly identity: CardDefinitionIdentity;
  readonly definition: CanonicalCardDefinition;
  readonly group: CanonicalCardDefinitionGroup;
}

export interface CardFieldValidationIssue {
  readonly code: "required" | "integer" | "number" | "range";
  readonly contribution: CardFieldContribution;
}

export function cardDefinitionRows(
  catalog: CanonicalCardDefinitionCatalog | null
): readonly CardDefinitionRow[] {
  if (!catalog) return [];
  return catalog.groups.flatMap((group) =>
    group.definitions.map((definition) => ({
      identity: cardIdentity(group.countryId, definition),
      definition,
      group
    }))
  );
}

export function cloneCardDefinition(definition: CanonicalCardDefinition): CanonicalCardDefinition {
  return { ...definition, attributes: { ...definition.attributes } };
}

export function createCardDefinition(id = "", name = ""): CanonicalCardDefinition {
  return {
    id,
    name,
    title: "",
    cardType: "strategy",
    price: "0",
    industry: "0",
    round: "0",
    tech: "1",
    relatedArmyId: "",
    maxTimes: "0",
    intro: "",
    image: "",
    baseImage: "",
    introImage: "",
    attributes: {},
    extensionsPresent: false
  };
}

export function createCardPlacement(
  countryId = "others",
  id = "",
  name = "",
  relatedArmyId = ""
): CanonicalCardDefinitionPlacement {
  return {
    countryId,
    definition: { ...createCardDefinition(id, name), relatedArmyId }
  };
}

export function cardIdentity(
  countryId: string,
  definition: CanonicalCardDefinition
): CardDefinitionIdentity {
  return {
    countryId,
    id: definition.id,
    relatedArmyId: definition.relatedArmyId,
    name: definition.name
  };
}

export function cardIdentityKey(identity: CardDefinitionIdentity): string {
  const runtimeId = normalizedRuntimeCardId(identity.id);
  return runtimeId === null
    ? [identity.countryId, "invalid", identity.id, identity.relatedArmyId, identity.name].join("\u0000")
    : [identity.countryId, "runtime", runtimeId].join("\u0000");
}

export function coreCardKey(identity: CardDefinitionIdentity): string {
  const runtimeId = normalizedRuntimeCardId(identity.id);
  return runtimeId === null
    ? ["invalid", identity.id, identity.relatedArmyId, identity.name].join("\u0000")
    : `runtime\u0000${runtimeId}`;
}

export function findCardDefinition(
  catalog: CanonicalCardDefinitionCatalog | null,
  identity: CardDefinitionIdentity
): CanonicalCardDefinitionPlacement | null {
  const definition = catalog?.groups
    .find((group) => group.countryId === identity.countryId)
    ?.definitions.find((candidate) => sameCardIdentity(candidate, identity));
  return definition
    ? { countryId: identity.countryId, definition: cloneCardDefinition(definition) }
    : null;
}

export function cardDefinitionCountries(
  catalog: CanonicalCardDefinitionCatalog | null,
  identity: CardDefinitionIdentity
): readonly string[] {
  if (!catalog) return [];
  return catalog.groups
    .filter((group) => group.definitions.some((definition) => sameCardIdentity(definition, identity)))
    .map((group) => group.countryId);
}

export function cardDefinitionFingerprint(
  placement: CanonicalCardDefinitionPlacement | null
): string {
  return placement ? JSON.stringify(placement) : "";
}

export function cardFieldValue(
  definition: CanonicalCardDefinition,
  contribution: CardFieldContribution
): string {
  const binding = contribution.binding;
  return binding.kind === "core"
    ? definition[binding.field]
    : definition.attributes[binding.name] ?? "";
}

export function updateCardField(
  definition: CanonicalCardDefinition,
  contribution: CardFieldContribution,
  rawValue: string
): CanonicalCardDefinition {
  const binding = contribution.binding;
  if (binding.kind === "core") {
    if (binding.field === "cardType" && rawValue !== definition.cardType
        && definition.attributes.legacyUiTab !== undefined) {
      const attributes = { ...definition.attributes };
      
      delete attributes.legacyUiTab;
      return { ...definition, [binding.field]: rawValue, attributes };
    }
    return { ...definition, [binding.field]: rawValue };
  }
  const attributes = { ...definition.attributes };
  if (rawValue === "") delete attributes[binding.name];
  else attributes[binding.name] = rawValue;
  return { ...definition, attributes };
}

export function validateCardPlacement(
  placement: CanonicalCardDefinitionPlacement | null,
  fields: readonly CardFieldContribution[]
): readonly CardFieldValidationIssue[] {
  if (!placement) return [];
  const issues: CardFieldValidationIssue[] = [];
  for (const contribution of fields) {
    const value = cardFieldValue(placement.definition, contribution);
    if (contribution.required && !value.trim()) {
      issues.push({ code: "required", contribution });
      continue;
    }
    if (contribution.editor !== "number" || value === "") continue;
    if (!/^-?[0-9]+$/u.test(value)) {
      issues.push({ code: contribution.integer ? "integer" : "number", contribution });
      continue;
    }
    const number = Number(value);
    if (!Number.isSafeInteger(number)) {
      issues.push({ code: "number", contribution });
      continue;
    }
    if ((contribution.min !== undefined && number < contribution.min) ||
        (contribution.max !== undefined && number > contribution.max)) {
      issues.push({ code: "range", contribution });
    }
  }
  return issues;
}

export function cardMatchesSearch(
  row: CardDefinitionRow,
  fields: readonly CardFieldContribution[],
  query: string,
  locale: string
): boolean {
  const normalized = query.trim().toLocaleLowerCase(locale);
  if (!normalized) return true;
  return [
    row.identity.countryId,
    ...fields.filter((field) => field.searchable)
      .map((field) => cardFieldValue(row.definition, field))
  ].some((value) => value.toLocaleLowerCase(locale).includes(normalized));
}

export function validCardKey(value: string, required = true): boolean {
  if (!value && !required) return true;
  return value.length > 0 && value.length <= 128 && value.trim() === value &&
    !/[<>&\u0000-\u001f\u007f]/u.test(value);
}

export function validCardRuntimeId(value: string): boolean {
  return normalizedRuntimeCardId(value) !== null;
}

export function validCardRelatedArmyId(value: string): boolean {
  return validCardKey(value, false);
}

function normalizedRuntimeCardId(value: string): string | null {
  if (!/^[0-9]+$/u.test(value)) return null;
  const number = Number(value);
  return Number.isInteger(number) && number >= 0 && number <= 127 ? String(number) : null;
}

function sameCardIdentity(
  definition: CanonicalCardDefinition,
  identity: CardDefinitionIdentity
): boolean {
  const definitionId = normalizedRuntimeCardId(definition.id);
  const identityId = normalizedRuntimeCardId(identity.id);
  return definitionId !== null && identityId !== null
    ? definitionId === identityId
    : definition.id === identity.id &&
      definition.relatedArmyId === identity.relatedArmyId &&
      definition.name === identity.name;
}
