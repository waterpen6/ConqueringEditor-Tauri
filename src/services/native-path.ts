const WINDOWS_VERBATIM_PREFIX = "\\\\?\\";
const WINDOWS_VERBATIM_UNC_PREFIX = "\\\\?\\UNC\\";
const WINDOWS_SLASH_VERBATIM_PREFIX = "//?/";
const WINDOWS_SLASH_VERBATIM_UNC_PREFIX = "//?/UNC/";

export function normalizeNativePath(path: string): string {
  const portable = removeWindowsVerbatimPrefix(path.trim());
  if (!portable || /^[a-z]:[\\/]$/iu.test(portable)) return portable;
  return portable.replace(/[\\/]+$/u, "");
}

export function normalizeNativeResponse<T>(value: T): T {
  if (typeof value === "string") {
    return removeWindowsVerbatimPrefix(value) as T;
  }
  if (Array.isArray(value)) {
    return value.map((entry) => normalizeNativeResponse(entry)) as T;
  }
  if (!isPlainRecord(value)) return value;
  return Object.fromEntries(
    Object.entries(value).map(([key, entry]) => [key, normalizeNativeResponse(entry)])
  ) as T;
}

function removeWindowsVerbatimPrefix(path: string): string {
  const folded = path.toLocaleUpperCase("en-US");
  if (folded.startsWith(WINDOWS_VERBATIM_UNC_PREFIX.toLocaleUpperCase("en-US"))) {
    return `\\\\${path.slice(WINDOWS_VERBATIM_UNC_PREFIX.length)}`;
  }
  if (path.startsWith(WINDOWS_VERBATIM_PREFIX)) {
    return path.slice(WINDOWS_VERBATIM_PREFIX.length);
  }
  if (folded.startsWith(WINDOWS_SLASH_VERBATIM_UNC_PREFIX.toLocaleUpperCase("en-US"))) {
    return `//${path.slice(WINDOWS_SLASH_VERBATIM_UNC_PREFIX.length)}`;
  }
  if (path.startsWith(WINDOWS_SLASH_VERBATIM_PREFIX)) {
    return path.slice(WINDOWS_SLASH_VERBATIM_PREFIX.length);
  }
  return path;
}

function isPlainRecord(value: unknown): value is Record<string, unknown> {
  if (!value || typeof value !== "object") return false;
  const prototype = Object.getPrototypeOf(value);
  return prototype === Object.prototype || prototype === null;
}
