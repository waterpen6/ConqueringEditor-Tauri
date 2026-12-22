import { entryValue } from "../string-tables/model";
import type { CanonicalStringTableProject } from "../../types/contracts";

const ARMY_NAMES_ZH: Readonly<Record<string, string>> = Object.freeze({
  infantry: "步兵",
  panzer: "装甲车",
  artillery: "火炮",
  rocket: "火箭炮",
  rocketlauncher: "火箭炮",
  tank: "坦克",
  heavytank: "重型坦克",
  destroyer: "驱逐舰",
  cruiser: "巡洋舰",
  battleship: "战列舰",
  aircraftcarrier: "航空母舰",
  eliteinfantry: "精英步兵",
  carrier: "运输船",
  airstrike: "空袭",
  bomber: "轰炸机",
  airborne: "空降兵",
  nuclearbomb: "核弹"
});

export function displayArmyName(
  armyType: string,
  displayName?: string | null,
  stringTables?: CanonicalStringTableProject | null
): string {
  const source = armyType.trim();
  const name = displayName?.trim() || source;
  const localized = entryValue(stringTables, "cn", "desktop", name)
    || entryValue(stringTables, "cn", "ipad", name);
  if (localized) return localized;
  if (!name) return "自定义兵种";
  const key = name.toLocaleLowerCase("en-US").replace(/[\s_-]+/gu, "");
  return ARMY_NAMES_ZH[key] ?? name;
}

export function displayArmyInstanceName(
  armyType: string,
  displayName: string | null | undefined
): string {
  return displayName?.trim() || displayArmyName(armyType);
}
