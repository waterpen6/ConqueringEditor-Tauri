const STATE_STORAGE_PREFIX = "conquering-editor.event-workspace-view-state.v1";
const MAX_STATE_BYTES = 128 * 1024;
const MAX_STATE_KEYS = 4_096;
const MAX_MEMORY_STATE_ENTRIES = 64;

const memoryState = new Map<string, unknown>();

export function readEventWorkspaceViewState<T>(
  viewId: string,
  scope: string,
  fallback: T,
  validate: (value: unknown) => value is T
): T {
  const key = stateKey(viewId, scope);
  const memory = memoryState.get(key);
  if (memory !== undefined && validate(memory)) {
    rememberState(key, memory);
    return memory;
  }
  if (typeof localStorage === "undefined") return fallback;
  try {
    const raw = localStorage.getItem(key);
    if (!raw || raw.length > MAX_STATE_BYTES) return fallback;
    const parsed: unknown = JSON.parse(raw);
    if (!validate(parsed)) return fallback;
    rememberState(key, parsed);
    return parsed;
  } catch {
    return fallback;
  }
}

export function writeEventWorkspaceViewState<T>(
  viewId: string,
  scope: string,
  state: T
): void {
  const key = stateKey(viewId, scope);
  let serialized: string;
  try {
    serialized = JSON.stringify(state);
  } catch {
    return;
  }
  if (serialized.length > MAX_STATE_BYTES) return;
  rememberState(key, state);
  if (typeof localStorage === "undefined") return;
  try {
    localStorage.setItem(key, serialized);
  } catch {
    
  }
}

export function clearEventWorkspaceViewState(viewId: string, scope: string): void {
  const key = stateKey(viewId, scope);
  memoryState.delete(key);
  if (typeof localStorage === "undefined") return;
  try {
    localStorage.removeItem(key);
  } catch {
    
  }
}

function stateKey(viewId: string, scope: string): string {
  return `${STATE_STORAGE_PREFIX}.${encodeURIComponent(viewId)}.${encodeURIComponent(scope || "session")}`;
}

function rememberState(key: string, state: unknown): void {
  memoryState.delete(key);
  memoryState.set(key, state);
  while (memoryState.size > MAX_MEMORY_STATE_ENTRIES) {
    const oldestKey = memoryState.keys().next().value;
    if (typeof oldestKey !== "string") break;
    memoryState.delete(oldestKey);
  }
}

export function isBoundedViewStateRecord(value: unknown): value is Record<string, unknown> {
  return Boolean(value)
    && typeof value === "object"
    && !Array.isArray(value)
    && Object.keys(value as object).length <= MAX_STATE_KEYS;
}
