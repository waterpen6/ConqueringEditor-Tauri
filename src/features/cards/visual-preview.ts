import type {
  CanonicalCardDefinition,
  CardDefinitionIdentity,
  CanonicalCountryVisualAtlas,
  CanonicalCountryVisualSprite,
  CountryVisualImagePreviewPayload
} from "../../types/contracts";

export type CardVisualTheme = "army" | "navy" | "airforce" | "development" | "strategy";

export interface ResolvedCardVisualPreview {
  readonly theme: CardVisualTheme;
  readonly currentSpriteName: string;
  readonly currentSprite: CanonicalCountryVisualSprite | null;
  readonly templateSprite: CanonicalCountryVisualSprite | null;
  readonly previewSprite: CanonicalCountryVisualSprite | null;
  readonly innerSprite: CanonicalCountryVisualSprite | null;
  readonly request: CountryVisualImagePreviewPayload | null;
}

export function resolveCardVisualPreview(
  definition: CanonicalCardDefinition,
  atlas: CanonicalCountryVisualAtlas | null
): ResolvedCardVisualPreview {
  const theme = cardVisualTheme(definition);
  const complete = definition.attributes.composition === "complete";
  const currentSpriteName = (complete && definition.attributes.compositionFrame)
    || definition.image || definition.baseImage || "card_infantry.png";
  const currentSprite = atlas?.sprites.find(
    (sprite) => sprite.name === currentSpriteName
  ) ?? null;
  const reusableCurrentSprite = currentSpriteName.startsWith("card_custom_")
    ? null
    : currentSpriteName;
  const candidates = [
    `card_template_${theme}.png`,
    reusableCurrentSprite,
    ...fallbackSpriteNames(theme)
  ].filter((name): name is string => Boolean(name));
  const templateSprite = candidates
    .map((name) => atlas?.sprites.find((sprite) => sprite.name === name) ?? null)
    .find((sprite) => sprite !== null) ?? null;
  const previewSprite = currentSprite
    ?? atlas?.sprites.find((sprite) => sprite.name === "card_none.png") ?? null;
  const innerSprite = complete ? null : resolveInnerSprite(currentSprite, atlas);
  const request = previewSprite
    ? {
        resourceId: "project-country-visuals" as const,
        selector: {
          descriptorFile: "cardtex_hd.xml",
          spriteName: previewSprite.name,
          completeCard: !complete,
          cardType: theme,
          ...(innerSprite ? { innerSpriteName: innerSprite.name } : {})
        }
      }
    : null;
  return {
    theme,
    currentSpriteName,
    currentSprite,
    templateSprite,
    previewSprite,
    innerSprite,
    request
  };
}

export function cardVisualPreviewKey(identity: CardDefinitionIdentity): string {
  return `card:${JSON.stringify([identity.countryId, identity.id, identity.relatedArmyId, identity.name])}`;
}

function cardVisualTheme(definition: CanonicalCardDefinition): CardVisualTheme {
  const type = definition.cardType.trim().toLowerCase();
  if (["army", "navy", "airforce", "development", "strategy"].includes(type)) {
    return type as CardVisualTheme;
  }
  const related = definition.relatedArmyId.toLowerCase();
  if (["destroyer", "cruiser", "battleship", "carrier", "navy", "ship"].some(
    (value) => related.includes(value)
  )) return "navy";
  if (["air", "bomber", "fighter", "plane", "missile", "nuclear"].some(
    (value) => related.includes(value)
  )) return "airforce";
  return "army";
}

function fallbackSpriteNames(theme: CardVisualTheme): readonly string[] {
  if (theme === "navy") {
    return ["card_destroyer.png", "card_aircraftcarriers.png", "card_cruiser.png", "card_battleship.png"];
  }
  if (theme === "airforce") {
    return ["card_airstrike.png", "card_bomber.png", "card_nuclearbomb.png", "card_airborneforce.png"];
  }
  if (theme === "development") {
    return ["card_city.png", "card_landfort.png", "card_antiaircraft.png", "card_airport.png"];
  }
  if (theme === "strategy") {
    return ["card_assaultart.png", "card_commander.png", "card_supplyline.png", "card_defendart.png"];
  }
  return ["card_infantry.png", "card_armour.png", "card_artillery.png", "card_rocketlaunch.png"];
}

function resolveInnerSprite(
  currentSprite: CanonicalCountryVisualSprite | null,
  atlas: CanonicalCountryVisualAtlas | null
): CanonicalCountryVisualSprite | null {
  if (!currentSprite?.name.startsWith("card_custom_")) return null;
  const dot = currentSprite.name.lastIndexOf(".");
  const name = dot < 0
    ? `${currentSprite.name}_inner.png`
    : `${currentSprite.name.slice(0, dot)}_inner${currentSprite.name.slice(dot)}`;
  return atlas?.sprites.find((candidate) => candidate.name === name) ?? null;
}
