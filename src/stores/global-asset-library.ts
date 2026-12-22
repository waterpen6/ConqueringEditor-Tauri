import { computed, ref, shallowRef } from "vue";
import { defineStore } from "pinia";
import { isTauriRuntime, runWorkspaceCommand } from "../services/tauri-client";
import { commandErrorMessage } from "../i18n/command-error";
import { createWorkspaceWriteQueue } from "./workspace/write-queue";
import { useAutoSaveStore } from "./autosave";
import { isLibraryMetadataEdit, projectLibraryMetadata } from "../features/asset-library/metadata-projection";
import type { AssetLibraryMutation, CanonicalAssetLibraryProject, ExportResult } from "../types/contracts";
import type { LocalizableMessage } from "../i18n/contracts";

interface LibrarySnapshot {
  revision: number;
  project: CanonicalAssetLibraryProject;
  canUndo: boolean;
  canRedo: boolean;
  migrationIssues?: string[];
}

export const GLOBAL_ASSET_LIBRARY_ID = "global-asset-library";

export const useGlobalAssetLibraryStore = defineStore("global-asset-library", () => {
  const project = shallowRef<CanonicalAssetLibraryProject | null>(null);
  const revision = ref(0);
  const canUndo = ref(false);
  const canRedo = ref(false);
  const loading = ref(false);
  const readError = shallowRef<LocalizableMessage | null>(null);
  const migrationError = shallowRef<LocalizableMessage | null>(null);
  const writeError = shallowRef<LocalizableMessage | null>(null);
  const errorMessage = computed(() => writeError.value ?? readError.value ?? migrationError.value);
  let retryWrite: (() => Promise<boolean>) | null = null;
  
  const autosave = useAutoSaveStore();
  autosave.initialize();
  const writes = createWorkspaceWriteQueue(ref(null), ref(0), (kind, args) =>
    !autosave.enabled && project.value !== null && kind === "metadata" && isLibraryMetadataEdit(args[0] as AssetLibraryMutation));
  const previews = shallowRef<AssetLibraryMutation[]>([]);
  const displayProject = computed(() => project.value && previews.value.reduce(projectLibraryMetadata, project.value));
  writes.observe((kind, args) => {
    if (kind !== "metadata") return;
    const mutation = args[0] as AssetLibraryMutation;
    previews.value = [...previews.value, mutation];
    const remove = () => { previews.value = previews.value.filter(value => value !== mutation); };
    return { finish: remove, setStagedActive: active => {
      remove();
      if (active) previews.value = [...previews.value, mutation];
    } };
  });
  let loadingPromise: Promise<boolean> | null = null;

  function accept(snapshot: LibrarySnapshot): void {
    if (snapshot.revision < revision.value) return;
    project.value = snapshot.project;
    revision.value = snapshot.revision;
    canUndo.value = snapshot.canUndo;
    canRedo.value = snapshot.canRedo;
    migrationError.value = snapshot.migrationIssues?.length
      ? { message: `部分旧素材暂未恢复（${snapshot.migrationIssues.length} 条记录），已有素材和新素材导入可继续使用。原件及详细修复记录已保留。` } : null;
  }

  async function load(): Promise<boolean> {
    if (project.value) return true;
    if (!isTauriRuntime()) return false;
    if (loadingPromise) return loadingPromise;
    loading.value = true;
    loadingPromise = (async () => {
      try {
        const result = await runWorkspaceCommand<Record<string, never>, LibrarySnapshot>("get_global_asset_library", undefined, {});
        accept(result.value);
        readError.value = null;
        return true;
      } catch (error) { readError.value = commandErrorMessage(error); return false; }
      finally { loading.value = false; loadingPromise = null; }
    })();
    return loadingPromise;
  }

  async function update<T>(command: string, payload: T, checkRevision = true): Promise<boolean> {
    if (!await load()) return false;
    const isEdit = command !== "adopt_legacy_asset_library";
    try {
      const result = await runWorkspaceCommand<T, LibrarySnapshot>(command, checkRevision ? revision.value : undefined, payload);
      accept(result.value);
      if (isEdit) { writeError.value = null; retryWrite = null; }
      else readError.value = null;
      return true;
    } catch (error) {
      if (isEdit) {
        writeError.value = commandErrorMessage(error);
        retryWrite = () => update(command, payload, checkRevision);
      } else readError.value = commandErrorMessage(error);
      return false;
    }
  }

  const mutate = writes.defer((mutation: AssetLibraryMutation) => update("mutate_global_asset_library", mutation), false, { kind: "metadata" });
  const adoptLegacy = writes.defer((rootPath: string) => update("adopt_legacy_asset_library", rootPath, false), false, { history: "none" });
  const undo = async () => writes.undoStaged() || writes.defer(() => update("history_global_asset_library", false), false)();
  const redo = async () => writes.redoStaged() || writes.defer(() => update("history_global_asset_library", true), false)();
  const retry = writes.defer(async () => retryWrite ? retryWrite() : load(), false);

  async function exportResource<T>(command: string, payload: T): Promise<boolean> {
    if (!await load()) return false;
    try {
      await runWorkspaceCommand<T, ExportResult>(command, undefined, payload);
      readError.value = null;
      return true;
    } catch (error) { readError.value = commandErrorMessage(error); return false; }
  }
  const exportLibrary = writes.defer((targetPath: string) => exportResource("export_global_asset_library", targetPath), false);
  const exportItem = writes.defer((assetId: string, targetPath: string) => exportResource("export_global_asset_library_item", {
    importId: GLOBAL_ASSET_LIBRARY_ID, assetId, targetPath
  }), false);

  async function flush(): Promise<boolean> {
    try { await writes.commitStaged(); }
    catch (error) { writeError.value ??= commandErrorMessage(error); return false; }
    await writes.flush();
    return !writeError.value;
  }

  return { project: displayProject, revision, loading, errorMessage, writeError,
    canUndo: computed(() => canUndo.value || writes.stagedCount.value > 0),
    canRedo: computed(() => canRedo.value || writes.stagedRedoCount.value > 0), load, mutate, adoptLegacy,
    stagedWriteCount: writes.stagedCount,
    undo, redo, retry, exportLibrary, exportItem, flush, pendingWriteCount: writes.pendingCount,
    ready: computed(() => project.value !== null), saving: computed(() => writes.pendingCount.value > 0) };
});
