import { computed, ref } from "vue";
import { defineStore } from "pinia";
import {
  editorKeybindingRegistry,
  type EditorCommandId,
  type InputBinding,
  type KeybindingOverrideReplacementResult
} from "../commands";
import {
  parseKeybindingProfile,
  serializeKeybindingProfile
} from "../services/keybinding-profile";

const KEYBINDING_STORAGE_KEY = "conquering-editor.keybindings";
const KEYBINDING_PREFERENCES_VERSION = 1;

export const useKeybindingStore = defineStore("keybindings", () => {
  const initialized = ref(false);
  const inputCaptureCount = ref(0);
  const inputCaptureTokens = new Set<symbol>();
  const registryRevision = computed(() => editorKeybindingRegistry.revision.value);
  const inputCaptureActive = computed(() => inputCaptureCount.value > 0);
  const hasOverrides = computed(() => {
    void registryRevision.value;
    return editorKeybindingRegistry.hasOverrides();
  });
  const bindings = computed(() => {
    void registryRevision.value;
    return editorKeybindingRegistry.list();
  });
  const conflicts = computed(() => {
    void registryRevision.value;
    return editorKeybindingRegistry.listConflicts();
  });

  function initializeKeybindings(): void {
    if (initialized.value) return;
    editorKeybindingRegistry.hydrateOverrides(readOverrides());
    initialized.value = true;
  }

  function setBinding(commandId: EditorCommandId, binding: InputBinding | null) {
    const result = editorKeybindingRegistry.setOverride(commandId, binding);
    if (result.accepted) persistOverrides();
    return result;
  }

  function resetBinding(commandId: EditorCommandId): boolean {
    const changed = editorKeybindingRegistry.resetOverride(commandId);
    if (changed) persistOverrides();
    return changed;
  }

  function resetAllBindings(): boolean {
    const changed = editorKeybindingRegistry.resetAllOverrides();
    if (changed) persistOverrides();
    return changed;
  }

  function exportProfile(): string {
    return serializeKeybindingProfile(editorKeybindingRegistry.serializeOverrides());
  }

  function importProfile(contents: string): KeybindingOverrideReplacementResult {
    const profile = parseKeybindingProfile(contents);
    const result = editorKeybindingRegistry.replaceOverrides(profile.overrides);
    if (result.accepted) persistOverrides();
    return result;
  }

  function beginInputCapture(): { dispose(): boolean } {
    const token = Symbol("input-binding-capture");
    inputCaptureTokens.add(token);
    inputCaptureCount.value = inputCaptureTokens.size;
    return {
      dispose: () => {
        if (!inputCaptureTokens.delete(token)) return false;
        inputCaptureCount.value = inputCaptureTokens.size;
        return true;
      }
    };
  }

  return {
    beginInputCapture,
    bindings,
    conflicts,
    hasOverrides,
    exportProfile,
    importProfile,
    initializeKeybindings,
    initialized,
    inputCaptureActive,
    resetAllBindings,
    registryRevision,
    resetBinding,
    setBinding
  };
});

function readOverrides(): Record<EditorCommandId, InputBinding | null> {
  if (typeof localStorage === "undefined") return {};
  try {
    const raw = localStorage.getItem(KEYBINDING_STORAGE_KEY);
    if (!raw) return {};
    const parsed: unknown = JSON.parse(raw);
    if (!isRecord(parsed) || parsed.version !== KEYBINDING_PREFERENCES_VERSION) return {};
    if (!isRecord(parsed.overrides)) return {};
    const result: Record<EditorCommandId, InputBinding | null> = {};
    for (const [commandId, binding] of Object.entries(parsed.overrides)) {
      if (typeof binding === "string" || binding === null) result[commandId] = binding;
    }
    return result;
  } catch {
    return {};
  }
}

function persistOverrides(): void {
  if (typeof localStorage === "undefined") return;
  try {
    localStorage.setItem(
      KEYBINDING_STORAGE_KEY,
      JSON.stringify({
        version: KEYBINDING_PREFERENCES_VERSION,
        overrides: editorKeybindingRegistry.serializeOverrides()
      })
    );
  } catch {
    
  }
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}
