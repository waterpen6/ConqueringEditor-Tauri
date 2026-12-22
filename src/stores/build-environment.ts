import { defineStore } from "pinia";
import { computed, ref } from "vue";
import { commandErrorMessage } from "../i18n/command-error";
import type { LocalizableMessage } from "../i18n/contracts";
import { inspectBuildEnvironment, isTauriRuntime } from "../services/tauri-client";
import { normalizeNativePath } from "../services/native-path";
import type { BuildEnvironmentInspection } from "../types/contracts";

const STORAGE_KEY = "conquering-editor.build-environment";
const STORAGE_VERSION = 1;
const OUTPUT_DIRECTORY_STORAGE_KEY = "conquering-editor.build-output-directory";
const OUTPUT_DIRECTORY_STORAGE_VERSION = 1;

type BuildEnvironmentStatus = "idle" | "checking" | "ready" | "error";

export const useBuildEnvironmentStore = defineStore("build-environment", () => {
  const selectedRootPath = ref(readStoredRootPath());
  const outputDirectory = ref(readStoredOutputDirectory());
  const inspection = ref<BuildEnvironmentInspection | null>(null);
  const status = ref<BuildEnvironmentStatus>("idle");
  const restoring = ref(false);
  const error = ref<LocalizableMessage | null>(null);
  const ready = computed(() => status.value === "ready" && inspection.value !== null);
  let inspectionGeneration = 0;
  let pendingResolution: { generation: number; requested: string; projectRoot: string; promise: Promise<BuildEnvironmentInspection> } | null = null;

  function normalizeInspection(inspected: BuildEnvironmentInspection): BuildEnvironmentInspection {
    return {
      ...inspected,
      rootPath: normalizeNativePath(inspected.rootPath),
      javaHome: normalizeNativePath(inspected.javaHome),
      androidSdkRoot: normalizeNativePath(inspected.androidSdkRoot),
      androidNdkRoot: normalizeNativePath(inspected.androidNdkRoot)
    };
  }

  function publishInspection(inspected: BuildEnvironmentInspection): BuildEnvironmentInspection {
    const result = normalizeInspection(inspected);
    selectedRootPath.value = result.rootPath;
    inspection.value = result;
    status.value = "ready";
    error.value = null;
    persistRootPath(result.rootPath);
    return result;
  }

  function ensureReady(projectRoot: string): Promise<BuildEnvironmentInspection> {
    const requested = selectedRootPath.value;
    if (pendingResolution?.generation === inspectionGeneration
      && pendingResolution.requested === requested && pendingResolution.projectRoot === projectRoot) {
      return pendingResolution.promise;
    }
    const generation = ++inspectionGeneration;
    const promise = (async () => {
      try {
        const inspected = await inspectBuildEnvironment(requested, projectRoot);
        
        
        return generation === inspectionGeneration ? publishInspection(inspected) : normalizeInspection(inspected);
      } catch (cause) {
        if (generation === inspectionGeneration) {
          status.value = "error";
          error.value = commandErrorMessage(cause);
        }
        throw cause;
      }
    })().finally(() => {
      if (pendingResolution?.generation === generation) pendingResolution = null;
    });
    pendingResolution = { generation, requested, projectRoot, promise };
    return promise;
  }

  async function inspect(rootPath = selectedRootPath.value): Promise<boolean> {
    const requested = normalizeRootPath(rootPath);
    if (!requested || !isTauriRuntime()) return false;
    const generation = ++inspectionGeneration;
    selectedRootPath.value = requested;
    inspection.value = null;
    status.value = "checking";
    error.value = null;
    try {
      const inspected = await inspectBuildEnvironment(requested);
      if (generation !== inspectionGeneration) return false;
      publishInspection(inspected);
      return true;
    } catch (cause) {
      if (generation !== inspectionGeneration) return false;
      status.value = "error";
      error.value = commandErrorMessage(cause);
      return false;
    }
  }

  async function restore(): Promise<boolean> {
    if (!selectedRootPath.value || !isTauriRuntime()) return false;
    restoring.value = true;
    try {
      return await inspect(selectedRootPath.value);
    } finally {
      restoring.value = false;
    }
  }

  function clear(): void {
    inspectionGeneration += 1;
    selectedRootPath.value = "";
    inspection.value = null;
    status.value = "idle";
    error.value = null;
    if (typeof localStorage === "undefined") return;
    try {
      localStorage.removeItem(STORAGE_KEY);
    } catch {
      
    }
  }

  function setOutputDirectory(path: string): void {
    outputDirectory.value = normalizeRootPath(path);
    persistOutputDirectory(outputDirectory.value);
  }

  return {
    selectedRootPath,
    outputDirectory,
    inspection,
    status,
    restoring,
    error,
    ready,
    ensureReady,
    inspect,
    restore,
    setOutputDirectory,
    clear
  };
});

function readStoredRootPath(): string {
  if (typeof localStorage === "undefined") return "";
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (!raw) return "";
    const parsed: unknown = JSON.parse(raw);
    if (
      typeof parsed !== "object"
      || parsed === null
      || Array.isArray(parsed)
      || !("version" in parsed)
      || parsed.version !== STORAGE_VERSION
      || !("rootPath" in parsed)
      || typeof parsed.rootPath !== "string"
    ) {
      return "";
    }
    return normalizeRootPath(parsed.rootPath);
  } catch {
    return "";
  }
}

function persistRootPath(rootPath: string): void {
  if (typeof localStorage === "undefined") return;
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify({
      version: STORAGE_VERSION,
      rootPath
    }));
  } catch {
    
  }
}

function readStoredOutputDirectory(): string {
  if (typeof localStorage === "undefined") return "";
  try {
    const raw = localStorage.getItem(OUTPUT_DIRECTORY_STORAGE_KEY);
    if (!raw) return "";
    const parsed: unknown = JSON.parse(raw);
    if (
      typeof parsed !== "object"
      || parsed === null
      || Array.isArray(parsed)
      || !("version" in parsed)
      || parsed.version !== OUTPUT_DIRECTORY_STORAGE_VERSION
      || !("path" in parsed)
      || typeof parsed.path !== "string"
    ) {
      return "";
    }
    return normalizeRootPath(parsed.path);
  } catch {
    return "";
  }
}

function persistOutputDirectory(path: string): void {
  if (typeof localStorage === "undefined") return;
  try {
    if (!path) {
      localStorage.removeItem(OUTPUT_DIRECTORY_STORAGE_KEY);
      return;
    }
    localStorage.setItem(OUTPUT_DIRECTORY_STORAGE_KEY, JSON.stringify({
      version: OUTPUT_DIRECTORY_STORAGE_VERSION,
      path
    }));
  } catch {
    
  }
}

function normalizeRootPath(rootPath: string): string {
  return normalizeNativePath(rootPath);
}
