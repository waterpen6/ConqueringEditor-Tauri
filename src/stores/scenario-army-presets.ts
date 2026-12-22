import { readonly, shallowRef } from "vue";
import { defineStore } from "pinia";
import {
  DEFAULT_SCENARIO_ARMY_PRESET,
  normalizeScenarioArmyPreset,
  SCENARIO_ARMY_PRESET_VERSION,
  type ScenarioArmyPreset
} from "../features/scenario-army-presets";

const STORAGE_KEY = "conquering-editor.scenario-army-preset";

export const useScenarioArmyPresetStore = defineStore("scenario-army-preset", () => {
  const initialized = shallowRef(false);
  const preset = shallowRef<ScenarioArmyPreset>({ ...DEFAULT_SCENARIO_ARMY_PRESET });

  function initialize(): void {
    if (initialized.value) return;
    preset.value = readPreset();
    initialized.value = true;
  }

  function replacePreset(next: ScenarioArmyPreset): void {
    initialize();
    preset.value = normalizeScenarioArmyPreset(next);
    persistPreset(preset.value);
  }

  function resetPreset(): void {
    replacePreset({ ...DEFAULT_SCENARIO_ARMY_PRESET });
  }

  return {
    initialized: readonly(initialized),
    preset: readonly(preset),
    initialize,
    replacePreset,
    resetPreset
  };
});

function readPreset(): ScenarioArmyPreset {
  if (typeof localStorage === "undefined") return { ...DEFAULT_SCENARIO_ARMY_PRESET };
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (!raw) return { ...DEFAULT_SCENARIO_ARMY_PRESET };
    const parsed: unknown = JSON.parse(raw);
    if (!isRecord(parsed) || parsed.version !== SCENARIO_ARMY_PRESET_VERSION) {
      return { ...DEFAULT_SCENARIO_ARMY_PRESET };
    }
    return normalizeScenarioArmyPreset(isRecord(parsed.preset) ? parsed.preset : null);
  } catch {
    return { ...DEFAULT_SCENARIO_ARMY_PRESET };
  }
}

function persistPreset(preset: ScenarioArmyPreset): void {
  if (typeof localStorage === "undefined") return;
  try {
    localStorage.setItem(
      STORAGE_KEY,
      JSON.stringify({ version: SCENARIO_ARMY_PRESET_VERSION, preset })
    );
  } catch {
    
  }
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}
