import { defineStore } from "pinia";
import { ref, shallowRef } from "vue";
import { commandErrorMessage } from "../i18n/command-error";
import { cleanEditorStorage, getEditorStorageUsage, isTauriRuntime,
  type EditorCleanupReceipt, type EditorStorageUsage } from "../services/tauri-client";

export const useEditorStorageStore = defineStore("editor-storage", () => {
  const usage = shallowRef<EditorStorageUsage | null>(null);
  const receipt = shallowRef<EditorCleanupReceipt | null>(null);
  const scanning = ref(false);
  const cleaning = ref(false);
  const scanError = ref("");
  const cleanupError = ref("");
  let pending: Promise<void> | null = null;

  async function refresh(force = false): Promise<void> {
    if (!isTauriRuntime()) return;
    while (pending) { await pending; if (!force) return; }
    scanning.value = true;
    scanError.value = "";
    const request = (async () => {
      try { usage.value = await getEditorStorageUsage(force); }
      catch (error) { scanError.value = commandErrorMessage(error).message; }
      finally { scanning.value = false; }
    })().finally(() => { if (pending === request) pending = null; });
    pending = request;
    await request;
  }

  async function cleanup(): Promise<void> {
    if (!isTauriRuntime() || cleaning.value) return;
    cleaning.value = true;
    cleanupError.value = "";
    receipt.value = null;
    try {
      receipt.value = await cleanEditorStorage();
      await refresh(true);
    } catch (error) {
      cleanupError.value = commandErrorMessage(error).message;
    } finally { cleaning.value = false; }
  }

  return { usage, receipt, scanning, cleaning, scanError, cleanupError, refresh, cleanup };
});
