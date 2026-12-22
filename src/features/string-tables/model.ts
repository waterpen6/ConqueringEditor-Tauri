import type {
  CanonicalStringTableDocument,
  CanonicalStringTableProject,
  StringTableDevice,
  StringTableLocale,
  StringTableValuePatch
} from "../../types/contracts";

export const STRING_TABLES_IMPORT_ID = "project-string-tables";
export const STRING_TABLE_LOCALES = ["cn", "en", "ja", "kr", "ru", "tw"] as const;
export const STRING_TABLE_DEVICES = ["desktop", "ipad"] as const;
export const STRING_TABLE_PATCH_LIMIT = 256;

const entryIndexes = new WeakMap<CanonicalStringTableDocument, ReadonlyMap<string, string>>();

export interface StringTableRow {
  key: string;
  exactKey: string;
  visibleKey: string;
  desktopValue: string | undefined;
  ipadValue: string | undefined;
}

export function documentFor(
  project: CanonicalStringTableProject | null | undefined,
  locale: StringTableLocale,
  device: StringTableDevice
): CanonicalStringTableDocument | undefined {
  return project?.documents.find(
    (document) => document.locale === locale && document.device === device
  );
}

export function entryValue(
  project: CanonicalStringTableProject | null | undefined,
  locale: StringTableLocale,
  device: StringTableDevice,
  key: string
): string | undefined {
  const document = documentFor(project, locale, device);
  if (!document) return undefined;
  let index = entryIndexes.get(document);
  if (!index) {
    index = new Map(document.entries.map((entry) => [entry.key, entry.value] as const));
    entryIndexes.set(document, index);
  }
  return index.get(key);
}

export function rowsForLocale(
  project: CanonicalStringTableProject | null | undefined,
  locale: StringTableLocale,
  pendingKeys: readonly string[] = []
): StringTableRow[] {
  const desktop = documentFor(project, locale, "desktop");
  const ipad = documentFor(project, locale, "ipad");
  const keys = new Set<string>(pendingKeys);
  for (const entry of desktop?.entries ?? []) keys.add(entry.key);
  for (const entry of ipad?.entries ?? []) keys.add(entry.key);
  return [...keys]
    .sort((left, right) => left.localeCompare(right, "en"))
    .map((key) => ({
      key,
      exactKey: key,
      visibleKey: visualizeWhitespace(key),
      desktopValue: desktop?.entries.find((entry) => entry.key === key)?.value,
      ipadValue: ipad?.entries.find((entry) => entry.key === key)?.value
    }));
}

export function filterStringTableRows(
  rows: readonly StringTableRow[],
  query: string
): StringTableRow[] {
  const normalized = query.trim().toLocaleLowerCase();
  if (!normalized) return [...rows];
  return rows.filter((row) =>
    [row.exactKey, row.desktopValue, row.ipadValue]
      .filter((value): value is string => value !== undefined)
      .some((value) => value.toLocaleLowerCase().includes(normalized))
  );
}

export function draftCoordinate(
  locale: StringTableLocale,
  device: StringTableDevice,
  key: string
): string {
  return `${locale}\u0000${device}\u0000${key}`;
}

export function patchFromCoordinate(
  coordinate: string,
  value: string
): StringTableValuePatch | null {
  const [locale, device, ...keyParts] = coordinate.split("\u0000");
  const key = keyParts.join("\u0000");
  if (!isStringTableLocale(locale) || !isStringTableDevice(device) || !key) return null;
  return { locale, device, key, value };
}

export function visualizeWhitespace(value: string): string {
  return value
    .replaceAll(" ", "\u00B7")
    .replaceAll("\t", "\u21E5")
    .replaceAll("\r", "\u240D")
    .replaceAll("\n", "\u21B5");
}

export function isValidNewKey(value: string): boolean {
  return value.length > 0 && new TextEncoder().encode(value).length <= 1024;
}

function isStringTableLocale(value: string | undefined): value is StringTableLocale {
  return STRING_TABLE_LOCALES.some((locale) => locale === value);
}

function isStringTableDevice(value: string | undefined): value is StringTableDevice {
  return STRING_TABLE_DEVICES.some((device) => device === value);
}
