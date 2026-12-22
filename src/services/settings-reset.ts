const APPLICATION_STORAGE_PREFIX = "conquering-editor.";
const TABLE_COLUMN_STORAGE_KEY = "conquest-editor-table-columns-v1";
const PRESERVED_LOCAL_STORAGE_KEYS = new Set([
  "conquering-editor.recent-projects",
  "conquering-editor.installation-id",
  "conquering-editor.pending-update"
]);

export interface SettingsResetReceipt {
  removedLocalStorageKeys: readonly string[];
  removedSessionStorageKeys: readonly string[];
}

export function resetAllApplicationSettings(): SettingsResetReceipt {
  if (typeof window === "undefined") {
    return { removedLocalStorageKeys: [], removedSessionStorageKeys: [] };
  }
  const removedLocalStorageKeys = removeManagedKeys(
    window.localStorage,
    PRESERVED_LOCAL_STORAGE_KEYS
  );
  const removedSessionStorageKeys = removeManagedKeys(window.sessionStorage, new Set());
  return {
    removedLocalStorageKeys: Object.freeze(removedLocalStorageKeys),
    removedSessionStorageKeys: Object.freeze(removedSessionStorageKeys)
  };
}

function removeManagedKeys(storage: Storage, preservedKeys: ReadonlySet<string>): string[] {
  const candidates: string[] = [];
  for (let index = 0; index < storage.length; index += 1) {
    const key = storage.key(index);
    if (!key || preservedKeys.has(key)) continue;
    if (key.startsWith(APPLICATION_STORAGE_PREFIX) || key === TABLE_COLUMN_STORAGE_KEY) {
      candidates.push(key);
    }
  }
  for (const key of candidates) storage.removeItem(key);
  return candidates.sort();
}
