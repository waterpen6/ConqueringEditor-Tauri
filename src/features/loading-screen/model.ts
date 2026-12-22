import type {
  CanonicalStringTableProject,
  StringTableDevice,
  StringTableLocale
} from "../../types/contracts";
import { entryValue } from "../string-tables/model";

export const LOADING_SCREEN_TIP_KEYS = Object.freeze(
  Array.from({ length: 11 }, (_, index) => `tip ${index + 1}`)
) as readonly LoadingScreenTipKey[];

export const LOADING_SCREEN_TIP_COUNT_KEY = "loading tip count";
export const MAX_LOADING_SCREEN_TIPS = 1000;
export type LoadingScreenTipKey = `tip ${number}`;

export function loadingScreenTipValue(
  project: CanonicalStringTableProject | null | undefined,
  locale: StringTableLocale,
  device: StringTableDevice,
  key: LoadingScreenTipKey
): string {
  return decodeLoadingScreenText(entryValue(project, locale, device, key) ?? "");
}

export function decodeLoadingScreenText(value: string): string {
  return value.replaceAll("\\n", "\n");
}

export function encodeLoadingScreenText(value: string): string {
  return value
    .replaceAll("\r\n", "\n")
    .replaceAll("\r", "\n")
    .replaceAll("\n", "\\n");
}
