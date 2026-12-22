import { defineStore } from "pinia";
import { computed, ref, shallowRef } from "vue";
import { commandErrorMessage } from "../i18n/command-error";
import { getSystemResourceSnapshot, isTauriRuntime } from "../services/tauri-client";
import type { SystemResourceSnapshot } from "../types/contracts";

type SystemResourceStatus = "idle" | "loading" | "ready" | "error" | "unsupported";

export const useSystemResourcesStore = defineStore("system-resources", () => {
  const snapshot = shallowRef<SystemResourceSnapshot | null>(null);
  const status = ref<SystemResourceStatus>(isTauriRuntime() ? "idle" : "unsupported");
  const error = ref("");
  let requestPending = false;
  let requestSequence = 0;
  let activeRootPath = "";

  const available = computed(() => snapshot.value !== null);

  async function refresh(rootPath = ""): Promise<void> {
    if (!isTauriRuntime()) {
      status.value = "unsupported";
      return;
    }
    const normalizedRootPath = rootPath.trim();
    const includeProjectSize = Boolean(normalizedRootPath);
    if (normalizedRootPath !== activeRootPath) {
      activeRootPath = normalizedRootPath;
      requestSequence += 1;
      requestPending = false;
      error.value = "";
    }
    if (requestPending) return;
    requestPending = true;
    const requestId = ++requestSequence;
    if (!snapshot.value) status.value = "loading";
    try {
      const result = await getSystemResourceSnapshot(normalizedRootPath || null);
      if (requestId !== requestSequence) return;
      const previousProjectSize = snapshot.value?.projectDirectoryPhysicalBytes;
      snapshot.value = includeProjectSize || previousProjectSize === null || previousProjectSize === undefined
        ? result
        : {
            ...result,
            projectDirectoryPhysicalBytes: previousProjectSize
          };
      status.value = "ready";
      error.value = "";
    } catch (cause) {
      if (requestId !== requestSequence) return;
      status.value = snapshot.value ? "ready" : "error";
      error.value = commandErrorMessage(cause).message;
    } finally {
      if (requestId === requestSequence) requestPending = false;
    }
  }

  function reset(): void {
    requestSequence += 1;
    requestPending = false;
    activeRootPath = "";
    snapshot.value = null;
    status.value = isTauriRuntime() ? "idle" : "unsupported";
    error.value = "";
  }

  return {
    snapshot,
    status,
    error,
    available,
    refresh,
    reset
  };
});
