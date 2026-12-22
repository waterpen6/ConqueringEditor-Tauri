import { ref } from "vue";
import { defineStore } from "pinia";

export const AUTO_SAVE_DELAY_OPTIONS = Object.freeze([30, 60, 120, 300, 600] as const);
export const DEFAULT_AUTO_SAVE_DELAY_SECONDS = 120;

export type AutoSaveStatus =
  | "disabled"
  | "unavailable"
  | "idle"
  | "scheduled"
  | "waiting"
  | "saving"
  | "saved"
  | "error";

const AUTO_SAVE_STORAGE_KEY = "conquering-editor.autosave";
const AUTO_SAVE_PREFERENCES_VERSION = 1;

interface AutoSavePreferences {
  enabled: boolean;
  delaySeconds: number;
}

export const useAutoSaveStore = defineStore("autosave", () => {
  const initialized = ref(false);
  const enabled = ref(true);
  const delaySeconds = ref(DEFAULT_AUTO_SAVE_DELAY_SECONDS);
  const status = ref<AutoSaveStatus>("idle");
  const scheduledForUnixMs = ref<number | null>(null);
  const lastSavedAtUnixMs = ref<number | null>(null);
  const lastError = ref("");

  function initialize(): void {
    if (initialized.value) return;
    const preferences = readPreferences();
    enabled.value = preferences.enabled;
    delaySeconds.value = preferences.delaySeconds;
    status.value = enabled.value ? "idle" : "disabled";
    initialized.value = true;
  }

  function setEnabled(value: boolean): void {
    initialize();
    if (enabled.value === value) return;
    enabled.value = value;
    if (value) {
      markIdle();
    } else {
      markDisabled();
    }
    persistPreferences(enabled.value, delaySeconds.value);
  }

  function setDelaySeconds(value: number): void {
    initialize();
    const normalized = normalizeDelaySeconds(value);
    if (delaySeconds.value === normalized) return;
    delaySeconds.value = normalized;
    persistPreferences(enabled.value, delaySeconds.value);
  }

  function markDisabled(): void {
    status.value = "disabled";
    scheduledForUnixMs.value = null;
    lastError.value = "";
  }

  function markUnavailable(): void {
    status.value = "unavailable";
    scheduledForUnixMs.value = null;
    lastError.value = "";
  }

  function markIdle(): void {
    status.value = "idle";
    scheduledForUnixMs.value = null;
    lastError.value = "";
  }

  function markScheduled(atUnixMs: number): void {
    status.value = "scheduled";
    scheduledForUnixMs.value = atUnixMs;
    lastError.value = "";
  }

  function markWaiting(retryAtUnixMs: number): void {
    status.value = "waiting";
    scheduledForUnixMs.value = retryAtUnixMs;
  }

  function markSaving(): void {
    status.value = "saving";
    scheduledForUnixMs.value = null;
    lastError.value = "";
  }

  function markSaved(atUnixMs: number): void {
    status.value = "saved";
    scheduledForUnixMs.value = null;
    lastSavedAtUnixMs.value = atUnixMs;
    lastError.value = "";
  }

  function markError(message: string, retryAtUnixMs: number | null): void {
    status.value = "error";
    scheduledForUnixMs.value = retryAtUnixMs;
    lastError.value = message;
  }

  function resetForProject(): void {
    status.value = enabled.value ? "idle" : "disabled";
    scheduledForUnixMs.value = null;
    lastSavedAtUnixMs.value = null;
    lastError.value = "";
  }

  return {
    delaySeconds,
    enabled,
    initialize,
    initialized,
    lastError,
    lastSavedAtUnixMs,
    markDisabled,
    markError,
    markIdle,
    markSaved,
    markSaving,
    markScheduled,
    markUnavailable,
    markWaiting,
    resetForProject,
    scheduledForUnixMs,
    setDelaySeconds,
    setEnabled,
    status
  };
});

function readPreferences(): AutoSavePreferences {
  const defaults: AutoSavePreferences = {
    enabled: true,
    delaySeconds: DEFAULT_AUTO_SAVE_DELAY_SECONDS
  };
  if (typeof localStorage === "undefined") return defaults;
  try {
    const raw = localStorage.getItem(AUTO_SAVE_STORAGE_KEY);
    if (!raw) return defaults;
    const parsed: unknown = JSON.parse(raw);
    if (!isRecord(parsed) || parsed.version !== AUTO_SAVE_PREFERENCES_VERSION) return defaults;
    return {
      enabled: typeof parsed.enabled === "boolean" ? parsed.enabled : defaults.enabled,
      delaySeconds: normalizeDelaySeconds(Number(parsed.delaySeconds))
    };
  } catch {
    return defaults;
  }
}

function persistPreferences(enabled: boolean, delaySeconds: number): void {
  if (typeof localStorage === "undefined") return;
  try {
    localStorage.setItem(
      AUTO_SAVE_STORAGE_KEY,
      JSON.stringify({
        version: AUTO_SAVE_PREFERENCES_VERSION,
        enabled,
        delaySeconds
      })
    );
  } catch {
    
  }
}

function normalizeDelaySeconds(value: number): number {
  return AUTO_SAVE_DELAY_OPTIONS.includes(value as (typeof AUTO_SAVE_DELAY_OPTIONS)[number])
    ? value
    : DEFAULT_AUTO_SAVE_DELAY_SECONDS;
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}
