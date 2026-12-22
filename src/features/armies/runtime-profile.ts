

const FUXING_ARMY_IDS: ReadonlyMap<string, number> = new Map([
  ["submarine", 28], ["intercontinentalmissile", 29],
  ...["farmer", "sword", "lancer", "mercenary", "guard", "archer", "musket", "catapult",
    "oldartillery", "carronade", "carriage", "scout", "cavalryarcher", "cavalry",
    "heavycavalry", "knight", "chariot", "elephant", "camp", "fortress", "bastion",
    "sloop", "caravel", "carrack", "bombketch"].map((name, index): [string, number] => [name, index + 60])
]);

export function profileArmyRuntimeId(type: string, profile?: string | null): number | undefined {
  return profile === "fuxing-v1" ? FUXING_ARMY_IDS.get(type.toLocaleLowerCase("en-US")) : undefined;
}
