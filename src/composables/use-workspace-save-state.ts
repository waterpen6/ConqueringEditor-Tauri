import { computed } from "vue";
import { useWorkspaceStore } from "../stores/workspace";
import { useGlobalAssetLibraryStore } from "../stores/global-asset-library";
import { workspaceLeaveGuardRegistry } from "../workspace-leave-guards";

export function useWorkspaceSaveState() {
  const workspace = useWorkspaceStore();
  const globalLibrary = useGlobalAssetLibraryStore();
  const drafts = workspaceLeaveGuardRegistry.blockingDrafts;
  const saving = computed(() => globalLibrary.saving || workspace.checkpointSaving || workspace.writeInProgress
    || drafts.value.some(item => item.contribution.isSaving?.()));
  const pending = computed(() => saving.value || globalLibrary.stagedWriteCount > 0 || workspace.stagedWriteCount > 0 || Boolean(workspace.summary?.dirty) || drafts.value.length > 0);
  const error = computed(() => globalLibrary.writeError?.message || workspace.stagedWriteError || workspace.checkpointError
    || drafts.value.find(item => item.evaluationError)?.evaluationError || "");
  const state = computed(() => {
    if (saving.value) return "saving";
    if (error.value) return "error";
    if (drafts.value.some(item => !item.contribution.save || item.contribution.canSave?.() === false)) return "pending";
    return pending.value ? "pending" : "saved";
  });
  return { pending, state, error };
}
