import type {
  CanonicalCountryVisualAtlas,
  CanonicalCountryVisualSprite
} from "../../types/contracts";

export interface CountryFlagVisualTarget {
  atlas: CanonicalCountryVisualAtlas;
  sprite: CanonicalCountryVisualSprite;
}

 
export function resolveCountryFlagVisual(
  atlases: readonly CanonicalCountryVisualAtlas[] | null | undefined,
  countryId: string
): CountryFlagVisualTarget | null {
  const candidates = atlases ?? [];
  const ids = flagIdCandidates(countryId);
  const flagAtlases = candidates.filter((entry) =>
    entry.descriptorFile.toLocaleLowerCase().startsWith("flag")
  );
  const ordered = [...flagAtlases, ...candidates.filter((entry) => !flagAtlases.includes(entry))];
  
  
  for (const exact of [true, false]) {
    for (const id of ids) {
      for (const atlas of ordered) {
        const sprite = atlas.sprites.find(entry => exact
          ? entry.name === `flag_${id}.png`
          : entry.name.toLocaleLowerCase() === `flag_${id.toLocaleLowerCase()}.png`);
        if (sprite) return { atlas, sprite };
      }
    }
  }
  return null;
}

function flagIdCandidates(countryId: string): string[] {
  const normalized = countryId.trim().replace(/\.png$/iu, "");
  const withoutPrefix = /^flag_/iu.test(normalized) ? normalized.slice(5) : normalized;
  const base = withoutPrefix.replace(/\d+$/u, "");
  return [...new Set([withoutPrefix, base].filter(Boolean))];
}

export interface ArmyVisualTarget {
  spriteName: string;
  templateSpriteName?: string;
}

const STANDARD_ARMY_SPRITE_PREFIXES: Readonly<Record<string, string>> = {
  infantry: "soldier",
  "步兵": "soldier",
  panzer: "panzer",
  "装甲车": "panzer",
  artillery: "cannon",
  "火炮": "cannon",
  rocket: "rocketlauncher",
  rocketlauncher: "rocketlauncher",
  "火箭炮": "rocketlauncher",
  tank: "tank",
  "坦克": "tank",
  "heavy tank": "heavytank",
  heavytank: "heavytank",
  "重型坦克": "heavytank",
  destroyer: "destroyer",
  "驱逐舰": "destroyer",
  cruiser: "cruiser",
  "巡洋舰": "cruiser",
  battleship: "battleship",
  "战列舰": "battleship",
  "aircraft carrier": "aircraftcarrier",
  aircraftcarrier: "aircraftcarrier",
  "航空母舰": "aircraftcarrier",
  "13": "soldier",
  airborne: "soldier",
  "airborne force": "soldier",
  "空降兵": "soldier",
  eliteinfantry: "eliteinfantry",
  "精英步兵": "eliteinfantry"
};

const STANDARD_ARMY_SHARED_SPRITES: Readonly<Record<string, string>> = {
  "10": "transportship.png",
  carrier: "transportship.png",
  "transport ship": "transportship.png",
  "运输船": "transportship.png",
  "11": "fighter.png",
  airstrike: "fighter.png",
  "air strike": "fighter.png",
  "空袭": "fighter.png",
  "12": "bomber.png",
  bomber: "bomber.png",
  "轰炸机": "bomber.png",
  "14": "bomb.png",
  nuclearbomb: "bomb.png",
  "nuclear bomb": "bomb.png",
  "核弹": "bomb.png"
};

export function resolveArmyVisualTarget(
  atlas: CanonicalCountryVisualAtlas | null | undefined,
  armyType: string,
  countryId: string,
  explicitSprite: string | undefined
): ArmyVisualTarget | null {
  if (!atlas) return null;
  const explicit = explicitSprite?.trim();
  const normalizedType = normalizeArmyType(armyType);
  const sourceType = armyType.trim();
  const prefix = STANDARD_ARMY_SPRITE_PREFIXES[normalizedType]
    ?? (/^[a-z][a-z0-9_]*$/iu.test(sourceType) ? sourceType : undefined);
  const sharedSprite = STANDARD_ARMY_SHARED_SPRITES[normalizedType];
  const country = countryId.trim();
  const explicitShared = Boolean(explicit && /_others\.png$/iu.test(explicit));
  const spriteName = (explicitShared ? "" : explicit) || sharedSprite || (prefix && country
    ? `${prefix}_${country}.png`
    : "") || explicit || "";
  if (!spriteName) return null;
  const direct = atlas.sprites.find(sprite => sprite.name === spriteName)
    ?? atlas.sprites.find(sprite => sprite.name.toLocaleLowerCase("en-US") === spriteName.toLocaleLowerCase("en-US"));
  if (direct) return { spriteName: direct.name };

  const candidates = [
    prefix && country ? `${prefix}_${country}.png` : undefined,
    prefix && country.replace(/\d+$/u, "") !== country
      ? `${prefix}_${country.replace(/\d+$/u, "")}.png` : undefined,
    explicitShared ? explicit : undefined,
    explicit ? explicit.replace(/_[^_./]+\.png$/i, "_others.png") : undefined,
    prefix ? `${prefix}_others.png` : undefined,
    prefix ? `${prefix}_ne.png` : undefined,
    prefix && ["destroyer", "cruiser", "battleship", "aircraftcarrier"].includes(prefix)
      ? `${prefix}.png` : undefined
  ].filter((candidate): candidate is string => Boolean(candidate));
  for (const exact of [true, false]) {
    for (const candidate of candidates) {
      const sprite = atlas.sprites.find(sprite => exact ? sprite.name === candidate
        : sprite.name.toLocaleLowerCase("en-US") === candidate.toLocaleLowerCase("en-US"));
      if (sprite) return { spriteName, templateSpriteName: sprite.name };
    }
  }
  return null;
}

function normalizeArmyType(value: string): string {
  return value.trim().replace(/\s+/g, " ").toLocaleLowerCase("en-US");
}
